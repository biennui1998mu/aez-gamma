//! Reads the installation named by `AEZ_REAL` and compares. Never writes to it.
//! `AEZ_REAL=G:\GAMMA cargo test -p aez-core --test real -- --ignored --nocapture`
use aez_core::{files::Conflicts, modlist::ModList, vfs, Instance};
use std::time::Instant;

fn real() -> Instance {
    Instance::open(std::path::Path::new(&std::env::var("AEZ_REAL").expect("AEZ_REAL"))).unwrap()
}

#[test]
#[ignore]
fn list_and_files() {
    let inst = real();
    println!("{inst:?} version {:?} busy {:?}", inst.gamma_version(), inst.busy());
    let text = std::fs::read_to_string(inst.modlist_path()).unwrap();
    let list = ModList::parse(&text);
    assert_eq!(list.to_text(), text);
    let active: Vec<String> = list.shown().filter(|e| e.is_on() && !e.is_separator()).map(|e| e.name.clone()).collect();
    println!("lines {} active {}", list.shown().count(), active.len());
    let start = Instant::now();
    let empty: Vec<_> = active.iter().filter(|n| !aez_core::files::has_content(&inst.mod_dir(n))).collect();
    println!("quick check {:?}, empty: {empty:?}", start.elapsed());
    let start = Instant::now();
    let conflicts = Conflicts::scan(&inst.mods_dir(), active.clone());
    println!("full scan {:?}, {} files", start.elapsed(), conflicts.file_count());
    let last = conflicts.of(active.last().unwrap()).unwrap();
    println!("{}: {} files, wins over {} mods", active.last().unwrap(), last.total, last.wins.len());
}

/// All real mods over an empty game folder: how long until the program starts.
#[test]
#[ignore]
fn launch_time() {
    let inst = real();
    let list = ModList::parse(&std::fs::read_to_string(inst.modlist_path()).unwrap());
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path().join("game");
    std::fs::create_dir_all(game.join("appdata")).unwrap();
    std::fs::create_dir_all(game.join("gamedata")).unwrap();
    let me = std::env::current_exe().unwrap();
    let probe = me.ancestors().map(|d| d.join("aez-probe.exe")).find(|p| p.exists()).expect("build aez-probe first");
    let report = tmp.path().join("report.txt");
    let start = Instant::now();
    let plan = vfs::LaunchPlan {
        usvfs: vfs::library(&inst.root), game_dir: game.clone(),
        mods: list.shown().filter(|e| e.is_on() && !e.is_separator()).map(|e| inst.mod_dir(&e.name)).filter(|p| p.is_dir()).collect(),
        overwrite: tmp.path().join("overwrite"), exe: probe,
        args: format!("\"{}\" \"{}\"", game.display(), report.display()), working_dir: game, steam_app_id: None,
        log: tmp.path().join("usvfs.log"),
    };
    let code = vfs::run(&plan, |_| println!("program up after {:?}", start.elapsed())).unwrap();
    let seen = std::fs::read_to_string(&report).unwrap();
    println!("exit {code} after {:?}; {}", start.elapsed(), seen.lines().find(|l| l.starts_with("list=")).unwrap().chars().take(300).collect::<String>());
    println!("log: {}", std::fs::read_to_string(tmp.path().join("usvfs.log")).unwrap().lines().take(5).collect::<Vec<_>>().join(" | "));
}
