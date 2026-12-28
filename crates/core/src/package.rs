//! Something the player dropped on the window, on its way to becoming a mod.
use crate::archive::{free_space, safe_path, SevenZip};
use crate::error::{Error, Explain, Result};
use crate::files::{self, is_game_dir};
use crate::fomod::{Answer, FileState, Fomod};
use crate::ini;
use crate::instance::Instance;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The record this app leaves in a mod folder, so another PC can install the mod the same way.
pub const RECORD: &str = "aez-install.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub archive: String,
    pub size: u64,
    pub md5: Option<String>,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub answers: Vec<Answer>,
}

/// A part of the archive that can go into the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Path in the archive; empty for the archive itself.
    pub path: String,
    /// Where it goes in the mod: empty, `gamedata` or `db/mods`.
    into: &'static str,
    pub files: usize,
    pub picked: bool,
}

pub enum Plan {
    Parts(Vec<Part>),
    Questions(Box<Fomod>),
}

pub struct Package {
    pub id: u64,
    pub source: PathBuf,
    pub name: String,
    pub plan: Plan,
    work: PathBuf,
    /// The folder the plan's paths start from.
    base: PathBuf,
    /// Things worth telling the player after installing.
    pub notes: Vec<String>,
}

/// Folders that lie directly inside `gamedata`. An archive that starts with these lacks the wrapper.
pub(crate) const INSIDE_GAMEDATA: &[&str] = &[
    "configs", "scripts", "textures", "meshes", "sounds", "shaders", "spawns", "levels", "anims", "particles", "ai", "materials",
];

fn subfolders(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut list: Vec<(String, PathBuf)> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect();
    list.sort_by_key(|(name, _)| name.to_lowercase());
    list
}

fn count_files(dir: &Path) -> usize {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).count()
}

fn is_db(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_lowercase();
        e.starts_with("db") && e.len() <= 4
    })
}

/// Finds what the game can use, however deep the author wrapped it.
fn find_parts(base: &Path) -> Vec<Part> {
    fn look(dir: &Path, rel: &str, depth: usize, parts: &mut Vec<(usize, Part)>) {
        let subs = subfolders(dir);
        let join = |name: &str| if rel.is_empty() { name.to_string() } else { format!("{rel}/{name}") };
        let part = |into, files| Part { path: rel.to_string(), into, files, picked: false };
        // `bin` alone is often a tool's own folder, so it takes more than that to be a mod.
        if subs.iter().any(|(n, _)| is_game_dir(n) && !n.eq_ignore_ascii_case("bin")) {
            let files = files::game_files(dir).len();
            if files > 0 {
                parts.push((depth, part("", files)));
            }
        } else if subs.iter().any(|(n, _)| INSIDE_GAMEDATA.iter().any(|g| g.eq_ignore_ascii_case(n))) {
            parts.push((depth, part("gamedata", count_files(dir))));
            return;
        } else {
            let loose = fs::read_dir(dir).into_iter().flatten().flatten()
                .filter(|e| e.path().is_file() && is_db(&e.file_name().to_string_lossy())).count();
            if loose > 0 {
                parts.push((depth, part("db/mods", loose)));
            }
        }
        if depth < 5 {
            for (name, path) in subs {
                if !is_game_dir(&name) && !name.eq_ignore_ascii_case("fomod") {
                    look(&path, &join(&name), depth + 1, parts);
                }
            }
        }
    }
    let mut parts = Vec::new();
    look(base, "", 0, &mut parts);
    // One part above all others is the mod; what lies deeper beside it is optional.
    if let Some(top) = parts.iter().map(|(d, _)| *d).min() {
        let main: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].0 == top).collect();
        if let [only] = main[..] {
            parts[only].1.picked = true;
        }
    }
    parts.into_iter().map(|(_, p)| p).collect()
}

