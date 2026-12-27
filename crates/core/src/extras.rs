//! What travels with a list when the player wants it: the settings of MCM and the newest saves.
use crate::instance::Instance;
use crate::hash::Wanted;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// What the player wants to send, or to take over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    pub xrrazom: bool,
    pub mcm: bool,
    pub saves: bool,
}

impl Default for Extras {
    fn default() -> Self {
        Self { xrrazom: true, mcm: true, saves: true }
    }
}

/// Every save ever sent stays in the history of the repository, so only the newest go.
pub const SAVES: usize = 5;
/// The save, what scripts keep beside it, and its picture.
const SAVE_TYPES: &[&str] = &["scop", "scoc", "dds"];
const MCM: &str = "gamedata/configs/axr_options.ltx";

/// A save as it is named in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub name: String,
    /// Seconds since 1970.
    pub time: u64,
}

pub struct Save {
    pub saved: Saved,
    pub files: Vec<(String, Wanted)>,
}

pub fn saves_dir(inst: &Instance) -> PathBuf {
    inst.game_dir.join("appdata/savedgames")
}

/// The name of a save and the kind of file, for a file that belongs to one.
pub fn save_part(file: &str) -> Option<(&str, String)> {
    let (name, kind) = file.rsplit_once('.')?;
    let kind = kind.to_lowercase();
    (!name.trim().is_empty() && SAVE_TYPES.contains(&kind.as_str())).then_some((name, kind))
}

/// All saves here, the newest first.
pub fn saves(inst: &Instance) -> Vec<Save> {
    let mut found: BTreeMap<String, Save> = BTreeMap::new();
    for entry in fs::read_dir(saves_dir(inst)).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some((name, kind)) = save_part(&file) else { continue };
        let Some(wanted) = Wanted::new(entry.path()).filter(|_| entry.path().is_file()) else { continue };
        let save = found.entry(name.to_lowercase()).or_insert_with(|| Save { saved: Saved { name: name.to_string(), time: 0 }, files: vec![] });
        if kind == "scop" {
            save.saved.time = wanted.seconds();
        }
        save.files.push((file.clone(), wanted));
    }
    // A picture without its save is nothing.
    let mut found: Vec<Save> = found.into_values().filter(|s| s.files.iter().any(|(f, _)| save_part(f).is_some_and(|(_, k)| k == "scop"))).collect();
    found.sort_by_key(|s| std::cmp::Reverse(s.saved.time));
    found
}

/// Where the game reads the settings of MCM from and writes them to, with these mods switched on,
/// the winning one first.
pub fn mcm_file<'a>(inst: &Instance, winning: impl Iterator<Item = &'a str>) -> Option<PathBuf> {
    std::iter::once(inst.overwrite_dir()).chain(winning.map(|name| inst.mod_dir(name))).map(|dir| dir.join(MCM)).find(|p| p.is_file())
}

/// Without such a file the game makes one here.
pub fn new_mcm_file(inst: &Instance) -> PathBuf {
    inst.overwrite_dir().join(MCM)
}
