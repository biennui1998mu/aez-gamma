//! From an empty folder to a playable game: the tools, Anomaly, and G.A.M.M.A. on top.
//!
//! Everything comes from where its makers put it and is compared with a fingerprint known before.
//! Each part looks at the disk to see whether it is done, so the same button starts and goes on.
use crate::archive::{free_space, SevenZip};
use crate::error::{Error, Explain, Result};
use crate::gamma::fresh::{free_name, Fresh, HOME, WORK};
use crate::gamma::{self, Browser, Left, Row};
use crate::git::Git;
use crate::ini::Ini;
use crate::instance::Instance;
use crate::job::{quiet, Job, Tone};
use crate::journal::{rename_patiently, write_whole};
use crate::modlist::key;
use crate::razom::sha256_of;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "G.A.M.M.A";
/// What a finished installation takes, with its downloads and room to unpack in.
const NEED_GAMMA: u64 = 132_000_000_000;
const NEED_ANOMALY: u64 = 18_000_000_000;
/// Longer than this and files of some mods could not be opened by the game any more.
const LONGEST: usize = 40;

/// A file from the net with the fingerprint it must have.
#[derive(Debug, Clone)]
pub struct Parcel {
    pub url: String,
    pub sha256: String,
}

/// Where everything comes from. Tests put their own small things here.
#[derive(Debug, Clone)]
pub struct Sources {
    /// Unpacks only 7z, which is enough to get at the real one.
    pub seven_small: Parcel,
    pub seven: Parcel,
    pub git: Parcel,
    pub organizer: Parcel,
    pub anomaly: Parcel,
    pub anomaly_size: u64,
    pub gamma: String,
    pub list: String,
    /// On a player's PC. Tests run in a temporary folder no game should live in, and leave Windows alone.
    pub real: bool,
}

impl Default for Sources {
    fn default() -> Self {
        let parcel = |url: &str, sha256: &str| Parcel { url: url.into(), sha256: sha256.into() };
        Self {
            seven_small: parcel("https://github.com/ip7z/7zip/releases/download/26.06/7zr.exe",
                "e80db2dad715a6c5adabe292d31ed54e11f4e9b99ca349827b50573b175891bc"),
            seven: parcel("https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe",
                "9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec"),
            git: parcel("https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/PortableGit-2.56.1.2-64-bit.7z.exe",
                "61c3b2828a05e801c8b0f70abfd6df3d8af8c25dfd117d96aadb28f6f326f391"),
            // Byte for byte the one in G.A.M.M.A.'s own package.
            organizer: parcel("https://github.com/ModOrganizer2/modorganizer/releases/download/v2.5.2/Mod.Organizer-2.5.2.7z",
                "e6376efd87fd5ddd95aee959405e8f067afa526ea6c2c0c5aa03c5108bf4a815"),
            // The fingerprint is the one the G.A.M.M.A. team publishes.
            anomaly: parcel("https://www.moddb.com/downloads/start/277404", "e564d9110e673eacfa5604b0837f6e6208eae4cd46cd5682326ed59f931527ae"),
            anomaly_size: 9_742_156_148,
            gamma: HOME.into(),
            list: gamma::LIST_ADDRESS.into(),
            real: true,
        }
    }
}

/// What the player chose. Kept until the installation is finished.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Order {
    pub root: PathBuf,
    /// Where Anomaly is, or is going to be.
    pub game: PathBuf,
    /// The player's own copy of the archive, which is only read.
    pub archive: Option<PathBuf>,
    /// The button was pressed once, so there may be something to go on with.
    pub begun: bool,
}

impl Order {
    /// Both folders side by side in `place`.
    pub fn in_folder(place: &Path) -> Self {
        // A whole drive is no folder for a game.
        let place = if place.parent().is_none() { place.join("STALKER") } else { place.to_path_buf() };
        Self { root: place.join("GAMMA"), game: place.join("Anomaly"), archive: None, begun: false }
    }

