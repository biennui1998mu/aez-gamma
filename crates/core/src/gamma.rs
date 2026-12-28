//! Updating G.A.M.M.A. itself without losing what the player changed.
//!
//! The G.A.M.M.A. Launcher keeps three clones: the definition (its own mods, patches for the game
//! and the list), large files, and the Gunslinger guns. The commit they stand at is what is
//! installed. An update is the difference to the newest commit, plus the lines of the download list
//! that changed. What the player altered is found by comparing with the installed commit.
use crate::archive::{safe_path, SevenZip};
use crate::error::{Error, Explain, Result};
use crate::files::has_content;
use crate::git::{Git, Repo, TreeFile};
use crate::hash;
use crate::instance::Instance;
use crate::job::{Job, Tone};
use crate::journal::Move;
use crate::modlist::{key, ModList, SEPARATOR};
use crate::store::{Store, Wish};
use crate::sync::Lines;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub mod fresh;

pub const LIST_ADDRESS: &str = "https://stalker-gamma.com/api/client/v1/mods/list";
const DEFINITION: &str = "Stalker_GAMMA";
/// From the one that gives way to the one that wins.
const CLONES: [&str; 3] = ["gamma_large_files_v2", "teivaz_anomaly_gunslinger", DEFINITION];
const GUNSLINGER: &str = "312- Gunslinger Guns for Anomaly - Teivazcz & Gunslinger Team";
const LIST_IN_REPO: &str = "G.A.M.M.A/modpack_data/modlist.txt";
const DOWNLOADS_IN_REPO: &str = "G.A.M.M.A/modpack_data/modpack_maker_list.txt";
const NEWEST: &str = "refs/aez/new";
const STATE: &str = ".aez/gamma.json";
/// How an update is called in the undo history.
pub const UPDATE_LABEL: &str = "Cập nhật GAMMA lên bản";
const INSTALLED_LIST: &str = ".Grok's Modpack Installer/mods.txt";

/// A line of the download list. Its number is part of the mod's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub number: usize,
    line: String,
    pub url: String,
    dirs: Vec<String>,
    author: String,
    pub title: String,
    page: String,
    file: String,
    md5: String,
    /// How many bytes come, where that is known beforehand.
    pub size: Option<u64>,
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{feff}').lines().map(str::trim_end).filter(|l| !l.trim().is_empty())
}

pub fn rows(text: &str) -> Vec<Row> {
    lines(text).enumerate().filter_map(|(i, line)| {
        let cells: Vec<&str> = line.split('\t').map(str::trim).collect();
        let cell = |n: usize| cells.get(n).copied().unwrap_or_default().to_string();
        // A line with a single cell names a group.
        if cells.len() < 4 || !cell(0).starts_with("http") {
            return None;
        }
        let mut dirs: Vec<String> = Vec::new();
        // Some lines begin the folder with a slash, as if it were a drive's.
        for dir in cell(1).split(':').map(|d| d.trim().trim_start_matches(['/', '\\'])).filter(|d| !d.is_empty() && *d != "0") {
            if !dirs.iter().any(|d| d == dir) {
                dirs.push(dir.to_string());
            }
        }
        // One line has a space where the tab before the checksum belongs.
        let (mut file, mut md5) = (cell(5), cell(6).to_lowercase());
        if let Some((name, sum)) = file.clone().rsplit_once(' ').filter(|(_, s)| md5.is_empty() && s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())) {
            (file, md5) = (name.trim().to_string(), sum.to_lowercase());
        }
        Some(Row {
            number: i + 1, line: line.to_string(), url: cell(0), dirs, author: cell(2), title: cell(3), page: cell(4),
            file, md5, size: None,
        })
    }).collect()
}