/// `Some mod-1234-1-2-1700000000 (1).zip` to `Some mod`.
fn name_from(source: &Path) -> String {
    let stem = if source.is_dir() { source.file_name() } else { source.file_stem() };
    let mut name = stem.unwrap_or_default().to_string_lossy().trim().to_string();
    if let Some((head, tail)) = name.rsplit_once(" (") {
        if tail.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            name = head.trim().to_string();
        }
    }
    // Nexus adds its mod number, the version and the upload time.
    let parts: Vec<&str> = name.split('-').collect();
    if parts.last().is_some_and(|p| p.len() >= 9 && p.bytes().all(|b| b.is_ascii_digit())) {
        let keep = parts.iter().rposition(|p| !p.bytes().all(|b| b.is_ascii_alphanumeric()) || !p.bytes().any(|b| b.is_ascii_digit())).unwrap_or(0);
        name = parts[..=keep].join("-");
    }
    // The list gives these signs a meaning at the start of a line.
    let name = name.trim_start_matches(['+', '-', '*', '#', ' ']);
    let name: String = name.replace('_', " ").chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(120).collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() { "Mod mới".to_string() } else { name.to_string() }
}

/// A name without its version, for finding the older copy of the same mod.
fn bare(name: &str) -> String {
    let mut out = String::new();
    for word in name.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '.') {
        let digits = word.strip_prefix('v').unwrap_or(word);
        if !digits.is_empty() && digits.starts_with(|c: char| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || ".abcrfix".contains(c)) {
            continue;
        }
        out.extend(word.chars().filter(|c| c.is_alphanumeric()));
    }
    out
}

/// Files that already lie in the mod as a link to the unpacked copy.
type Linked = HashSet<PathBuf>;

/// Puts `from` at `to`, over whatever is there. Both lie on the same drive, so a link is enough;
/// a file used twice is copied the second time, or editing one of the two would change both.
fn place_file(from: &Path, to: &Path, linked: &mut Linked) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).explain("Không tạo được thư mục của mod.")?;
    }
    if to.exists() {
        fs::remove_file(to).explain("Không thay được file của mod.")?;
    }
    if !linked.insert(from.to_path_buf()) || fs::hard_link(from, to).is_err() {
        fs::copy(from, to).explain("Không chép được file của mod. Ổ đĩa có thể đã đầy.")?;
    }
    Ok(())
}

fn place_folder(from: &Path, to: &Path, linked: &mut Linked) -> Result<()> {
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry.explain("Không đọc được file của mod.")?;
        if entry.file_type().is_file() {
            let rel = entry.path().strip_prefix(from).expect("below the start");
            place_file(entry.path(), &to.join(rel), linked)?;
        }
    }
    Ok(())
}

pub(crate) fn check_room(work: &Path, size: u64) -> Result<()> {
    // Leave some room: the game and Windows need it too.
    if free_space(work).is_some_and(|free| free < size.saturating_add(512 * 1024 * 1024)) {
        return Err(Error::new(format!("Ổ đĩa không đủ chỗ. Mod này cần {:.1} GB.", size as f64 / 1e9)));
    }
    Ok(())
}

fn check_stop(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) { Err(Error::new("Đã dừng.")) } else { Ok(()) }
}

/// Copies a dropped folder, after a look at whether that makes sense and fits.
fn copy_folder(source: &Path, work: &Path, stop: &AtomicBool, progress: &dyn Fn(u8)) -> Result<()> {
    if Fomod::find(source).is_none() && find_parts(source).is_empty() {
        return Err(Error::new("Không thấy phần nào của game trong thư mục này, nên có thể đây không phải mod Anomaly."));
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(source) {
        check_stop(stop)?;
        let entry = entry.explain("Không đọc được thư mục này.")?;
        if entry.path_is_symlink() && entry.depth() > 0 {
            return Err(Error::with("Trong thư mục này có lối tắt trỏ ra nơi khác nên app không cài.", entry.path().display()));
        }
        if entry.file_type().is_file() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            files.push(entry.into_path());
        }
    }
    check_room(work, total)?;
    let mut copied = 0u64;
    for file in files {
        check_stop(stop)?;
        let to = work.join(file.strip_prefix(source).expect("below the start"));
        fs::create_dir_all(to.parent().expect("has a parent")).explain("Không tạo được thư mục tạm.")?;
        copied += fs::copy(&file, to).explain("Không chép được mod. Ổ đĩa có thể đã đầy.")?;
        progress((copied * 100 / total.max(1)).min(100) as u8);
    }
    Ok(())
}

