//! What a mod puts into the game.
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;
use walkdir::WalkDir;

/// The folders of a mod that the game reads.
pub const GAME_DIRS: &[&str] = &["gamedata", "db", "appdata", "bin"];

pub fn is_game_dir(name: &str) -> bool {
    GAME_DIRS.iter().any(|d| d.eq_ignore_ascii_case(name))
}

fn walk(mod_dir: &Path) -> impl Iterator<Item = walkdir::DirEntry> + '_ {
    GAME_DIRS
        .iter()
        .flat_map(move |dir| WalkDir::new(mod_dir.join(dir)).into_iter().flatten())
        .filter(|e| e.file_type().is_file() && !e.file_name().to_string_lossy().ends_with(".mohidden"))
}

/// Whether the mod has at least one file for the game. A folder alone proves nothing: a failed
/// download leaves the folder and no files.
pub fn has_content(mod_dir: &Path) -> bool {
    walk(mod_dir).next().is_some()
}

/// Paths below the mod folder, lower case, with `/`.
pub fn game_files(mod_dir: &Path) -> Vec<String> {
    walk(mod_dir)
        .filter_map(|e| Some(e.path().strip_prefix(mod_dir).ok()?.to_string_lossy().replace('\\', "/").to_lowercase()))
        .collect()
}

/// Which mods supply which files. Mods are given from the lowest priority to the highest.
pub struct Conflicts {
    names: Vec<String>,
    files: Vec<Vec<String>>,
    owners: HashMap<String, Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Overlap {
    pub name: String,
    pub files: Vec<String>,
    pub count: usize,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ModConflicts {
    pub total: usize,
    /// Files of other mods that this mod replaces.
    pub wins: Vec<Overlap>,
    /// Files of this mod that a mod further down replaces.
    pub loses: Vec<Overlap>,
}

/// More than this many paths per pair of mods is no use on screen.
const SHOWN_FILES: usize = 200;

impl Conflicts {
    pub fn scan(mods_dir: &Path, names: Vec<String>) -> Self {
        let files: Vec<Vec<String>> = names.par_iter().map(|n| game_files(&mods_dir.join(n))).collect();
        let mut owners: HashMap<String, Vec<u32>> = HashMap::new();
        for (index, list) in files.iter().enumerate() {
            for file in list {
                owners.entry(file.clone()).or_default().push(index as u32);
            }
        }
        // A file with one owner is no conflict, and most files have one.
        owners.retain(|_, who| who.len() > 1);
        Self { names, files, owners }
    }

    pub fn of(&self, name: &str) -> Option<ModConflicts> {
        let me = self.names.iter().position(|n| n == name)?;
        let mut wins: HashMap<u32, Vec<String>> = HashMap::new();
        let mut loses: HashMap<u32, Vec<String>> = HashMap::new();
        for file in &self.files[me] {
            let Some(who) = self.owners.get(file) else { continue };
            for &other in who {
                if (other as usize) < me {
                    wins.entry(other).or_default().push(file.clone());
                }
            }
            // Only the last mod decides what the game reads.
            let last = *who.last().expect("more than one owner");
            if last as usize > me {
                loses.entry(last).or_default().push(file.clone());
            }
        }
        let list = |map: HashMap<u32, Vec<String>>| {
            let mut list: Vec<Overlap> = map
                .into_iter()
                .map(|(i, mut files)| {
                    files.sort();
                    let count = files.len();
                    files.truncate(SHOWN_FILES);
                    Overlap { name: self.names[i as usize].clone(), files, count }
                })
                .collect();
            list.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
            list
        };
        Some(ModConflicts { total: self.files[me].len(), wins: list(wins), loses: list(loses) })
    }

    pub fn file_count(&self) -> usize {
        self.files.iter().map(Vec::len).sum()
    }
}
