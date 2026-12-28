//! The programs of xrRazom, the co-op engine.
//!
//! They are never taken from somebody's folder on GitHub: whoever can write there could put any
//! program on everybody's PC. A list only names the release, and the files come from the author's
//! own page, checked against the fingerprint GitHub publishes for them.
use crate::archive::{safe_path, SevenZip};
use crate::error::{Error, Explain, Result};
use crate::hash::Wanted;
use crate::instance::Instance;
use crate::job::{Job, Tone};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::journal::Move;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PROJECT: &str = "Riabkov/xray-monolith-xrRazom";
/// The part of an archive that belongs in the game folder; the rest is a mod.
const GAME_PART: &str = "Anomaly/";
const APP_ID: &str = "bin/steam_appid.txt";
/// Comes with every release of xrRazom and with nothing else.
const SIGN: &str = "bin/GameNetworkingSockets.dll";
/// The table at the end of the archive takes 47 KB; this leaves room to grow.
const TABLE: u64 = 400_000;

/// Which release is in use, as written in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Razom {
    pub tag: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    /// What Steam takes the game for. Players only find each other under the same number.
    #[serde(default)]
    pub app_id: Option<String>,
}

impl Razom {
    pub fn version(&self) -> &str {
        self.tag.trim_start_matches('v')
    }
}

/// A file of a release, by its path in the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Piece {
    pub(crate) path: String,
    pub(crate) crc: u32,
    size: u64,
}

/// What is needed for the same release as in somebody's list.
pub struct Change {
    pub razom: Razom,
    pub files: usize,
    /// None when only a small text or nothing from the archive is needed.
    pub download: u64,
    put: Vec<Piece>,
    /// Files of the release that was here before, which the new one does not have.
    drop: Vec<String>,
    /// The release that is here now, if it is one.
    pub old: Option<String>,
    app_id: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    None,
    Release(Razom),
    /// Its programs are here, but as in no release: a version somebody built or changed.
    Other,
}

pub struct Shop {
    api: String,
    files: String,
    dir: PathBuf,
    /// The author's page, asked once.
    page: OnceLock<Vec<Release>>,
}

