//! The installation as the player sees and changes it.
use crate::error::{Error, Explain, Result};
use crate::files::{self, Conflicts};
use crate::instance::Instance;
use crate::journal::{Journal, Move};
use crate::modlist::{key, Entry, Mark, ModList, SEPARATOR};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Store {
    pub inst: Instance,
    text: String,
    list: ModList,
    /// Mod folders the list does not mention yet, for example copied in by hand.
    unlisted: Vec<String>,
    folders: HashSet<String>,
    journal: Journal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Mod,
    Separator,
    Fixed,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    /// The folder name; also what the list is sorted and changed by.
    pub name: String,
    pub title: String,
    pub author: Option<String>,
    /// The mod's number in the G.A.M.M.A. list.
    pub number: Option<u32>,
    pub kind: Kind,
    pub on: bool,
    pub missing: bool,
}

/// A line another list asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// In the list, but there is no folder.
    Missing,
    /// There is a folder without a single file for the game.
    Empty,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub name: String,
    pub title: String,
    pub trouble: Trouble,
    /// Empty for everyone who installs this G.A.M.M.A. version, so nothing is wrong on this PC.
    pub expected: Option<String>,
}

/// Mods that are empty on every PC because the G.A.M.M.A. list itself points at the wrong folder.
const EMPTY_FOR_EVERYONE: &[(&str, &str)] =
    &[("defended lab x10", "Danh sách G.A.M.M.A. ghi sai thư mục của mod này nên máy nào cài cũng trống.")];

fn split_name(name: &str) -> (Option<u32>, String, Option<String>) {
    let numbered = name.split_once("- ").and_then(|(n, rest)| Some((n.trim().parse::<u32>().ok()?, rest)));
    match numbered {
        Some((number, rest)) => match rest.rsplit_once(" - ") {
            Some((title, author)) if !title.trim().is_empty() => {
                (Some(number), title.trim().to_string(), Some(author.trim().to_string()))
            }
            _ => (Some(number), rest.trim().to_string(), None),
        },
        None => (None, name.to_string(), None),
    }
}

/// A folder name Windows accepts, or the reason it does not.
pub fn check_name(name: &str) -> Result<String> {
    let name = name.trim().trim_end_matches(['.', ' ']).to_string();
    let bad = name.chars().find(|c| c.is_control() || "<>:\"/\\|?*".contains(*c));
    if name.is_empty() {
        return Err(Error::new("Hãy đặt tên."));
    }
    if let Some(c) = bad {
        return Err(Error::new(format!("Tên không được có ký tự {c}")));
    }
    if name.chars().count() > 120 {
        return Err(Error::new("Tên dài quá, tối đa 120 ký tự."));
    }
    let stem = name.split('.').next().unwrap_or_default().to_uppercase();
    let numbered = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()));
    if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT") || key(&name) == "overwrite" {
        return Err(Error::new("Windows không cho dùng tên này."));
    }
    if name.starts_with(['+', '-', '*', '#']) {
        return Err(Error::new("Tên không được bắt đầu bằng + - * hoặc #."));
    }
    Ok(name)
}

impl Store {
    /// Opens an installation. The second value names a change that was cut off and put back.
    pub fn open(inst: Instance) -> Result<(Self, Option<String>)> {
        let mut journal = Journal::open(&inst.root, &inst.modlist_path())?;
        // While the game runs its files cannot move; `commit` recovers later instead.
        let recovered = if inst.busy().is_none() { journal.recover()? } else { None };
        let mut store = Self {
            inst, journal, text: String::new(), list: ModList::parse(""), unlisted: Vec::new(), folders: HashSet::new(),
        };
        store.reload()?;
        Ok((store, recovered))
    }