    pub fn instance(&self) -> Instance {
        Instance { root: self.root.clone(), game_dir: self.game.clone(), profile: PROFILE.into(), steam_app_id: Some("480".into()) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    Here,
    Archive,
    Wanted,
}

/// How far it is, by what lies on the disk.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub root: PathBuf,
    pub game_dir: PathBuf,
    pub archive: Option<PathBuf>,
    pub begun: bool,
    /// Parts of Windows the game needs and does not find.
    pub windows: Vec<WindowsPart>,
    pub tools: bool,
    pub game: Game,
    /// Mods in place, and how many it will be. Not known before the start.
    pub mods: Option<(usize, usize)>,
    pub free: Option<u64>,
    pub need: u64,
    /// Why it cannot be put there.
    pub problem: Option<Error>,
}

pub fn look(order: &Order) -> Look {
    let inst = order.instance();
    let game = if is_anomaly(&order.game) { Game::Here } else if order.archive.is_some() { Game::Archive } else { Game::Wanted };
    let list = fs::read_to_string(order.root.join(WORK).join("mods.txt")).unwrap_or_default();
    let rows = gamma::rows(&list);
    let mods = (!rows.is_empty()).then(|| (rows.iter().filter(|r| inst.mod_dir(&r.folder()).join("meta.ini").is_file()).count(), rows.len()));
    let need = NEED_GAMMA.saturating_sub(used(&order.root)) + if game == Game::Here { 0 } else { NEED_ANOMALY };
    let free = existing(&order.root).and_then(free_space);
    let problem = check_place(&order.root).and_then(|()| if game == Game::Here { Ok(()) } else { check_place(&order.game) })
        .and_then(|()| check_empty(order, game))
        .and_then(|()| match free {
            Some(free) if free < need => Err(Error::new(format!("Ổ {} thiếu {:.0} GB. Dọn bớt, hoặc chọn chỗ khác.", drive_of(&order.root), ((need - free) as f64 / 1e9).ceil()))),
            _ => Ok(()),
        });
    Look {
        root: order.root.clone(), game_dir: order.game.clone(), archive: order.archive.clone(), begun: order.begun,
        windows: missing_in_windows(), tools: has_tools(&inst), game, mods, free, need, problem: problem.err(),
    }
}

fn drive_of(path: &Path) -> String {
    path.to_string_lossy().chars().take(2).collect()
}

/// The nearest folder above that is there already.
fn existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.is_dir())
}

fn used(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

/// Whether the game and mods of this size can live there.
pub fn check_place(folder: &Path) -> Result<()> {
    let text = folder.to_string_lossy();
    let parts: Vec<String> = folder.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let within = |names: &[&str]| parts.iter().any(|p| names.iter().any(|n| p == n || (p.starts_with("onedrive") && *n == "onedrive")));
    let bytes = text.as_bytes();
    if !(bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\") {
        return Err(Error::new("Chọn một thư mục trên ổ cứng trong máy, ví dụ D:\\STALKER."));
    }
    if !text.is_ascii() {
        return Err(Error::new("Game không đọc được đường dẫn có dấu. Chọn thư mục tên không dấu, ví dụ D:\\STALKER."));
    }
    if within(&["users", "windows", "program files", "program files (x86)", "programdata", "onedrive", "$recycle.bin"]) {
        return Err(Error::new("Windows giữ riêng chỗ này nên game hay lỗi. Chọn thư mục khác, ví dụ D:\\STALKER."));
    }
    if text.len() > LONGEST {
        return Err(Error::new("Đường dẫn dài quá, vài mod sẽ không mở được. Chọn chỗ ngắn hơn, ví dụ D:\\STALKER."));
    }
    if !is_fixed(&text[..3]) {
        return Err(Error::new("Cần ổ cứng trong máy, không dùng ổ USB hay ổ mạng."));
    }
    Ok(())
}

/// Neither folder may hold something else that this would be poured over.
pub fn check_empty(order: &Order, game: Game) -> Result<()> {
    let holds = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().any(|e| e.file_name() != ".aez");
    if game != Game::Here && holds(&order.game) && !order.game.join(".aez").join(MOVING).exists() {
        return Err(Error::new(format!("{} đã có thứ khác nhưng không đủ Anomaly. Chọn chỗ khác, hoặc dọn thư mục đó.", order.game.display())));
    }
    if order.root.join("ModOrganizer.exe").is_file() && !is_unfinished(&order.root) {
        return Err(Error::new(format!("{} đã có GAMMA cài xong. Về Bắt đầu, bấm Đã có GAMMA để dùng luôn, hoặc chọn chỗ khác.", order.root.display())));
    }
    if holds(&order.root) && !is_unfinished(&order.root) {
        return Err(Error::new(format!("{} đã có thứ khác. Chọn chỗ khác, hoặc dọn thư mục đó.", order.root.display())));
    }
    Ok(())
}

#[cfg(windows)]
fn is_fixed(drive: &str) -> bool {
    const DRIVE_FIXED: u32 = 3;
    let wide: Vec<u16> = drive.encode_utf16().chain([0]).collect();
    // SAFETY: a text that ends with a zero and lives through the call.
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide.as_ptr()) == DRIVE_FIXED }
}
#[cfg(not(windows))]
fn is_fixed(_drive: &str) -> bool {
    true
}

