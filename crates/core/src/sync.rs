//! Sharing a mod list through a Git repository.
//!
//! Everyone has a folder there: `nguoi-choi/<name>/` with `list.json` (the whole list with order and
//! switches), `files.txt` (size, fingerprint and path of every shared file) and `mods/`. Only mods
//! that do not come with G.A.M.M.A. are uploaded; the others everybody already has.
//! If the player wants, `mcm.ltx` (settings) and `save/` go along, and the list names the release of
//! xrRazom, whose programs everybody gets from its author.
use crate::archive::safe_path;
use crate::error::{Error, Explain, Result};
use crate::extras::{self, Extras, Saved};
use crate::gamma::unnumbered;
use crate::git::{Git, Person, Repo, Source, TreeFile};
use crate::hash::{self, Cache, Wanted};
use crate::instance::Instance;
use crate::job::{Job, Tone};
use crate::journal::Move;
use crate::modlist::{key, SEPARATOR};
use crate::razom::{self, Found, Razom, Shop};
use crate::store::{check_name, Store, Wish};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_REPO: &str = "biennui1998mu/gamma-mods";
const PEOPLE: &str = "nguoi-choi";
const FORMAT: u32 = 1;
/// GitHub refuses single files from 100 MB and pushes from 2 GB.
const LARGEST_FILE: u64 = 100 * 1024 * 1024;
const PUSH_SIZE: u64 = 700_000_000;
const FETCH_SIZE: u64 = 200_000_000;

/// Programs and leftovers. The game does not read them from a mod, and a list from the internet must
/// never put a program on somebody's PC.
const LEFT_OUT: &[&str] = &[
    "exe", "dll", "com", "scr", "msi", "bat", "cmd", "ps1", "vbs", "js", "jar", "lnk", "url", "reg", "hta", "cpl", "sys",
    "pdb", "mdmp", "dmp", "log", "bak", "backup", "tmp", "py", "pyw", "sh", "mohidden", "zip", "7z", "rar", "psd", "pdn", "xcf", "blend", "blend1", "max",
];

/// What belongs to one player: saves and settings. A mod made from Mod Organizer's `overwrite` folder
/// is full of them, and the repository may be open to everybody.
const PRIVATE: &[&str] = &["axr_options.ltx", "user.ltx", "desktop.ini", "thumbs.db"];
const PRIVATE_TYPES: &[&str] = &["scop", "scoc", "scos", "sav"];

/// Whether a file of a mod, given by its path in the mod, is shared. Holds for both directions.
fn shared(rel: &str) -> bool {
    let lower = rel.to_lowercase();
    if lower.split('/').any(|part| part.starts_with('.')) {
        return false;
    }
    let name = lower.rsplit('/').next().unwrap_or_default();
    let kind = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    if LEFT_OUT.contains(&kind) || PRIVATE_TYPES.contains(&kind) || PRIVATE.contains(&name) {
        return false;
    }
    match lower.split_once('/') {
        Some((dir, _)) => SHARED_DIRS.contains(&dir),
        None => name == "meta.ini" || ["txt", "md"].iter().any(|e| name.ends_with(&format!(".{e}"))) || name.starts_with("licen"),
    }
}

/// `appdata` holds saves, settings and screenshots, `bin` the programs of the game.
const SHARED_DIRS: &[&str] = &["gamedata", "db"];

/// The lines of a `meta.ini` that say what the mod is, and none that say whose PC it was on.
pub fn clean_meta(bytes: &[u8]) -> Vec<u8> {
    const KEPT: &[&str] = &["gamename", "modid", "version", "newestversion", "ignoredversion", "category", "installationfile", "repository", "url", "hascustomurl", "color"];
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::from("[General]\r\n");
    let mut inside = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line.trim_start().starts_with('[') {
            inside = line.trim().eq_ignore_ascii_case("[general]");
            continue;
        }
        let Some((name, value)) = line.split_once('=').filter(|_| inside) else { continue };
        if !KEPT.contains(&name.trim().to_lowercase().as_str()) {
            continue;
        }
        let path_like = name.trim().eq_ignore_ascii_case("installationfile");
        let value = if path_like { value.trim().trim_matches('"').rsplit(['/', '\\']).next().unwrap_or_default() } else { value.trim() };
        out.push_str(&format!("{}={value}\r\n", name.trim()));
    }
    out.into_bytes()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared {
    pub format: u32,
    pub by: String,
    /// Seconds since 1970.
    pub time: u64,
    pub gamma: String,
    /// The list from the lowest priority to the highest.
    pub list: Vec<Listed>,
    /// Mods whose files are in the repository.
    pub own: Vec<String>,
    /// Files GitHub does not take.
    pub too_big: Vec<String>,
    pub files: usize,
    pub bytes: u64,
    /// G.A.M.M.A. mod to a fingerprint of its configs, to spot differing versions.
    pub configs: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xrrazom: Option<Razom>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saves: Vec<Saved>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub name: String,
    pub time: u64,
    pub gamma: String,
    pub on: usize,
    pub own: usize,
    pub bytes: u64,
    /// The list in order, a letter for each line: `|` a group, `m` an own mod, `g` one of
    /// G.A.M.M.A., `.` a mod that is off.
    pub marks: String,
    /// The release of xrRazom, whether the settings of MCM are there, and how many saves.
    pub xrrazom: Option<String>,
    pub mcm: bool,
    pub saves: usize,
}

struct Local {
    /// As on disk, with `/`.
    rel: String,
    sha: String,
    size: u64,
}

pub struct Sync {
    repo: Repo,
    inst: Instance,
    cache: Cache,
    shop: Shop,
    /// The number the app starts the game under, if it sets one.
    steam: Option<String>,
}

fn is_settings_mod(name: &str) -> bool {
    key(name).starts_with("g.a.m.m.a. mcm values")
}

fn is_mcm(rel: &str) -> bool {
    rel == "mcm.ltx"
}

/// Files of a mod that are shared, without fingerprints yet.
fn list_files(dir: &Path) -> Result<Vec<(String, Wanted)>> {
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(dir).follow_links(false).sort_by_file_name() {
        let entry = entry.explain("Không đọc được thư mục mod.")?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(dir).expect("below the start").to_string_lossy().replace('\\', "/");
        if shared(&rel) {
            let wanted = Wanted::new(entry.into_path()).ok_or_else(|| Error::new("Không đọc được file của mod."))?;
            found.push((rel, wanted));
        }
    }
    Ok(found)
}

