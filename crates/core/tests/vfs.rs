//! Runs a real program through usvfs. Needs `usvfs_x64.dll` from a Mod Organizer folder
//! (`AEZ_MO2`, default `G:\GAMMA`); without one the test says so and passes.
#![cfg(windows)]
use aez_core::vfs::{library, run, LaunchPlan};
use std::fs;
use std::path::{Path, PathBuf};

fn put(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn probe() -> PathBuf {
    let me = std::env::current_exe().unwrap();
    me.ancestors().map(|dir| dir.join("aez-probe.exe")).find(|p| p.exists()).unwrap_or_default()
}

#[test]
fn a_program_sees_the_mods_in_priority_order() {
    let usvfs = library(Path::new(&std::env::var("AEZ_MO2").unwrap_or_else(|_| "G:\\GAMMA".into())));
    if !usvfs.exists() || !probe().exists() {
        eprintln!("SKIPPED: needs {} and {}", usvfs.display(), probe().display());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path().join("Game có dấu");
    let mods = tmp.path().join("mods");
    put(game.join("gamedata/shared.txt"), "game");
    put(game.join("gamedata/only_game.txt"), "game");
    fs::create_dir_all(game.join("appdata")).unwrap();
    put(mods.join("A/gamedata/shared.txt"), "A");
    put(mods.join("A/gamedata/only_a.txt"), "A");
    put(mods.join("B's mod/gamedata/shared.txt"), "B");
    put(mods.join("B's mod/gamedata/only_b.txt"), "B");
    put(mods.join("Off/gamedata/off.txt"), "off");
    let report = tmp.path().join("report.txt");
    let plan = LaunchPlan {
        usvfs,
        game_dir: game.clone(),
        mods: vec![mods.join("A"), mods.join("B's mod")],
        overwrite: tmp.path().join("overwrite"),
        exe: probe(),
        args: format!("\"{}\" \"{}\"", game.display(), report.display()),
        working_dir: game.clone(),
        steam_app_id: Some("480".into()),
        log: tmp.path().join("logs/usvfs.log"),
    };
    let mut pid = 0;
    let code = run(&plan, |p| pid = p).unwrap();
    assert_eq!(code, 0);
    assert_ne!(pid, 0);
    let seen = fs::read_to_string(&report).unwrap();
    assert!(seen.contains("shared.txt=B\n"), "{seen}");
    assert!(seen.contains("only_a.txt=A\n"), "{seen}");
    assert!(seen.contains("only_b.txt=B\n"), "{seen}");
    assert!(seen.contains("only_game.txt=game\n"), "{seen}");
    assert!(seen.contains("off.txt=MISSING\n"), "{seen}");
    assert!(seen.contains("list=") && seen.contains("only_a.txt,only_b.txt,only_game.txt,shared.txt"), "{seen}");
    assert!(seen.contains("appid=480"), "{seen}");
    // New files land in overwrite, saves in the real appdata, and the game folder stays clean.
    assert!(tmp.path().join("overwrite/gamedata/made_by_game.txt").exists());
    assert!(!game.join("gamedata/made_by_game.txt").exists());
    assert!(game.join("appdata/save.txt").exists());
    assert_eq!(fs::read_to_string(game.join("gamedata/shared.txt")).unwrap(), "game");
}
