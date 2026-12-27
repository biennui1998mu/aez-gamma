//! Changes that can be taken back, also after a power cut.
//!
//! A change is a list of folder renames plus the new text of `modlist.txt`. It is written down
//! before the first rename. If the app dies halfway, the next start puts everything back.
use crate::error::{Error, Explain, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A rename; both paths are relative to the Mod Organizer folder, so the whole folder can move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub id: u64,
    pub label: String,
    /// Names of saved copies of `modlist.txt` in `.aez/lists`.
    before: String,
    after: String,
    moves: Vec<Move>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pending {
    change: Change,
    back: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    next_id: u64,
    done: Vec<Change>,
    undone: Vec<Change>,
    pending: Option<Pending>,
}

const KEPT_CHANGES: usize = 50;

pub struct Journal {
    root: PathBuf,
    modlist: PathBuf,
    saved: Saved,
    /// The journal could not be understood, so earlier changes cannot be taken back.
    pub history_lost: bool,
}

/// Reads a file another program may be holding for a moment. `None` when there is no such file.
fn read_patiently(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let mut wait = 20;
    loop {
        match fs::read(path) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) if wait < 1500 => {
                std::thread::sleep(Duration::from_millis(wait));
                wait *= 2;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Paths as Windows compares them.
fn plain(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// For every step the first earlier one that starts where it ends, and whether an earlier one ends
/// where it starts or at a folder around that. An update has thousands of steps, so this is one walk over them.
fn earlier(moves: &[Move]) -> Vec<(Option<usize>, bool)> {
    let mut starts: HashMap<String, usize> = HashMap::new();
    let mut ends: HashSet<String> = HashSet::new();
    moves.iter().enumerate().map(|(i, step)| {
        let (from, to) = (plain(&step.from), plain(&step.to));
        let arrives = std::iter::successors(Some(from.as_str()), |p| p.rsplit_once('/').map(|(parent, _)| parent)).any(|p| ends.contains(p));
        let found = (starts.get(&to).copied(), arrives);
        starts.entry(from).or_insert(i);
        ends.insert(to);
        found
    }).collect()
}

/// Virus scanners hold new files for a moment, so a refused rename is worth another try.
pub fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut wait = 20;
    loop {
        match fs::rename(from, to) {
            // Refused, or 32 and 33: in use by another program.
            Err(e) if (e.kind() == std::io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 33))) && wait < 1500 && from.exists() => {
                std::thread::sleep(Duration::from_millis(wait));
                wait *= 2;
            }
            other => return other,
        }
    }
}

/// Writes beside the file and renames over it, so readers see the old text or the new, never half.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".aez-new");
    let temp = path.with_file_name(name);
    let mut file = fs::File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    rename_patiently(&temp, path)
}

fn fingerprint(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}-{}", text.len())
}

impl Journal {
    pub fn open(root: &Path, modlist: &Path) -> Result<Self> {
        let path = root.join(".aez/journal.json");
        // Going on without a journal that is merely locked would forget a change that was cut off.
        let bytes = read_patiently(&path)
            .explain("Không đọc được nhật ký hoàn tác vì chương trình khác đang giữ nó. Chờ một chút rồi mở lại app.")?;
        let read = bytes.as_ref().map(|b| serde_json::from_slice::<Saved>(b));
        let history_lost = matches!(read, Some(Err(_)));
        if history_lost {
            // Keep the unreadable file for a look later; undo starts afresh.
            fs::rename(&path, path.with_extension("broken.json")).explain("Nhật ký hoàn tác bị hỏng và không cất đi được.")?;
        }
        let mut saved = read.and_then(std::result::Result::ok).unwrap_or_default();
        // Numbers name folders, so one that is still in use must not come round again.
        for dir in ["trash", "ready"] {
            let taken = fs::read_dir(root.join(".aez").join(dir)).into_iter().flatten().flatten();
            let highest = taken.filter_map(|e| e.file_name().to_string_lossy().parse().ok()).max();
            saved.next_id = saved.next_id.max(highest.unwrap_or(0));
        }
        Ok(Self { root: root.to_path_buf(), modlist: modlist.to_path_buf(), saved, history_lost })
    }

