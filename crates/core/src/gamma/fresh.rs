//! Installing G.A.M.M.A. where there is none yet. It takes hours, so every part looks at the disk to
//! see what is done, and goes on from there after a stop. The list of mods is written last: a folder
//! without it is not installed.
use super::{downloads, laid, newest_text, rows, unpack, Archive, Blob, Browser, Clones, Fetched, Laid, Left, Row, State};
use super::{CLONES, DEFINITION, DOWNLOADS_IN_REPO, INSTALLED_LIST, LIST_IN_REPO, NEWEST, STATE};
use crate::archive::{free_space, SevenZip};
use crate::error::{Error, Explain, Result};
use crate::files::has_content;
use crate::git::{Git, Repo};
use crate::hash;
use crate::instance::Instance;
use crate::job::{Job, Tone};
use crate::journal::{rename_patiently, write_whole};
use crate::modlist::{key, ModList, SEPARATOR};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::SystemTime;

/// Where the three clones of G.A.M.M.A. live.
pub const HOME: &str = "https://github.com/Grokitach";
/// Everything of a first installation that is not finished.
pub const WORK: &str = ".aez/setup";
/// What was in the game folder before G.A.M.M.A. replaced it.
const BEFORE: &str = ".aez/trash/goc";
const VERSION_IN_REPO: &str = "G.A.M.M.A_definition_version.txt";
/// The mods this installation has put in place, and the ones that could not be had.
const OURS: &str = "ours.txt";
const FAILED: &str = "failed.txt";
/// Less room than this and the next large mod may not fit.
const ROOM: u64 = 5_000_000_000;
/// So many failures of ModDB in a row are no longer about single files.
const ENOUGH: usize = 3;
/// Files written shortly before the power went may be empty although they have their name.
const DOUBTFUL: u64 = 120;

pub struct Fresh {
    inst: Instance,
    clones: Clones,
    list_text: String,
    rows: Vec<Row>,
    laid: Laid,
}

impl Fresh {
    /// Settles which G.A.M.M.A. it is going to be. An installation that goes on another day stays with
    /// the one it began with, or it would end up half old and half new.
    pub fn begin(inst: &Instance, home: &str, list_address: &str, job: &Job) -> Result<Self> {
        let git = Git::find(inst)?;
        let resources = inst.installer_dir().join("resources");
        let pinned = inst.root.join(WORK).join("mods.txt");
        let settled = fs::read_to_string(&pinned).ok().filter(|t| !rows(t).is_empty());
        let mut clones = Clones { repos: BTreeMap::new(), applied: BTreeMap::new(), heads: BTreeMap::new() };
        for (i, name) in CLONES.into_iter().enumerate() {
            job.step("Xem GAMMA có những gì", i as u64, CLONES.len() as u64);
            let repo = Repo::start(git.clone(), &resources.join(name), &format!("{home}/{name}"))?;
            let known = settled.as_ref().and_then(|_| repo.ask(&["rev-parse", "-q", "--verify", NEWEST]).ok()).map(|t| t.trim().to_string());
            let commit = match known {
                Some(commit) => commit,
                None => repo.fetch_newest(NEWEST, name, job)?,
            };
            clones.heads.insert(name.to_string(), repo.ask(&["rev-parse", "HEAD"])?.trim().to_string());
            clones.applied.insert(name, commit);
            clones.repos.insert(name, repo);
        }
        let list_text = match settled {
            Some(text) => text,
            None => {
                let text = match newest_text(list_address) {
                    Ok(text) if !rows(&text).is_empty() => text,
                    other => {
                        let why = other.err().map(|e| e.to_string()).unwrap_or_default();
                        job.log(Tone::Bad, format!("Không lấy được danh sách tải có mã kiểm, dùng danh sách trong kho GAMMA. {why}"));
                        clones.file(&clones.applied[DEFINITION], DOWNLOADS_IN_REPO)?
                    }
                };
                if rows(&text).is_empty() {
                    return Err(Error::new("Danh sách tải của GAMMA trông không đúng nên app chưa cài gì. Hãy thử lại sau."));
                }
                fs::create_dir_all(inst.root.join(WORK)).explain("Không tạo được thư mục tạm.")?;
                write_whole(&pinned, text.as_bytes()).explain("Không ghi được danh sách tải.")?;
                text
            }
        };
        let rows = rows(&list_text);
        let laid = laid(&clones, &clones.applied, &inst.game_dir, &rows)?;
        Ok(Self { inst: inst.clone(), clones, list_text, rows, laid })
    }