/// One fingerprint for all configs of a mod, the same whichever line ends the files have.
fn config_print(dir: &Path) -> Option<String> {
    let mut lines: Vec<String> = walkdir::WalkDir::new(dir.join("gamedata/configs")).into_iter().flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/").to_lowercase();
            let fine = [".ltx", ".xml"].iter().any(|x| rel.ends_with(x)) && !rel.ends_with("axr_options.ltx");
            fine.then(|| Some(format!("{rel} {}\n", hash::of_bytes(&hash::without_cr(&fs::read(e.path()).ok()?))))).flatten()
        })
        .collect();
    lines.sort_unstable();
    (!lines.is_empty()).then(|| hash::of_bytes(lines.concat().as_bytes())[..12].to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pushed {
    pub by: String,
    pub mods: usize,
    pub files: usize,
    pub bytes: u64,
    pub sent_files: usize,
    pub sent_bytes: u64,
    pub too_big: Vec<String>,
    /// Nothing had changed since the last time.
    pub same: bool,
    /// Mods in the player's folder that are not on this PC. When there are any, nothing was sent:
    /// the player has to say first that they may go.
    pub gone: Vec<String>,
    /// The same for settings and saves that another PC sent or that are gone here, in words.
    pub others: Vec<String>,
    pub xrrazom: Option<String>,
    pub mcm: bool,
    pub saves: usize,
    /// What the player wanted along and did not get, in words.
    pub notes: Vec<String>,
}

/// What taking over somebody's list would do, before any of it is done.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub by: String,
    pub time: u64,
    pub new_mods: Vec<String>,
    pub changed_mods: Vec<String>,
    /// Switched on now and off afterwards.
    pub off: Vec<String>,
    /// Off now, on afterwards, new mods not counted.
    pub on: Vec<String>,
    pub order: bool,
    pub download_files: usize,
    pub download_bytes: u64,
    /// G.A.M.M.A. mods the other PC uses and this one does not have.
    pub missing: Vec<String>,
    /// G.A.M.M.A. mods with other configs than on the other PC.
    pub differs: Vec<String>,
    pub too_big: Vec<String>,
    pub gamma_here: String,
    pub gamma_there: String,
    pub xrrazom: Option<RazomPreview>,
    /// The other side's settings of MCM differ from the ones here.
    pub mcm: bool,
    /// Saves that are not here yet, by the names they will get.
    pub saves: Vec<String>,
    pub saves_bytes: u64,
    pub notes: Vec<String>,
    pub nothing: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RazomPreview {
    pub version: String,
    /// The release that is here now.
    pub old: Option<String>,
    pub files: usize,
    pub bytes: u64,
}

struct FileStep {
    folder: String,
    /// Path of the new file and where it comes from, or none when a file only goes.
    put: Option<(String, String)>,
    /// The file as it is on disk now.
    old: Option<String>,
}

pub struct Plan {
    pub preview: Preview,
    wishes: Vec<Wish>,
    /// New mods with all their files, and single files of mods that are here.
    whole: Vec<(String, Vec<(String, String)>)>,
    steps: Vec<FileStep>,
    download: Vec<(String, u64)>,
    /// Files with the wanted content that are on this PC already.
    here: HashMap<String, PathBuf>,
    xrrazom: Option<razom::Change>,
    /// Fingerprint and size of the settings, and the file they take the place of.
    mcm: Option<(String, u64, PathBuf)>,
    /// Files of saves: the name it gets, fingerprint, size and time.
    saves: Vec<(String, String, u64, u64)>,
}

/// A list that also changed the programs of the game, so the drawn shaders have to go.
pub const RAZOM_LABEL: &str = "Lấy list kèm xrRazom của";

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Bytes free on the drive of a folder, unless Windows does not say.
fn need_room(dir: &Path, need: u64) -> Result<()> {
    crate::package::check_room(dir, need)
}

impl Sync {
    pub fn open(inst: &Instance, address: &str) -> Result<Self> {
        let dir = inst.own_dir().join("sync");
        // Another address is another store.
        let slug: String = address.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let repo = Repo::open(Git::find(inst)?, &dir.join(format!("{slug}.git")), address)?;
        Ok(Self { repo, inst: inst.clone(), cache: Cache::open(dir.join("hashes.txt")), shop: Shop::open(inst), steam: None })
    }
    pub fn steam(mut self, id: Option<String>) -> Self {
        self.steam = id;
        self
    }
    /// Another place with releases of xrRazom, for tests.
    pub fn shop_at(mut self, address: &str) -> Self {
        self.shop = self.shop.at(address);
        self
    }

    pub fn person(&self, ask: bool, job: &Job) -> Result<Person> {
        self.repo.person(ask, job)
    }
    pub fn may_push(&self, job: &Job) -> Option<bool> {
        self.repo.may_push(job)
    }

    fn read_list(&self, commit: &str, name: &str, job: &Job) -> Result<(Shared, Vec<TreeFile>)> {
        let base = format!("{PEOPLE}/{name}/");
        let tree = self.repo.files(commit, &base)?;
        let sha = |file: &str| tree.iter().find(|f| f.path == format!("{base}{file}")).map(|f| f.sha.clone());
        let sha = sha("list.json").ok_or_else(|| Error::new(format!("{name} chưa đẩy xong list nào.")))?;
        self.repo.fetch_small(std::slice::from_ref(&sha), job)?;
        let bytes = self.repo.read(std::slice::from_ref(&sha))?.remove(&sha).unwrap_or_default();
        let list: Shared = serde_json::from_slice(&bytes).explain(format!("List của {name} không đọc được."))?;
        if list.format != FORMAT {
            return Err(Error::new(format!("List của {name} do bản app mới hơn tạo ra. Hãy cập nhật app.")));
        }
        Ok((list, tree))
    }

    /// Everyone who has put a list up, the newest first.
    pub fn players(&self, job: &Job) -> Result<Vec<Player>> {
        let Some(tip) = self.repo.look(job)? else { return Ok(vec![]) };
        let mut found = Vec::new();
        for name in self.repo.folders(&tip, &format!("{PEOPLE}/"))? {
            // A first upload that was cut off has no list yet.
            let Ok((list, tree)) = self.read_list(&tip, &name, job) else { continue };
            found.push(Player {
                on: list.list.iter().filter(|l| l.on && !l.name.ends_with(SEPARATOR)).count(),
                marks: marks(&list),
                mcm: tree.iter().any(|f| f.path == format!("{PEOPLE}/{name}/mcm.ltx")),
                xrrazom: list.xrrazom.as_ref().map(|r| r.version().to_string()), saves: list.saves.len(),
                own: list.own.len(), time: list.time, gamma: list.gamma, bytes: list.bytes, name,
            });
        }
        found.sort_by_key(|p| std::cmp::Reverse(p.time));
        Ok(found)
    }

    /// The shared files of the named mods with their fingerprints.
    fn scan(&mut self, names: &[String], job: &Job) -> Result<BTreeMap<String, Vec<Local>>> {
        let title = "Đọc file mod";
        let mut listed = Vec::new();
        for name in names {
            for (rel, wanted) in list_files(&self.inst.mod_dir(name))? {
                listed.push((name.clone(), rel, wanted));
            }
        }
        let wanted: Vec<Wanted> = listed.iter().map(|(_, _, w)| w.clone()).collect();
        let shas = self.cache.of_all(&wanted, job, title)?;
        let mut found: BTreeMap<String, Vec<Local>> = names.iter().map(|n| (n.clone(), vec![])).collect();
        for ((name, rel, wanted), sha) in listed.into_iter().zip(shas) {
            let (sha, size) = if rel.eq_ignore_ascii_case("meta.ini") {
                let clean = clean_meta(&fs::read(&wanted.path).explain("Không đọc được meta.ini.")?);
                (hash::of_bytes(&clean), clean.len() as u64)
            } else {
                (sha, wanted.size)
            };
            found.get_mut(&name).expect("listed").push(Local { rel, sha, size });
        }
        Ok(found)
    }

    fn prints(&self, names: &[String]) -> BTreeMap<String, String> {
        names.par_iter().filter(|n| !is_settings_mod(n))
            .filter_map(|n| Some((n.clone(), config_print(&self.inst.mod_dir(n))?))).collect()
    }

    /// Size of every file somebody sent, by fingerprint.
    fn sizes(&self, tree: &[TreeFile], base: &str, job: &Job) -> Result<Option<HashMap<String, u64>>> {
        let Some(file) = tree.iter().find(|f| f.path == format!("{base}files.txt")) else { return Ok(None) };
        self.repo.fetch_small(std::slice::from_ref(&file.sha), job)?;
        let text = self.repo.read(std::slice::from_ref(&file.sha))?.remove(&file.sha).unwrap_or_default();
        Ok(Some(String::from_utf8_lossy(&text).lines().filter_map(|l| {
            let mut parts = l.splitn(3, ' ');
            let size = parts.next()?.parse().ok()?;
            Some((parts.next()?.to_string(), size))
        }).collect()))
    }

    /// Puts this PC's list and own mods up, in the folder of whoever is signed in.
    pub fn push(&mut self, store: &Lines, drop_gone: bool, along: Extras, job: &Job) -> Result<Pushed> {
        let person = self.repo.person(false, job)?;
        let me = format!("{PEOPLE}/{}", person.login);
        let gamma = crate::gamma::names(&self.inst)?;
        let active: Vec<String> = store.0.iter().filter(|l| l.on && !l.name.ends_with(SEPARATOR)).map(|l| l.name.clone()).collect();
        // A mod an update could not fetch keeps its old number for a while; it is still not the player's own.
        let titles: HashSet<&str> = gamma.iter().filter(|n| unnumbered(n) != n.as_str()).map(|n| unnumbered(n)).collect();
        let (theirs, mut mine): (Vec<String>, Vec<String>) = active.into_iter()
            .partition(|n| gamma.contains(&key(n)) || (unnumbered(n) != n.as_str() && titles.contains(unnumbered(&key(n)))));
        if let Some(bad) = mine.iter().find(|n| check_name(n).ok().as_ref() != Some(*n)) {
            return Err(Error::new(format!("Tên mod \"{bad}\" có ký tự lạ nên không đẩy lên được. Hãy đổi tên nó.")));
        }
        job.say(format!("{} mod tự thêm đang bật, đẩy vào {me}", mine.len()));
        let mut scan = self.scan(&mine, job)?;
        // Nothing but settings or programs: there is nothing to give to others.
        mine.retain(|name| {
            let useful = scan[name].iter().any(|f| f.rel.contains('/'));
            if !useful {
                job.log(Tone::Bad, format!("{name}: chỉ có file cá nhân hoặc chương trình, không đẩy lên"));
                scan.remove(name);
            }
            useful
        });
        job.step("So với bản trên GitHub", 0, 0);
        let configs = self.prints(&theirs);

        let mut too_big = Vec::new();
        let mut tree = Vec::new();
        let mut places: HashMap<String, (PathBuf, u64, bool)> = HashMap::new();
        let (mut count, mut bytes) = (0, 0);
        let mut listing = String::new();
        for (name, files) in &scan {
            for file in files {
                if file.size >= LARGEST_FILE {
                    job.log(Tone::Bad, format!("GitHub không nhận file từ 100 MB: {name}/{}", file.rel));
                    too_big.push(format!("{name}/{}", file.rel));
                    continue;
                }
                count += 1;
                bytes += file.size;
                listing.push_str(&format!("{} {} {name}/{}\n", file.size, file.sha, file.rel));
                tree.push(TreeFile { path: format!("{me}/mods/{name}/{}", file.rel), sha: file.sha.clone() });
                let meta = file.rel.eq_ignore_ascii_case("meta.ini");
                places.insert(file.sha.clone(), (self.inst.mod_dir(name).join(&file.rel), file.size, meta));
            }
        }
        let mut notes = Vec::new();
        let mut note = |text: String| { job.log(Tone::Bad, text.clone()); notes.push(text) };
        let mut xrrazom = None;
        if along.xrrazom {
            match self.shop.here(&self.inst.game_dir, self.steam.as_deref(), job) {
                Ok(Found::Release(found)) => {
                    job.say(format!("xrRazom {}: người khác sẽ tải bản này từ trang của tác giả", found.version()));
                    xrrazom = Some(found);
                }
                Ok(Found::None) => {}
                Ok(Found::Other) => note("File chạy của xrRazom trên máy này không giống bản phát hành nào của tác giả, nên không ghi vào list.".into()),
                Err(e) => {
                    job.check()?;
                    note(format!("Chưa ghi được bản xrRazom vào list: {}", e.message));
                }
            }
        }
        let mut more: Vec<(String, Wanted)> = Vec::new();
        if along.mcm {
            let winning = store.0.iter().rev().filter(|l| l.on).map(|l| l.name.as_str());
            if let Some(file) = extras::mcm_file(&self.inst, winning).and_then(Wanted::new) {
                more.push(("mcm.ltx".into(), file));
            }
        }
        let mut saves = Vec::new();
        let seen = Seen::open(&self.inst);
        for save in extras::saves(&self.inst).into_iter().filter(|_| along.saves) {
            if saves.len() == extras::SAVES {
                break;
            }
            // A friend's save that came with their list is theirs to give away.
            let whole = save.files.iter().find(|(f, _)| f.to_lowercase().ends_with(".scop")).map(|(_, w)| w.clone());
            if whole.is_some_and(|w| hash::of_file(&w.path).is_ok_and(|sha| seen.came_with(&person.login, &sha))) {
                continue;
            }
            if save.files.iter().any(|(_, w)| w.size >= LARGEST_FILE) || check_name(&save.saved.name).ok().as_ref() != Some(&save.saved.name) {
                note(format!("Save {} quá 100 MB hoặc có tên lạ, không đẩy lên.", save.saved.name));
                continue;
            }
            saves.push(save.saved);
            more.extend(save.files.into_iter().map(|(name, w)| (format!("save/{name}"), w)));
        }
        let shas = self.cache.of_all(&more.iter().map(|(_, w)| w.clone()).collect::<Vec<_>>(), job, "Đọc save và cài đặt")?;
        for ((rel, file), sha) in more.into_iter().zip(shas) {
            listing.push_str(&format!("{} {sha} {rel}\n", file.size));
            tree.push(TreeFile { path: format!("{me}/{rel}"), sha: sha.clone() });
            places.insert(sha, (file.path, file.size, false));
        }
        let ours: Vec<String> = tree.iter().filter(|f| is_extra(&me, &f.path)).map(|f| f.sha.clone()).collect();
        let mut mcm = tree.iter().any(|f| f.path == format!("{me}/mcm.ltx"));
        let mut list = Shared {
            format: FORMAT, by: person.login.clone(), time: now(), gamma: crate::gamma::state_name(&self.inst),
            list: store.0.clone(), own: mine.clone(), too_big: too_big.clone(), files: count, bytes, configs, xrrazom, saves,
        };
        let result = |list: &Shared, mcm: bool, sent: (usize, u64), same: bool, (gone, others): (Vec<String>, Vec<String>), notes: &[String]| Pushed {
            by: list.by.clone(), mods: list.own.len(), files: list.files, bytes: list.bytes, sent_files: sent.0, sent_bytes: sent.1,
            too_big: list.too_big.clone(), same, gone, others, xrrazom: list.xrrazom.as_ref().map(|r| r.version().to_string()), mcm, saves: list.saves.len(), notes: notes.to_vec(),
        };

        let mut sent: (usize, u64) = (0, 0);
        for _ in 0..8 {
            let tip = self.repo.look(job)?;
            let there = match &tip {
                Some(tip) => self.repo.files(tip, "")?,
                None => vec![],
            };
            let old = match &tip {
                Some(tip) if there.iter().any(|f| f.path == format!("{me}/list.json")) => Some(self.read_list(tip, &person.login, job)?),
                _ => None,
            };
            if let Some((old, old_tree)) = &old {
                // A PC without settings or without any save, for example a new one: the ones up
                // there may be the last.
                let (no_mcm, no_saves) = (along.mcm && !mcm, along.saves && list.saves.is_empty());
                let keep: Vec<&TreeFile> = old_tree.iter().filter(|f| f.path.strip_prefix(&format!("{me}/")).is_some_and(|rel| {
                    (no_mcm && is_mcm(rel)) || (no_saves && rel.starts_with("save/"))
                })).collect();
                if !keep.is_empty() {
                    let sizes = self.sizes(old_tree, &format!("{me}/"), job)?.unwrap_or_default();
                    for file in keep {
                        listing.push_str(&format!("{} {} {}\n", sizes.get(&file.sha).unwrap_or(&0), file.sha, &file.path[me.len() + 1..]));
                        mcm |= file.path.ends_with("/mcm.ltx");
                        tree.push(file.clone());
                    }
                    if no_saves {
                        list.saves = old.saves.clone();
                    }
                }
                if !drop_gone {
                    // A new PC, or a friend's: its list must not wipe out what only is up there.
                    let gone: Vec<String> = old.own.iter().filter(|n| !mine.iter().any(|m| key(m) == key(n)) && !self.inst.mod_dir(n).is_dir()).cloned().collect();
                    let stays: HashSet<&str> = tree.iter().map(|f| f.sha.as_str()).collect();
                    let here: HashSet<String> = extras::saves(&self.inst).iter().map(|s| key(&s.saved.name)).collect();
                    let others: Vec<String> = old_tree.iter().filter(|f| !stays.contains(f.sha.as_str())).filter_map(|f| {
                        let rel = f.path.strip_prefix(&format!("{me}/"))?;
                        let ours = seen.ours(&person.login, &f.sha);
                        if is_mcm(rel) {
                            return (!ours).then(|| "Cài đặt MCM".to_string());
                        }
                        let (name, _) = rel.strip_prefix("save/").and_then(extras::save_part).filter(|(_, kind)| kind == "scop")?;
                        // Sent from here once, but gone here since: what is up there may be the last.
                        (!ours || !here.contains(&key(name))).then(|| format!("Save {name}"))
                    }).collect();
                    if !gone.is_empty() || !others.is_empty() {
                        job.say("Trên GitHub đang có thứ mà máy này không có, chưa đẩy gì.");
                        return Ok(result(&list, mcm, sent, false, (gone, others), &notes));
                    }
                }
            }
            let known = crate::git::known(&there);
            let mut missing: Vec<(&String, &(PathBuf, u64, bool))> = places.iter().filter(|(sha, _)| !known.contains(sha.as_str())).collect();
            missing.sort_by(|a, b| a.1.0.cmp(&b.1.0));

            // Files first, on the side; the finished list then only points at them. Until that last
            // step everybody still sees the previous list whole.
            let groups = crate::git::split(&missing, PUSH_SIZE, |(_, (_, size, _))| *size);
            if !groups.is_empty() {
                let total: u64 = missing.iter().map(|(_, (_, size, _))| size).sum();
                job.say(format!("{} file mới, {:.1} MB, chia {} phần", missing.len(), total as f64 / 1e6, groups.len()));
                let mut done = 0u64;
                let mut lost = false;
                let mut at = tip.clone();
                for (i, part) in groups.iter().enumerate() {
                    let title = "Đẩy file mod lên GitHub";
                    let change = self.repo.change(&person)?;
                    let sources = part.iter().map(|(sha, (path, _, meta))| {
                        let source = if *meta {
                            Source::Bytes(clean_meta(&fs::read(path).explain("Không đọc được meta.ini.")?))
                        } else {
                            Source::File(path.clone())
                        };
                        Ok(((*sha).clone(), source))
                    }).collect::<Result<Vec<_>>>()?;
                    let size: u64 = part.iter().map(|(_, (_, size, _))| size).sum();
                    job.say(format!("Phần {}/{}: nén {:.1} MB", i + 1, groups.len(), size as f64 / 1e6));
                    let mut packed = 0;
                    // Packing is the quick half, so it moves the bar a third of the way.
                    change.add(&sources, job, |n| { packed += n; job.step(title, done + packed / 3, total) })?;
                    let put: Vec<TreeFile> = part.iter().map(|(sha, _)| TreeFile { path: format!("{me}/dang-tai/{sha}"), sha: (*sha).clone() }).collect();
                    let commit = change.commit(at.as_deref(), &[], &put, &format!("sync({}): phần {}/{}", person.login, i + 1, groups.len()), job)?;
                    if !change.push(&commit, job)? {
                        lost = true;
                        break;
                    }
                    drop(change);
                    done += size;
                    sent.0 += part.len();
                    sent.1 += size;
                    job.step(title, done, total);
                    at = self.repo.look(job)?;
                }
                if lost {
                    job.say("Có người vừa đẩy lên trước, làm lại trên bản mới nhất.");
                }
                // Look again: the state to build the last step on is the one just made.
                continue;
            }

            // Everything is up there. Put the folder together.
            if sent.0 == 0 {
                if let Some((old, old_tree)) = old {
                    let paths = |files: &[TreeFile]| files.iter().map(|f| (f.path.clone(), f.sha.clone())).collect::<HashSet<_>>();
                    let old_files: Vec<TreeFile> = old_tree.into_iter().filter(|f| f.path != format!("{me}/modlist.txt") && f.path != format!("{me}/list.json") && f.path != format!("{me}/files.txt")).collect();
                    list.time = old.time;
                    let same = serde_json::to_string(&old).ok() == serde_json::to_string(&list).ok();
                    if same && paths(&old_files) == paths(&tree) {
                        job.log(Tone::Good, "Trên GitHub đã đúng bản này, không có gì mới để đẩy.");
                        seen.sent(&ours);
                        return Ok(result(&list, mcm, sent, true, Default::default(), &notes));
                    }
                    list.time = now();
                }
            }
            let change = self.repo.change(&person)?;
            let mut put = tree.clone();
            let mut texts = vec![
                (format!("{me}/list.json"), serde_json::to_vec_pretty(&list).explain("Không ghi được list.")?),
                (format!("{me}/files.txt"), listing.clone().into_bytes()),
                (format!("{me}/modlist.txt"), readable(&list).into_bytes()),
            ];
            if !there.iter().any(|f| f.path == "README.md") {
                texts.push(("README.md".into(), README.as_bytes().to_vec()));
            }
            let mut sources = Vec::new();
            for (path, text) in texts {
                let sha = hash::of_bytes(&text);
                put.push(TreeFile { path, sha: sha.clone() });
                sources.push((sha, Source::Bytes(text)));
            }
            change.add(&sources, job, |_| {})?;
            let message = format!("sync({}): {} mod tự thêm, {count} file", person.login, mine.len());
            let commit = change.commit(tip.as_deref(), std::slice::from_ref(&me), &put, &message, job)?;
            if change.push(&commit, job)? {
                drop(change);
                seen.sent(&ours);
                // It is up there; not seeing it right now changes nothing about that.
                let _ = self.repo.look(job);
                job.log(Tone::Good, format!("Đã đẩy lên main, thư mục {me}."));
                return Ok(result(&list, mcm, sent, false, Default::default(), &notes));
            }
            job.say("Có người vừa đẩy lên trước, làm lại trên bản mới nhất.");
        }
        Err(Error::new("Có người khác đẩy lên liên tục nên chưa xong. Hãy bấm đồng bộ lại."))
    }

    /// Works out what taking over the list of `name` means here. Changes nothing.
    pub fn plan(&mut self, store: &Lines, name: &str, job: &Job) -> Result<Plan> {
        let tip = self.repo.look(job)?.ok_or_else(|| Error::new("Trên GitHub chưa có list nào."))?;
        let (list, tree) = self.read_list(&tip, name, job)?;
        let base = format!("{PEOPLE}/{name}/");
        let refuse = |what: &str| Error::with(format!("List của {name} có tên không hợp lệ nên app không lấy."), what);

        let sizes = self.sizes(&tree, &base, job)?.ok_or_else(|| refuse("files.txt"))?;

        // What the other side sent is checked like an archive from the internet.
        if check_name(name).ok().as_deref() != Some(name) {
            return Err(refuse(name));
        }
        for own in &list.own {
            if check_name(own).ok().as_ref() != Some(own) {
                return Err(refuse(own));
            }
        }
        let own: HashMap<String, &String> = list.own.iter().map(|n| (key(n), n)).collect();
        let mut wanted: BTreeMap<&String, Vec<(String, String)>> = list.own.iter().map(|n| (n, vec![])).collect();
        let mods = format!("{base}mods/");
        for file in &tree {
            let Some(rest) = file.path.strip_prefix(&mods) else { continue };
            let (folder, rel) = rest.split_once('/').ok_or_else(|| refuse(rest))?;
            let exact = safe_path(rel).is_some_and(|p| p.to_string_lossy().replace('\\', "/") == rel);
            if !exact || !shared(rel) {
                return Err(refuse(rest));
            }
            let Some(folder) = own.get(&key(folder)) else { continue };
            wanted.get_mut(folder).expect("listed").push((rel.to_string(), file.sha.clone()));
        }

        let here: HashMap<String, &Listed> = store.0.iter().map(|l| (key(&l.name), l)).collect();
        let inst = self.inst.clone();
        let folder_of = |name: &str| here.get(&key(name)).map(|l| l.name.clone()).filter(|n| inst.mod_dir(n).is_dir());
        let present: Vec<String> = list.own.iter().filter_map(|n| folder_of(n)).collect();
        let mut local = self.scan(&present, job)?;

        let mut plan = Plan { preview: Preview { by: name.into(), time: list.time, too_big: list.too_big.clone(), ..Preview::default() }, wishes: vec![], whole: vec![], steps: vec![], download: vec![], here: HashMap::new(), xrrazom: None, mcm: None, saves: vec![] };
        for (folder, files) in &local {
            for file in files.iter().filter(|f| !f.rel.eq_ignore_ascii_case("meta.ini")) {
                plan.here.insert(file.sha.clone(), self.inst.mod_dir(folder).join(&file.rel));
            }
        }
        let mut need: BTreeMap<String, u64> = BTreeMap::new();
        for (name, files) in wanted {
            let mut want = |sha: &String| {
                if !plan.here.contains_key(sha) {
                    need.insert(sha.clone(), sizes.get(sha).copied().unwrap_or(0));
                }
            };
            let Some(folder) = folder_of(name) else {
                files.iter().for_each(|(_, sha)| want(sha));
                plan.preview.new_mods.push(name.clone());
                plan.whole.push((name.clone(), files));
                continue;
            };
            let mut old: HashMap<String, Local> = local.remove(&folder).unwrap_or_default().into_iter().map(|f| (f.rel.to_lowercase(), f)).collect();
            let before = plan.steps.len();
            for (rel, sha) in files {
                match old.remove(&rel.to_lowercase()) {
                    Some(file) if file.sha == sha => {}
                    file => {
                        want(&sha);
                        plan.steps.push(FileStep { folder: folder.clone(), put: Some((rel, sha)), old: file.map(|f| f.rel) });
                    }
                }
            }
            let missing_there = |f: &Local| list.too_big.iter().any(|t| key(t) == key(&format!("{name}/{}", f.rel)));
            for file in old.into_values().filter(|f| !missing_there(f)) {
                plan.steps.push(FileStep { folder: folder.clone(), put: None, old: Some(file.rel) });
            }
            if plan.steps.len() > before {
                plan.preview.changed_mods.push(folder);
            }
        }
        plan.preview.download_files = need.len();
        plan.preview.download_bytes = need.values().sum();
        plan.download = need.into_iter().collect();

        // The list: theirs, as far as the mods are here or come along.
        for line in &list.list {
            let group = line.name.ends_with(SEPARATOR);
            let known = here.contains_key(&key(&line.name));
            if !known && !own.contains_key(&key(&line.name)) {
                if group && check_name(line.name.trim_end_matches(SEPARATOR)).is_ok() {
                    plan.wishes.push(Wish { name: line.name.clone(), on: false });
                } else if line.on {
                    plan.preview.missing.push(line.name.clone());
                }
                continue;
            }
            plan.wishes.push(Wish { name: line.name.clone(), on: line.on });
        }
        let after: HashMap<String, bool> = plan.wishes.iter().map(|w| (key(&w.name), w.on)).collect();
        for line in store.0.iter().filter(|l| !l.name.ends_with(SEPARATOR)) {
            match (line.on, after.get(&key(&line.name)).copied().unwrap_or(false)) {
                (true, false) => plan.preview.off.push(line.name.clone()),
                (false, true) => plan.preview.on.push(line.name.clone()),
                _ => {}
            }
        }
        let order = |names: Vec<String>, other: &HashSet<String>| names.into_iter().filter(|n| other.contains(n)).collect::<Vec<_>>();
        let (mine, theirs): (Vec<String>, Vec<String>) = (store.0.iter().map(|l| key(&l.name)).collect(), plan.wishes.iter().map(|w| key(&w.name)).collect());
        let (a, b): (HashSet<String>, HashSet<String>) = (mine.iter().cloned().collect(), theirs.iter().cloned().collect());
        plan.preview.order = order(mine, &b) != order(theirs, &a);

        let common: Vec<String> = list.configs.keys().filter_map(|n| folder_of(n)).collect();
        let prints: HashMap<String, String> = self.prints(&common).into_iter().map(|(n, p)| (key(&n), p)).collect();
        plan.preview.differs = list.configs.iter()
            .filter(|(n, print)| here.contains_key(&key(n)) && prints.get(&key(n)) != Some(print))
            .map(|(n, _)| n.clone()).collect();
        plan.preview.gamma_here = crate::gamma::state_name(&self.inst);
        plan.preview.gamma_there = list.gamma.clone();
        self.plan_extras(&list, &tree, &sizes, &mut plan, job)?;
        let p = &mut plan.preview;
        p.nothing = p.xrrazom.is_none() && !p.mcm && p.saves.is_empty() && p.new_mods.is_empty() && p.changed_mods.is_empty() && p.off.is_empty() && p.on.is_empty() && !p.order;
        Ok(plan)
    }

    fn plan_extras(&mut self, list: &Shared, tree: &[TreeFile], sizes: &HashMap<String, u64>, plan: &mut Plan, job: &Job) -> Result<()> {
        let base = format!("{PEOPLE}/{}/", plan.preview.by);
        let size = |sha: &String| sizes.get(sha).copied().unwrap_or(0);
        if let Some(wanted) = &list.xrrazom {
            let inst = self.inst.clone();
            let laid = || crate::gamma::in_game(&inst).ok();
            let steam = self.steam.clone();
            if let (Some(theirs), Some(_)) = (wanted.app_id.as_deref(), steam.as_deref().filter(|own| wanted.app_id.as_deref() != Some(own))) {
                let word = if theirs == "480" { "bật" } else { "tắt" };
                plan.preview.notes.push(format!("Hai máy chạy game dưới hai mã Steam khác nhau nên không mời được nhau. Muốn chơi chung thì {word} \"Hiện là Spacewar trên Steam\" trong Cài đặt."));
            }
            match self.shop.change(wanted, &self.inst.game_dir, steam.as_deref(), laid, job) {
                Ok(None) => {}
                Ok(Some(change)) => {
                    plan.preview.xrrazom = Some(RazomPreview { version: change.razom.version().into(), old: change.old.clone(), files: change.files, bytes: change.download });
                    plan.xrrazom = Some(change);
                }
                Err(e) => {
                    job.check()?;
                    job.log(Tone::Bad, e.to_string());
                    plan.preview.notes.push(format!("Chưa lấy được xrRazom: {}", e.message));
                }
            }
        }
        if let Some(file) = tree.iter().find(|f| f.path.strip_prefix(&base).is_some_and(is_mcm)) {
            // Which file counts is decided by the list as it will be.
            let winning = plan.wishes.iter().rev().filter(|w| w.on).map(|w| w.name.as_str()).filter(|n| plan.whole.iter().all(|(whole, _)| key(whole) != key(n)));
            let here = extras::mcm_file(&self.inst, winning);
            if here.as_deref().map(hash::of_file).transpose()?.as_ref() != Some(&file.sha) {
                plan.preview.mcm = true;
                plan.mcm = Some((file.sha.clone(), size(&file.sha), here.unwrap_or_else(|| extras::new_mcm_file(&self.inst))));
            }
        }

        // Saves only ever get added: nobody's own game is lost by taking a list.
        let mut theirs: BTreeMap<String, (String, Vec<(String, String)>)> = BTreeMap::new();
        for file in tree {
            let Some(name) = file.path.strip_prefix(&format!("{base}save/")) else { continue };
            let exact = !name.contains('/') && safe_path(name).is_some_and(|p| p.as_os_str() == name);
            let Some((stem, kind)) = extras::save_part(name).filter(|_| exact) else {
                return Err(Error::with(format!("List của {} có tên không hợp lệ nên app không lấy.", plan.preview.by), name));
            };
            if check_name(stem).ok().as_deref() != Some(stem) {
                return Err(Error::with(format!("List của {} có tên không hợp lệ nên app không lấy.", plan.preview.by), name));
            }
            // Scripts of the game write their part under the same name in lower case.
            let save = theirs.entry(key(stem)).or_default();
            if kind == "scop" {
                save.0 = stem.to_string();
            }
            save.1.push((kind, file.sha.clone()));
        }
        let mine = extras::saves(&self.inst);
        let parts: Vec<Wanted> = mine.iter().flat_map(|s| &s.files).filter(|(f, _)| extras::save_part(f).is_some_and(|(_, k)| k == "scop")).map(|(_, w)| w.clone()).collect();
        let have: HashSet<String> = if theirs.is_empty() { HashSet::new() } else { self.cache.of_all(&parts, job, "Đọc save")?.into_iter().collect() };
        // Any file of that name is in the way, also a picture without its save.
        let mut taken: HashSet<String> = fs::read_dir(extras::saves_dir(&self.inst)).into_iter().flatten().flatten()
            .filter_map(|e| Some(e.file_name().to_string_lossy().rsplit_once('.')?.0.to_lowercase())).collect();
        for (_, (stem, mut files)) in theirs {
            // The save itself goes in last, so the game never shows one that is not complete.
            files.sort_by_key(|(kind, _)| kind == "scop");
            let Some((_, whole)) = files.iter().find(|(kind, _)| kind == "scop") else { continue };
            if have.contains(whole) {
                continue;
            }
            let others = (1..).map(|n| if n == 1 { format!("{stem} - {}", plan.preview.by) } else { format!("{stem} - {} {n}", plan.preview.by) });
            let name = std::iter::once(stem.clone()).chain(others).find(|n| !taken.contains(&n.to_lowercase())).expect("some number is free");
            taken.insert(name.to_lowercase());
            let time = list.saves.iter().find(|s| key(&s.name) == key(&stem)).map_or(list.time, |s| s.time);
            for (kind, sha) in files {
                plan.preview.saves_bytes += size(&sha);
                plan.saves.push((format!("{name}.{kind}"), sha.clone(), size(&sha), time));
            }
            plan.preview.saves.push(name);
        }
        Ok(())
    }

    fn blobs(&self) -> PathBuf {
        self.inst.own_dir().join("sync/files")
    }

    /// Downloads what the plan needs. Can be cut off and called again.
    pub fn fetch(&self, plan: &Plan, along: Extras, job: &Job) -> Result<()> {
        let mut wanted: BTreeMap<String, u64> = plan.download.iter().cloned().collect();
        wanted.extend(plan.mcm.iter().filter(|_| along.mcm).map(|(sha, size, _)| (sha.clone(), *size)));
        wanted.extend(plan.saves.iter().filter(|_| along.saves).map(|(_, sha, size, _)| (sha.clone(), *size)));
        // Everything is on disk twice for a moment: packed and unpacked.
        need_room(&self.inst.own_dir(), wanted.values().sum::<u64>() + FETCH_SIZE)?;
        self.repo.download(&wanted.into_iter().collect::<Vec<_>>(), &self.blobs(), FETCH_SIZE, job)?;
        match &plan.xrrazom {
            Some(change) if along.xrrazom => self.shop.fetch(change, job),
            _ => Ok(()),
        }
    }

    /// Puts the downloaded files and the list in place, as one step that can be taken back.
    /// Says whether there is something to take back: saves alone are not.
    pub fn apply(&self, store: &mut Store, plan: &Plan, along: Extras, job: &Job) -> Result<bool> {
        store.prepare()?;
        job.step("Lắp vào GAMMA", 0, 0);
        let id = store.next_id();
        let ready = store.ready_dir(id);
        // The game may be on another drive, so its files are made ready there.
        let game_ready = self.inst.game_dir.join(".aez/ready").join(id.to_string());
        let programs = plan.xrrazom.as_ref().filter(|_| along.xrrazom);
        let before = store.last_change();
        let mut added = Vec::new();
        let result = self.put_together(&ready, id, plan, job).and_then(|mut moves| {
            self.put_extras(&ready, &game_ready, id, plan, along, &mut moves, job)?;
            for wish in plan.wishes.iter().filter(|w| w.name.ends_with(SEPARATOR) && !self.inst.mod_dir(&w.name).exists()) {
                fs::create_dir_all(ready.join(&wish.name)).explain("Không tạo được thư mục cho nhóm.")?;
                moves.push(Move { from: format!(".aez/ready/{id}/{}", wish.name), to: format!("mods/{}", wish.name) });
            }
            if along.saves {
                self.add_saves(plan, &mut added).explain("Không chép được save vào game. Hãy lấy list lại.")?;
            }
            let label = if programs.is_some() { RAZOM_LABEL } else { "Lấy list của" };
            job.step("Lắp vào GAMMA", 0, 0);
            store.take_over(id, format!("{label} {}", plan.preview.by), moves, &plan.wishes)
        });
        if let Err(e) = result {
            store.drop_ready(&ready);
            store.drop_ready(&game_ready);
            for file in added {
                let _ = fs::remove_file(file);
            }
            return Err(e);
        }
        let _ = fs::remove_dir_all(&game_ready);
        if let Some(change) = programs {
            self.shop.done(change);
            crate::gamma::clear_shaders(&self.inst);
        }
        let _ = fs::remove_dir_all(self.blobs());
        let taken = plan.saves.iter().filter(|_| along.saves).map(|(_, sha, ..)| sha).chain(plan.mcm.iter().filter(|_| along.mcm).map(|(sha, ..)| sha));
        Seen::open(&self.inst).taken(&plan.preview.by, taken);
        job.log(Tone::Good, format!("Đã lắp xong list của {}.", plan.preview.by));
        Ok(store.last_change() != before)
    }

    /// Adds the other side's saves. They are no part of the change: the game may write into one of
    /// them, and taking the list back must not take away what was played since.
    fn add_saves(&self, plan: &Plan, added: &mut Vec<PathBuf>) -> std::io::Result<()> {
        let dir = extras::saves_dir(&self.inst);
        fs::create_dir_all(&dir)?;
        for (i, (name, sha, _, time)) in plan.saves.iter().enumerate() {
            // Beside its place, which may be on another drive, under a name the game does not list.
            let (made, to) = (dir.join(format!("aez-{i}.part")), dir.join(name));
            added.push(made.clone());
            fs::copy(self.blobs().join(sha), &made)?;
            // The game sorts its list by time.
            if let Some(time) = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(*time)) {
                let _ = fs::File::options().write(true).open(&made).and_then(|f| f.set_modified(time));
            }
            if to.exists() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            fs::rename(&made, &to)?;
            added.push(to);
        }
        Ok(())
    }

    /// The programs and settings the player wants along.
    #[allow(clippy::too_many_arguments)]
    fn put_extras(&self, ready: &Path, game_ready: &Path, id: u64, plan: &Plan, along: Extras, moves: &mut Vec<Move>, job: &Job) -> Result<()> {
        let text = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let blob = |sha: &str, to: &Path| -> Result<()> {
            fs::create_dir_all(to.parent().expect("has a parent")).explain("Không tạo được thư mục tạm.")?;
            fs::copy(self.blobs().join(sha), to).map(|_| ()).explain("Không chép được file. Ổ đĩa có thể đã đầy.")
        };
        let game = &self.inst.game_dir;
        let game_trash = game.join(".aez/trash").join(id.to_string());
        if let Some(change) = plan.xrrazom.as_ref().filter(|_| along.xrrazom) {
            let (put, drop) = self.shop.unpack(change, &self.inst, game_ready, job)?;
            for rel in drop.iter().chain(put.keys()).filter(|rel| game.join(rel).exists()) {
                moves.push(Move { from: text(&game.join(rel)), to: text(&game_trash.join(rel)) });
            }
            for (rel, from) in &put {
                moves.push(Move { from: text(from), to: text(&game.join(rel)) });
            }
        }
        if let Some((sha, _, to)) = plan.mcm.as_ref().filter(|_| along.mcm) {
            let inside = text(to.strip_prefix(&self.inst.root).unwrap_or(to));
            blob(sha, &ready.join("mcm/axr_options.ltx"))?;
            if to.exists() {
                moves.push(Move { from: inside.clone(), to: format!(".aez/trash/{id}/mcm/axr_options.ltx") });
            }
            moves.push(Move { from: format!(".aez/ready/{id}/mcm/axr_options.ltx"), to: inside });
        }
        Ok(())
    }

    fn put_together(&self, ready: &Path, id: u64, plan: &Plan, job: &Job) -> Result<Vec<Move>> {
        // The first use takes a hard link, which costs nothing; the downloads folder is emptied
        // afterwards. A second use is a copy, so that no two files of the game are one on disk.
        let used = std::cell::RefCell::new(HashSet::new());
        let place = |sha: &str, to: &Path| -> Result<()> {
            fs::create_dir_all(to.parent().expect("has a parent")).explain("Không tạo được thư mục tạm.")?;
            let blob = self.blobs().join(sha);
            if blob.is_file() {
                let first = used.borrow_mut().insert(sha.to_string());
                let linked = first && fs::hard_link(&blob, to).is_ok();
                return if linked { Ok(()) } else { fs::copy(&blob, to).map(|_| ()) }.explain("Không chép được file. Ổ đĩa có thể đã đầy.");
            }
            let from = plan.here.get(sha).ok_or_else(|| Error::new("Thiếu file vừa tải. Hãy lấy list lại."))?;
            fs::copy(from, to).explain("Không chép được file. Ổ đĩa có thể đã đầy.")?;
            if hash::of_file(to)? != sha {
                return Err(Error::new("Có mod vừa thay đổi. Hãy lấy list lại."));
            }
            Ok(())
        };
        fs::create_dir_all(ready).explain("Không tạo được thư mục tạm.")?;
        let mut moves = Vec::new();
        for (name, files) in &plan.whole {
            job.check()?;
            for (rel, sha) in files {
                place(sha, &ready.join(name).join(rel))?;
            }
            // Not in the list, yet something stands there, for example an empty shell.
            if self.inst.mod_dir(name).exists() {
                moves.push(Move { from: format!("mods/{name}"), to: format!(".aez/trash/{id}/{name}") });
            }
            fs::create_dir_all(ready.join(name)).explain("Không tạo được thư mục tạm.")?;
            moves.push(Move { from: format!(".aez/ready/{id}/{name}"), to: format!("mods/{name}") });
        }
        for step in &plan.steps {
            if let Some(old) = &step.old {
                moves.push(Move { from: format!("mods/{}/{old}", step.folder), to: format!(".aez/trash/{id}/{}/{old}", step.folder) });
            }
            if let Some((rel, sha)) = &step.put {
                place(sha, &ready.join(&step.folder).join(rel))?;
                moves.push(Move { from: format!(".aez/ready/{id}/{}/{rel}", step.folder), to: format!("mods/{}/{rel}", step.folder) });
            }
        }
        Ok(moves)
    }
}

