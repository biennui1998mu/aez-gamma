//! Mods that come with questions: the FOMOD `ModuleConfig.xml` format.
use crate::archive::safe_path;
use crate::error::{Error, Explain, Result};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupKind {
    ExactlyOne,
    AtMostOne,
    AtLeastOne,
    All,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionKind {
    Required,
    Recommended,
    Optional,
    CouldBeUsable,
    NotUsable,
}

#[derive(Debug, Clone)]
enum Need {
    All(Vec<Need>),
    OneOf(Vec<Need>),
    Flag(String, String),
    File(String, String),
    /// Versions of games and tools that have nothing to do with Anomaly.
    Met,
}

#[derive(Debug, Clone)]
struct FileRule {
    source: String,
    /// `None`: same as the source.
    target: Option<String>,
    folder: bool,
    priority: i32,
    always: bool,
}

#[derive(Debug, Clone)]
struct Choice {
    name: String,
    description: String,
    image: Option<String>,
    files: Vec<FileRule>,
    flags: Vec<(String, String)>,
    kind: OptionKind,
    kind_when: Vec<(Need, OptionKind)>,
}

#[derive(Debug, Clone)]
struct Group {
    name: String,
    kind: GroupKind,
    choices: Vec<Choice>,
}

#[derive(Debug, Clone)]
struct Step {
    name: String,
    visible: Option<Need>,
    groups: Vec<Group>,
}

#[derive(Debug, Clone)]
pub struct Fomod {
    pub name: String,
    image: Option<String>,
    required: Vec<FileRule>,
    steps: Vec<Step>,
    when: Vec<(Need, Vec<FileRule>)>,
    picked: BTreeSet<(usize, usize, usize)>,
    touched: BTreeSet<(usize, usize)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChoiceView {
    pub name: String,
    pub description: String,
    pub image: Option<String>,
    pub kind: OptionKind,
    pub picked: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub name: String,
    pub kind: GroupKind,
    pub choices: Vec<ChoiceView>,
}
#[derive(Debug, Clone, Serialize)]
pub struct StepView {
    /// Position in the script; steps that are not needed are left out of the view.
    pub index: usize,
    pub name: String,
    pub groups: Vec<GroupView>,
}
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub name: String,
    pub image: Option<String>,
    pub steps: Vec<StepView>,
}

/// What was picked, by name, so two PCs can compare how they installed the same mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Answer {
    pub step: String,
    pub group: String,
    pub picked: Vec<String>,
}

/// One file or folder to put into the mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub source: PathBuf,
    pub target: PathBuf,
    pub folder: bool,
}

/// Tells whether a game file is there: `Active`, `Inactive` or `Missing`.
pub type FileState<'a> = &'a dyn Fn(&str) -> &'static str;

pub(crate) fn decode(bytes: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| pair([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        // UTF-16 saved without its mark: every other byte of `<?` is zero.
        [b'<', 0, ..] => String::from_utf16_lossy(&bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Reading XML goes one call deeper per level, so a file made to nest without end would run out of
/// stack. Real scripts stay around ten levels.
fn nests_too_deep(text: &str) -> bool {
    const DEEPEST: i32 = 100;
    let (mut rest, mut depth) = (text, 0);
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let end = if rest.starts_with("<!--") { "-->" } else if rest.starts_with("<![CDATA[") { "]]>" } else { ">" };
        let Some(close) = rest.find(end) else { return false };
        let tag = &rest[..close];
        if tag.starts_with("</") {
            depth -= 1;
        } else if !tag.starts_with("<!") && !tag.starts_with("<?") && !tag.ends_with('/') {
            depth += 1;
            if depth > DEEPEST {
                return true;
            }
        }
        rest = &rest[close + end.len()..];
    }
    false
}

/// The description in an `info.xml`.
pub(crate) fn info_text(bytes: &[u8]) -> Option<String> {
    let text = decode(bytes);
    let text = text.trim_start_matches('\u{feff}');
    if nests_too_deep(text) {
        return None;
    }
    let document = roxmltree::Document::parse(text).ok()?;
    child(document.root_element(), "Description")?.text().map(str::to_string)
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name))
}
fn child<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    children(node, name).next()
}
fn attr(node: Node, name: &str) -> String {
    node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value().trim().to_string()).unwrap_or_default()
}
fn image(node: Node, name: &'static str) -> Option<String> {
    child(node, name).map(|n| attr(n, "path")).filter(|p| !p.is_empty())
}