impl Row {
    /// A download that is no line of the list, such as the game itself.
    pub fn page(url: &str, title: &str, size: u64) -> Self {
        Self {
            number: 0, line: String::new(), url: url.into(), dirs: Vec::new(), author: String::new(), title: title.into(),
            page: String::new(), file: String::new(), md5: String::new(), size: Some(size),
        }
    }
    pub fn folder(&self) -> String {
        format!("{}- {} {}", self.number, self.title, self.author).trim().to_string()
    }
    fn same_mod(&self, other: &Row) -> bool {
        key(&self.title) == key(&other.title) && key(&self.author) == key(&other.author)
    }
    /// Whether both lines install the same files.
    fn same_files(&self, other: &Row) -> bool {
        self.url == other.url && self.dirs == other.dirs && (self.md5 == other.md5 || self.md5.is_empty() || other.md5.is_empty())
    }
    pub fn from_moddb(&self) -> bool {
        let host = self.url.split('/').nth(2).unwrap_or_default();
        host == "moddb.com" || host.ends_with(".moddb.com")
    }
    /// The name the archive gets in `downloads`.
    pub fn archive(&self) -> String {
        let name = if self.file.is_empty() { self.url.rsplit('/').next().unwrap_or_default().to_string() } else { self.file.clone() };
        let name: String = name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect();
        // Many archives on GitHub are all called `main.zip`.
        if self.file.is_empty() { format!("aez-{}-{name}", self.number) } else { name }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    /// The commit whose files are installed, for each clone.
    applied: BTreeMap<String, String>,
    /// Where the clone stood then. When it has moved, the G.A.M.M.A. Launcher ran after this app.
    heads: BTreeMap<String, String>,
}

struct Clones {
    repos: BTreeMap<&'static str, Repo>,
    applied: BTreeMap<&'static str, String>,
    heads: BTreeMap<String, String>,
}

impl Clones {
    fn open(inst: &Instance) -> Result<Self> {
        let git = Git::find(inst)?;
        let state: State = fs::read(inst.root.join(STATE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut all = Self { repos: BTreeMap::new(), applied: BTreeMap::new(), heads: BTreeMap::new() };
        for name in CLONES {
            let dir = inst.installer_dir().join("resources").join(name);
            if !dir.join(".git").exists() {
                return Err(Error::new("Chưa thấy dữ liệu của GAMMA Launcher trên máy này. Hãy mở nó và cài GAMMA một lần, sau đó app cập nhật được."));
            }
            let repo = Repo::of_others(git.clone(), &dir);
            let head = repo.ask(&["rev-parse", "HEAD"])?.trim().to_string();
            let ours = state.applied.get(name).filter(|_| state.heads.get(name) == Some(&head));
            all.applied.insert(name, ours.cloned().unwrap_or_else(|| head.clone()));
            all.heads.insert(name.to_string(), head);
            all.repos.insert(name, repo);
        }
        Ok(all)
    }

    /// Makes sure the files themselves are on this PC.
    fn bring<'b>(&self, title: &str, blobs: impl Iterator<Item = &'b Blob>, job: &Job) -> Result<()> {
        let mut wanted: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        for blob in blobs {
            wanted.entry(blob.clone).or_default().insert(blob.sha.clone());
        }
        for (clone, shas) in wanted {
            self.repos[clone].bring(title, &shas.into_iter().collect::<Vec<_>>(), job)?;
        }
        Ok(())
    }

    fn file(&self, commit: &str, path: &str) -> Result<String> {
        self.repos[DEFINITION].ask(&["cat-file", "blob", &format!("{commit}:{path}")])
    }
}

fn day(repo: &Repo, commit: &str) -> String {
    let text = repo.ask(&["show", "-s", "--format=%cs %h", commit]).unwrap_or_default();
    match text.trim().split_once(' ').and_then(|(date, hash)| Some((date.splitn(3, '-').collect::<Vec<_>>(), hash.get(..7)?))) {
        Some((date, hash)) if date.len() == 3 => format!("{}/{}/{} ({hash})", date[2], date[1], date[0]),
        _ => String::new(),
    }
}

/// The installed state in words: the day and the short name of its commit.
pub fn state_name(inst: &Instance) -> String {
    let known = Clones::open(inst).map(|c| day(&c.repos[DEFINITION], &c.applied[DEFINITION])).unwrap_or_default();
    if known.is_empty() { inst.gamma_version().unwrap_or_default() } else { known }
}

/// The names in the list of the installed G.A.M.M.A., in lower case.
pub fn names(inst: &Instance) -> Result<HashSet<String>> {
    let installed = Clones::open(inst).and_then(|c| c.file(&c.applied[DEFINITION], LIST_IN_REPO)).ok();
    let own = [inst.installer_dir().join("resources").join(DEFINITION).join(LIST_IN_REPO), inst.installer_dir().join(LIST_IN_REPO)];
    let text = installed.or_else(|| own.iter().find_map(|p| fs::read_to_string(p).ok()))
        .ok_or_else(|| Error::new("Không thấy danh sách gốc của GAMMA. Hãy mở GAMMA Launcher một lần rồi làm lại."))?;
    Ok(ModList::parse(&text).shown().map(|e| key(&e.name)).collect())
}

/// Keys, mouse and graphics of the player, in the game folder. No update touches it.
const SETTINGS: &str = "/appdata/user.ltx";

/// The files the installed G.A.M.M.A. puts into the game folder, by path in it, in lower case.
pub fn in_game(inst: &Instance) -> Result<HashSet<String>> {
    let clones = Clones::open(inst)?;
    let base = format!("{}/", inst.game_dir.to_string_lossy().replace('\\', "/").to_lowercase());
    let all = laid(&clones, &clones.applied, &inst.game_dir, &installed_rows(inst))?;
    Ok(all.into_iter().filter(|(_, (folder, _))| folder.is_none()).filter_map(|(to, _)| Some(to.strip_prefix(&base)?.to_string())).collect())
}

fn installed_rows(inst: &Instance) -> Vec<Row> {
    rows(&String::from_utf8_lossy(&fs::read(inst.root.join(INSTALLED_LIST)).unwrap_or_default()))
}

fn newest_text(address: &str) -> Result<String> {
    if address.starts_with("http") {
        crate::web::get(address, None)
    } else {
        fs::read_to_string(address).explain("Không đọc được danh sách tải của GAMMA.")
    }
}

/// Whether there is something newer than what is installed. Quick, and changes nothing.
pub fn check(inst: &Instance, list_address: &str, job: &Job) -> Result<bool> {
    let clones = Clones::open(inst)?;
    for (name, repo) in &clones.repos {
        job.check()?;
        let newest = repo.ask(&["ls-remote", "origin", "refs/heads/main"])?;
        if newest.split_whitespace().next().is_some_and(|n| n != clones.applied[name]) {
            return Ok(true);
        }
    }
    let (old, new) = (installed_rows(inst), rows(&newest_text(list_address)?));
    Ok(!old.is_empty() && new.iter().any(|r| !old.iter().any(|o| o.number == r.number && o.same_mod(r) && o.same_files(r))))
}

/// The page that says which G.A.M.M.A. Launcher is the current one. Nothing else says so.
pub const LAUNCHER_PAGE: &str = "https://raw.githubusercontent.com/Grokitach/Stalker_GAMMA/main/README.md";

/// The version of the G.A.M.M.A. Launcher, `8.6`: the one here, and a newer one if there is any.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Launcher {
    pub here: String,
    pub new: Option<String>,
}

/// The version Windows shows for a program, out of the fixed block every version resource has.
fn file_version(program: &[u8]) -> Option<(u16, u16)> {
    const START: [u8; 8] = [0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0];
    let at = program.windows(START.len()).position(|w| w == START)? + START.len();
    let half = |i: usize| Some(u16::from_le_bytes(program.get(at + i..at + i + 2)?.try_into().ok()?));
    Some((half(2)?, half(0)?))
}

/// `8.6` out of a badge like `launcher-v8.6-ffc72b`.
fn announced(page: &str) -> Option<(u16, u16)> {
    let text: String = page.split_once("badge/launcher-v")?.1.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let mut parts = text.split('.');
    Some((parts.next()?.parse().ok()?, parts.next().unwrap_or("0").parse().ok()?))
}

/// Looks whether the G.A.M.M.A. Launcher itself is still the current one. This app does everything it
/// does, but some still open it. `None`: it is not here.
pub fn launcher(inst: &Instance, page: &str) -> Result<Option<Launcher>> {
    let Ok(program) = fs::read(inst.installer_dir().join("G.A.M.M.A. Launcher.exe")) else { return Ok(None) };
    let Some(here) = file_version(&program) else { return Ok(None) };
    let new = announced(&newest_text(page)?).filter(|new| *new > here);
    let text = |(major, minor): (u16, u16)| format!("{major}.{minor}");
    Ok(Some(Launcher { here: text(here), new: new.map(text) }))
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub from: String,
    pub to: String,
    /// What the G.A.M.M.A. team wrote about its changes, the newest first.
    pub news: Vec<String>,
    pub new_mods: Vec<String>,
    pub changed_mods: Vec<String>,
    /// Mods that lost their files and are put back along the way.
    pub mended: Vec<String>,
    /// Single files replaced in mods and in the game folder.
    pub files: usize,
    pub from_moddb: usize,
    pub from_elsewhere: usize,
    /// Already in `downloads`.
    pub at_hand: usize,
    /// Files the player changed that stay as they are.
    pub kept: Vec<String>,
    /// Files the player changed that the update replaces. The old ones can be brought back.
    pub replaced: Vec<String>,
    pub nothing: bool,
}

#[derive(Debug, Clone)]
struct Blob {
    clone: &'static str,
    sha: String,
    /// The path to put it at: in the G.A.M.M.A. folder, or a full one in the game folder.
    to: String,
}

struct FileStep {
    put: Option<Blob>,
    /// The file as it is on disk now.
    old: Option<String>,
    in_game: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Archive {
    Wanted,
    Here(PathBuf),
    Failed(String),
}

struct Parcel {
    row: Row,
    /// The folder of the same mod under its old number.
    old_folder: Option<String>,
    archive: Archive,
}

pub struct Plan {
    pub preview: Preview,
    parcels: Vec<Parcel>,
    /// Old folder and new folder of mods whose number changed.
    renames: Vec<(String, String)>,
    /// Whole mods that come from the clones alone.
    whole: BTreeMap<String, Vec<Blob>>,
    /// What the clones lay over mods from archives.
    over: HashMap<String, Vec<Blob>>,
    steps: Vec<FileStep>,
    clear_shaders: bool,
    old_list: Vec<Wish>,
    new_list: Vec<Wish>,
    old_rows: Vec<Row>,
    new_rows: Vec<Row>,
    list_text: String,
    state: State,
}

/// What a file of a clone becomes: which mod it belongs to (none for the game itself) and its path.
fn place(clone: &str, path: &str, game: &Path, guns: &str) -> Option<(Option<String>, String)> {
    let safe = safe_path(path).is_some_and(|p| p.to_string_lossy().replace('\\', "/") == path);
    if !safe {
        return None;
    }
    match clone {
        DEFINITION => {
            if let Some(rest) = path.strip_prefix("G.A.M.M.A/modpack_addons/") {
                let (folder, _) = rest.split_once('/')?;
                return Some((Some(folder.to_string()), format!("mods/{rest}")));
            }
            // ReShade loads by these two. G.A.M.M.A.'s own launcher takes them away again, so whoever has them wanted them.
            let rest = path.strip_prefix("G.A.M.M.A/modpack_patches/").filter(|r| !["bin/dxgi.dll", "bin/d3d9.dll"].contains(&r.to_lowercase().as_str()))?;
            Some((None, format!("{}/{rest}", game.to_string_lossy().replace('\\', "/"))))
        }
        "teivaz_anomaly_gunslinger" => {
            let (_, rest) = path.split_once("gamedata/").filter(|(before, _)| before.is_empty() || before.ends_with('/'))?;
            Some((Some(guns.to_string()), format!("mods/{guns}/gamedata/{rest}")))
        }
        _ => {
            let (folder, _) = path.split_once('/')?;
            Some((Some(folder.to_string()), format!("mods/{path}")))
        }
    }
}

type Laid = HashMap<String, (Option<String>, Blob)>;

/// The folder of the Gunslinger mod, whose number changes like any other.
fn gunslinger(rows: &[Row]) -> String {
    let title = GUNSLINGER.split_once("- ").and_then(|(_, rest)| rest.split_once(" - ")).map_or("", |(title, _)| title);
    rows.iter().find(|r| key(&r.title) == key(title)).map_or_else(|| GUNSLINGER.to_string(), Row::folder)
}

/// Files the clones lay over a mod under its old number belong to the same mod under its new one.
fn renumber(laid: Laid, names: &HashMap<String, String>) -> Laid {
    let (moving, mut all): (Laid, Laid) = laid.into_iter().partition(|(_, (folder, _))| folder.as_ref().is_some_and(|f| names.contains_key(&key(f))));
    for (_, (folder, mut blob)) in moving {
        let new = &names[&key(&folder.expect("has one"))];
        let rest = blob.to.splitn(3, '/').nth(2).unwrap_or_default().to_string();
        blob.to = format!("mods/{new}/{rest}");
        // A folder that has the new number already counts more.
        all.entry(blob.to.to_lowercase()).or_insert((Some(new.clone()), blob));
    }
    all
}

/// A name without its number.
pub(crate) fn unnumbered(name: &str) -> &str {
    match name.split_once("- ") {
        Some((number, rest)) if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => name,
    }
}

/// Everything the clones put on the PC at these commits, by path in lower case.
fn laid(clones: &Clones, commits: &BTreeMap<&'static str, String>, game: &Path, rows: &[Row]) -> Result<Laid> {
    let guns = gunslinger(rows);
    let mut all = Laid::new();
    for clone in CLONES {
        let mut files: Vec<TreeFile> = clones.repos[clone].files(&commits[clone], "")?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        for file in files {
            if let Some((folder, to)) = place(clone, &file.path, game, &guns) {
                all.insert(to.to_lowercase(), (folder, Blob { clone, sha: file.sha, to }));
            }
        }
    }
    Ok(all)
}

fn wishes(list: &ModList) -> Vec<Wish> {
    list.shown().map(|e| Wish { name: e.name.clone(), on: e.is_on() }).collect()
}

/// Positions of a longest run of `of` that only goes up.
fn rising(of: &[usize]) -> HashSet<usize> {
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; of.len()];
    for i in 0..of.len() {
        let at = ends.partition_point(|&e| of[e] < of[i]);
        before[i] = at.checked_sub(1).map(|p| ends[p]);
        if at == ends.len() { ends.push(i) } else { ends[at] = i }
    }
    let mut run = HashSet::new();
    let mut next = ends.last().copied();
    while let Some(i) = next {
        run.insert(i);
        next = before[i];
    }
    run
}

/// Joins three lists: G.A.M.M.A.'s before, G.A.M.M.A.'s now, and the player's. The new order holds,
/// except for what the player moved or added; a switch the player turned stays turned.
pub fn merge(old: &[Wish], new: &[Wish], mine: &[Wish]) -> Vec<Wish> {
    let at = |list: &[Wish]| list.iter().enumerate().map(|(i, w)| (key(&w.name), i)).collect::<HashMap<_, _>>();
    let (old_at, new_at) = (at(old), at(new));
    let shared: Vec<(usize, usize)> = mine.iter().enumerate().filter_map(|(i, w)| Some((i, *old_at.get(&key(&w.name))?))).collect();
    let run = rising(&shared.iter().map(|(_, o)| *o).collect::<Vec<_>>());
    let unmoved: HashSet<usize> = shared.iter().enumerate().filter(|(n, _)| run.contains(n)).map(|(_, (i, _))| *i).collect();
    let mine_at = at(mine);

    let mut result: Vec<Wish> = Vec::new();
    for wish in new {
        match mine_at.get(&key(&wish.name)) {
            // The player had taken this one out of the list; it does not come back by itself.
            None if old_at.contains_key(&key(&wish.name)) => {}
            None => result.push(wish.clone()),
            Some(&i) => {
                let turned = old_at.get(&key(&wish.name)).is_none_or(|&o| old[o].on != mine[i].on);
                if unmoved.contains(&i) || !old_at.contains_key(&key(&wish.name)) {
                    result.push(Wish { name: mine[i].name.clone(), on: if turned { mine[i].on } else { wish.on } });
                }
            }
        }
    }
    // The rest keeps standing right above what it stood above, so it still wins over the same mods.
    for i in (0..mine.len()).rev() {
        let name = key(&mine[i].name);
        if result.iter().any(|w| key(&w.name) == name) {
            continue;
        }
        let on = match (old_at.get(&name), new_at.get(&name)) {
            // G.A.M.M.A. dropped it.
            (Some(_), None) => false,
            (Some(&o), Some(&n)) if old[o].on == mine[i].on => new[n].on,
            _ => mine[i].on,
        };
        let below = mine[i + 1..].iter().find_map(|m| result.iter().position(|w| key(&w.name) == key(&m.name)));
        result.insert(below.unwrap_or(result.len()), Wish { name: mine[i].name.clone(), on });
    }
    result
}

fn is_settings_mod(name: &str) -> bool {
    key(name).starts_with("g.a.m.m.a. mcm values")
}

pub(crate) fn md5_of(path: &Path, job: &Job) -> Result<String> {
    use std::io::Read;
    let mut file = fs::File::open(path).explain("Không đọc được file vừa tải.")?;
    let mut context = md5::Context::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        job.check()?;
        match file.read(&mut buffer).explain("Không đọc được file vừa tải.")? {
            0 => break,
            count => context.consume(&buffer[..count]),
        }
    }
    Ok(format!("{:x}", context.compute()))
}