    fn base(&self) -> String {
        format!("{}/", self.inst.game_dir.to_string_lossy().replace('\\', "/"))
    }

    /// Mods somebody put straight into the game folder, which G.A.M.M.A. would mix with its own.
    pub fn strangers(&self) -> Vec<String> {
        let base = self.base();
        let mut found = Vec::new();
        for dir in ["gamedata", "db/mods", "db/addons"] {
            for entry in walkdir::WalkDir::new(self.inst.game_dir.join(dir)).into_iter().flatten().filter(|e| e.file_type().is_file()) {
                let Ok(rel) = entry.path().strip_prefix(&self.inst.game_dir) else { continue };
                let rel = rel.to_string_lossy().replace('\\', "/");
                // The game writes the first of these itself, Windows and editors leave the others.
                let harmless = ["cache_dbg.ltx", "desktop.ini", "thumbs.db"].iter().any(|n| rel.to_lowercase().ends_with(n)) || rel.contains("/.");
                if !harmless && !self.laid.contains_key(&format!("{base}{rel}").to_lowercase()) {
                    found.push(rel);
                }
            }
        }
        found
    }

    /// Downloads the files of the three clones, which hold G.A.M.M.A.'s own mods.
    pub fn sources(&self, job: &Job) -> Result<()> {
        self.clones.bring("Tải kho của GAMMA", self.laid.values().map(|(_, b)| b), job)
    }

    /// Downloads and unpacks every mod that is not in place yet. Gives back what could not be had.
    /// Unpacking goes on beside the downloads: together they take as long as the slower one.
    pub fn mods(&self, browser: Browser, job: &Job) -> Result<Vec<Left>> {
        let sorry = "Không ghi được vào thư mục GAMMA.";
        let work = self.inst.root.join(WORK);
        let running = work.join("running");
        fs::create_dir_all(self.inst.mods_dir()).explain("Không tạo được thư mục mods.")?;
        fs::create_dir_all(&work).explain("Không tạo được thư mục tạm.")?;
        if running.exists() {
            self.throw_out_doubtful(job)?;
        }
        fs::write(&running, "").explain(sorry)?;
        let result = self.all_mods(browser, job);
        let _ = fs::remove_file(&running);
        result
    }

    /// The app had no time to say goodbye, so the last mods may have names without content.
    fn throw_out_doubtful(&self, job: &Job) -> Result<()> {
        let put = noted(&self.inst.root.join(WORK).join(OURS));
        let Some(last) = put.values().max() else { return Ok(()) };
        for name in put.iter().filter(|(_, time)| **time + DOUBTFUL >= *last).map(|(name, _)| name) {
            let dir = self.inst.mod_dir(name);
            if dir.is_dir() {
                job.log(Tone::Output, format!("Lần trước máy tắt đột ngột, làm lại {name}"));
                fs::remove_dir_all(&dir).explain("Không xóa được mod cài dở. Đóng các chương trình đang mở nó rồi làm lại.")?;
            }
        }
        Ok(())
    }