/// The script may ask for its parts to be sorted by name; unlike the format's own default, parts
/// without an `order` stay as written, which is what authors see in their editor.
fn sorted<T>(mut list: Vec<T>, parent: Node, name: impl Fn(&T) -> String) -> Vec<T> {
    match attr(parent, "order").as_str() {
        "Ascending" => list.sort_by_key(|x| name(x).to_lowercase()),
        "Descending" => {
            list.sort_by_key(|x| name(x).to_lowercase());
            list.reverse();
        }
        _ => {}
    }
    list
}

fn read_needs(node: Node) -> Need {
    let list: Vec<Need> = node.children().filter(Node::is_element).map(|n| match n.tag_name().name() {
        "dependencies" => read_needs(n),
        "flagDependency" => Need::Flag(attr(n, "flag"), attr(n, "value")),
        "fileDependency" => Need::File(attr(n, "file"), attr(n, "state")),
        _ => Need::Met,
    }).collect();
    if attr(node, "operator").eq_ignore_ascii_case("or") { Need::OneOf(list) } else { Need::All(list) }
}

fn read_files(node: Option<Node>) -> Vec<FileRule> {
    let Some(node) = node else { return Vec::new() };
    node.children().filter(Node::is_element).filter_map(|n| {
        let folder = match n.tag_name().name().to_ascii_lowercase().as_str() {
            "folder" => true,
            "file" => false,
            _ => return None,
        };
        let yes = |name| matches!(attr(n, name).as_str(), "true" | "1");
        Some(FileRule {
            source: attr(n, "source"),
            target: n.attributes().any(|a| a.name().eq_ignore_ascii_case("destination")).then(|| attr(n, "destination")),
            folder,
            priority: attr(n, "priority").parse().unwrap_or(0),
            always: yes("alwaysInstall"),
        })
    }).collect()
}

fn read_kind(node: Option<Node>) -> OptionKind {
    match node.map(|n| attr(n, "name")).unwrap_or_default().as_str() {
        "Required" => OptionKind::Required,
        "Recommended" => OptionKind::Recommended,
        "NotUsable" => OptionKind::NotUsable,
        "CouldBeUsable" => OptionKind::CouldBeUsable,
        _ => OptionKind::Optional,
    }
}

fn read_choice(node: Node) -> Choice {
    let kind = child(node, "typeDescriptor");
    let depends = kind.and_then(|k| child(k, "dependencyType"));
    Choice {
        name: attr(node, "name"),
        description: child(node, "description").and_then(|d| d.text()).unwrap_or_default().trim().to_string(),
        image: image(node, "image"),
        files: read_files(child(node, "files")),
        flags: child(node, "conditionFlags").into_iter().flat_map(|c| children(c, "flag"))
            .map(|f| (attr(f, "name"), f.text().unwrap_or_default().trim().to_string())).collect(),
        kind: read_kind(depends.and_then(|d| child(d, "defaultType")).or_else(|| kind.and_then(|k| child(k, "type")))),
        kind_when: depends.and_then(|d| child(d, "patterns")).into_iter().flat_map(|p| children(p, "pattern"))
            .map(|p| (child(p, "dependencies").map_or(Need::Met, read_needs), read_kind(child(p, "type")))).collect(),
    }
}

fn read_group(node: Node) -> Group {
    let choices = child(node, "plugins").map(|p| sorted(children(p, "plugin").map(read_choice).collect(), p, |c: &Choice| c.name.clone()));
    Group {
        name: attr(node, "name"),
        kind: match attr(node, "type").as_str() {
            "SelectExactlyOne" => GroupKind::ExactlyOne,
            "SelectAtMostOne" => GroupKind::AtMostOne,
            "SelectAtLeastOne" => GroupKind::AtLeastOne,
            "SelectAll" => GroupKind::All,
            _ => GroupKind::Any,
        },
        choices: choices.unwrap_or_default(),
    }
}

impl Need {
    fn met(&self, flags: &HashMap<String, String>, files: FileState) -> bool {
        match self {
            Need::All(list) => list.iter().all(|n| n.met(flags, files)),
            Need::OneOf(list) => list.is_empty() || list.iter().any(|n| n.met(flags, files)),
            Need::Flag(name, value) => flags.get(name).map(String::as_str).unwrap_or_default() == value,
            Need::File(path, state) => files(path).eq_ignore_ascii_case(state),
            Need::Met => true,
        }
    }
}