fn downloads(inst: &Instance) -> PathBuf {
    inst.root.join("downloads")
}

/// Works out the update. Fetches the new commits, changes nothing that is installed.
pub fn plan(store: &Lines, inst: &Instance, broken: &[String], list_address: &str, job: &Job) -> Result<Plan> {
    let clones = Clones::open(inst)?;
    let into = format!("+refs/heads/main:{NEWEST}");
    let mut newest: BTreeMap<&'static str, String> = BTreeMap::new();
    for (i, name) in CLONES.iter().enumerate() {
        job.step("Xem GAMMA có gì mới", i as u64, CLONES.len() as u64);
        let repo = &clones.repos[name];
        repo.fetch_into(&into, name, job)?;
        newest.insert(name, repo.ask(&["rev-parse", NEWEST])?.trim().to_string());
    }
    job.step("So với bản đang cài", 0, 0);
    let (applied, definition) = (&clones.applied, &clones.repos[DEFINITION]);
    let old_rows = installed_rows(inst);
    let list_text = match newest_text(list_address) {
        Ok(text) if !rows(&text).is_empty() => text,
        other => {
            let why = other.err().map(|e| e.to_string()).unwrap_or_default();
            job.log(Tone::Bad, format!("Không lấy được danh sách tải có mã kiểm, dùng danh sách trong kho GAMMA. {why}"));
            clones.file(&newest[DEFINITION], DOWNLOADS_IN_REPO)?
        }
    };
    let new_rows = rows(&list_text);
    if old_rows.is_empty() {
        return Err(Error::new("Không đọc được danh sách mod GAMMA đã cài (mods.txt). Hãy chạy GAMMA Launcher một lần."));
    }
    // A much shorter list means a changed format or a cut-off answer, not hundreds of mods gone.
    if new_rows.len() * 2 < old_rows.len() {
        return Err(Error::new("Danh sách mới của GAMMA trông không đúng nên app không cập nhật. Hãy thử lại sau, hoặc dùng GAMMA Launcher."));
    }

    let mut preview = Preview {
        from: day(definition, &applied[DEFINITION]), to: day(definition, &newest[DEFINITION]), ..Preview::default()
    };
    let range = format!("{}..{}", applied[DEFINITION], newest[DEFINITION]);
    preview.news = definition.ask(&["log", "--no-merges", "--format=%cs %s", "-60", &range])?.lines().map(str::to_string).collect();

    let claimed: HashSet<String> = old_rows.iter().chain(&new_rows).map(|r| key(&r.folder())).collect();
    // The folder of a mod on this PC, also when an update that could not fetch it left the old number.
    let folder_here = |name: &str| -> Option<String> {
        let exact = store.0.iter().find(|l| key(&l.name) == key(name)).map(|l| l.name.clone()).unwrap_or_else(|| name.to_string());
        let other = || store.0.iter().map(|l| &l.name)
            .find(|n| unnumbered(n) != n.as_str() && key(unnumbered(n)) == key(unnumbered(name)) && !claimed.contains(&key(n)) && inst.mod_dir(n).is_dir());
        if inst.mod_dir(&exact).is_dir() { Some(exact) } else { other().cloned() }
    };
    let once = |list: &[Row], url: &str| list.iter().filter(|r| r.url == url).count() == 1;
    let listed: HashSet<String> = store.0.iter().map(|l| key(&l.name)).collect();
    let broken: HashSet<String> = broken.iter().map(|n| key(n)).collect();
    let (mut parcels, mut renames) = (Vec::new(), Vec::new());
    let mut thrown_out = HashSet::new();
    for row in &new_rows {
        let folder = row.folder();
        // Another title at the same address is the same mod renamed, unless several share the address.
        let old = old_rows.iter().find(|o| o.same_mod(row) && o.number == row.number)
            .or_else(|| old_rows.iter().find(|o| o.same_mod(row)))
            .or_else(|| old_rows.iter().find(|o| o.url == row.url && once(&old_rows, &row.url) && once(&new_rows, &row.url) && !new_rows.iter().any(|n| n.same_mod(o))));
        let old_folder = old.and_then(|o| folder_here(&o.folder()));
        let moved = old_folder.clone().filter(|f| key(f) != key(&folder));
        let gone = !inst.mod_dir(&folder).is_dir() && moved.is_none();
        let parcel = |old_folder| Parcel { row: row.clone(), old_folder, archive: Archive::Wanted };
        // No folder and no line: the player threw it out, so it stays out.
        if gone && old.is_some_and(|o| !listed.contains(&key(&folder)) && !listed.contains(&key(&o.folder()))) {
            thrown_out.extend(old.iter().map(|o| key(&o.folder())).chain([key(&folder)]));
            continue;
        }
        match old {
            None => {
                preview.new_mods.push(folder);
                parcels.push(parcel(None));
            }
            Some(old) if !old.same_files(row) => {
                preview.changed_mods.push(folder);
                parcels.push(parcel(moved));
            }
            Some(_) if gone || broken.contains(&key(&folder)) || moved.as_ref().is_some_and(|m| broken.contains(&key(m))) => {
                preview.mended.push(folder);
                parcels.push(parcel(moved));
            }
            Some(_) => renames.extend(moved.map(|m| (m, folder))),
        }
    }

    let numbers: HashMap<String, String> = renames.iter().cloned()
        .chain(parcels.iter().filter_map(|p| Some((p.old_folder.clone()?, p.row.folder()))))
        .map(|(old, new)| (key(&old), new)).collect();
    let before = renumber(laid(&clones, applied, &inst.game_dir, &old_rows)?, &numbers);
    let after = renumber(laid(&clones, &newest, &inst.game_dir, &new_rows)?, &numbers);
    let from_archive: HashSet<String> = new_rows.iter().map(|r| key(&r.folder())).collect();
    let arriving: HashSet<String> = parcels.iter().map(|p| key(&p.row.folder())).collect();
    // Single files go in before a folder gets its new number, so they are named by the old one.
    let still: HashMap<String, String> = renames.iter().map(|(old, new)| (key(new), old.clone())).collect();
    let mut over: HashMap<String, Vec<Blob>> = HashMap::new();
    let mut whole: BTreeMap<String, Vec<Blob>> = BTreeMap::new();
    let mut steps = Vec::new();
    let mut clear_shaders = false;
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let full = |to: &str| if Path::new(to).is_absolute() { PathBuf::from(to) } else { inst.root.join(to) };
    let mut have: HashMap<String, bool> = HashMap::new();
    let had_before: HashSet<String> = before.values().filter_map(|(folder, _)| folder.as_ref().map(|f| key(f))).collect();
    for path in paths {
        let (old, new) = (before.get(path), after.get(path));
        let (folder, _) = new.or(old).expect("in one of them");
        if let Some(name) = folder {
            if thrown_out.contains(&key(name)) {
                continue;
            }
            if arriving.contains(&key(name)) {
                over.entry(key(name)).or_default().extend(new.map(|(_, b)| b.clone()));
                continue;
            }
            let here = *have.entry(key(name)).or_insert_with(|| has_content(&inst.mod_dir(name)) || inst.mod_dir(name).join("meta.ini").is_file());
            if !here && !from_archive.contains(&key(name)) {
                // A mod the player threw out stays out.
                if had_before.contains(&key(name)) && !listed.contains(&key(name)) {
                    continue;
                }
                if let Some((_, blob)) = new {
                    whole.entry(name.clone()).or_default().push(blob.clone());
                }
                continue;
            }
        }
        let sha = |side: Option<&(Option<String>, Blob)>| side.map(|(_, b)| b.sha.clone());
        if sha(old) == sha(new) {
            continue;
        }
        let Some(name) = folder.as_ref().map(|n| key(n)).or(Some(String::new())) else { continue };
        let to = &new.or(old).expect("in one of them").1.to;
        let at = |to: &str| match still.get(&name) {
            Some(folder) => format!("mods/{folder}/{}", to.splitn(3, '/').nth(2).unwrap_or_default()),
            None => to.to_string(),
        };
        let on_disk = full(&at(to));
        let content = fs::read(&on_disk).ok();
        let is = |sha: &Option<String>| match (&content, sha) {
            (Some(bytes), Some(sha)) => hash::of_bytes(bytes) == *sha || hash::of_bytes(&hash::without_cr(bytes)) == *sha,
            (None, None) => true,
            _ => false,
        };
        if is(&sha(new)) {
            continue;
        }
        let untouched = is(&sha(old));
        // Not even one that is still as G.A.M.M.A. left it, or gone: the game writes it all the time,
        // so taking an update back would take the player's newest settings along.
        if folder.is_none() && path.ends_with(SETTINGS) {
            if !untouched && content.is_some() {
                preview.kept.push(to.to_string());
            }
            continue;
        }
        let shown = to.strip_prefix("mods/").unwrap_or(to).to_string();
        let mine = folder.is_none() || folder.as_ref().is_some_and(|n| is_settings_mod(n));
        if !untouched && content.is_some() && (mine || new.is_none()) {
            preview.kept.push(shown);
            continue;
        }
        if new.is_none() && (content.is_none() || from_archive.contains(&name)) {
            // The archive may have brought a file of that name too, so it stays.
            continue;
        }
        if !untouched && content.is_some() {
            preview.replaced.push(shown);
        }
        clear_shaders |= path.contains("/shaders/");
        let put = new.map(|(_, b)| Blob { to: at(&b.to), ..b.clone() });
        steps.push(FileStep { put, old: content.map(|_| at(to)), in_game: folder.is_none() });
    }
    preview.files = steps.len() + whole.values().map(Vec::len).sum::<usize>();
    for name in whole.keys() {
        let list = if had_before.contains(&key(name)) { &mut preview.mended } else { &mut preview.new_mods };
        list.push(name.clone());
    }

    for (i, parcel) in parcels.iter_mut().enumerate() {
        job.step("Xem file đã tải sẵn", i as u64, 0);
        let file = downloads(inst).join(parcel.row.archive());
        if !parcel.row.md5.is_empty() && file.is_file() && md5_of(&file, job)? == parcel.row.md5 {
            parcel.archive = Archive::Here(file);
            preview.at_hand += 1;
        } else if parcel.row.from_moddb() {
            preview.from_moddb += 1;
        } else {
            preview.from_elsewhere += 1;
        }
    }
    let old_list = wishes(&ModList::parse(&clones.file(&applied[DEFINITION], LIST_IN_REPO)?));
    let new_list = wishes(&ModList::parse(&clones.file(&newest[DEFINITION], LIST_IN_REPO)?));
    let same_state = applied.iter().all(|(name, commit)| newest[name] == *commit);
    preview.nothing = same_state && parcels.is_empty() && renames.is_empty() && steps.is_empty() && whole.is_empty();
    let state = State {
        applied: newest.iter().map(|(n, c)| (n.to_string(), c.clone())).collect(),
        heads: clones.heads.clone(),
    };
    Ok(Plan { preview, parcels, renames, whole, over, steps, clear_shaders, old_list, new_list, old_rows, new_rows, list_text, state })
}

