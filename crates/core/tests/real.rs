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

/// Every script of questions that installed mods still have.
#[test]
#[ignore]
fn questions() {
    let inst = real();
    let mut read = 0;
    for entry in std::fs::read_dir(inst.mods_dir()).unwrap().flatten() {
        let script = entry.path().join("fomod/ModuleConfig.xml");
        let Ok(bytes) = std::fs::read(&script) else { continue };
        match aez_core::fomod::Fomod::parse(&bytes) {
            Ok(mut fomod) => {
                let view = fomod.view(&|_| "Missing");
                let placed = fomod.placements(&|_| "Missing");
                read += 1;
                if view.steps.is_empty() || placed.as_ref().map_or(true, Vec::is_empty) {
                    println!("odd: {:?} steps {} placed {placed:?}", entry.file_name(), view.steps.len());
                }
            }
            Err(e) => println!("FAILED {:?}: {e}", entry.file_name()),
        }
    }
    println!("read {read}");
}

/// Opens the smaller archives G.A.M.M.A. downloaded, unpacking into a temporary folder.
#[test]
#[ignore]
fn archives() {
    use aez_core::package::{Package, Plan};
    use rayon::prelude::*;
    let inst = real();
    let tmp = tempfile::tempdir().unwrap();
    let mut fake = inst.clone();
    fake.root = tmp.path().to_path_buf();
    let tools = fake.installer_dir().join("resources/7zip");
    std::fs::create_dir_all(&tools).unwrap();
    for file in ["7z.exe", "7z.dll"] {
        std::fs::copy(inst.installer_dir().join("resources/7zip").join(file), tools.join(file)).unwrap();
    }
    let limit: u64 = std::env::var("AEZ_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000_000);
    let list: Vec<_> = std::fs::read_dir(inst.root.join("downloads")).unwrap().flatten()
        .filter(|e| !e.file_name().to_string_lossy().ends_with(".meta") && e.metadata().is_ok_and(|m| m.is_file() && m.len() < limit))
        .map(|e| e.path()).collect();
    let results: Vec<(String, String)> = list.par_iter().enumerate().map(|(i, path)| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let result = match Package::open(&fake, i as u64, path, &std::sync::atomic::AtomicBool::new(false), &|_| {}) {
            Ok(mut package) => {
                let kind = match &package.plan {
                    Plan::Questions(_) => "questions".to_string(),
                    Plan::Parts(p) => match p.iter().filter(|p| p.picked).count() { 0 => "choose".into(), _ if p.len() > 1 => "main+optional".into(), _ => "simple".to_string() },
                };
                let built = package.build(&tmp.path().join("ready").join(i.to_string()), &|_| "Missing");
                package.close();
                match built { Err(e) if kind != "choose" => format!("{kind} BUILD {e}"), _ => kind }
            }
            Err(e) => format!("ERROR {e}"),
        };
        (result, name)
    }).collect();
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for (result, name) in &results {
        *counts.entry(result).or_default() += 1;
        if result.contains("ERROR") || result.contains("BUILD") { println!("{name}: {result}"); }
    }
    println!("{} archives {counts:?}", results.len());
}