/// The drive in this PC with the most room.
pub fn best_place() -> PathBuf {
    let drives = ('C'..='Z').map(|d| format!("{d}:\\")).filter(|d| is_fixed(d));
    let best = drives.max_by_key(|d| free_space(Path::new(d)).unwrap_or(0));
    PathBuf::from(best.unwrap_or_else(|| "C:\\".into())).join("STALKER")
}

/// A copy of the archive the player downloaded before, where such files usually land.
pub fn find_archive(folders: &[PathBuf], sources: &Sources) -> Option<PathBuf> {
    folders.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten())
        .find(|e| e.file_name().to_string_lossy().starts_with("Anomaly-1.5.3-Full") && e.metadata().is_ok_and(|m| m.is_file() && m.len() == sources.anomaly_size))
        .map(|e| e.path())
}

/// Whether a file can be Anomaly's archive at all. The fingerprint is taken later, it takes a while.
pub fn check_archive(file: &Path, sources: &Sources) -> Result<()> {
    match fs::metadata(file) {
        Ok(meta) if meta.is_file() && meta.len() == sources.anomaly_size => Ok(()),
        Ok(meta) if meta.is_file() => Err(Error::new("File này không phải Anomaly-1.5.3-Full.2.7z, hoặc tải chưa xong. Đúng thì nó nặng 9,74 GB.")),
        _ => Err(Error::new("Không mở được file này.")),
    }
}

pub fn is_anomaly(dir: &Path) -> bool {
    has_anomaly(dir) && !dir.join(".aez").join(MOVING).exists()
}
fn has_anomaly(dir: &Path) -> bool {
    ["AnomalyLauncher.exe", "fsgame.ltx"].iter().all(|f| dir.join(f).is_file()) && ["bin", "db"].iter().all(|d| dir.join(d).is_dir())
}

/// Whether a folder of Mod Organizer is there but G.A.M.M.A. was never installed into it, as after
/// unpacking the package of the G.A.M.M.A. team, or after this app was stopped on the way.
pub fn is_unfinished(root: &Path) -> bool {
    if root.join(WORK).is_dir() {
        return true;
    }
    if !root.join("ModOrganizer.exe").is_file() || !root.join(".Grok's Modpack Installer").is_dir() {
        return false;
    }
    let list = fs::read(root.join(".Grok's Modpack Installer/mods.txt")).unwrap_or_default();
    let rows = gamma::rows(&String::from_utf8_lossy(&list));
    // The numbers move when a line is added to the list, so they do not count.
    let bare = |name: &str| key(gamma::unnumbered(name));
    let mods: HashSet<String> = fs::read_dir(root.join("mods")).into_iter().flatten().flatten().map(|e| bare(&e.file_name().to_string_lossy())).collect();
    if rows.is_empty() {
        return mods.len() < 50;
    }
    rows.iter().filter(|r| mods.contains(&bare(&r.folder()))).count() * 2 < rows.len()
}