/// What this run has downloaded: many lines take another part of the same archive.
#[derive(Default)]
struct Fetched(HashSet<(String, PathBuf)>);

impl Fetched {
    /// The archive of one line, from `folder` or from the network. An error only for being stopped.
    fn bring(&mut self, row: &Row, folder: &Path, browser: Browser, job: &Job) -> Result<Archive> {
        job.check()?;
        let to = folder.join(row.archive());
        if self.0.contains(&(row.url.clone(), to.clone())) || (!row.md5.is_empty() && to.is_file() && md5_of(&to, job)? == row.md5) {
            return Ok(Archive::Here(to));
        }
        let got = if row.from_moddb() {
            let landed = folder.join(".aez");
            let _ = fs::remove_dir_all(&landed);
            fs::create_dir_all(&landed).explain("Không tạo được thư mục downloads.")?;
            browser(row, &landed)
        } else {
            let landed = folder.join(format!("{}.new", row.archive()));
            crate::web::download(&row.url, &landed, job).map(|()| landed)
        };
        match got {
            Err(e) => {
                job.check()?;
                job.log(Tone::Bad, e.to_string());
                Ok(Archive::Failed(e.message))
            }
            Ok(landed) if !row.md5.is_empty() && md5_of(&landed, job)? != row.md5 => {
                let _ = fs::remove_file(&landed);
                let why = "File trên mạng khác bản GAMMA ghi trong danh sách. Tác giả có thể vừa đổi file, hãy cập nhật lại sau vài giờ.";
                job.log(Tone::Bad, format!("{}: {why}", row.title));
                Ok(Archive::Failed(why.into()))
            }
            Ok(landed) => {
                if to.exists() {
                    fs::remove_file(&to).explain("Không thay được file tải cũ.")?;
                }
                crate::journal::rename_patiently(&landed, &to).explain("Không lưu được file vừa tải.")?;
                self.0.insert((row.url.clone(), to.clone()));
                Ok(Archive::Here(to))
            }
        }
    }
}