impl Fomod {
    /// Finds the script in an unpacked archive: the folder that holds `fomod`, and the script.
    pub fn find(dir: &Path) -> Option<(PathBuf, PathBuf)> {
        walkdir::WalkDir::new(dir).max_depth(4).sort_by_file_name().into_iter().flatten()
            .filter(|e| e.file_type().is_file() && e.file_name().eq_ignore_ascii_case("ModuleConfig.xml"))
            .filter_map(|e| {
                let folder = e.path().parent()?;
                folder.file_name()?.eq_ignore_ascii_case("fomod").then(|| (folder.parent().unwrap_or(dir).to_path_buf(), e.path().to_path_buf()))
            })
            .min_by_key(|(root, _)| root.components().count())
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = decode(bytes);
        let text = text.trim_start_matches('\u{feff}').trim();
        if nests_too_deep(text) {
            return Err(Error::new("Bảng lựa chọn cài đặt của mod này bị lỗi."));
        }
        let doc = Document::parse(text).explain("Bảng lựa chọn cài đặt của mod này bị lỗi.")?;
        let root = doc.root_element();
        if !root.tag_name().name().eq_ignore_ascii_case("config") {
            return Err(Error::new("Bảng lựa chọn cài đặt của mod này bị lỗi."));
        }
        let steps = child(root, "installSteps").map(|all| {
            let steps = children(all, "installStep").map(|s| Step {
                name: attr(s, "name"),
                visible: child(s, "visible").map(read_needs),
                groups: child(s, "optionalFileGroups")
                    .map(|g| sorted(children(g, "group").map(read_group).collect(), g, |g: &Group| g.name.clone())).unwrap_or_default(),
            }).collect();
            sorted(steps, all, |s: &Step| s.name.clone())
        });
        let when = child(root, "conditionalFileInstalls").and_then(|c| child(c, "patterns")).into_iter()
            .flat_map(|p| children(p, "pattern"))
            .map(|p| (child(p, "dependencies").map_or(Need::Met, read_needs), read_files(child(p, "files")))).collect();
        Ok(Self {
            name: child(root, "moduleName").and_then(|n| n.text()).unwrap_or_default().trim().to_string(),
            image: image(root, "moduleImage"),
            required: read_files(child(root, "requiredInstallFiles")),
            steps: steps.unwrap_or_default(),
            when,
            picked: BTreeSet::new(),
            touched: BTreeSet::new(),
        })
    }

    /// Goes through the steps in order, settling each group, and calls `seen` for every step that
    /// shows. Returns the flags set by the end.
    fn settle(&mut self, files: FileState, mut seen: impl FnMut(usize, &Step, &[Vec<OptionKind>], &BTreeSet<(usize, usize, usize)>)) -> HashMap<String, String> {
        let mut flags = HashMap::new();
        for (s, step) in self.steps.iter().enumerate() {
            if step.visible.as_ref().is_some_and(|need| !need.met(&flags, files)) {
                continue;
            }
            let mut all_kinds = Vec::new();
            for (g, group) in step.groups.iter().enumerate() {
                let kinds: Vec<OptionKind> = group.choices.iter()
                    .map(|c| c.kind_when.iter().find(|(need, _)| need.met(&flags, files)).map_or(c.kind, |(_, kind)| *kind)).collect();
                let of = |kind: OptionKind| kinds.iter().position(|&k| k == kind);
                let first_usable = of(OptionKind::Required).or(of(OptionKind::Recommended))
                    .or_else(|| kinds.iter().position(|&k| k != OptionKind::NotUsable));
                let mut on: BTreeSet<usize> = if self.touched.contains(&(s, g)) {
                    (0..kinds.len()).filter(|&c| self.picked.contains(&(s, g, c))).collect()
                } else {
                    (0..kinds.len()).filter(|&c| kinds[c] == OptionKind::Recommended).collect()
                };
                on.retain(|&c| kinds[c] != OptionKind::NotUsable);
                on.extend((0..kinds.len()).filter(|&c| kinds[c] == OptionKind::Required));
                match group.kind {
                    GroupKind::All => on = (0..kinds.len()).collect(),
                    GroupKind::Any => {}
                    GroupKind::AtLeastOne => if on.is_empty() { on.extend(first_usable) },
                    GroupKind::ExactlyOne | GroupKind::AtMostOne => {
                        if on.len() > 1 {
                            let keep = on.iter().copied().find(|&c| kinds[c] == OptionKind::Required).or(on.first().copied());
                            on = keep.into_iter().collect();
                        }
                        if on.is_empty() && group.kind == GroupKind::ExactlyOne {
                            on.extend(first_usable);
                        }
                    }
                }
                for c in 0..kinds.len() {
                    if on.contains(&c) { self.picked.insert((s, g, c)); } else { self.picked.remove(&(s, g, c)); }
                }
                all_kinds.push(kinds);
            }
            // Flags count from the next step on, as when a person goes through the pages.
            for (g, group) in step.groups.iter().enumerate() {
                for (c, choice) in group.choices.iter().enumerate() {
                    if self.picked.contains(&(s, g, c)) {
                        flags.extend(choice.flags.iter().cloned());
                    }
                }
            }
            seen(s, step, &all_kinds, &self.picked);
        }
        flags
    }