    /// Reads the list and the mod folders again. True when the list had changed.
    pub fn reload(&mut self) -> Result<bool> {
        let bytes = fs::read(self.inst.modlist_path()).explain("Không đọc được danh sách mod.")?;
        let text = String::from_utf8(bytes)
            .map_err(|_| Error::new("Danh sách mod (modlist.txt) bị hỏng nên app không đụng vào."))?;
        let changed = text != self.text;
        self.list = ModList::parse(&text);
        self.text = text;
        let mut names: Vec<String> = fs::read_dir(self.inst.mods_dir())
            .explain("Không mở được thư mục mods.")?
            .flatten()
            // A mod folder may be a link to another drive.
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() || (t.is_symlink() && e.path().is_dir())))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort_by_key(|n| key(n));
        self.folders = names.iter().map(|n| key(n)).collect();
        self.unlisted = names.into_iter().filter(|n| self.list.get(n).is_none()).collect();
        Ok(changed)
    }

    /// The list with folders it does not mention yet added at the end, switched off, which is
    /// what Mod Organizer does with them.
    fn full_list(&self) -> ModList {
        let mut list = self.list.clone();
        for name in &self.unlisted {
            list.add_last(Entry::new(name.clone(), false));
        }
        list
    }

    pub fn lines(&self) -> Vec<Line> {
        self.full_list()
            .shown()
            .map(|entry| {
                let kind = match entry.mark {
                    Mark::Fixed => Kind::Fixed,
                    _ if entry.is_separator() => Kind::Separator,
                    _ => Kind::Mod,
                };
                let (number, title, author) = match kind {
                    Kind::Separator => (None, entry.name.trim_end_matches(SEPARATOR).to_string(), None),
                    _ => split_name(&entry.name),
                };
                Line {
                    missing: kind == Kind::Mod && !self.folders.contains(&key(&entry.name)),
                    on: entry.is_on(),
                    name: entry.name.clone(), title, author, number, kind,
                }
            })
            .collect()
    }

    /// Mods that are switched on, from the lowest priority to the highest.
    pub fn active(&self) -> Vec<String> {
        self.list.shown().filter(|e| e.is_on() && !e.is_separator()).map(|e| e.name.clone()).collect()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.journal.undo_label()
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.journal.redo_label()
    }

    /// Whether opening found a journal it could not read.
    pub fn history_lost(&self) -> bool {
        self.journal.history_lost
    }

    /// Puts back a change that was cut off, if nothing is in the way now. Opening the installation
    /// skips that while the game or Mod Organizer runs.
    pub fn settle(&mut self) -> Result<Option<String>> {
        if self.inst.busy().is_some() {
            return Ok(None);
        }
        let label = self.journal.recover()?;
        if label.is_some() {
            self.reload()?;
        }
        Ok(label)
    }

    /// Everything that changes or uses the mod folders starts here: whatever is worked out from
    /// them must not come from a half-done state.
    pub fn prepare(&mut self) -> Result<()> {
        self.inst.check_can_change()?;
        match self.settle()? {
            Some(label) => Err(Error::new(format!(
                "Lần trước app bị tắt giữa chừng khi \"{label}\". Mọi thứ vừa được trả về như cũ, hãy làm lại thao tác."
            ))),
            None => Ok(()),
        }
    }

    fn change(&mut self, id: u64, label: String, moves: Vec<Move>, edit: impl FnOnce(&mut ModList) -> Result<()>) -> Result<()> {
        self.prepare()?;
        if self.reload()? {
            return Err(Error::new("Danh sách mod vừa được đổi ở ngoài app. Danh sách đã được đọc lại, hãy làm lại thao tác."));
        }
        let mut list = self.full_list();
        edit(&mut list)?;
        let after = list.to_text();
        if after == self.text && moves.is_empty() {
            return Ok(());
        }
        let now = self.text.clone();
        self.journal.commit(id, label, &now, &after, moves)?;
        self.reload()?;
        Ok(())
    }

    pub fn set_on(&mut self, names: &[String], on: bool) -> Result<()> {
        let word = if on { "Bật" } else { "Tắt" };
        let label = self.label(word, names);
        let id = self.journal.next_id();
        self.change(id, label, vec![], |list| {
            list.set_on(names, on);
            Ok(())
        })
    }

    pub fn move_before(&mut self, names: &[String], before: Option<&str>) -> Result<()> {
        let label = self.label("Chuyển", names);
        let id = self.journal.next_id();
        self.change(id, label, vec![], |list| list.move_before(names, before))
    }

    fn label(&self, word: &str, names: &[String]) -> String {
        let title = |n: &String| {
            let group = n.strip_suffix(SEPARATOR);
            group.map(|g| format!("nhóm {g}")).unwrap_or_else(|| split_name(n).1)
        };
        match names {
            [one] => format!("{word} {}", title(one)),
            [first, rest @ ..] if first.ends_with(SEPARATOR) => format!("{word} {} ({} mod)", title(first), rest.len()),
            _ => format!("{word} {} mod", names.len()),
        }
    }

    pub fn add_group(&mut self, title: &str, before: Option<&str>) -> Result<()> {
        self.prepare()?;
        let name = check_name(title)? + SEPARATOR;
        if self.full_list().get(&name).is_some() {
            return Err(Error::new("Đã có nhóm tên này."));
        }
        let id = self.journal.next_id();
        // Mod Organizer keeps a folder for every separator and drops lines without one.
        let ready = self.ready_dir(id);
        fs::create_dir_all(&ready).explain("Không tạo được thư mục cho nhóm.")?;
        let moves = vec![Move { from: self.relative(&ready), to: format!("mods/{name}") }];
        self.change(id, format!("Thêm nhóm {title}"), moves, |list| {
            list.add_last(Entry::new(name.clone(), false));
            match before {
                Some(before) => list.move_before(&[name], Some(before)),
                None => Ok(()),
            }
        })
    }

    pub fn rename(&mut self, name: &str, title: &str) -> Result<()> {
        self.prepare()?;
        let group = name.ends_with(SEPARATOR);
        let new = check_name(title)? + if group { SEPARATOR } else { "" };
        if new == name {
            return Ok(());
        }
        if key(&new) != key(name) && self.folders.contains(&key(&new)) {
            return Err(Error::new("Đã có mod tên này."));
        }
        let id = self.journal.next_id();
        let mut moves = Vec::new();
        if self.inst.mod_dir(name).exists() {
            // Two steps, so that a change of case alone also works.
            let between = format!(".aez/ready/{id}");
            moves.push(Move { from: format!("mods/{name}"), to: between.clone() });
            moves.push(Move { from: between, to: format!("mods/{new}") });
        }
        self.change(id, format!("Đổi tên thành {title}"), moves, |list| list.rename(name, &new))
    }

    /// Takes mods or groups out. Mod folders go to `.aez/trash`, from where undo brings them back.
    pub fn remove(&mut self, names: &[String]) -> Result<()> {
        self.prepare()?;
        let label = self.label("Gỡ", names);
        let id = self.journal.next_id();
        let moves = names
            .iter()
            .filter(|n| self.inst.mod_dir(n).exists())
            .map(|n| Move { from: format!("mods/{n}"), to: format!(".aez/trash/{id}/{n}") })
            .collect();
        self.change(id, label, moves, |list| {
            for name in names {
                list.remove(name);
            }
            Ok(())
        })
    }

    /// An empty place on the mods' drive where a mod is put together before it goes in.
    pub fn ready_dir(&self, id: u64) -> PathBuf {
        self.inst.own_dir().join("ready").join(id.to_string())
    }
    /// Clears what was being put together, unless a change is still half done: then some of the
    /// player's own folders may stand there.
    pub fn drop_ready(&self, dir: &Path) {
        if self.journal.settled() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    pub fn next_id(&mut self) -> u64 {
        self.journal.next_id()
    }
    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.inst.root).unwrap_or(path).to_string_lossy().replace('\\', "/")
    }

    /// Puts a finished mod folder in. An existing mod of that name keeps its place and its switch;
    /// a new one goes last, where it wins, and is switched on.
    pub fn put_in(&mut self, id: u64, name: &str) -> Result<()> {
        self.put_in_with(id, name, vec![], None)
    }

    /// The same, together with other files as one change, called `label`.
    pub fn put_in_with(&mut self, id: u64, name: &str, along: Vec<Move>, label: Option<String>) -> Result<()> {
        self.prepare()?;
        let ready = self.ready_dir(id);
        if !files::has_content(&ready) {
            return Err(Error::new("Mod này không có file nào cho game nên chưa được cài."));
        }
        // Keep the spelling the folder already has.
        let name = self.full_list().get(name).map(|e| e.name.clone()).unwrap_or_else(|| name.to_string());
        let old = self.inst.mod_dir(&name).exists();
        let mut moves = Vec::new();
        if old {
            moves.push(Move { from: format!("mods/{name}"), to: format!(".aez/trash/{id}/{name}") });
        }
        moves.push(Move { from: self.relative(&ready), to: format!("mods/{name}") });
        let word = if old { "Thay" } else { "Cài" };
        let label = label.unwrap_or_else(|| self.label(word, std::slice::from_ref(&name)));
        moves.extend(along);
        self.change(id, label, moves, |list| {
            if list.get(&name).is_none() {
                list.add_last(Entry::new(name.clone(), true));
            }
            Ok(())
        })
    }

    /// Whether a file of the game exists, in the words a FOMOD script uses.
    pub fn file_state(&self) -> impl Fn(&str) -> &'static str {
        let mut places = vec![self.inst.game_dir.clone()];
        places.extend(self.active().iter().map(|n| self.inst.mod_dir(n)));
        move |path| {
            let safe = crate::archive::safe_path(path);
            if safe.is_some_and(|p| places.iter().any(|dir| dir.join(&p).exists())) { "Active" } else { "Missing" }
        }
    }

    /// The number of the change that undo would take back.
    pub fn last_change(&self) -> Option<u64> {
        self.journal.last_change()
    }

    /// Puts prepared files in and makes the list the one asked for. Lines nobody asked for keep
    /// their neighbours and are switched off.
    pub fn take_over(&mut self, id: u64, label: String, moves: Vec<Move>, wishes: &[Wish]) -> Result<()> {
        self.change(id, label, moves, |list| { list.follow(wishes, true); Ok(()) })
    }

    /// The same for a list that was worked out from this one, so it names every line. `gone` are the
    /// old names of mods that have another one now.
    pub fn replace_list(&mut self, id: u64, label: String, moves: Vec<Move>, wishes: &[Wish], gone: &HashSet<String>) -> Result<()> {
        self.change(id, label, moves, |list| {
            for name in gone {
                list.remove(name);
            }
            list.follow(wishes, false);
            Ok(())
        })
    }

    pub fn undo(&mut self) -> Result<Option<String>> {
        self.prepare()?;
        let label = self.journal.undo();
        self.reload()?;
        label
    }
    pub fn redo(&mut self) -> Result<Option<String>> {
        self.prepare()?;
        let label = self.journal.redo();
        self.reload()?;
        label
    }

    /// Mods that are switched on but give the game nothing.
    pub fn check(&self) -> Vec<Finding> {
        use rayon::prelude::*;
        self.active()
            .into_par_iter()
            .filter_map(|name| {
                let dir = self.inst.mod_dir(&name);
                let trouble = if !dir.is_dir() {
                    Trouble::Missing
                } else if !files::has_content(&dir) {
                    Trouble::Empty
                } else {
                    return None;
                };
                let title = split_name(&name).1;
                let known = EMPTY_FOR_EVERYONE.iter().find(|(part, _)| key(&title).contains(part));
                let expected = known.filter(|_| matches!(trouble, Trouble::Empty)).map(|(_, why)| why.to_string());
                Some(Finding { name, title, trouble, expected })
            })
            .collect()
    }

    /// Mods without files that installing the right archive would mend, switched off ones without a
    /// folder included.
    pub fn broken(&self) -> Vec<String> {
        let found: HashSet<String> = self.check().into_iter().filter(|f| f.expected.is_none()).map(|f| f.name).collect();
        self.lines().into_iter().filter(|l| l.missing || found.contains(&l.name)).map(|l| l.name).collect()
    }

    pub fn conflicts(&self) -> Conflicts {
        Conflicts::scan(&self.inst.mods_dir(), self.active())
    }

    /// An update also puts files of the game folder aside, on that folder's drive.
    fn old_copies_dirs(&self) -> [PathBuf; 4] {
        let (own, game) = (self.inst.own_dir(), self.inst.game_dir.join(".aez"));
        [own.join("trash"), own.join("ready"), game.join("trash"), game.join("ready")]
    }

    /// Bytes held by old copies that undo still needs.
    pub fn old_copies_size(&self) -> u64 {
        self.old_copies_dirs()
            .into_iter()
            .flat_map(|d| walkdir::WalkDir::new(d).into_iter().flatten())
            .filter_map(|e| e.metadata().ok().filter(|m| m.is_file()).map(|m| m.len()))
            .sum()
    }

    /// Deletes the old copies for good. Undo has nothing left afterwards.
    pub fn delete_old_copies(&mut self) -> Result<()> {
        self.prepare()?;
        self.journal.forget()?;
        for dir in self.old_copies_dirs() {
            if dir.exists() {
                fs::remove_dir_all(&dir).explain("Chưa xóa hết được bản cũ.")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_names_the_gamma_installer_makes() {
        assert_eq!(split_name("461- GAMMA Pack - GIMP - andtheherois"), (Some(461), "GAMMA Pack - GIMP".into(), Some("andtheherois".into())));
        assert_eq!(split_name("Anh Em Zone Fixpack"), (None, "Anh Em Zone Fixpack".into(), None));
        assert_eq!(split_name("xr - thing"), (None, "xr - thing".into(), None));
        assert_eq!(split_name("12- Alone"), (Some(12), "Alone".into(), None));
    }

    #[test]
    fn refuses_names_windows_refuses() {
        for bad in ["", " . ", "a/b", "a:b", "nul", "COM1.x", "overwrite", "a\nb", "-x"] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(check_name(" Súng mới. ").unwrap(), "Súng mới");
        assert!(check_name("Command").is_ok());
    }
}