/// Fetches one page's file in a browser window and gives back where it landed.
pub type Browser<'b> = &'b dyn Fn(&Row, &Path) -> Result<PathBuf>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    pub name: String,
    pub why: String,
}

impl Plan {
    /// Addresses on ModDB that still have to be visited.
    pub fn needs_moddb(&self) -> bool {
        self.parcels.iter().any(|p| p.archive == Archive::Wanted && p.row.from_moddb())
    }

    /// Downloads what is missing. Finished files are found again after a stop.
    pub fn fetch(&mut self, inst: &Instance, browser: Browser, job: &Job) -> Result<()> {
        let folder = downloads(inst);
        fs::create_dir_all(&folder).explain("Không tạo được thư mục downloads.")?;
        // A clone this app began knows names without having the files.
        let clones = Clones::open(inst)?;
        let blobs = self.whole.values().chain(self.over.values()).flatten().chain(self.steps.iter().filter_map(|s| s.put.as_ref()));
        clones.bring("Tải file của GAMMA", blobs, job)?;
        let total = self.parcels.len() as u64;
        let mut fetched = Fetched::default();
        for (i, parcel) in self.parcels.iter_mut().enumerate() {
            job.step("Tải mod của GAMMA", i as u64, total);
            if !matches!(parcel.archive, Archive::Here(_)) {
                let row = &parcel.row;
                job.say(format!("{} ({}/{total})", row.folder(), i + 1));
                parcel.archive = fetched.bring(row, &folder, browser, job)?;
            }
        }
        let _ = fs::remove_dir_all(folder.join(".aez"));
        job.step("Tải mod của GAMMA", total, total);
        Ok(())
    }