    pub fn view(&mut self, files: FileState) -> View {
        let mut steps = Vec::new();
        self.settle(files, |index, step, kinds, picked| {
            let groups = step.groups.iter().enumerate().map(|(g, group)| GroupView {
                name: group.name.clone(), kind: group.kind,
                choices: group.choices.iter().enumerate().map(|(c, choice)| ChoiceView {
                    name: choice.name.clone(), description: choice.description.clone(), image: choice.image.clone(),
                    kind: kinds[g][c], picked: picked.contains(&(index, g, c)),
                }).collect(),
            }).collect();
            steps.push(StepView { index, name: step.name.clone(), groups });
        });
        View { name: self.name.clone(), image: self.image.clone(), steps }
    }

    /// The player clicks a choice.
    pub fn pick(&mut self, step: usize, group: usize, choice: usize) {
        let Some(kind) = self.steps.get(step).and_then(|s| s.groups.get(group)).filter(|g| choice < g.choices.len()).map(|g| g.kind) else { return };
        self.touched.insert((step, group));
        let me = (step, group, choice);
        let was = self.picked.contains(&me);
        match kind {
            GroupKind::All => {}
            GroupKind::ExactlyOne | GroupKind::AtMostOne => {
                self.picked.retain(|&(s, g, _)| (s, g) != (step, group));
                if !was || kind == GroupKind::ExactlyOne {
                    self.picked.insert(me);
                }
            }
            GroupKind::Any | GroupKind::AtLeastOne => {
                if was { self.picked.remove(&me); } else { self.picked.insert(me); }
            }
        }
    }

    pub fn answers(&mut self, files: FileState) -> Vec<Answer> {
        self.view(files).steps.into_iter().flat_map(|step| {
            step.groups.into_iter().map(move |g| Answer {
                step: step.name.clone(), group: g.name,
                picked: g.choices.into_iter().filter(|c| c.picked).map(|c| c.name).collect(),
            })
        }).collect()
    }