/// A release worth going to.
pub struct Newer {
    pub razom: Razom,
    /// The day it came out, as `2026-12-26`.
    pub day: String,
    /// Not sure: what is here is gone from the page, and nobody wrote down how old it was.
    pub sure: bool,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    /// A build for trying out. It only joins the very same build.
    #[serde(default)]
    prerelease: bool,
    /// As GitHub writes times, which sort as text.
    #[serde(default)]
    published_at: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Release {
    /// The small archive has everything the game needs; the large one only adds languages.
    fn razom(&self) -> Option<Razom> {
        let asset = self.assets.iter().find(|a| a.name.ends_with("-Slim.zip"))?;
        let sha256 = asset.digest.as_deref()?.strip_prefix("sha256:")?.to_lowercase();
        let fine = plain_name(&self.tag_name) && plain_name(&asset.name) && sha256.len() == 64;
        fine.then(|| Razom { tag: self.tag_name.clone(), file: asset.name.clone(), sha256, size: asset.size, app_id: None })
    }
}

/// The files in a zip, read from the table at its end.
fn table(tail: &[u8], size: u64) -> Option<Vec<Piece>> {
    let u16_at = |at: usize| Some(u64::from(u16::from_le_bytes(tail.get(at..at + 2)?.try_into().ok()?)));
    let u32_at = |at: usize| Some(u32::from_le_bytes(tail.get(at..at + 4)?.try_into().ok()?));
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (count, start) = (u16_at(end + 10)?, u64::from(u32_at(end + 16)?));
    let mut at = usize::try_from(start.checked_sub(size - tail.len() as u64)?).ok()?;
    let mut found = Vec::new();
    for _ in 0..count {
        if tail.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (crc, size) = (u32_at(at + 16)?, u64::from(u32_at(at + 24)?));
        let (name, extra, note) = (u16_at(at + 28)? as usize, u16_at(at + 30)? as usize, u16_at(at + 32)? as usize);
        let path = String::from_utf8_lossy(tail.get(at + 46..at + 46 + name)?).replace('\\', "/");
        found.push(Piece { path, crc, size });
        at += 46 + name + extra + note;
    }
    Some(found)
}

pub(crate) fn crc_of(path: &Path) -> Option<u32> {
    let mut file = fs::File::open(path).ok()?;
    let mut crc = crc32fast::Hasher::new();
    let mut buffer = vec![0u8; 1 << 18];
    loop {
        match file.read(&mut buffer).ok()? {
            0 => return Some(crc.finalize()),
            count => crc.update(&buffer[..count]),
        }
    }
}

pub(crate) fn is_here(game: &Path, piece: &Piece) -> bool {
    let path = game.join(&piece.path);
    fs::metadata(&path).is_ok_and(|m| m.len() == piece.size) && crc_of(&path) == Some(piece.crc)
}

fn is_program(piece: &Piece) -> bool {
    let path = piece.path.to_lowercase();
    path.starts_with("bin/") && (path.ends_with(".exe") || path.ends_with(".dll"))
}

/// The number in the file only counts when the app does not start the game under another one.
fn app_id(game: &Path, steam: Option<&str>) -> Option<String> {
    steam.map(str::to_string).or_else(|| app_id_in_file(game))
}
fn app_id_in_file(game: &Path) -> Option<String> {
    let text = fs::read_to_string(game.join(APP_ID)).ok()?.trim().to_string();
    good_app_id(&text).then_some(text)
}
fn good_app_id(text: &str) -> bool {
    (1..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// Changes whenever a program of the game does, without reading any of them.
fn state(game: &Path) -> String {
    let mut lines: Vec<String> = fs::read_dir(game.join("bin")).into_iter().flatten().flatten()
        .filter(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.ends_with(".exe") || n.ends_with(".dll") })
        .filter_map(|e| Wanted::new(e.path())).map(|w| w.print()).collect();
    lines.sort_unstable();
    crate::hash::of_bytes(lines.concat().as_bytes())
}

impl Shop {
    pub fn open(inst: &Instance) -> Self {
        Self {
            api: format!("https://api.github.com/repos/{PROJECT}"),
            files: format!("https://github.com/{PROJECT}/releases/download"),
            dir: inst.own_dir().join("sync/xrrazom"),
            page: OnceLock::new(),
        }
    }
    /// Another place with releases, for tests.
    pub fn at(mut self, address: &str) -> Self {
        self.api = address.to_string();
        self.files = format!("{address}/files");
        self
    }

    fn address(&self, razom: &Razom) -> String {
        format!("{}/{}/{}", self.files, razom.tag, razom.file)
    }

    fn page(&self) -> Result<&[Release]> {
        if self.page.get().is_none() {
            let text = crate::web::get(&format!("{}/releases?per_page=50", self.api), None)?;
            let _ = self.page.set(serde_json::from_str(&text).explain("Trang của xrRazom trả lời không đọc được.")?);
        }
        Ok(self.page.get().map(Vec::as_slice).unwrap_or_default())
    }

    /// The newest release for everybody, when it is newer than the one here, and its day.
    /// Days are compared and not names: builds for trying out have names without an order.
    pub fn newer(&self, here: &Found) -> Result<Option<Newer>> {
        let mut sure = true;
        let page = self.page()?;
        let remembered = |r: &Razom| self.remembered().filter(|(_, known, day)| known.sha256 == r.sha256 && !day.is_empty()).map(|(.., day)| day);
        let day = |r: &Release| r.published_at.get(..10).unwrap_or_default().to_string();
        let newest = page.iter().filter(|r| !r.prerelease).filter_map(|r| Some((r, r.razom()?))).max_by(|a, b| a.0.published_at.cmp(&b.0.published_at));
        let Some((release, razom)) = newest else { return Ok(None) };
        if let Found::Release(here) = here {
            if here.sha256 == razom.sha256 {
                return Ok(None);
            }
            match page.iter().find(|r| r.razom().is_some_and(|r| r.sha256 == here.sha256)) {
                Some(mine) if mine.published_at >= release.published_at => return Ok(None),
                Some(_) => {}
                // The author has taken it down. It may have been a newer build for trying out.
                None => match remembered(here) {
                    Some(mine) if mine > release.published_at => return Ok(None),
                    Some(_) => {}
                    None => sure = false,
                },
            }
        }
        Ok(Some(Newer { day: day(release), razom, sure }))
    }

    /// Every file in the archive of a release. `None`: packed in a way this app does not know.
    pub(crate) fn all_pieces(&self, razom: &Razom) -> Result<Option<Vec<Piece>>> {
        let kept = self.dir.join(format!("{}-all.json", razom.sha256));
        if let Some(pieces) = fs::read(&kept).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
            return Ok(Some(pieces));
        }
        let tail = crate::web::end_of(&self.address(razom), razom.size, TABLE)?;
        let Some(all) = table(&tail, razom.size) else { return Ok(None) };
        let _ = fs::create_dir_all(&self.dir);
        let _ = fs::write(kept, serde_json::to_vec(&all).unwrap_or_default());
        Ok(Some(all))
    }

    /// What a release puts into the game folder.
    fn pieces(&self, razom: &Razom) -> Result<Option<Vec<Piece>>> {
        let Some(all) = self.all_pieces(razom)? else { return Ok(None) };
        let mut pieces = Vec::new();
        for piece in all {
            let Some(path) = piece.path.strip_prefix(GAME_PART).filter(|p| !p.is_empty() && !p.ends_with('/')) else { continue };
            let exact = safe_path(path).is_some_and(|p| p.to_string_lossy().replace('\\', "/") == path);
            let lower = path.to_lowercase();
            if !exact || !(lower.starts_with("bin/") || lower.starts_with("gamedata/") || lower.starts_with("db/")) {
                return Ok(None);
            }
            pieces.push(Piece { path: path.to_string(), ..piece });
        }
        Ok(pieces.iter().any(is_program).then_some(pieces))
    }

    /// The release found here last, if no program has changed since. Asks nobody.
    pub fn known(&self, game: &Path) -> Option<Razom> {
        self.remembered().filter(|(then, ..)| *then == state(game)).map(|(_, razom, _)| razom)
    }
    /// The state of the game folder, the release found in it, and when that came out, if the page said so.
    fn remembered(&self) -> Option<(String, Razom, String)> {
        let bytes = fs::read(self.dir.join("here.json")).ok()?;
        // Version 0.3.0 did not write down the day.
        serde_json::from_slice(&bytes).ok().or_else(|| serde_json::from_slice(&bytes).ok().map(|(state, razom)| (state, razom, String::new())))
    }
    fn remember(&self, game: &Path, razom: &Razom) {
        let on_page = self.page.get().and_then(|page| page.iter().find(|r| r.razom().is_some_and(|r| r.sha256 == razom.sha256)));
        let before = || self.remembered().filter(|(_, r, _)| r.sha256 == razom.sha256).map(|(.., day)| day);
        let day = on_page.map(|r| r.published_at.clone()).or_else(before).unwrap_or_default();
        let _ = fs::create_dir_all(&self.dir);
        let _ = fs::write(self.dir.join("here.json"), serde_json::to_vec(&(state(game), Razom { app_id: None, ..razom.clone() }, day)).unwrap_or_default());
    }

    /// Which release this PC plays with. `steam` is the number the app starts the game under.
    pub fn here(&self, game: &Path, steam: Option<&str>, job: &Job) -> Result<Found> {
        if !game.join(SIGN).is_file() {
            return Ok(Found::None);
        }
        let with_id = |razom: Razom| Found::Release(Razom { app_id: app_id(game, steam), ..razom });
        if let Some(razom) = self.known(game) {
            return Ok(with_id(razom));
        }
        job.step("Xem bản xrRazom", 0, 0);
        for razom in self.page()?.iter().filter_map(Release::razom) {
            job.check()?;
            // An old release packed another way is not the one here. Without an answer nothing is said.
            let Some(pieces) = self.pieces(&razom)? else { continue };
            let programs: Vec<&Piece> = pieces.iter().filter(|p| is_program(p)).collect();
            let sizes = programs.iter().all(|p| fs::metadata(game.join(&p.path)).is_ok_and(|m| m.len() == p.size));
            if sizes && programs.par_iter().all(|p| is_here(game, p)) {
                self.remember(game, &razom);
                return Ok(with_id(razom));
            }
        }
        Ok(Found::Other)
    }

    /// What it takes to have the release of a list here, or `None` when it is here. `laid` are the
    /// files G.A.M.M.A. puts into the game folder itself, by path in lower case, if that is known.
    pub fn change(&self, wanted: &Razom, game: &Path, steam: Option<&str>, laid: impl FnOnce() -> Option<HashSet<String>>, job: &Job) -> Result<Option<Change>> {
        let refuse = || Error::new("List ghi bản xrRazom không hợp lệ, nên app không tải.");
        if !plain_name(&wanted.tag) || !plain_name(&wanted.file) || wanted.app_id.as_deref().is_some_and(|id| !good_app_id(id)) {
            return Err(refuse());
        }
        job.step("Xem bản xrRazom", 0, 0);
        let release = crate::web::get(&format!("{}/releases/tags/{}", self.api, wanted.tag), None).map_err(|e| {
            if e.detail.contains("404") { Error::with(format!("tác giả đã gỡ bản {} khỏi trang của họ.", wanted.version()), e.detail) } else { e }
        })?;
        let release: Release = serde_json::from_str(&release).explain("Trang của xrRazom trả lời không đọc được.")?;
        // The author's page has the last word on what the file is, not the list.
        let razom = release.razom().filter(|r| r.tag == wanted.tag && r.file == wanted.file && r.sha256 == wanted.sha256).ok_or_else(refuse)?;
        let razom = Razom { app_id: wanted.app_id.clone(), ..razom };
        let pieces = self.pieces(&razom)?.ok_or_else(|| Error::new(format!("không đọc được danh sách file của bản {}.", razom.version())))?;
        // The number is the player's own choice, once there is one.
        let chosen = game.join(APP_ID).is_file();
        let mut put: Vec<Piece> = pieces.par_iter().filter(|p| !(chosen && p.path.eq_ignore_ascii_case(APP_ID)) && !is_here(game, p)).cloned().collect();

        // Alone it is not worth the whole archive.
        if put.iter().all(|p| p.path.eq_ignore_ascii_case(APP_ID)) {
            put.clear();
        }

        let (mut drop, mut old) = (Vec::new(), None);
        if !put.is_empty() {
            if let Found::Release(was) = self.here(game, steam, job)? {
                let stays: HashSet<String> = pieces.iter().map(|p| p.path.to_lowercase()).chain([APP_ID.to_string()]).collect();
                old = Some(was.version().to_string());
                // Only for tidying up, so a release that is gone from the page must not hold up the new one.
                let before = self.pieces(&was).unwrap_or_else(|e| {
                    job.log(Tone::Output, format!("Không đọc được danh sách file của xrRazom {}, nên file thừa của bản đó còn lại: {}", was.version(), e.message));
                    None
                });
                let too_much: Vec<Piece> = before.unwrap_or_default().into_iter().filter(|p| !stays.contains(&p.path.to_lowercase()) && is_here(game, p)).collect();
                if !too_much.is_empty() {
                    // Not knowing which of them G.A.M.M.A. needs, all stay.
                    if let Some(laid) = laid() {
                        drop.extend(too_much.into_iter().map(|p| p.path).filter(|p| !laid.contains(&p.to_lowercase())));
                    }
                }
            }
        }
        let app_id = wanted.app_id.clone().filter(|id| steam.is_none() && app_id_in_file(game).as_ref() != Some(id));
        if put.is_empty() && app_id.is_none() {
            return Ok(None);
        }
        let download = if put.is_empty() { 0 } else { self.to_download(&razom) };
        Ok(Some(Change { files: put.len(), download, razom, put, drop, old, app_id }))
    }

    fn kept(&self, razom: &Razom) -> PathBuf {
        self.dir.join(&razom.file)
    }
    /// What has to be downloaded to have the archive.
    pub(crate) fn to_download(&self, razom: &Razom) -> u64 {
        if self.kept(razom).is_file() { 0 } else { razom.size }
    }

    pub fn fetch(&self, change: &Change, job: &Job) -> Result<()> {
        if change.put.is_empty() { Ok(()) } else { self.bring(&change.razom, job).map(|_| ()) }
    }

    /// The archive of a release, downloaded and proven to be the author's.
    pub(crate) fn bring(&self, razom: &Razom, job: &Job) -> Result<PathBuf> {
        let file = self.kept(razom);
        if !file.is_file() {
            crate::package::check_room(&self.dir, razom.size)?;
            job.step(&format!("Tải xrRazom {}", razom.version()), 0, 0);
            crate::web::download(&self.address(razom), &file, job)?;
        }
        job.step("Kiểm file vừa tải", 0, 0);
        if sha256_of(&file, job)? != razom.sha256 {
            let _ = fs::remove_file(&file);
            return Err(Error::new("File xrRazom tải về không đúng bản của tác giả nên app đã bỏ. Hãy làm lại."));
        }
        job.log(Tone::Output, format!("xrRazom {}: đúng mã sha256 của tác giả", razom.version()));
        Ok(file)
    }

    /// Unpacks what is needed into `ready`, on the drive of the game. Gives back, by path in the
    /// game folder, the files made ready there and the ones to take away.
    fn unpack(&self, change: &Change, inst: &Instance, ready: &Path, job: &Job) -> Result<(HashMap<String, PathBuf>, Vec<String>)> {
        let mut put = HashMap::new();
        fs::create_dir_all(ready).explain("Không tạo được thư mục tạm.")?;
        if !change.put.is_empty() {
            let archive = self.kept(&change.razom);
            job.log(Tone::Command, format!("7z x {}", change.razom.file));
            job.step("Giải nén xrRazom", 0, 100);
            let seven = SevenZip::find(inst)?;
            let items = seven.list(&archive)?;
            crate::package::check_room(ready, items.iter().map(|i| i.size).sum())?;
            let to = ready.join("xrrazom");
            seven.unpack(&archive, &items, &to, job.stop, &|percent| job.step("Giải nén xrRazom", u64::from(percent), 100))?;
            for piece in &change.put {
                let from = to.join(GAME_PART).join(&piece.path);
                if !is_here(&to.join(GAME_PART), piece) {
                    return Err(Error::with("Giải nén xrRazom bị thiếu file. Phần mềm diệt virus có thể đã chặn.", &piece.path));
                }
                put.insert(piece.path.clone(), from);
            }
        }
        if let Some(id) = &change.app_id {
            let file = ready.join("steam_appid.txt");
            fs::write(&file, id).explain("Không ghi được file. Ổ đĩa có thể đã đầy.")?;
            put.insert(APP_ID.into(), file);
        }
        crate::package::flush(put.values().cloned().collect());
        Ok((put, change.drop.clone()))
    }

    /// The same as steps of change number `id`. What was there goes aside on the drive of the game.
    pub fn moves(&self, change: &Change, inst: &Instance, id: u64, ready: &Path, job: &Job) -> Result<Vec<Move>> {
        let text = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let (game, trash) = (&inst.game_dir, inst.game_dir.join(".aez/trash").join(id.to_string()));
        let (put, drop) = self.unpack(change, inst, ready, job)?;
        let old = drop.iter().chain(put.keys()).filter(|rel| game.join(rel).exists());
        let mut moves: Vec<Move> = old.map(|rel| Move { from: text(&game.join(rel)), to: text(&trash.join(rel)) }).collect();
        moves.extend(put.iter().map(|(rel, from)| Move { from: text(from), to: text(&game.join(rel)) }));
        Ok(moves)
    }

    /// The archive is only needed until its files are in place.
    pub fn done(&self, razom: &Razom, game: &Path) {
        let _ = fs::remove_file(self.kept(razom));
        self.remember(game, razom);
    }
}

pub(crate) fn sha256_of(path: &Path, job: &Job) -> Result<String> {
    let mut file = fs::File::open(path).explain("Không đọc được file vừa tải.")?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        job.check()?;
        match file.read(&mut buffer).explain("Không đọc được file vừa tải.")? {
            0 => return Ok(sha.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            count => sha.update(&buffer[..count]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_make_an_address() {
        for good in ["v1.5-dev.60a226129d", "xrRazom-1.6-Slim.zip"] {
            assert!(plain_name(good), "{good}");
        }
        for bad in ["", "..", "a/b", "v1?x", "a b", "v1#", "%2e%2e"] {
            assert!(!plain_name(bad), "{bad}");
        }
        assert!(good_app_id("480") && !good_app_id("") && !good_app_id("48 0") && !good_app_id("12345678901"));
    }

    #[test]
    fn a_cut_off_table_is_no_table() {
        assert_eq!(table(b"", 0), None);
        assert_eq!(table(b"PK\x05\x06", 4), None);
        assert_eq!(table(&[b"PK\x05\x06".as_slice(), &[0; 6], &[9, 0], &[0; 8]].concat(), 20), None);
    }
}