    fn own(&self) -> PathBuf {
        self.root.join(".aez")
    }

    fn save(&self) -> Result<()> {
        fs::create_dir_all(self.own()).explain("Không tạo được thư mục .aez.")?;
        let bytes = serde_json::to_vec(&self.saved).explain("Không ghi được nhật ký.")?;
        write_whole(&self.own().join("journal.json"), &bytes).explain("Không ghi được nhật ký hoàn tác.")
    }

    fn keep_list(&self, text: &str) -> Result<String> {
        let name = fingerprint(text);
        let path = self.own().join("lists").join(&name);
        if !path.exists() {
            fs::create_dir_all(self.own().join("lists")).explain("Không tạo được thư mục .aez.")?;
            write_whole(&path, text.as_bytes()).explain("Không lưu được bản sao danh sách mod.")?;
        }
        Ok(name)
    }

    fn kept_list(&self, name: &str) -> Result<String> {
        fs::read_to_string(self.own().join("lists").join(name)).explain("Không đọc được bản sao danh sách mod.")
    }

    pub fn next_id(&mut self) -> u64 {
        self.saved.next_id += 1;
        self.saved.next_id
    }

    /// Whether no change is left half done.
    pub fn settled(&self) -> bool {
        self.saved.pending.is_none()
    }