/// Makes sure the files are on the disk itself before the journal says the mod is in.
pub(crate) fn flush(files: Vec<PathBuf>) {
    use rayon::prelude::*;
    files.par_iter().for_each(|path| {
        // A file that cannot be flushed is still installed; Windows writes it out by itself soon after.
        if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
            let _ = file.sync_all();
        }
    });
}

impl Package {
    /// Unpacks what was dropped and works out how it can be installed. Changes no mod.
    pub fn open(inst: &Instance, id: u64, source: &Path, stop: &AtomicBool, progress: &dyn Fn(u8)) -> Result<Self> {
        let work = inst.own_dir().join("work").join(id.to_string());
        let result = Self::open_in(inst, id, source, &work, stop, progress);
        if result.is_err() {
            let _ = fs::remove_dir_all(&work);
        }
        result
    }

    fn open_in(inst: &Instance, id: u64, source: &Path, work: &Path, stop: &AtomicBool, progress: &dyn Fn(u8)) -> Result<Self> {
        let _ = fs::remove_dir_all(work);
        fs::create_dir_all(work).explain("Không tạo được thư mục tạm.")?;
        if source.is_dir() {
            if source.starts_with(&inst.root) || inst.root.starts_with(source) || inst.game_dir.starts_with(source) || source.starts_with(&inst.game_dir) {
                return Err(Error::new("Thư mục này đang nằm trong game hoặc G.A.M.M.A., không phải mod mới."));
            }
            copy_folder(source, work, stop, progress)?;
        } else {
            let zip = SevenZip::find(inst)?;
            let items = zip.list(source)?;
            let size: u64 = items.iter().map(|i| i.size).sum();
            check_room(work, size)?;
            zip.unpack(source, &items, work, stop, progress)?;
        }
        let mut notes = Vec::new();
        let mut plan = None;
        let mut base = work.to_path_buf();
        if let Some((root, script)) = Fomod::find(work) {
            match fs::read(&script).explain("Không đọc được bảng lựa chọn.").and_then(|b| Fomod::parse(&b)) {
                Ok(fomod) => {
                    base = root;
                    plan = Some(Plan::Questions(Box::new(fomod)));
                }
                Err(_) => notes.push("Bảng lựa chọn của mod này bị lỗi, nên app cho chọn thẳng thư mục.".to_string()),
            }
        }
        let plan = match plan {
            Some(plan) => plan,
            None => {
                let parts = find_parts(work);
                if parts.is_empty() {
                    let inner = walkdir::WalkDir::new(work).into_iter().flatten().any(|e| {
                        e.path().extension().is_some_and(|x| ["zip", "7z", "rar"].iter().any(|k| x.eq_ignore_ascii_case(k)))
                    });
                    return Err(Error::new(if inner {
                        "Bên trong file này lại là file nén khác. Hãy giải nén ra rồi kéo từng file vào."
                    } else {
                        "Không thấy phần nào của game trong file này, nên có thể đây không phải mod Anomaly."
                    }));
                }
                Plan::Parts(parts)
            }
        };
        check_stop(stop)?;
        Ok(Self { id, source: source.to_path_buf(), name: name_from(source), plan, work: work.to_path_buf(), base, notes })
    }

    /// Installed mods this looks like a newer copy of.
    pub fn older_copies(&self, store: &Store) -> Vec<String> {
        let me = bare(&self.name);
        let same = |other: &str| other.to_lowercase() == self.name.to_lowercase() || (me.len() >= 4 && bare(other) == me);
        store.lines().into_iter()
            .filter(|l| l.kind == crate::store::Kind::Mod && (same(&l.title) || same(&l.name)))
            .map(|l| l.name).collect()
    }

    /// A picture that belongs to the questions.
    pub fn picture(&self, path: &str) -> Option<PathBuf> {
        let path = self.base.join(safe_path(path)?);
        path.is_file().then_some(path)
    }