/// The order for such a folder: the game it names, else one beside it.
pub fn order_for(root: &Path) -> Order {
    let ini = fs::read(root.join("ModOrganizer.ini")).unwrap_or_default();
    let named = Ini::parse(&String::from_utf8_lossy(&ini)).text("general/gamepath").map(PathBuf::from).filter(|p| is_anomaly(p));
    let game = named.unwrap_or_else(|| root.parent().unwrap_or(root).join("Anomaly"));
    Order { root: root.to_path_buf(), game, archive: None, begun: root.join(WORK).is_dir() }
}

// ------------------------------------------------------------------ doing it

pub fn run(order: &Order, sources: &Sources, browser: Browser, job: &Job) -> Result<Vec<Left>> {
    let inst = order.instance();
    if let Some(problem) = look(order).problem.filter(|_| sources.real) {
        return Err(problem);
    }
    inst.check_can_change()?;
    fs::create_dir_all(order.root.join(WORK)).explain("Không tạo được thư mục GAMMA.")?;
    tools(&inst, sources, job)?;
    if sources.real {
        for part in missing_in_windows() {
            // The game is hours away and this may be put right until then.
            if let Err(e) = part.install(&std::env::temp_dir().join("anh-em-zone-cai"), &inst, job) {
                job.check()?;
                job.log(Tone::Bad, format!("{e} Cài tiếp phần khác, cuối cùng app nhắc lại."));
            }
        }
    }
    let fresh = Fresh::begin(&inst, &sources.gamma, &sources.list, job)?;
    if is_anomaly(&order.game) {
        check_original(order, job)?;
        let strangers = fresh.strangers();
        if !strangers.is_empty() {
            return Err(Error::with(
                format!("Anomaly ở {} có {} file mod riêng, trộn với GAMMA sẽ lỗi. App chưa đụng gì vào đó. Ở hàng Anomaly, bấm Tải bản sạch.", order.game.display(), strangers.len()),
                strangers.iter().take(20).cloned().collect::<Vec<_>>().join("\n"),
            ));
        }
    } else {
        anomaly(order, sources, browser, job)?;
    }
    fresh.sources(job)?;
    let left = fresh.mods(browser, job)?;
    organizer_settings(order)?;
    fresh.finish(&left, job)?;
    let word = if left.is_empty() { "Đã cài xong.".to_string() } else { format!("Đã cài xong, còn {} mod chưa tải được.", left.len()) };
    job.log(if left.is_empty() { Tone::Good } else { Tone::Bad }, word);
    Ok(left)
}

const FETCHED: &str = "tai";

/// Downloads a parcel into `to`, unless it lies there already, and proves it is the right one.
fn bring(parcel: &Parcel, to: &Path, job: &Job) -> Result<PathBuf> {
    let file = to.join(parcel.url.rsplit('/').next().unwrap_or("file"));
    if !file.is_file() {
        crate::web::download(&parcel.url, &file, job)?;
    }
    prove(&file, &parcel.sha256, true, job)?;
    Ok(file)
}