    pub fn last_change(&self) -> Option<u64> {
        self.saved.done.last().map(|c| c.id)
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.saved.done.last().map(|c| c.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.saved.undone.last().map(|c| c.label.as_str())
    }

    /// Puts back a change that was cut off. Returns its label if there was one.
    pub fn recover(&mut self) -> Result<Option<String>> {
        let Some(pending) = self.saved.pending.clone() else { return Ok(None) };
        let (moves, start, goal) = self.steps(&pending.change, pending.back);
        self.put_back(&moves)?;
        let start = self.kept_list(&start)?;
        let now = fs::read_to_string(&self.modlist).unwrap_or_default();
        if now != start && now == self.kept_list(&goal)? {
            write_whole(&self.modlist, start.as_bytes()).explain("Không khôi phục được danh sách mod.")?;
        }
        self.saved.pending = None;
        if let Err(e) = self.save() {
            // On disk the change is still open, so it has to stay open here too.
            self.saved.pending = Some(pending);
            return Err(e);
        }
        Ok(Some(pending.change.label))
    }

    fn steps(&self, change: &Change, back: bool) -> (Vec<Move>, String, String) {
        if back {
            let moves = change.moves.iter().rev().map(|m| Move { from: m.to.clone(), to: m.from.clone() }).collect();
            (moves, change.after.clone(), change.before.clone())
        } else {
            (change.moves.clone(), change.before.clone(), change.after.clone())
        }
    }

    fn put_back(&self, moves: &[Move]) -> Result<()> {
        let earlier = earlier(moves);
        for (i, step) in moves.iter().enumerate().rev() {
            let (from, to) = (self.root.join(&step.from), self.root.join(&step.to));
            // A step that needed an earlier one to make room cannot have run unless that one did.
            // Without this look, what stands at `to` could be the folder that was there all along.
            let made_room = earlier[i].0.map(|at| &moves[at]).filter(|m| plain(&m.to) != plain(&step.from));
            if made_room.is_some_and(|m| !self.root.join(&m.to).exists()) {
                continue;
            }
            if to.exists() && !from.exists() {
                if let Some(parent) = from.parent() {
                    fs::create_dir_all(parent).explain("Không tạo được thư mục.")?;
                }
                rename_patiently(&to, &from)
                    .explain(format!("Không đưa lại được thư mục {}. Đóng cửa sổ đang mở nó rồi mở lại app.", step.from))?;
            }
        }
        Ok(())
    }

    /// Carries out a change and notes it down with `record`. After an error everything is as before.
    fn carry_out(&mut self, change: &Change, back: bool, record: impl FnOnce(&mut Saved)) -> Result<()> {
        let (moves, _, goal) = self.steps(change, back);
        let goal = self.kept_list(&goal)?;
        for (step, (makes_room, on_the_way)) in moves.iter().zip(earlier(&moves)) {
            // A folder can be moved twice; then the second start appears on the way.
            if !on_the_way && !self.root.join(&step.from).exists() {
                return Err(Error::new(format!("Không còn thấy thư mục {}, nên chưa đổi gì.", step.from)));
            }
            if makes_room.is_none() && self.root.join(&step.to).exists() {
                return Err(Error::new(format!("Đã có sẵn thư mục {}, nên chưa đổi gì.", step.to)));
            }
        }
        self.saved.pending = Some(Pending { change: change.clone(), back });
        if let Err(e) = self.save() {
            self.saved.pending = None;
            return Err(e);
        }
        let open = self.saved.clone();
        let result = (|| {
            for step in &moves {
                let (from, to) = (self.root.join(&step.from), self.root.join(&step.to));
                if to.exists() {
                    return Err(Error::new(format!("Đã có sẵn thư mục {}.", step.to)));
                }
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent).explain("Không tạo được thư mục.")?;
                }
                rename_patiently(&from, &to).explain(format!(
                    "Không chuyển được thư mục {}. Có thể file trong đó đang mở ở chương trình khác.",
                    step.from
                ))?;
            }
            write_whole(&self.modlist, goal.as_bytes()).explain("Không ghi được danh sách mod.")?;
            self.saved.pending = None;
            record(&mut self.saved);
            self.save()
        })();
        if let Err(e) = result {
            // Leave `pending` in place if putting back fails too: the next change tries again.
            self.saved = open;
            self.recover()?;
            return Err(e);
        }
        Ok(())
    }

    /// Makes a change. `now` is the text of `modlist.txt` the change was worked out from.
    pub fn commit(&mut self, id: u64, label: String, now: &str, after: &str, moves: Vec<Move>) -> Result<()> {
        self.recover()?;
        let change = Change { id, label, before: self.keep_list(now)?, after: self.keep_list(after)?, moves };
        self.carry_out(&change.clone(), false, |saved| {
            saved.done.push(change);
            saved.undone.clear();
            if saved.done.len() > KEPT_CHANGES {
                saved.done.remove(0);
            }
        })?;
        self.drop_old_lists();
        Ok(())
    }

    fn step(&mut self, back: bool) -> Result<Option<String>> {
        self.recover()?;
        let from = if back { &self.saved.done } else { &self.saved.undone };
        let Some(change) = from.last().cloned() else { return Ok(None) };
        let (_, start, _) = self.steps(&change, back);
        let now = fs::read_to_string(&self.modlist).explain("Không đọc được danh sách mod.")?;
        if now != self.kept_list(&start)? {
            return Err(Error::new(
                "Danh sách mod đã được đổi ở ngoài app (ví dụ trong Mod Organizer), nên không hoàn tác bước này được nữa.",
            ));
        }
        let label = change.label.clone();
        self.carry_out(&change.clone(), back, |saved| {
            if back {
                saved.done.pop();
                saved.undone.push(change);
            } else {
                saved.undone.pop();
                saved.done.push(change);
            }
        })?;
        Ok(Some(label))
    }

    pub fn undo(&mut self) -> Result<Option<String>> {
        self.step(true)
    }
    pub fn redo(&mut self) -> Result<Option<String>> {
        self.step(false)
    }

    /// Forgets every change, after which the old copies they point at can be deleted.
    pub fn forget(&mut self) -> Result<()> {
        self.recover()?;
        self.saved.done.clear();
        self.saved.undone.clear();
        self.save()?;
        self.drop_old_lists();
        Ok(())
    }

    fn drop_old_lists(&self) {
        let used = |name: &str| {
            self.saved.done.iter().chain(&self.saved.undone).any(|c| c.before == name || c.after == name)
        };
        for entry in fs::read_dir(self.own().join("lists")).into_iter().flatten().flatten() {
            if !used(&entry.file_name().to_string_lossy()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn putting_back_twice_does_not_take_the_original() {
        let (tmp, mut journal) = setup();
        let mut moves = replace_a();
        moves.push(Move { from: "mods/none".into(), to: "mods/b".into() });
        assert!(journal.commit(1, "x".into(), "+a\r\n", "-a\r\n", moves).is_err());
        // The place where the new copy was put together is cleared after a failure.
        fs::remove_dir_all(tmp.path().join(".aez/ready/1")).unwrap();
        journal.put_back(&replace_a()).unwrap();
        assert_eq!(read(&tmp, "mods/a/f"), "mods/a");
    }

    #[test]
    fn a_damaged_journal_is_told_and_numbers_do_not_come_round_again() {
        let (tmp, mut journal) = setup();
        assert_eq!(journal.next_id(), 2);
        journal.commit(2, "x".into(), "+a\r\n", "-a\r\n", vec![Move { from: "mods/a".into(), to: ".aez/trash/2/a".into() }]).unwrap();
        fs::write(tmp.path().join(".aez/journal.json"), "{half").unwrap();
        let mut journal = Journal::open(tmp.path(), &tmp.path().join("modlist.txt")).unwrap();
        assert!(journal.history_lost && journal.next_id() == 3);
    }

    fn setup() -> (tempfile::TempDir, Journal) {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("modlist.txt"), "+a\r\n").unwrap();
        for dir in ["mods/a", ".aez/ready/1"] {
            fs::create_dir_all(tmp.path().join(dir)).unwrap();
            fs::write(tmp.path().join(dir).join("f"), dir).unwrap();
        }
        let journal = Journal::open(tmp.path(), &tmp.path().join("modlist.txt")).unwrap();
        (tmp, journal)
    }
    fn replace_a() -> Vec<Move> {
        vec![
            Move { from: "mods/a".into(), to: ".aez/trash/1-a".into() },
            Move { from: ".aez/ready/1".into(), to: "mods/a".into() },
        ]
    }
    fn read(tmp: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(tmp.path().join(path)).unwrap()
    }

    #[test]
    fn a_change_goes_back_and_forth() {
        let (tmp, mut journal) = setup();
        journal.commit(1, "Thay a".into(), "+a\r\n", "-a\r\n", replace_a()).unwrap();
        assert_eq!((read(&tmp, "modlist.txt"), read(&tmp, "mods/a/f")), ("-a\r\n".into(), ".aez/ready/1".into()));
        // The journal outlives the app.
        let mut journal = Journal::open(tmp.path(), &tmp.path().join("modlist.txt")).unwrap();
        assert_eq!(journal.undo().unwrap().as_deref(), Some("Thay a"));
        assert_eq!((read(&tmp, "modlist.txt"), read(&tmp, "mods/a/f")), ("+a\r\n".into(), "mods/a".into()));
        assert_eq!(journal.redo().unwrap().as_deref(), Some("Thay a"));
        assert_eq!(read(&tmp, "mods/a/f"), ".aez/ready/1");
        assert_eq!(journal.redo().unwrap(), None);
    }

    /// A virus scanner reads new files, which Windows reports as "in use" and not as "refused".
    #[test]
    fn waits_for_a_file_that_is_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let (from, to) = (tmp.path().join("a"), tmp.path().join("b"));
        fs::write(&from, "x").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&from).unwrap();
        let let_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(held);
        });
        rename_patiently(&from, &to).unwrap();
        let_go.join().unwrap();
        assert!(to.exists());
    }

    /// The swap fails, and so does putting back. Once the file is free, opening the app mends it.
    #[test]
    fn mends_itself_later_when_putting_back_failed_too() {
        use std::os::windows::fs::OpenOptionsExt;
        let (tmp, mut journal) = setup();
        fs::create_dir_all(tmp.path().join("mods/taken")).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(tmp.path().join("mods/a/f")).unwrap();
        // One file out of `ready` first, then the held file: that step fails.
        let moves = vec![
            Move { from: ".aez/ready/1/f".into(), to: "mods/new/f".into() },
            Move { from: "mods/a/f".into(), to: ".aez/trash/1/f".into() },
        ];
        let pinned = fs::OpenOptions::new().read(true).share_mode(1).open(tmp.path().join(".aez/ready/1/f")).unwrap();
        drop(pinned);
        assert!(journal.commit(1, "x".into(), "+a\r\n", "-a\r\n", moves.clone()).is_err());
        drop(held);
        assert!(journal.settled());
        // Cut off after the first step, and the empty folder it came from is gone.
        let change = Change { id: 1, label: "x".into(), before: journal.keep_list("+a\r\n").unwrap(), after: journal.keep_list("-a\r\n").unwrap(), moves };
        journal.saved.pending = Some(Pending { change, back: false });
        journal.save().unwrap();
        fs::create_dir_all(tmp.path().join("mods/new")).unwrap();
        fs::rename(tmp.path().join(".aez/ready/1/f"), tmp.path().join("mods/new/f")).unwrap();
        fs::remove_dir_all(tmp.path().join(".aez/ready")).unwrap();
        let mut journal = Journal::open(tmp.path(), &tmp.path().join("modlist.txt")).unwrap();
        assert!(!journal.settled());
        assert_eq!(journal.recover().unwrap().as_deref(), Some("x"));
        assert!(tmp.path().join("mods/a/f").exists() && !tmp.path().join("mods/new/f").exists());
    }

    #[test]
    fn a_failure_halfway_leaves_everything_as_it_was() {
        let (tmp, mut journal) = setup();
        let mut moves = replace_a();
        fs::create_dir_all(tmp.path().join("mods/taken")).unwrap();
        moves[1].to = "mods/taken".into();
        assert!(journal.commit(1, "x".into(), "+a\r\n", "-a\r\n", moves).is_err());
        assert_eq!((read(&tmp, "modlist.txt"), read(&tmp, "mods/a/f")), ("+a\r\n".into(), "mods/a".into()));
        assert_eq!(journal.undo_label(), None);
    }

    #[test]
    fn a_power_cut_at_any_point_is_put_back() {
        // 0: before the first rename, 1: between the two, 2: before the list, 3: after the list.
        for cut in 0..=3 {
            let (tmp, mut journal) = setup();
            let change = Change {
                id: 1, label: "x".into(),
                before: journal.keep_list("+a\r\n").unwrap(), after: journal.keep_list("-a\r\n").unwrap(),
                moves: replace_a(),
            };
            journal.saved.pending = Some(Pending { change, back: false });
            journal.save().unwrap();
            for step in replace_a().iter().take(cut) {
                fs::create_dir_all(tmp.path().join(&step.to).parent().unwrap()).unwrap();
                fs::rename(tmp.path().join(&step.from), tmp.path().join(&step.to)).unwrap();
            }
            if cut == 3 {
                fs::write(tmp.path().join("modlist.txt"), "-a\r\n").unwrap();
            }
            drop(journal);
            let mut journal = Journal::open(tmp.path(), &tmp.path().join("modlist.txt")).unwrap();
            assert_eq!(journal.recover().unwrap().as_deref(), Some("x"), "cut {cut}");
            assert_eq!((read(&tmp, "modlist.txt"), read(&tmp, "mods/a/f")), ("+a\r\n".into(), "mods/a".into()), "cut {cut}");
            assert_eq!(read(&tmp, ".aez/ready/1/f"), ".aez/ready/1", "cut {cut}");
        }
    }

    #[test]
    fn does_not_undo_over_a_list_changed_elsewhere() {
        let (tmp, mut journal) = setup();
        journal.commit(1, "x".into(), "+a\r\n", "-a\r\n", vec![]).unwrap();
        fs::write(tmp.path().join("modlist.txt"), "+b\r\n-a\r\n").unwrap();
        assert!(journal.undo().is_err());
        assert_eq!(read(&tmp, "modlist.txt"), "+b\r\n-a\r\n");
    }
}