    /// Puts the mod together in `ready`. Can be called again after other choices.
    pub fn build(&mut self, ready: &Path, files: FileState) -> Result<()> {
        if ready.exists() {
            fs::remove_dir_all(ready).explain("Không dọn được thư mục tạm.")?;
        }
        fs::create_dir_all(ready).explain("Không tạo được thư mục tạm.")?;
        let mut record = Record {
            archive: self.source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            size: fs::metadata(&self.source).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0),
            md5: file_md5(&self.source),
            folders: Vec::new(),
            answers: Vec::new(),
        };
        let linked = &mut Linked::new();
        match &mut self.plan {
            Plan::Parts(parts) => {
                for part in parts.iter().filter(|p| p.picked) {
                    let from = self.base.join(&part.path);
                    record.folders.push(part.path.clone());
                    if part.into.is_empty() {
                        for (name, dir) in subfolders(&from) {
                            if is_game_dir(&name) {
                                place_folder(&dir, &ready.join(name.to_lowercase()), linked)?;
                            }
                        }
                        for entry in fs::read_dir(&from).explain("Không đọc được file của mod.")?.flatten() {
                            if entry.path().is_file() {
                                place_file(&entry.path(), &ready.join(entry.file_name()), linked)?;
                            }
                        }
                    } else if part.into == "gamedata" {
                        place_folder(&from, &ready.join("gamedata"), linked)?;
                    } else {
                        for entry in fs::read_dir(&from).explain("Không đọc được file của mod.")?.flatten() {
                            if entry.path().is_file() && is_db(&entry.file_name().to_string_lossy()) {
                                place_file(&entry.path(), &ready.join("db/mods").join(entry.file_name()), linked)?;
                            }
                        }
                    }
                }
            }
            Plan::Questions(fomod) => {
                record.answers = fomod.answers(files);
                let mut absent = Vec::new();
                for step in fomod.placements(files)? {
                    let (from, to) = (self.base.join(&step.source), ready.join(&step.target));
                    match (step.folder, from.is_dir(), from.is_file()) {
                        (true, true, _) => place_folder(&from, &to, linked)?,
                        (false, _, true) => place_file(&from, &to, linked)?,
                        _ => absent.push(step.source.to_string_lossy().into_owned()),
                    }
                }
                if !absent.is_empty() {
                    absent.dedup();
                    self.notes.push(format!("Tác giả mod ghi thiếu {} thư mục trong file nén: {}.", absent.len(), absent.join(", ")));
                }
            }
        }
        if !files::has_content(ready) {
            return Err(Error::new("Lựa chọn này không có file nào cho game. Hãy chọn ít nhất một phần."));
        }
        // A mod may ship its own copies of these two; the ones written here must be ours.
        for name in ["meta.ini", RECORD] {
            let _ = fs::remove_file(ready.join(name));
        }
        crate::about::keep(&self.work, ready);
        fs::write(ready.join("meta.ini"), ini::new_meta(&self.source.to_string_lossy(), None)).explain("Không ghi được thông tin mod.")?;
        let record = serde_json::to_vec_pretty(&record).explain("Không ghi được thông tin mod.")?;
        fs::write(ready.join(RECORD), record).explain("Không ghi được thông tin mod.")?;
        flush(walkdir::WalkDir::new(ready).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect());
        Ok(())
    }

    /// Removes the unpacked copy.
    pub fn close(self) {
        let _ = fs::remove_dir_all(&self.work);
    }
}

fn file_md5(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut context = md5::Context::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buffer).ok()? {
            0 => return Some(format!("{:x}", context.compute())),
            count => context.consume(&buffer[..count]),
        }
    }
}

/// Clears what an earlier run left half unpacked.
pub fn clear_work(inst: &Instance) {
    let _ = fs::remove_dir_all(inst.own_dir().join("work"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_names_people_recognise() {
        for (file, name) in [
            ("Pathfinder_CRAP_v1.0.7z", "Pathfinder CRAP v1.0"),
            ("Better Guns-123-1-2-1700000000.zip", "Better Guns"),
            ("mod (2).rar", "mod"),
            ("Half-Life HUD.zip", "Half-Life HUD"),
            ("+Guns.zip", "Guns"),
            ("#1 mod..zip", "1 mod"),
            ("---.zip", "Mod mới"),
        ] {
            assert_eq!(name_from(Path::new(file)), name, "{file}");
        }
    }

    #[test]
    fn sees_through_versions() {
        assert_eq!(bare("Anh Em Zone Fixpack v2.2"), bare("anh_em zone Fixpack"));
        assert_eq!(bare("Mod 1.0.3b"), bare("Mod"));
        assert_ne!(bare("Mod A"), bare("Mod B"));
    }
}