    fn all_mods(&self, browser: Browser, job: &Job) -> Result<Vec<Left>> {
        let seven = SevenZip::find(&self.inst)?;
        let mut over: HashMap<String, Vec<&Blob>> = HashMap::new();
        for (folder, blob) in self.laid.values() {
            if let Some(folder) = folder {
                over.entry(key(folder)).or_default().push(blob);
            }
        }
        let is_in = |folder: &str| {
            let dir = self.inst.mod_dir(folder);
            // Written into a mod as its last file.
            dir.join("meta.ini").is_file() && has_content(&dir) && over.get(&key(folder)).into_iter().flatten().all(|b| self.inst.root.join(&b.to).is_file())
        };

        // Mods that are in the clones alone.
        let from_archive: HashSet<String> = self.rows.iter().map(|r| key(&r.folder())).collect();
        let whole: BTreeMap<String, &Vec<&Blob>> = over.iter().filter(|(k, _)| !from_archive.contains(*k))
            .filter_map(|(_, blobs)| Some((blobs[0].to.split('/').nth(1)?.to_string(), blobs))).collect();
        for (i, (folder, blobs)) in whole.iter().enumerate() {
            job.step("Lắp mod của GAMMA", i as u64, whole.len() as u64);
            job.check()?;
            if !blobs.iter().all(|b| self.inst.root.join(&b.to).is_file()) {
                self.put_in(folder, blobs, &mut |_| Ok(()), job)?;
            }
        }

        let folder = downloads(&self.inst);
        fs::create_dir_all(&folder).explain("Không tạo được thư mục downloads.")?;
        let total = self.rows.len() as u64;
        let (send, take) = channel::<(&Row, Archive)>();
        let none = Vec::new();
        let (seven, over, none) = (&seven, &over, &none);
        let (fetched, unpacked) = std::thread::scope(|scope| {
            let unpack_all = move || -> Result<Vec<Left>> {
                let mut left = Vec::new();
                for (row, archive) in take {
                    job.check()?;
                    let name = row.folder();
                    let made = match &archive {
                        Archive::Here(file) => {
                            job.log(Tone::Command, format!("7z x {}", file.file_name().unwrap_or_default().to_string_lossy()));
                            let work = self.inst.root.join(WORK).join("unpack");
                            self.put_in(&name, over.get(&key(&name)).unwrap_or(none), &mut |to| unpack(seven, file, &work, to, row, job), job)
                        }
                        Archive::Failed(why) => Err(Error::new(why.clone())),
                        Archive::Wanted => Err(Error::new("Chưa tải.")),
                    };
                    if let Err(e) = made {
                        job.check()?;
                        self.check_room()?;
                        job.log(Tone::Bad, format!("{name}: {e}"));
                        left.push(Left { name, why: e.message });
                    }
                }
                Ok(left)
            };
            let unpacking = scope.spawn(move || {
                let result = unpack_all();
                if result.is_err() {
                    // The other side may be waiting for a page for minutes.
                    job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                result
            });
            let fetching = (|| -> Result<()> {
                let mut fetched = Fetched::default();
                let mut failures = 0;
                // Files that are gone for good must not look like a dead ModDB when they come one after
                // the other, with everything between them done.
                let failed = self.inst.root.join(WORK).join(FAILED);
                let before: HashSet<String> = noted(&failed).keys().map(|n| key(n)).collect();
                for (i, row) in self.rows.iter().enumerate() {
                    job.step("Tải mod", i as u64, total);
                    job.check()?;
                    if is_in(&row.folder()) {
                        continue;
                    }
                    self.check_room()?;
                    job.say(format!("{} ({}/{total})", row.folder(), i + 1));
                    let archive = fetched.bring(row, &folder, browser, job)?;
                    if !matches!(archive, Archive::Failed(_)) {
                        failures = 0;
                    } else if !before.contains(&key(&row.folder())) {
                        failures += usize::from(row.from_moddb());
                        note(&failed, &row.folder())?;
                    }
                    if failures == ENOUGH {
                        return Err(Error::new("ModDB ngừng trả lời nên app dừng lại. Kiểm tra mạng hoặc bật VPN, rồi bấm Cài tiếp. Những gì đã tải vẫn giữ."));
                    }
                    if send.send((row, archive)).is_err() {
                        // The other side has ended, and says why.
                        break;
                    }
                }
                Ok(())
            })();
            drop(send);
            job.step("Giải nén nốt", 0, 0);
            (fetching, unpacking.join().unwrap_or_else(|_| Err(Error::new("App gặp lỗi khi giải nén."))))
        });
        let _ = fs::remove_dir_all(folder.join(".aez"));
        let left = unpacked?;
        fetched?;
        Ok(left)
    }

    fn check_room(&self) -> Result<()> {
        if free_space(&self.inst.root).is_some_and(|free| free < ROOM) {
            return Err(Error::new("Ổ đĩa sắp đầy nên app dừng lại. Dọn bớt chỗ rồi bấm Cài tiếp. Những gì đã tải vẫn giữ."));
        }
        Ok(())
    }

    /// Builds one mod on the side and puts it in place whole.
    fn put_in(&self, folder: &str, over: &[&Blob], make: &mut dyn FnMut(&Path) -> Result<()>, job: &Job) -> Result<()> {
        let work = self.inst.root.join(WORK);
        let (ready, blobs) = (work.join("ready"), work.join("blobs"));
        let _ = fs::remove_dir_all(&ready);
        let to = ready.join("mods").join(folder);
        fs::create_dir_all(&to).explain("Không tạo được thư mục tạm.")?;
        make(&to)?;
        self.lay(over, &blobs, |blob| ready.join(&blob.to), job)?;
        let place = self.inst.mod_dir(folder);
        if place.exists() {
            // Only what this installation put there itself may go.
            let ours = noted(&work.join(OURS)).keys().any(|n| key(n) == key(folder));
            if ours {
                let old = work.join("old");
                let _ = fs::remove_dir_all(&old);
                rename_patiently(&place, &old).explain("Không thay được mod cài dở. Đóng các chương trình đang mở nó rồi làm lại.")?;
                let _ = fs::remove_dir_all(&old);
            } else {
                aside(&place, &self.inst.root.join(BEFORE).join("mods").join(folder))?;
            }
        }
        note(&work.join(OURS), folder)?;
        rename_patiently(&to, &place).explain("Không đặt được mod vào chỗ. Phần mềm diệt virus có thể đang giữ file.")?;
        let _ = fs::remove_dir_all(work.join("unpack"));
        Ok(())
    }

    /// Writes files of the clones where `to` says.
    fn lay(&self, files: &[&Blob], blobs: &Path, to: impl Fn(&Blob) -> PathBuf, job: &Job) -> Result<()> {
        let _ = fs::remove_dir_all(blobs);
        for (clone, repo) in &self.clones.repos {
            let shas: HashSet<String> = files.iter().filter(|b| b.clone == *clone).map(|b| b.sha.clone()).collect();
            if !shas.is_empty() {
                repo.write_out(&shas.into_iter().collect::<Vec<_>>(), blobs, job)?;
            }
        }
        for blob in files {
            let to = to(blob);
            fs::create_dir_all(to.parent().expect("has a parent")).explain("Không tạo được thư mục tạm.")?;
            fs::copy(blobs.join(&blob.sha), to).explain("Không chép được file. Ổ đĩa có thể đã đầy.")?;
        }
        let _ = fs::remove_dir_all(blobs);
        Ok(())
    }

    /// Puts G.A.M.M.A.'s files into the game, keeping the ones they replace, and writes the list of
    /// mods. After that it is an installation like any other.
    pub fn finish(&self, left: &[Left], job: &Job) -> Result<()> {
        job.step("Lắp vào game", 0, 0);
        let game = &self.inst.game_dir;
        let base = self.base();
        let rel = |blob: &Blob| blob.to.strip_prefix(&base).unwrap_or(&blob.to).to_string();
        let same = |blob: &Blob| fs::read(game.join(rel(blob))).is_ok_and(|bytes| hash::is_for_windows(&bytes, &blob.sha));
        let files: Vec<&Blob> = self.laid.values().filter(|(folder, _)| folder.is_none()).map(|(_, b)| b).filter(|b| !same(b)).collect();
        let ready = game.join(".aez/setup");
        let _ = fs::remove_dir_all(&ready);
        self.lay(&files, &self.inst.root.join(WORK).join("blobs"), |blob| ready.join(rel(blob)), job)?;
        crate::package::flush(files.iter().map(|b| ready.join(rel(b))).collect());
        for blob in &files {
            job.check()?;
            let place = game.join(rel(blob));
            fs::create_dir_all(place.parent().expect("has a parent")).explain("Không ghi được vào thư mục game.")?;
            if place.exists() {
                aside(&place, &game.join(BEFORE).join(rel(blob)))?;
            }
            rename_patiently(&ready.join(rel(blob)), &place).explain("Không ghi được vào thư mục game. Phần mềm diệt virus có thể đang giữ file.")?;
        }
        let _ = fs::remove_dir_all(&ready);

        let sorry = "Không ghi được vào thư mục GAMMA.";
        let state = State { applied: self.clones.applied.iter().map(|(n, c)| (n.to_string(), c.clone())).collect(), heads: self.clones.heads.clone() };
        let state = serde_json::to_vec_pretty(&state).explain(sorry)?;
        write_whole(&self.inst.root.join(STATE), &state).explain(sorry)?;
        write_whole(&self.inst.root.join(INSTALLED_LIST), self.list_text.as_bytes()).explain(sorry)?;
        let definition = |path: &str| self.clones.file(&self.clones.applied[DEFINITION], path);
        if let Ok(version) = definition(VERSION_IN_REPO) {
            write_whole(&self.inst.installer_dir().join(VERSION_IN_REPO), version.as_bytes()).explain(sorry)?;
        }

        // Lines of mods that exist nowhere would only be mods that give nothing.
        let list = definition(LIST_IN_REPO)?;
        let mut missing: HashSet<String> = HashSet::new();
        for entry in ModList::parse(&list).shown().filter(|e| !self.inst.mod_dir(&e.name).is_dir()) {
            if entry.name.ends_with(SEPARATOR) {
                fs::create_dir_all(self.inst.mod_dir(&entry.name)).explain(sorry)?;
            } else if !left.iter().any(|l| key(&l.name) == key(&entry.name)) {
                missing.insert(entry.name.clone());
            }
        }
        let lines: Vec<&str> = list.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.get(1..).is_some_and(|n| missing.contains(n))).collect();
        let path = self.inst.modlist_path();
        fs::create_dir_all(path.parent().expect("has a parent")).explain(sorry)?;
        let text = lines.join("\r\n") + "\r\n";
        if fs::read(&path).is_ok_and(|old| old != text.as_bytes()) {
            // Somebody's order of mods is work, too.
            fs::copy(&path, free_name(&path.with_extension("txt.truoc-aez"))).explain(sorry)?;
        }
        write_whole(&path, text.as_bytes()).explain(sorry)?;
        // In one step: what is left of this folder would make it look unfinished again.
        let over = free_name(&self.inst.root.join(".aez/setup-xong"));
        rename_patiently(&self.inst.root.join(WORK), &over).explain("Đã cài xong nhưng chưa dọn được thư mục tạm. Bấm Cài tiếp lần nữa.")?;
        let _ = fs::remove_dir_all(over);
        super::clear_shaders(&self.inst);
        Ok(())
    }
}