/// `ours`: a wrong file came from the net and goes, so the next try starts anew.
fn prove(file: &Path, sha256: &str, ours: bool, job: &Job) -> Result<()> {
    if sha256_of(file, job)? == sha256 {
        return Ok(());
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if ours {
        let _ = fs::remove_file(file);
        return Err(Error::new(format!("{name} tải về không đúng bản gốc nên app đã bỏ. Hãy bấm lại.")));
    }
    Err(Error::new(format!("{name} không đúng bản gốc, có thể tải hỏng hoặc đã bị sửa. Ở hàng Anomaly, bấm Tải bản sạch.")))
}

fn has_tools(inst: &Instance) -> bool {
    SevenZip::find(inst).is_ok() && Git::find(inst).is_ok_and(|g| g.is_recent()) && inst.root.join("ModOrganizer.exe").is_file()
}

fn tools(inst: &Instance, sources: &Sources, job: &Job) -> Result<()> {
    if has_tools(inst) {
        return Ok(());
    }
    let work = inst.root.join(WORK);
    let (resources, fetched, side) = (inst.installer_dir().join("resources"), work.join("cong-cu"), work.join("tools"));
    let anew = || { let _ = fs::remove_dir_all(&side); };
    let unpack = |seven: &SevenZip, archive: &Path| -> Result<()> {
        anew();
        job.log(Tone::Command, format!("7z x {}", archive.file_name().unwrap_or_default().to_string_lossy()));
        seven.unpack(archive, &seven.list(archive)?, &side, job.stop, &|_| {})
    };
    job.step("Tải công cụ", 0, 3);
    if SevenZip::find(inst).is_err() {
        let small = SevenZip::at(&bring(&sources.seven_small, &fetched, job)?);
        unpack(&small, &bring(&sources.seven, &fetched, job)?)?;
        pour(&side, &resources.join("7zip"), "7z.exe")?;
    }
    let seven = SevenZip::find(inst)?;
    job.step("Tải công cụ", 1, 3);
    if !Git::find(inst).is_ok_and(|g| g.is_recent()) {
        unpack(&seven, &bring(&sources.git, &fetched, job)?)?;
        // `cmd` is where the program is looked for, so it comes last.
        pour(&side, &resources, "cmd")?;
        if !Git::find(inst)?.is_recent() {
            return Err(Error::new("Git vừa tải không chạy được. Phần mềm diệt virus có thể đã chặn; hãy cho phép thư mục này rồi bấm lại."));
        }
    }
    job.step("Tải công cụ", 2, 3);
    if !inst.root.join("ModOrganizer.exe").is_file() {
        unpack(&seven, &bring(&sources.organizer, &fetched, job)?)?;
        pour(&side, &inst.root, "ModOrganizer.exe")?;
    }
    anew();
    let _ = fs::remove_dir_all(&fetched);
    Ok(())
}

/// Moves what lies in `from` into `to`, `last` at the end: when that is there, all of it is.
fn pour(from: &Path, to: &Path, last: &str) -> Result<()> {
    fs::create_dir_all(to).explain("Không tạo được thư mục.")?;
    let mut names: Vec<_> = fs::read_dir(from).explain("Không đọc được thư mục vừa giải nén.")?.flatten().map(|e| e.file_name()).collect();
    names.sort_by_key(|n| n.eq_ignore_ascii_case(last));
    for name in names {
        let place = to.join(&name);
        // Left behind by a try that was cut off, or brought by an older package.
        let _ = if place.is_dir() { fs::remove_dir_all(&place) } else { fs::remove_file(&place) };
        rename_patiently(&from.join(&name), &place).explain("Không đặt được file vào chỗ. Phần mềm diệt virus có thể đang giữ file.")?;
    }
    Ok(())
}

/// Beside `.aez/goc`: the archive is unpacked in full and only has to move up.
const UNPACKED: &str = "goc-du";
/// From the first file in the game folder until all of them have proved to be there.
const MOVING: &str = "goc-dang-dat";

fn anomaly(order: &Order, sources: &Sources, browser: Browser, job: &Job) -> Result<()> {
    let own = order.game.join(".aez");
    let (side, whole, moving) = (own.join("goc"), own.join(UNPACKED), own.join(MOVING));
    let fetched = order.root.join(WORK).join(FETCHED);
    let sorry = "Không ghi được vào thư mục game.";
    if !whole.exists() {
        let (file, ours) = match &order.archive {
            Some(file) => (file.clone(), false),
            None => (fetch_anomaly(&fetched, sources, browser, job)?, true),
        };
        job.step("Kiểm file Anomaly", 0, 0);
        prove(&file, &sources.anomaly.sha256, ours, job)?;
        job.log(Tone::Output, "Anomaly: đúng mã sha256 của bản gốc");
        let seven = SevenZip::find(&order.instance())?;
        job.log(Tone::Command, format!("7z x {}", file.file_name().unwrap_or_default().to_string_lossy()));
        let _ = fs::remove_dir_all(&side);
        let items = seven.list(&file)?;
        crate::package::check_room(existing(&order.game).unwrap_or(&order.game), items.iter().map(|i| i.size).sum())?;
        seven.unpack(&file, &items, &side, job.stop, &|percent| job.step("Giải nén Anomaly", u64::from(percent), 100))?;
        // The mark must not reach the disk before the files it speaks for.
        crate::package::flush(walkdir::WalkDir::new(&side).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect());
        fs::write(&moving, "").and_then(|()| fs::write(&whole, "")).explain(sorry)?;
    }
    if side.is_dir() {
        let mut names: Vec<_> = fs::read_dir(&side).explain("Không đọc được thư mục vừa giải nén.")?.flatten().map(|e| e.file_name()).collect();
        names.sort_by_key(|n| n.eq_ignore_ascii_case("AnomalyLauncher.exe"));
        for name in names {
            let place = order.game.join(&name);
            if place.exists() {
                // Of an earlier try that lost a file on the way. Saves live in one of these folders.
                let keep = order.game.join(".aez/trash/goc");
                fs::create_dir_all(&keep).explain(sorry)?;
                rename_patiently(&place, &free_name(&keep.join(&name))).explain(sorry)?;
            }
            rename_patiently(&side.join(&name), &place).explain("Không đặt được file vào thư mục game. Phần mềm diệt virus có thể đang giữ file.")?;
        }
        let _ = fs::remove_dir_all(&side);
    }
    // Another try has to unpack again.
    fs::remove_file(&whole).explain(sorry)?;
    if !has_anomaly(&order.game) {
        return Err(Error::new("Giải nén xong mà thiếu file của Anomaly. Phần mềm diệt virus có thể đã xóa; hãy cho phép thư mục này rồi bấm lại."));
    }
    fs::remove_file(&moving).explain(sorry)?;
    let _ = fs::remove_dir_all(&fetched);
    Ok(())
}

fn fetch_anomaly(fetched: &Path, sources: &Sources, browser: Browser, job: &Job) -> Result<PathBuf> {
    let file = fetched.join("Anomaly-1.5.3-Full.2.7z");
    if file.is_file() {
        return Ok(file);
    }
    job.step("Tải Anomaly", 0, 0);
    let landing = fetched.join("dang-tai");
    let _ = fs::remove_dir_all(&landing);
    fs::create_dir_all(&landing).explain("Không tạo được thư mục tải.")?;
    let landed = browser(&Row::page(&sources.anomaly.url, "Anomaly 1.5.3", sources.anomaly_size), &landing)?;
    rename_patiently(&landed, &file).explain("Không lưu được file vừa tải.")?;
    let _ = fs::remove_dir_all(&landing);
    Ok(file)
}

/// Compares the large files of a copy the player already has with the list its makers put in.
fn check_original(order: &Order, job: &Job) -> Result<()> {
    use rayon::prelude::*;
    let known = order.root.join(WORK).join("anomaly.txt");
    let name = order.game.to_string_lossy().into_owned();
    if fs::read_to_string(&known).is_ok_and(|t| t == name) {
        return Ok(());
    }
    job.step("Kiểm Anomaly đang có", 0, 0);
    let sums = fs::read_to_string(order.game.join("tools/checksums.md5")).unwrap_or_default();
    let sums: Vec<(&str, &str)> = sums.lines().filter_map(|l| l.trim().split_once(" *")).filter(|(_, f)| f.starts_with("db\\")).collect();
    let wrong: Vec<&str> = sums.par_iter().filter(|(md5, file)| gamma::md5_of(&order.game.join(file), job).ok().as_deref() != Some(*md5)).map(|(_, f)| *f).collect();
    job.check()?;
    if sums.is_empty() || !wrong.is_empty() {
        return Err(Error::with(
            format!("Anomaly ở {} không phải bản 1.5.3 gốc, hoặc thiếu file. App chưa đụng gì vào đó. Ở hàng Anomaly, bấm Tải bản sạch.", order.game.display()),
            wrong.join("\n"),
        ));
    }
    write_whole(&known, name.as_bytes()).explain("Không ghi được vào thư mục GAMMA.")
}

/// What Mod Organizer asks at its first start, answered. It stays usable beside this app.
fn organizer_settings(order: &Order) -> Result<()> {
    let sorry = "Không ghi được vào thư mục GAMMA.";
    let path = order.root.join("ModOrganizer.ini");
    if let Ok(old) = fs::read(&path) {
        let named = Ini::parse(&String::from_utf8_lossy(&old)).text("general/gamepath");
        let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
        if named.is_some_and(|n| norm(&n) == norm(&order.game.to_string_lossy())) {
            return Ok(());
        }
        write_whole(&path.with_extension("ini.truoc-aez"), &old).explain(sorry)?;
    }
    let game = order.game.to_string_lossy();
    let (escaped, slashed) = (game.replace('\\', "\\\\"), game.replace('\\', "/"));
    let mut text = format!("[General]\r\ngameName=STALKER Anomaly\r\ngamePath=@ByteArray({escaped})\r\nselected_profile=@ByteArray({PROFILE})\r\nversion=2.5.2\r\nfirst_start=false\r\n\r\n[customExecutables]\r\n");
    let programs = [("Anomaly Launcher", "AnomalyLauncher.exe", ""), ("Anomaly (DX11-AVX)", "bin/AnomalyDX11AVX.exe", "\\\\bin"),
        ("Anomaly (DX11)", "bin/AnomalyDX11.exe", "\\\\bin"), ("Anomaly (DX9-AVX)", "bin/AnomalyDX9AVX.exe", "\\\\bin"), ("Anomaly (DX8-AVX)", "bin/AnomalyDX8AVX.exe", "\\\\bin")];
    text += &format!("size={}\r\n", programs.len());
    for (i, (title, exe, below)) in programs.iter().enumerate() {
        let n = i + 1;
        text += &format!("{n}\\arguments=\r\n{n}\\binary={slashed}/{exe}\r\n{n}\\hide=false\r\n{n}\\ownicon=true\r\n{n}\\steamAppID=480\r\n{n}\\title={title}\r\n{n}\\toolbar=false\r\n{n}\\workingDirectory={escaped}{below}\r\n");
    }
    for dir in ["overwrite", "downloads"] {
        fs::create_dir_all(order.root.join(dir)).explain(sorry)?;
    }
    let profile = order.root.join("profiles").join(PROFILE).join("settings.ini");
    fs::create_dir_all(profile.parent().expect("has a parent")).explain(sorry)?;
    if !profile.is_file() {
        write_whole(&profile, b"[General]\r\nLocalSaves=false\r\nLocalSettings=true\r\nAutomaticArchiveInvalidation=false\r\n").explain(sorry)?;
    }
    write_whole(&order.root.join("portable.txt"), b"").explain(sorry)?;
    write_whole(&path, text.as_bytes()).explain(sorry)
}

// ------------------------------------------------------------------ parts of Windows

/// Parts the game needs that Windows does not bring. Both come from Microsoft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowsPart {
    VisualC,
    DirectX,
}

