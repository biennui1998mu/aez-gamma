//! Works out how to start the game: which program, which arguments, which mods.
use crate::error::{Error, Explain, Result};
use crate::instance::Instance;
use crate::vfs::{self, LaunchPlan};
use std::fs;
use std::path::{Path, PathBuf};

/// The game's own settings window, which writes the choices read below.
pub const SETTINGS_WINDOW: &str = "AnomalyLauncher.exe";

/// The program the game's settings window would start, from what the player last chose there.
pub fn chosen_exe(game_dir: &Path) -> String {
    let text = fs::read_to_string(game_dir.join("AnomalyLauncher.cfg")).unwrap_or_default();
    let has = |word: &str| text.lines().any(|l| l.trim() == word);
    let renderer = ["DX8", "DX9", "DX10", "DX11"].into_iter().find(|r| has(r)).unwrap_or("DX11");
    let avx = if text.is_empty() || has("AVX") { "AVX" } else { "" };
    let exe = format!("bin/Anomaly{renderer}{avx}.exe");
    if game_dir.join(&exe).is_file() { exe } else { "bin/AnomalyDX11.exe".into() }
}

/// Programs in the game folder that can be started.
pub fn choices(game_dir: &Path) -> Vec<String> {
    let mut list: Vec<String> = fs::read_dir(game_dir.join("bin")).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_lowercase().starts_with("anomalydx") && n.to_lowercase().ends_with(".exe"))
        .map(|n| format!("bin/{n}")).collect();
    // DX11 before DX8, and 10 after 9.
    list.sort_by_key(|n| {
        let digits: String = n.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
        (std::cmp::Reverse(digits.parse::<u32>().unwrap_or(0)), !n.contains("AVX"))
    });
    list
}

/// The arguments the settings window saved, such as `-smap2048`. Only plain switches are passed on.
fn arguments(game_dir: &Path) -> String {
    let text = fs::read_to_string(game_dir.join("commandline.txt")).unwrap_or_default();
    let plain = |w: &&str| w.starts_with('-') && w[1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    text.split_whitespace().filter(plain).collect::<Vec<_>>().join(" ")
}

/// `active` runs from the lowest priority to the highest. Mods without a folder are left out.
pub fn plan(inst: &Instance, active: &[String], exe: &str, steam_app_id: Option<String>) -> Result<LaunchPlan> {
    let usvfs = vfs::library(&inst.root);
    if !usvfs.is_file() {
        return Err(Error::new("Thiếu file usvfs_x64.dll trong thư mục GAMMA, nên không nạp được mod."));
    }
    let allowed = exe == SETTINGS_WINDOW || choices(&inst.game_dir).iter().any(|c| c.eq_ignore_ascii_case(exe));
    let path = inst.game_dir.join(exe);
    if !allowed || !path.is_file() {
        return Err(Error::new(format!("Không thấy {exe} trong thư mục game.")));
    }
    // The game crashes when it finds this file only in the virtual folder.
    let cache = inst.game_dir.join("gamedata/configs/cache_dbg.ltx");
    if !cache.exists() {
        fs::create_dir_all(cache.parent().expect("has a parent")).explain("Không ghi được vào thư mục game.")?;
        fs::write(&cache, "").explain("Không ghi được vào thư mục game.")?;
    }
    fs::create_dir_all(inst.game_dir.join("appdata")).explain("Không ghi được vào thư mục game.")?;
    Ok(LaunchPlan {
        usvfs,
        game_dir: inst.game_dir.clone(),
        mods: active.iter().map(|n| inst.mod_dir(n)).filter(|p| p.is_dir()).collect(),
        overwrite: inst.overwrite_dir(),
        working_dir: path.parent().map_or_else(PathBuf::new, Path::to_path_buf),
        args: if exe == SETTINGS_WINDOW { String::new() } else { arguments(&inst.game_dir) },
        exe: path,
        steam_app_id,
        log: inst.own_dir().join("logs/play.log"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_games_own_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("bin")).unwrap();
        for exe in ["DX11AVX", "DX11", "DX9", "DX10AVX"] {
            fs::write(dir.join(format!("bin/Anomaly{exe}.exe")), "").unwrap();
        }
        assert_eq!(chosen_exe(dir), "bin/AnomalyDX11AVX.exe");
        fs::write(dir.join("AnomalyLauncher.cfg"), "-smap2048\r\nDX9\r\nNOAVX\r\n0\r\n").unwrap();
        assert_eq!(chosen_exe(dir), "bin/AnomalyDX9.exe");
        fs::write(dir.join("AnomalyLauncher.cfg"), "-smap2048\r\nDX8\r\nAVX\r\n").unwrap();
        assert_eq!(chosen_exe(dir), "bin/AnomalyDX11.exe", "a program that is not there");
        assert_eq!(choices(dir), ["bin/AnomalyDX11AVX.exe", "bin/AnomalyDX11.exe", "bin/AnomalyDX10AVX.exe", "bin/AnomalyDX9.exe"]);
        fs::write(dir.join("commandline.txt"), "-smap2048 -dbg \"& calc\" -x;y\r\n").unwrap();
        assert_eq!(arguments(dir), "-smap2048 -dbg");
    }
}
