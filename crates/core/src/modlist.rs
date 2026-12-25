//! Mod Organizer's `modlist.txt`.
//!
//! In the file the highest priority comes first and a separator comes after its mods. On screen it
//! is the other way round: the lowest priority first, each separator above its mods, and a mod
//! further down wins. Everything public here uses the order on screen.
use crate::error::{Error, Result};
use std::collections::HashSet;

pub const SEPARATOR: &str = "_separator";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    On,
    Off,
    /// `*`: content Mod Organizer manages itself.
    Fixed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub mark: Mark,
    /// Comments and blank lines that stood before this line in the file.
    raw_before: Vec<String>,
}

impl Entry {
    pub fn new(name: impl Into<String>, on: bool) -> Self {
        Self { name: name.into(), mark: if on { Mark::On } else { Mark::Off }, raw_before: Vec::new() }
    }
    pub fn is_separator(&self) -> bool {
        self.name.ends_with(SEPARATOR)
    }
    pub fn is_on(&self) -> bool {
        self.mark == Mark::On
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModList {
    bom: bool,
    eol: &'static str,
    ends_with_eol: bool,
    /// Comments at the top of the file. They stay on top whatever moves.
    head: Vec<String>,
    /// In the order of the file.
    entries: Vec<Entry>,
    tail: Vec<String>,
}

/// Windows treats names that differ only in case as the same folder.
pub fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl ModList {
    pub fn parse(text: &str) -> Self {
        let bom = text.starts_with('\u{feff}');
        let text = text.trim_start_matches('\u{feff}');
        let eol = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let ends_with_eol = text.is_empty() || text.ends_with(eol);
        let body = text.strip_suffix(eol).unwrap_or(text);
        let mut head = Vec::new();
        let mut entries: Vec<Entry> = Vec::new();
        let mut raw = Vec::new();
        if !text.is_empty() {
            for line in body.split(eol) {
                let mark = match line.as_bytes().first() {
                    Some(b'+') => Some(Mark::On),
                    Some(b'-') => Some(Mark::Off),
                    Some(b'*') => Some(Mark::Fixed),
                    _ => None,
                };
                match mark {
                    Some(mark) if line.len() > 1 => {
                        if entries.is_empty() {
                            head = std::mem::take(&mut raw);
                        }
                        entries.push(Entry { name: line[1..].to_string(), mark, raw_before: std::mem::take(&mut raw) });
                    }
                    _ => raw.push(line.to_string()),
                }
            }
        }
        if entries.is_empty() {
            head = std::mem::take(&mut raw);
        }
        Self { bom, eol, ends_with_eol, head, entries, tail: raw }
    }

    pub fn to_text(&self) -> String {
        let mut lines: Vec<String> = self.head.clone();
        for entry in &self.entries {
            lines.extend(entry.raw_before.iter().cloned());
            let mark = match entry.mark {
                Mark::On => '+',
                Mark::Off => '-',
                Mark::Fixed => '*',
            };
            lines.push(format!("{mark}{}", entry.name));
        }
        lines.extend(self.tail.iter().cloned());
        let mut text = String::new();
        if self.bom {
            text.push('\u{feff}');
        }
        text.push_str(&lines.join(self.eol));
        if self.ends_with_eol && !lines.is_empty() {
            text.push_str(self.eol);
        }
        text
    }

    /// Lowest priority first, as on screen.
    pub fn shown(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        let wanted = key(name);
        self.entries.iter().find(|e| key(&e.name) == wanted)
    }

    pub fn set_on(&mut self, names: &[String], on: bool) {
        let wanted: HashSet<String> = names.iter().map(|n| key(n)).collect();
        for entry in &mut self.entries {
            if entry.mark != Mark::Fixed && !entry.is_separator() && wanted.contains(&key(&entry.name)) {
                entry.mark = if on { Mark::On } else { Mark::Off };
            }
        }
    }

    /// Moves the named lines, keeping their order among themselves, to just above `before` on
    /// screen, or to the very end when `before` is `None`.
    pub fn move_before(&mut self, names: &[String], before: Option<&str>) -> Result<()> {
        let wanted: HashSet<String> = names.iter().map(|n| key(n)).collect();
        let mut shown: Vec<Entry> = self.entries.drain(..).rev().collect();
        // Dropping onto a line that is itself moving means: before the first line after it that stays.
        let target = before.map(|name| {
            let at = shown.iter().position(|e| key(&e.name) == key(name));
            at.map(|at| shown[at..].iter().find(|e| !wanted.contains(&key(&e.name))).map(|e| key(&e.name)))
        });
        let target = match target {
            Some(None) => {
                self.entries = shown.into_iter().rev().collect();
                return Err(Error::new("Không thấy chỗ cần chuyển tới trong danh sách mod."));
            }
            Some(Some(found)) => found,
            None => None,
        };
        let (moving, mut staying): (Vec<Entry>, Vec<Entry>) =
            shown.drain(..).partition(|e| wanted.contains(&key(&e.name)));
        let at = target
            .and_then(|name| staying.iter().position(|e| key(&e.name) == name))
            .unwrap_or(staying.len());
        staying.splice(at..at, moving);
        self.entries = staying.into_iter().rev().collect();
        Ok(())
    }

    /// Takes the order and the switches of `wishes`, given as on screen, adding lines that are new.
    /// Lines `wishes` does not name stay right above what they stood above.
    pub fn follow(&mut self, wishes: &[crate::store::Wish], others_off: bool) {
        let shown: Vec<Entry> = self.entries.drain(..).rev().collect();
        let mut old: std::collections::HashMap<String, Entry> = shown.iter().map(|e| (key(&e.name), e.clone())).collect();
        let mut result: Vec<Entry> = Vec::with_capacity(shown.len());
        let mut placed: HashSet<String> = HashSet::new();
        for wish in wishes {
            if !placed.insert(key(&wish.name)) {
                continue;
            }
            let mut entry = old.remove(&key(&wish.name)).unwrap_or_else(|| Entry::new(wish.name.clone(), false));
            if entry.mark != Mark::Fixed && !entry.is_separator() {
                entry.mark = if wish.on { Mark::On } else { Mark::Off };
            }
            result.push(entry);
        }
        let mut below: Option<String> = None;
        for mut entry in shown.into_iter().rev() {
            let name = key(&entry.name);
            if !placed.contains(&name) {
                if others_off && entry.mark == Mark::On && !entry.is_separator() {
                    entry.mark = Mark::Off;
                }
                let at = below.as_ref().and_then(|b| result.iter().position(|e| key(&e.name) == *b)).unwrap_or(result.len());
                result.insert(at, entry);
            }
            below = Some(name);
        }
        self.entries = result.into_iter().rev().collect();
    }

    /// Adds a line at the end of the screen, where it wins over everything above it.
    pub fn add_last(&mut self, entry: Entry) {
        self.entries.insert(0, entry);
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let wanted = key(name);
        let count = self.entries.len();
        self.entries.retain(|e| key(&e.name) != wanted);
        self.entries.len() != count
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        if key(from) != key(to) && self.get(to).is_some() {
            return Err(Error::new(format!("Đã có tên \"{}\" trong danh sách.", to.trim_end_matches(SEPARATOR))));
        }
        let wanted = key(from);
        match self.entries.iter_mut().find(|e| key(&e.name) == wanted) {
            Some(entry) => {
                entry.name = to.to_string();
                Ok(())
            }
            None => Err(Error::new(format!("Không thấy \"{from}\" trong danh sách."))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // On screen: [G1] a b [Empty] [G2] c d
    const LIST: &str = "# header\r\n+d\r\n-c\r\n-G2_separator\r\n-Empty_separator\r\n+b\r\n+a\r\n-G1_separator\r\n";

    fn names(list: &ModList) -> Vec<&str> {
        list.shown().map(|e| e.name.trim_end_matches(SEPARATOR)).collect()
    }
    fn s(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn writes_back_exactly_what_it_read() {
        for text in [LIST, "", "+a", "+a\r\n", "\u{feff}# x\n+a\n\n-b\n# end", "# only\r\n", "\r\n+a\r\n\r\n", "+a\r\n+a\r\n"] {
            assert_eq!(ModList::parse(text).to_text(), text, "{text:?}");
        }
    }

    #[test]
    fn shows_the_lowest_priority_first() {
        assert_eq!(names(&ModList::parse(LIST)), ["G1", "a", "b", "Empty", "G2", "c", "d"]);
    }

    #[test]
    fn moves_one_line() {
        let mut list = ModList::parse(LIST);
        list.move_before(&s(&["d"]), Some("a")).unwrap();
        assert_eq!(names(&list), ["G1", "d", "a", "b", "Empty", "G2", "c"]);
        assert!(list.to_text().starts_with("# header\r\n-c\r\n"));
    }

    #[test]
    fn moves_several_lines_in_their_own_order() {
        let mut list = ModList::parse(LIST);
        list.move_before(&s(&["d", "a"]), Some("G2_separator")).unwrap();
        assert_eq!(names(&list), ["G1", "b", "Empty", "a", "d", "G2", "c"]);
        list.move_before(&s(&["b", "G1_separator"]), None).unwrap();
        assert_eq!(names(&list), ["Empty", "a", "d", "G2", "c", "G1", "b"]);
    }

    #[test]
    fn moves_into_an_empty_group() {
        let mut list = ModList::parse(LIST);
        list.move_before(&s(&["a"]), Some("G2_separator")).unwrap();
        assert_eq!(names(&list), ["G1", "b", "Empty", "a", "G2", "c", "d"]);
    }

    #[test]
    fn dropping_a_line_on_itself_changes_nothing() {
        let mut list = ModList::parse(LIST);
        list.move_before(&s(&["a", "b"]), Some("a")).unwrap();
        assert_eq!(list.to_text(), LIST);
        list.move_before(&s(&["c", "d"]), Some("c")).unwrap();
        assert_eq!(list.to_text(), LIST);
    }

    #[test]
    fn an_unknown_target_leaves_the_list_alone() {
        let mut list = ModList::parse(LIST);
        assert!(list.move_before(&s(&["a"]), Some("nowhere")).is_err());
        assert_eq!(list.to_text(), LIST);
    }

    #[test]
    fn switches_mods_but_not_separators_or_fixed_lines() {
        let mut list = ModList::parse("*DLC\r\n+a\r\n-G_separator\r\n");
        list.set_on(&s(&["A", "DLC", "G_separator"]), true);
        assert_eq!(list.to_text(), "*DLC\r\n+a\r\n-G_separator\r\n");
        list.set_on(&s(&["A"]), false);
        assert_eq!(list.to_text(), "*DLC\r\n-a\r\n-G_separator\r\n");
    }

    #[test]
    fn renames_without_making_two_of_a_name() {
        let mut list = ModList::parse(LIST);
        assert!(list.rename("a", "B").is_err());
        list.rename("a", "A").unwrap();
        list.rename("Empty_separator", "Đồ mới_separator").unwrap();
        assert_eq!(names(&list), ["G1", "A", "b", "Đồ mới", "G2", "c", "d"]);
    }

    #[test]
    fn adds_the_winner_last_on_screen() {
        let mut list = ModList::parse(LIST);
        list.add_last(Entry::new("new", true));
        assert_eq!(names(&list).last(), Some(&"new"));
        assert!(list.to_text().starts_with("# header\r\n+new\r\n+d\r\n"));
        assert!(list.remove("NEW"));
        assert_eq!(list.to_text(), LIST);
    }
}
