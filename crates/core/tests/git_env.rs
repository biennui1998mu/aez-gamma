//! Alone in its file, because it changes the environment of the whole process.
use aez_core::sync::Sync;
use aez_core::Instance;
use std::fs;

/// Terminals of coding tools, and careful people, tell Git to ignore bare repositories it happens
/// to stand in. The app's own store is one, and it is opened on purpose.
#[test]
fn the_store_opens_where_git_is_told_to_ignore_bare_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("GAMMA");
    fs::create_dir_all(tmp.path().join("Anomaly/bin")).unwrap();
    fs::create_dir_all(root.join("profiles/G.A.M.M.A")).unwrap();
    fs::create_dir_all(root.join("mods")).unwrap();
    fs::write(root.join("ModOrganizer.ini"), "[General]\r\nselected_profile=@ByteArray(G.A.M.M.A)\r\n").unwrap();
    fs::write(root.join("profiles/G.A.M.M.A/modlist.txt"), "").unwrap();
    // SAFETY: the only test of this process, before any other thread reads the environment.
    unsafe { std::env::set_var("GIT_CONFIG_PARAMETERS", "'safe.bareRepository=explicit'") };
    let inst = Instance::open(&root).unwrap();
    for _ in 0..2 {
        Sync::open(&inst, "someone/mods").unwrap();
    }
}
