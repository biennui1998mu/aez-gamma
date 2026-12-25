//! A Mod Organizer folder with G.A.M.M.A. in it, and the game it belongs to.
use crate::error::{Error, Explain, Result};
use crate::ini::Ini;
use crate::procs;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Instance {
    /// The folder with `ModOrganizer.exe`, `mods` and `profiles`.
    pub root: PathBuf,
    pub game_dir: PathBuf,
    pub profile: String,
    pub steam_app_id: Option<String>,
}

/// Whether `path` lies inside `dir`, however the two are written.
fn inside(path: &Path, dir: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase() + "\\";
    norm(path).starts_with(&norm(dir))
}

impl Instance {
    /// Opens the folder the player points at. A folder one level above or below also works.
    pub fn open(folder: &Path) -> Result<Self> {
        let candidates = [folder.to_path_buf(), folder.join("GAMMA"), folder.parent().map(|p| p.join("GAMMA")).unwrap_or_default()];
        let root = candidates
            .into_iter()
            .find(|p| p.join("ModOrganizer.ini").is_file() && p.join("mods").is_dir())
            .ok_or_else(|| Error::new("Thư mục này không có G.A.M.M.A. Hãy chọn thư mục chứa file ModOrganizer.exe, thường tên là GAMMA."))?;
        let ini = fs::read(root.join("ModOrganizer.ini")).explain("Không đọc được ModOrganizer.ini.")?;
        let ini = Ini::parse(&String::from_utf8_lossy(&ini));
        let game_dir = ini
            .text("general/gamepath")
            .map(PathBuf::from)
            .filter(|p| p.join("bin").is_dir())
            // The folder may have been moved to another drive together with the game.
            .or_else(|| root.parent().map(|p| p.join("Anomaly")).filter(|p| p.join("bin").is_dir()))
            .ok_or_else(|| Error::new("Không thấy thư mục game Anomaly mà G.A.M.M.A. đang dùng."))?;
        let mut profile = ini.text("general/selected_profile").unwrap_or_default();
        if !root.join("profiles").join(&profile).join("modlist.txt").is_file() || profile.is_empty() {
            profile = "G.A.M.M.A".into();
        }
        if !root.join("profiles").join(&profile).join("modlist.txt").is_file() {
            return Err(Error::new("Không thấy danh sách mod (modlist.txt) của G.A.M.M.A."));
        }
        let steam_app_id = (1..=20)
            .filter(|i| ini.text(&format!("customexecutables/{i}\\binary")).is_some_and(|b| b.to_lowercase().contains("anomaly")))
            .find_map(|i| ini.text(&format!("customexecutables/{i}\\steamappid")))
            .filter(|id| id.bytes().all(|b| b.is_ascii_digit()));
        Ok(Self { root, game_dir, profile, steam_app_id })
    }

    pub fn mods_dir(&self) -> PathBuf {
        self.root.join("mods")
    }
    pub fn mod_dir(&self, name: &str) -> PathBuf {
        self.mods_dir().join(name)
    }
    pub fn modlist_path(&self) -> PathBuf {
        self.root.join("profiles").join(&self.profile).join("modlist.txt")
    }
    pub fn overwrite_dir(&self) -> PathBuf {
        self.root.join("overwrite")
    }
    pub fn installer_dir(&self) -> PathBuf {
        self.root.join(".Grok's Modpack Installer")
    }
    /// This app's own files: old copies, work in progress, the undo journal, logs.
    /// On the same drive as the mods, so putting a mod in place is a rename.
    pub fn own_dir(&self) -> PathBuf {
        self.root.join(".aez")
    }

    pub fn gamma_version(&self) -> Option<String> {
        fs::read_to_string(self.installer_dir().join("G.A.M.M.A_definition_version.txt"))
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty() && t.len() < 20)
    }

    /// The program that would undo or trip over a change made now, in words for the player.
    pub fn busy(&self) -> Option<Busy> {
        let mut busy = None;
        for (name, path) in procs::running() {
            let lower = name.to_lowercase();
            // Without a path (the program runs as administrator) assume it is ours: waiting is safe.
            let here = |dir: &Path| path.as_deref().is_none_or(|p| inside(p, dir));
            if lower.starts_with("anomaly") && here(&self.game_dir) {
                return Some(Busy::Game);
            }
            if lower == "modorganizer.exe" && here(&self.root) {
                busy = Some(Busy::ModOrganizer);
            } else if lower.starts_with("g.a.m.m.a") && busy.is_none() && here(&self.root) {
                busy = Some(Busy::GammaLauncher);
            }
        }
        busy
    }

    pub fn check_can_change(&self) -> Result<()> {
        match self.busy() {
            None => Ok(()),
            Some(Busy::Game) => Err(Error::new("Game đang mở. Thoát game rồi hãy đổi mod.")),
            Some(Busy::ModOrganizer) => Err(Error::new("Mod Organizer đang mở và sẽ ghi đè thay đổi. Đóng nó rồi làm lại.")),
            Some(Busy::GammaLauncher) => Err(Error::new("GAMMA Launcher đang mở. Đóng nó rồi làm lại.")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Busy {
    Game,
    ModOrganizer,
    GammaLauncher,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_a_longer_name_is_not_inside() {
        assert!(inside(Path::new("g:/gamma/ModOrganizer.exe"), Path::new("G:\\GAMMA")));
        assert!(!inside(Path::new("G:\\GAMMA2\\ModOrganizer.exe"), Path::new("G:\\GAMMA")));
    }
}