/// Takes something of the player's out of the way, beside what was kept there before.
fn aside(what: &Path, keep: &Path) -> Result<()> {
    let sorry = "Không cất được file cũ. Đóng các chương trình đang mở nó rồi làm lại.";
    fs::create_dir_all(keep.parent().expect("has a parent")).explain(sorry)?;
    rename_patiently(what, &free_name(keep)).explain(sorry)
}

/// This name, or the first with a number that is not taken.
pub(crate) fn free_name(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    std::iter::once(path.to_path_buf()).chain((2..).map(|n| path.with_file_name(format!("{name}-{n}")))).find(|p| !p.exists()).expect("numbers go on")
}

/// Adds a name and the time to a list on disk that outlives a stop.
fn note(list: &Path, name: &str) -> Result<()> {
    use std::io::Write;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    fs::OpenOptions::new().create(true).append(true).open(list).and_then(|mut f| { writeln!(f, "{now}\t{name}")?; f.sync_all() })
        .explain("Không ghi được vào thư mục GAMMA.")
}
fn noted(list: &Path) -> BTreeMap<String, u64> {
    let text = fs::read(list).unwrap_or_default();
    String::from_utf8_lossy(&text).lines().filter_map(|l| l.split_once('\t')).filter_map(|(time, name)| Some((name.to_string(), time.parse().ok()?))).collect()
}