    /// Builds everything on the side and then swaps it in, as one step that can be taken back.
    /// Gives back what could not be brought up to date.
    pub fn apply(&mut self, store: &mut Store, job: &Job) -> Result<Vec<Left>> {
        store.prepare()?;
        let id = store.next_id();
        let ready = store.ready_dir(id);
        let game = store.inst.game_dir.join(".aez");
        let result = self.put_together(store, id, &ready, &game, job);
        if result.is_err() {
            for dir in [ready, game.join("ready").join(id.to_string())] {
                store.drop_ready(&dir);
            }
        }
        result
    }

    fn put_together(&mut self, store: &mut Store, id: u64, ready: &Path, game: &Path, job: &Job) -> Result<Vec<Left>> {
        let inst = store.inst.clone();
        let clones = Clones::open(&inst)?;
        let blobs = ready.join("blobs");
        let mut left = Vec::new();
        let mut moves: Vec<Move> = Vec::new();
        let step = |from: String, to: String| Move { from, to };
        let (at_ready, at_trash) = (format!(".aez/ready/{id}"), format!(".aez/trash/{id}"));
        fs::create_dir_all(ready).explain("Không tạo được thư mục tạm.")?;

        // Files from the clones, each once, by fingerprint.
        let failed: HashSet<String> = self.parcels.iter().filter(|p| !matches!(p.archive, Archive::Here(_))).map(|p| key(&p.row.folder())).collect();
        let over: Vec<&Blob> = self.over.iter().filter(|(n, _)| !failed.contains(*n)).flat_map(|(_, b)| b).collect();
        let used = self.whole.values().flatten().chain(over).chain(self.steps.iter().filter_map(|s| s.put.as_ref()));
        let mut wanted: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        for blob in used {
            wanted.entry(blob.clone).or_default().insert(blob.sha.clone());
        }
        for (clone, shas) in wanted {
            job.step("Lấy file của GAMMA", 0, 0);
            clones.repos[clone].write_out(&shas.into_iter().collect::<Vec<_>>(), &blobs, job)?;
        }
        let lay = |blob: &Blob, to: &Path| -> Result<()> {
            fs::create_dir_all(to.parent().expect("has a parent")).explain("Không tạo được thư mục tạm.")?;
            fs::copy(blobs.join(&blob.sha), to).map(|_| ()).explain("Không chép được file. Ổ đĩa có thể đã đầy.")
        };

        let seven = SevenZip::find(&inst)?;
        let total = self.parcels.len() as u64;
        for (i, parcel) in self.parcels.iter().enumerate() {
            let folder = parcel.row.folder();
            job.step("Giải nén mod", i as u64, total);
            job.check()?;
            let made = match &parcel.archive {
                Archive::Here(archive) => {
                    job.log(Tone::Command, format!("7z x {}", archive.file_name().unwrap_or_default().to_string_lossy()));
                    let work = ready.join("unpack");
                    let to = ready.join("mods").join(&folder);
                    let made = unpack(&seven, archive, &work, &to, &parcel.row, job);
                    let _ = fs::remove_dir_all(&work);
                    made
                }
                Archive::Failed(why) => Err(Error::new(why.clone())),
                Archive::Wanted => Err(Error::new("Chưa tải.")),
            };
            if let Err(e) = made {
                job.check()?;
                job.log(Tone::Bad, format!("{folder}: {e}"));
                let _ = fs::remove_dir_all(ready.join("mods").join(&folder));
                left.push(Left { name: folder, why: e.message });
                continue;
            }
            for blob in self.over.get(&key(&folder)).into_iter().flatten() {
                lay(blob, &ready.join(&blob.to))?;
            }
            let old = parcel.old_folder.clone().or_else(|| inst.mod_dir(&folder).exists().then(|| folder.clone()));
            if let Some(old) = old {
                moves.push(step(format!("mods/{old}"), format!("{at_trash}/{old}")));
            }
            moves.push(step(format!("{at_ready}/mods/{folder}"), format!("mods/{folder}")));
        }
        for (name, files) in &self.whole {
            job.check()?;
            for blob in files {
                lay(blob, &ready.join(&blob.to))?;
            }
            if inst.mod_dir(name).exists() {
                moves.push(step(format!("mods/{name}"), format!("{at_trash}/{name}")));
            }
            moves.push(step(format!("{at_ready}/mods/{name}"), format!("mods/{name}")));
        }
        // The game folder may be on another drive, so its files are made ready there.
        let base = format!("{}/", inst.game_dir.to_string_lossy().replace('\\', "/"));
        let own = game.to_string_lossy().replace('\\', "/");
        for file in &self.steps {
            let side = |kind: &str, to: &str| match to.strip_prefix(&base) {
                Some(rel) if file.in_game => format!("{own}/{kind}/{id}/{rel}"),
                _ => format!(".aez/{kind}/{id}/single/{}", to.trim_start_matches("mods/")),
            };
            if let Some(old) = &file.old {
                moves.push(step(old.clone(), side("trash", old)));
            }
            if let Some(blob) = &file.put {
                let from = side("ready", &blob.to);
                lay(blob, &inst.root.join(&from))?;
                moves.push(step(from, blob.to.clone()));
            }
        }
        for (i, (old, _)) in self.renames.iter().enumerate() {
            moves.push(step(format!("mods/{old}"), format!("{at_ready}/named/{i}")));
        }
        for (i, (_, new)) in self.renames.iter().enumerate() {
            moves.push(step(format!("{at_ready}/named/{i}"), format!("mods/{new}")));
        }
        let _ = fs::remove_dir_all(&blobs);

        // What failed stays marked as old, so the next look finds it again.
        let mut text: Vec<String> = lines(&self.list_text).map(str::to_string).collect();
        for row in self.new_rows.iter().filter(|r| left.iter().any(|l| l.name == r.folder())) {
            if let (Some(line), Some(old)) = (text.get_mut(row.number - 1), self.old_rows.iter().find(|o| o.same_mod(row))) {
                *line = old.line.clone();
            }
        }
        let state = serde_json::to_vec_pretty(&self.state).explain("Không ghi được trạng thái.")?;
        for (path, bytes) in [(INSTALLED_LIST, (text.join("\n") + "\n").into_bytes()), (STATE, state)] {
            let name = path.rsplit('/').next().unwrap_or(path);
            fs::write(ready.join(name), bytes).explain("Không ghi được trạng thái.")?;
            if inst.root.join(path).exists() {
                moves.push(step(path.to_string(), format!("{at_trash}/{name}")));
            }
            moves.push(step(format!("{at_ready}/{name}"), path.to_string()));
        }

        job.step("Thay vào GAMMA", 0, 0);
        let failed = |p: &Parcel| left.iter().any(|l| l.name == p.row.folder());
        let names: HashMap<String, String> = self.renames.iter().cloned()
            .chain(self.parcels.iter().filter(|p| !failed(p)).filter_map(|p| Some((p.old_folder.clone()?, p.row.folder()))))
            .map(|(old, new)| (key(&old), new)).collect();
        // A mod whose new files could not be had stays what it was, old number included.
        let stays: HashMap<String, String> = self.parcels.iter().filter(|p| failed(p))
            .filter_map(|p| Some((key(&p.row.folder()), p.old_folder.clone()?))).collect();
        let follow = |list: &[Wish]| -> Vec<Wish> {
            let mut seen = HashSet::new();
            list.iter().map(|w| Wish { name: names.get(&key(&w.name)).or(stays.get(&key(&w.name))).cloned().unwrap_or_else(|| w.name.clone()), on: w.on })
                .filter(|w| seen.insert(key(&w.name))).collect()
        };
        let mine: Vec<Wish> = follow(&Lines::of(store).0.into_iter().map(|l| Wish { name: l.name, on: l.on }).collect::<Vec<_>>());
        let mut merged = merge(&follow(&self.old_list), &follow(&self.new_list), &mine);
        // A line of G.A.M.M.A.'s list without a folder would only be a mod that gives nothing.
        let coming: HashSet<String> = moves.iter().filter_map(|m| m.to.strip_prefix("mods/")).filter(|n| !n.contains('/')).map(key).collect();
        let had: HashSet<String> = mine.iter().map(|w| key(&w.name)).collect();
        let mut groups = Vec::new();
        merged.retain(|w| {
            let there = had.contains(&key(&w.name)) || coming.contains(&key(&w.name));
            if !there && w.name.ends_with(SEPARATOR) {
                groups.push(w.name.clone());
                return true;
            }
            there || left.iter().any(|l| key(&l.name) == key(&w.name))
        });
        for name in groups.into_iter().filter(|n| !inst.mod_dir(n).exists()) {
            fs::create_dir_all(ready.join("mods").join(&name)).explain("Không tạo được thư mục cho nhóm.")?;
            moves.push(step(format!("{at_ready}/mods/{name}"), format!("mods/{name}")));
        }
        let gone: HashSet<String> = names.iter().filter(|(old, new)| **old != key(new)).map(|(old, _)| old.clone()).collect();
        store.replace_list(id, format!("{UPDATE_LABEL} {}", self.preview.to), moves, &merged, &gone)?;
        if self.clear_shaders {
            clear_shaders(&inst);
        }
        let _ = fs::remove_dir_all(ready);
        let _ = fs::remove_dir_all(game.join("ready"));
        let word = if left.is_empty() { "Đã cập nhật xong.".to_string() } else { format!("Đã cập nhật, còn {} mod chưa được.", left.len()) };
        job.log(if left.is_empty() { Tone::Good } else { Tone::Bad }, word);
        Ok(left)
    }
}