fn is_extra(me: &str, path: &str) -> bool {
    path.strip_prefix(me).and_then(|p| p.strip_prefix('/')).is_some_and(|rel| is_mcm(rel) || rel.starts_with("save/"))
}

/// Which settings and saves this PC sent, and which came with somebody's list. So a second PC does
/// not replace what the first one sent, and nobody sends a friend's save as their own.
struct Seen {
    file: PathBuf,
    lines: HashSet<String>,
}

impl Seen {
    fn open(inst: &Instance) -> Self {
        let file = inst.own_dir().join("sync/seen.txt");
        let lines = fs::read_to_string(&file).unwrap_or_default().lines().map(str::to_string).collect();
        Self { file, lines }
    }
    fn ours(&self, login: &str, sha: &str) -> bool {
        self.lines.contains(&format!("{sha} sent")) || self.lines.contains(&format!("{sha} from {login}"))
    }
    fn came_with(&self, login: &str, sha: &str) -> bool {
        !self.ours(login, sha) && self.lines.iter().any(|l| l.starts_with(&format!("{sha} from ")))
    }
    fn add(&self, new: impl Iterator<Item = String>) {
        use std::io::Write;
        let text: String = new.filter(|l| !self.lines.contains(l)).map(|l| l + "\n").collect();
        if !text.is_empty() {
            // Without it the player is asked once more, nothing else.
            let _ = fs::File::options().append(true).create(true).open(&self.file).and_then(|mut f| f.write_all(text.as_bytes()));
        }
    }
    fn sent(&self, shas: &[String]) {
        self.add(shas.iter().map(|sha| format!("{sha} sent")));
    }
    fn taken<'a>(&self, by: &str, shas: impl Iterator<Item = &'a String>) {
        self.add(shas.map(|sha| format!("{sha} from {by}")));
    }
}