    /// What to copy, in order: later entries go over earlier ones.
    pub fn placements(&mut self, files: FileState) -> Result<Vec<Placement>> {
        let mut rules: Vec<FileRule> = self.required.clone();
        let flags = self.settle(files, |s, step, _, picked| {
            for (g, group) in step.groups.iter().enumerate() {
                for (c, choice) in group.choices.iter().enumerate() {
                    let on = picked.contains(&(s, g, c));
                    rules.extend(choice.files.iter().filter(|f| on || f.always).cloned());
                }
            }
        });
        for (need, files_when) in &self.when {
            if need.met(&flags, files) {
                rules.extend(files_when.iter().cloned());
            }
        }
        rules.sort_by_key(|r| r.priority);
        rules.into_iter().filter(|r| r.folder || !r.source.is_empty()).map(|rule| {
            let inside = |p: &str| safe_path(p).ok_or_else(|| Error::with("Mod này muốn ghi ra ngoài thư mục của nó, nên app không cài.", p));
            let source = inside(&rule.source)?;
            let mut target = match &rule.target {
                Some(target) => inside(target)?,
                None => source.clone(),
            };
            // A file aimed at a folder keeps its own name.
            if !rule.folder && rule.target.as_deref().is_some_and(|t| t.is_empty() || t.ends_with(['/', '\\'])) {
                target.push(source.file_name().unwrap_or_default());
            }
            Ok(Placement { source, target, folder: rule.folder })
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: FileState = &|_| "Missing";

    const XML: &str = r#"<?xml version="1.0"?><config><moduleName>Test</moduleName>
    <requiredInstallFiles><folder source="core" destination="gamedata"/></requiredInstallFiles>
    <installSteps order="Explicit">
     <installStep name="Main"><optionalFileGroups><group name="Size" type="SelectExactlyOne"><plugins order="Explicit">
      <plugin name="Small"><description> nhỏ </description><files><folder source="small" destination="gamedata" priority="1"/></files>
        <conditionFlags><flag name="big">no</flag></conditionFlags><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
      <plugin name="Big"><files><folder source="big" destination="gamedata" priority="1"/></files>
        <conditionFlags><flag name="big">yes</flag></conditionFlags><typeDescriptor><type name="Recommended"/></typeDescriptor></plugin>
     </plugins></group></optionalFileGroups></installStep>
     <installStep name="Big only"><visible><flagDependency flag="big" value="yes"/></visible><optionalFileGroups>
      <group name="Extras" type="SelectAny"><plugins>
       <plugin name="Icon"><files><file source="extra\icon.dds" destination="gamedata\textures\"/></files><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
       <plugin name="Bad"><typeDescriptor><type name="NotUsable"/></typeDescriptor></plugin>
      </plugins></group></optionalFileGroups></installStep>
    </installSteps>
    <conditionalFileInstalls><patterns><pattern><dependencies operator="And"><flagDependency flag="big" value="yes"/></dependencies>
      <files><file source="patch.ltx" destination="gamedata/configs/patch.ltx"/></files></pattern></patterns></conditionalFileInstalls>
    </config>"#;

    fn sources(f: &mut Fomod) -> Vec<String> {
        f.placements(NONE).unwrap().iter().map(|p| p.source.to_string_lossy().replace('\\', "/")).collect()
    }

    #[test]
    fn starts_with_what_the_author_recommends() {
        let mut f = Fomod::parse(XML.as_bytes()).unwrap();
        let view = f.view(NONE);
        assert_eq!(view.steps.len(), 2);
        assert_eq!(view.steps[0].groups[0].choices.iter().map(|c| c.picked).collect::<Vec<_>>(), [false, true]);
        assert_eq!(view.steps[0].groups[0].choices[0].description, "nhỏ");
        // Priority 0 first, so the picked folder goes over the core files.
        assert_eq!(sources(&mut f), ["core", "patch.ltx", "big"]);
    }

    #[test]
    fn a_choice_changes_later_steps_and_files() {
        let mut f = Fomod::parse(XML.as_bytes()).unwrap();
        f.view(NONE);
        f.pick(1, 0, 0);
        f.pick(1, 0, 1);
        assert_eq!(sources(&mut f), ["core", "extra/icon.dds", "patch.ltx", "big"]);
        let icon = f.placements(NONE).unwrap().into_iter().find(|p| !p.folder && p.source.ends_with("icon.dds")).unwrap();
        assert_eq!(icon.target, ["gamedata", "textures", "icon.dds"].iter().collect::<PathBuf>());
        f.pick(0, 0, 0);
        assert_eq!(f.view(NONE).steps.len(), 1);
        assert_eq!(sources(&mut f), ["core", "small"]);
        assert_eq!(f.answers(NONE), [Answer { step: "Main".into(), group: "Size".into(), picked: vec!["Small".into()] }]);
        // Clicking the picked one of "exactly one" keeps it.
        f.pick(0, 0, 0);
        assert_eq!(sources(&mut f), ["core", "small"]);
    }

    #[test]
    fn reads_utf16() {
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(XML.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(Fomod::parse(&bytes).unwrap().name, "Test");
    }

    #[test]
    fn refuses_to_write_outside_the_mod() {
        let xml = r#"<config><requiredInstallFiles><file source="a" destination="..\..\a"/></requiredInstallFiles></config>"#;
        assert!(Fomod::parse(xml.as_bytes()).unwrap().placements(NONE).is_err());
    }
}