/// The game builds this cache anew from the shaders it finds. It is no part of what can be undone:
/// the game has made another one by then.
pub fn clear_shaders(inst: &Instance) {
    let _ = fs::remove_dir_all(inst.game_dir.join("appdata/shaders_cache"));
}

/// Unpacks an archive and keeps the folders the list asks for, the later over the earlier. The G.A.M.M.A.
/// Launcher moves a folder away with all that is in it, so it never finds a later one that lay inside.
/// Whether the authors know or not: everybody plays with that, and co-op wants the same files.
pub fn unpack(seven: &SevenZip, archive: &Path, work: &Path, to: &Path, row: &Row, job: &Job) -> Result<()> {
    let _ = fs::remove_dir_all(work);
    let items = seven.items(archive)?;
    let nothing = items.iter().all(|i| i.folder);
    crate::package::check_room(to, 2 * items.iter().map(|i| i.size).sum::<u64>())?;
    seven.unpack(archive, &items, work, job.stop, &|_| {})?;
    // What the archive has at its top always comes along.
    pick(work, to)?;
    let mut taken: Vec<PathBuf> = Vec::new();
    for dir in row.dirs.iter().filter(|_| !nothing) {
        let Some(from) = safe_path(dir).map(|d| work.join(d)) else {
            return Err(Error::with("Danh sách GAMMA ghi thư mục không hợp lệ cho mod này.", dir));
        };
        if taken.iter().any(|t| from != *t && from.starts_with(t)) {
            continue;
        }
        if !from.is_dir() {
            // Common in the real list, whose authors rarely follow a change of the archive.
            job.say(format!("{}: trong file không có thư mục {dir}, bỏ qua", row.title));
            continue;
        }
        if from.join("gamedata").is_dir() { pick(&from, to)? } else { pour(&from, &to.join("gamedata"))? }
        taken.push(from);
    }
    fs::create_dir_all(to).explain("Không tạo được thư mục tạm.")?;
    let name = archive.file_name().unwrap_or_default().to_string_lossy();
    let meta = format!(
        "[General]\r\ngameName=stalkeranomaly\r\nmodid=0\r\nignoredversion={name}\r\nversion={name}\r\nnewestversion={name}\r\ncategory=\"-1,\"\r\nnexusFileStatus=1\r\ninstallationFile={name}\r\nrepository=\r\nurl={}\r\nhasCustomURL=true\r\nconverted=false\r\nvalidated=false\r\ntracked=0\r\n",
        row.page
    );
    fs::write(to.join("meta.ini"), meta).explain("Không ghi được meta.ini.")
}