pub fn missing_in_windows() -> Vec<WindowsPart> {
    let Some(system) = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32")) else { return Vec::new() };
    let lacks = |names: &[&str]| names.iter().any(|n| !system.join(n).is_file());
    let mut parts = Vec::new();
    if lacks(&["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "concrt140.dll"]) {
        parts.push(WindowsPart::VisualC);
    }
    if lacks(&["d3dx9_43.dll", "d3dx11_43.dll", "D3DCompiler_43.dll"]) {
        parts.push(WindowsPart::DirectX);
    }
    parts
}

impl WindowsPart {
    pub fn name(self) -> &'static str {
        match self {
            Self::VisualC => "Visual C++",
            Self::DirectX => "DirectX",
        }
    }

    /// Runs Microsoft's own installer. Windows asks the player whether it may.
    pub fn install(self, work: &Path, inst: &Instance, job: &Job) -> Result<()> {
        job.step(&format!("Cài {} của Microsoft", self.name()), 0, 0);
        let file = match self {
            Self::VisualC => work.join("vc_redist.x64.exe"),
            Self::DirectX => work.join("directx_Jun2010_redist.exe"),
        };
        let url = match self {
            Self::VisualC => "https://aka.ms/vs/17/release/vc_redist.x64.exe",
            Self::DirectX => "https://download.microsoft.com/download/8/4/A/84A35BF1-DAFE-4AE8-82AF-AD2AE20B6B14/directx_Jun2010_redist.exe",
        };
        if !file.is_file() {
            crate::web::download(url, &file, job)?;
        }
        // Microsoft changes these files without a word, so its signature is the thing to go by.
        from_microsoft(&file)?;
        let (program, arguments) = match self {
            Self::VisualC => (file, "/install /passive /norestart"),
            Self::DirectX => {
                let seven = SevenZip::find(inst)?;
                let side = work.join("directx");
                let _ = fs::remove_dir_all(&side);
                seven.unpack(&file, &seven.list(&file)?, &side, job.stop, &|_| {})?;
                let program = side.join("DXSETUP.exe");
                from_microsoft(&program)?;
                (program, "/silent")
            }
        };
        job.log(Tone::Command, format!("{} {arguments}", program.file_name().unwrap_or_default().to_string_lossy()));
        job.say("Windows hỏi có cho phép không thì chọn Có.");
        let mut command = powershell("$p = Start-Process -FilePath $env:AEZ_FILE -ArgumentList $env:AEZ_ARGS -Verb RunAs -Wait -PassThru; exit $p.ExitCode");
        command.env("AEZ_FILE", &program).env("AEZ_ARGS", arguments);
        let out = job.run(&mut command, None, None)?;
        if missing_in_windows().contains(&self) {
            return Err(Error::with(format!("Chưa cài được {} của Microsoft.", self.name()), format!("mã {:?} {}", out.code, out.said)));
        }
        Ok(())
    }
}