/// The list as it is on screen, taken once so the store is free while the long work goes on.
pub struct Lines(pub Vec<Listed>);

impl Lines {
    pub fn of(store: &Store) -> Self {
        let lines = store.lines().into_iter().filter(|l| l.kind != crate::store::Kind::Fixed);
        Self(lines.map(|l| Listed { on: l.on, name: l.name }).collect())
    }
}

fn marks(list: &Shared) -> String {
    let own: HashSet<&str> = list.own.iter().map(String::as_str).collect();
    list.list.iter().map(|l| match l {
        l if l.name.ends_with(SEPARATOR) => '|',
        l if !l.on => '.',
        l if own.contains(l.name.as_str()) => 'm',
        _ => 'g',
    }).collect()
}

fn readable(list: &Shared) -> String {
    let mut text = format!("# List của {}, {} mod đang bật. Dòng dưới nạp sau và thắng.\n", list.by, list.list.iter().filter(|l| l.on).count());
    for line in &list.list {
        match line.name.strip_suffix(SEPARATOR) {
            Some(title) => text.push_str(&format!("\n== {title}\n")),
            None => text.push_str(&format!("{} {}\n", if line.on { "+" } else { "-" }, line.name)),
        }
    }
    text
}

const README: &str = "# Mod của anh em\n\nAnh Em Zone Launcher ghi repo này. Mỗi người một thư mục trong `nguoi-choi/`:\n\n- `list.json`: danh sách mod, thứ tự, bật/tắt\n- `modlist.txt`: cũng danh sách đó, để người đọc\n- `mods/`: file của các mod tự thêm (mod có sẵn trong G.A.M.M.A. không nằm ở đây)\n- `mcm.ltx`: cài đặt MCM, `save/`: save mới nhất (nếu người đó chọn đẩy kèm)\n\nFile chạy của xrRazom không nằm ở đây: `list.json` ghi tên bản, app tải bản đó từ trang của tác giả.\n\nMuốn dùng list của ai: mở app, vào Đồng bộ, chọn tên người đó. Mod thuộc về tác giả của chúng; nguồn ghi trong `meta.ini` của từng mod.\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_what_points_at_a_pc() {
        let meta = "[General]\nversion=1.5\ninstallationFile=C:/Users/An/Downloads/x.zip\nnotes=mine\nurl=https://a.b\n[installedFiles]\nsize=1\nversion=9\n";
        assert_eq!(String::from_utf8(clean_meta(meta.as_bytes())).unwrap(), "[General]\r\nversion=1.5\r\ninstallationFile=x.zip\r\nurl=https://a.b\r\n");
        let twice = clean_meta(&clean_meta(meta.as_bytes()));
        assert_eq!(twice, clean_meta(meta.as_bytes()));
        assert!(!String::from_utf8(clean_meta(b"[General]\ninstallationFile=\"D:\\\\OneDrive\\\\An\\\\y.7z\"\n")).unwrap().contains("An"));
    }

    #[test]
    fn shares_game_files_only() {
        for yes in ["gamedata/configs/a.ltx", "meta.ini", "Credits.txt", "LICENSE", "db/mods/x.db0", "Gamedata/x.pe"] {
            assert!(shared(yes), "{yes}");
        }
        for no in ["gamedata/x.exe", "bin/evil.DLL", "gamedata/a.ltx.mohidden", "fomod/ModuleConfig.xml", "run.bat", "gamedata/t.7z", "x.png"] {
            assert!(!shared(no), "{no}");
        }
    }
}