fn pick(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from).explain("Không đọc được thư mục vừa giải nén.")?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.path().is_dir() && ["gamedata", "appdata", "db"].contains(&name.as_str()) {
            pour(&entry.path(), &to.join(name))?;
        }
    }
    Ok(())
}

/// Moves everything over, on top of what is there. The empty folders stay behind.
/// The G.A.M.M.A. Launcher does this with Robocopy, which takes a file of the same size and time for the
/// same file and leaves it. A few weapons shoot differently for that, so co-op needs it here, too.
fn pour(from: &Path, to: &Path) -> Result<()> {
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry.explain("Không đọc được thư mục vừa giải nén.")?;
        let target = to.join(entry.path().strip_prefix(from).expect("below the start"));
        let seen = |path: &Path| fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
        let done = if entry.file_type().is_dir() {
            fs::create_dir_all(&target)
        } else if seen(&target).is_some_and(|there| Some(there) == seen(entry.path())) {
            Ok(())
        } else {
            crate::journal::rename_patiently(entry.path(), &target)
        };
        done.explain("Không chép được file. Ổ đĩa có thể đã đầy.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_folder_wins_unless_robocopy_would_not_see_the_difference() {
        let tmp = tempfile::tempdir().unwrap();
        let hour = |n: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + 3600 * n);
        for (name, text, time) in [("a/same.ltx", "600", 1), ("b/same.ltx", "650", 1), ("a/size.ltx", "600", 1), ("b/size.ltx", "1000", 1), ("a/time.ltx", "600", 1), ("b/time.ltx", "650", 2)] {
            let path = tmp.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_modified(hour(time)).unwrap();
        }
        let to = tmp.path().join("to");
        for from in ["a", "b"] {
            pour(&tmp.path().join(from), &to).unwrap();
        }
        assert_eq!(["same", "size", "time"].map(|n| fs::read_to_string(to.join(n).with_extension("ltx")).unwrap()), ["600", "1000", "650"]);
    }

    #[test]
    fn reads_the_odd_lines_of_the_real_list() {
        let list = rows("https://x/main.zip\t\\M-main:\\M-main\\patch:/M-main/more\t - A\t Mags\thttps://p\nhttps://x/main.zip\t0\t - B\t Screens\thttps://p\tscreens v1.zip 9B60ACAF459a82185cbfbd517209a37f\n");
        assert_eq!(list[0].dirs, ["M-main", "M-main\\patch", "M-main/more"]);
        assert_eq!((list[1].file.as_str(), list[1].md5.as_str()), ("screens v1.zip", "9b60acaf459a82185cbfbd517209a37f"));
    }

    #[test]
    fn reads_the_version_of_the_launcher() {
        let mut program = b"MZ..padding".to_vec();
        program.extend([0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0, 6, 0, 8, 0, 0, 0, 0, 0]);
        assert_eq!(file_version(&program), Some((8, 6)));
        assert_eq!(file_version(&program[..20]), None);
        assert_eq!(announced("(https://img.shields.io/badge/gamma-v0.9.5.1-f5dd42) (https://img.shields.io/badge/launcher-v8.10-ffc72b?x)"), Some((8, 10)));
        assert_eq!(announced("nothing"), None);
    }

    fn list(text: &str) -> Vec<Wish> {
        text.split_whitespace().map(|w| Wish { name: w[1..].into(), on: w.starts_with('+') }).collect()
    }
    fn joined(old: &str, new: &str, mine: &str) -> String {
        merge(&list(old), &list(new), &list(mine)).iter().map(|w| format!("{}{}", if w.on { '+' } else { '-' }, w.name)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn joins_three_lists() {
        // Nothing of the player's own: simply the new list.
        assert_eq!(joined("+a +b +c", "+c +a -b +d", "+a +b +c"), "+c +a -b +d");
        // An own mod at the end keeps winning, one in the middle keeps winning over the same mods.
        assert_eq!(joined("+a +b", "+a +n +b +m", "+a +x +b +y"), "+a +n +x +b +m +y");
        // Switches the player turned stay, others follow.
        assert_eq!(joined("+a +b -c", "+a -b +c", "-a +b -c"), "-a -b +c");
        // A mod the player moved stays where it was put.
        assert_eq!(joined("+a +b +c +d", "+a +b +c +d +e", "+d +a +b +c"), "+d +a +b +c +e");
        // Dropped by G.A.M.M.A.: off, but still there. Taken out by the player: stays out.
        assert_eq!(joined("+a +b +c", "+a +c", "+a +b +c"), "+a -b +c");
        assert_eq!(joined("+a +b +c", "+a +b +c +d", "+a +c"), "+a +c +d");
        // Own mods stay as they were, on or off, in their own group.
        assert_eq!(joined("-g_separator +a -h_separator +b", "-g_separator +a +n -h_separator +b", "-g_separator +a -o_separator +x -y -h_separator +b"),
            "-g_separator +a +n -o_separator +x -y -h_separator +b");
        assert_eq!(joined("", "", "+x"), "+x");
    }

    #[test]
    fn reads_the_download_list() {
        let text = "\u{feff} Audio\r\nhttps://www.moddb.com/addons/start/1\t0\t - Me\t Sounds\thttps://p\ta.zip\tAB\r\nhttps://github.com/a/b/archive/main.zip\tMain:Opt:Main\t - You\t Guns\thttps://q\r\n";
        let rows = rows(text);
        assert_eq!(rows.iter().map(Row::folder).collect::<Vec<_>>(), ["2- Sounds - Me", "3- Guns - You"]);
        assert_eq!((rows[0].dirs.len(), rows[1].dirs.clone()), (0, vec!["Main".to_string(), "Opt".into()]));
        assert_eq!((rows[0].archive(), rows[1].archive()), ("a.zip".into(), "aez-3-main.zip".into()));
        assert!(rows[0].from_moddb() && !rows[1].from_moddb());
    }
}