fn powershell(script: &str) -> Command {
    let own = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).filter(|p| p.is_file());
    let mut command = Command::new(own.unwrap_or_else(|| "powershell".into()));
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    // Modules of a newer PowerShell this app was started from do not load in this one.
    command.env_remove("PSModulePath");
    command
}

fn from_microsoft(file: &Path) -> Result<()> {
    let mut command = powershell("$s = Get-AuthenticodeSignature -LiteralPath $env:AEZ_FILE; \"$($s.Status)|$($s.SignerCertificate.Subject)\"");
    let out = quiet(&mut command).env("AEZ_FILE", file).output().explain("Không kiểm được chữ ký của file.")?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if said.starts_with("Valid|") && said.contains("O=Microsoft Corporation,") {
        return Ok(());
    }
    let _ = fs::remove_file(file);
    Err(Error::with("File tải về không có chữ ký của Microsoft nên app đã bỏ.", said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_where_a_game_can_live() {
        let bad = |p: &str| check_place(Path::new(p)).err().map(|e| e.message);
        for place in [r"C:\Users\An\Desktop\GAMMA", r"C:\Program Files\GAMMA", r"C:\OneDrive - Cty\GAMMA", r"C:\windows\x"] {
            assert!(bad(place).unwrap().contains("giữ riêng"), "{place}");
        }
        assert!(bad(r"C:\Trò chơi\GAMMA").unwrap().contains("có dấu"));
        assert!(bad(r"\\nas\games\GAMMA").unwrap().contains("ổ cứng trong máy"));
        assert!(bad(r"C:\").is_some() && bad("GAMMA").is_some());
        assert!(bad(r"C:\a folder with quite a long name indeed\GAMMA").unwrap().contains("dài quá"));
        assert_eq!(bad(r"C:\STALKER\GAMMA"), None);
        assert_eq!(Order::in_folder(Path::new("D:\\")).root, Path::new(r"D:\STALKER\GAMMA"));
        assert_eq!(Order::in_folder(Path::new(r"D:\Games")).game, Path::new(r"D:\Games\Anomaly"));
    }

    #[test]
    #[cfg(windows)]
    fn takes_only_files_signed_by_microsoft() {
        let own = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let tmp = tempfile::tempdir().unwrap();
        let (good, bad) = (tmp.path().join("good.exe"), tmp.path().join("bad.exe"));
        fs::write(&bad, "MZ").unwrap();
        assert!(from_microsoft(&bad).is_err() && !bad.exists());
        // Signed inside the file, unlike most of Windows.
        if let Some(edge) = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"].iter().map(Path::new).find(|p| p.is_file()) {
            fs::copy(edge, &good).unwrap();
            from_microsoft(&good).unwrap();
        }
        assert!(own.is_file());
    }
}
