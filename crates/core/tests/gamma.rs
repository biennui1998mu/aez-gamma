//! An update of a made-up G.A.M.M.A. with everything a player may have changed.
use aez_core::error::{Error, Result};
use aez_core::gamma::{self, Left, Preview, Row};
use aez_core::job::{Event, Job};
use aez_core::sync::Lines;
use aez_core::{Instance, Store};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

fn put(path: PathBuf, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=true"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{args:?} {}", String::from_utf8_lossy(&out.stderr));
}
fn seven_zip() -> PathBuf {
    [r"G:\GAMMA\.Grok's Modpack Installer\resources\7zip\7z.exe", r"C:\Program Files\7-Zip\7z.exe"]
        .iter().map(PathBuf::from).find(|p| p.exists()).expect("these tests need 7-Zip")
}
/// Everything below a folder, by path, without this app's own folder.
fn all(dir: &Path) -> HashMap<String, Vec<u8>> {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"), fs::read(e.path()).unwrap()))
        .filter(|(p, _)| !p.contains("shaders_cache/") && !p.contains(".aez/") && !p.contains(".git/") && !p.starts_with("downloads/")).collect()
}

const DEF: &str = "Stalker_GAMMA";
const MCM: &str = "G.A.M.M.A. MCM values - Rename to keep your personal changes";

struct World {
    tmp: tempfile::TempDir,
    store: Store,
    archives: PathBuf,
    port: u16,
    visits: std::sync::atomic::AtomicUsize,
}

impl World {
    fn commit(&self, repo: &str, files: &[(&str, Option<&str>)]) {
        let dir = self.tmp.path().join("remote").join(repo);
        for (path, text) in files {
            match text {
                Some(text) => put(dir.join(path), text),
                None => fs::remove_file(dir.join(path)).unwrap(),
            }
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "thay đổi"]);
    }
    fn pack(&self, name: &str, files: &[(&str, &str)]) -> String {
        let dir = self.tmp.path().join("src").join(name);
        for (path, text) in files {
            put(dir.join(path), text);
        }
        let archive = self.archives.join(name);
        let _ = fs::remove_file(&archive);
        assert!(Command::new(seven_zip()).args(["a", "-bso0", "-bsp0"]).arg(&archive).arg(".").current_dir(&dir).status().unwrap().success());
        format!("{:x}", md5::compute(fs::read(archive).unwrap()))
    }
    fn write_rows(&self, rows: &[String]) -> String {
        let path = self.tmp.path().join("list.txt");
        fs::write(&path, rows.join("\n")).unwrap();
        path.to_string_lossy().into_owned()
    }
    fn root(&self) -> PathBuf {
        self.store.inst.root.clone()
    }
    fn update(&mut self, list: &str) -> Result<(Preview, Vec<Left>)> {
        let log = std::sync::Mutex::new(Vec::new());
        let stop = AtomicBool::new(false);
        let send = |e: Event| if let Event::Log { text, .. } = e { log.lock().unwrap().push(text) };
        let job = Job::new(&stop, &send);
        let archives = self.archives.clone();
        let visits = &self.visits;
        let browser = |row: &Row, to: &Path| {
            visits.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let name = format!("{}.zip", row.url.rsplit('/').next().unwrap());
            fs::copy(archives.join(&name), to.join(&name)).map_err(|_| Error::new("Trang mod báo không còn file."))?;
            Ok(to.join(name))
        };
        let broken = self.store.broken();
        let result = (|| {
            let mut plan = gamma::plan(&Lines::of(&self.store), &self.store.inst, &broken, list, &job)?;
            let preview = plan.preview.clone();
            if preview.nothing {
                return Ok((preview, vec![]));
            }
            plan.fetch(&self.store.inst, &browser, &job)?;
            Ok((preview, plan.apply(&mut self.store, &job)?))
        })();
        eprintln!("{}\n", log.lock().unwrap().join("\n"));
        result
    }
    fn mod_file(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root().join("mods").join(path)).ok()
    }
    fn list(&self) -> Vec<String> {
        self.store.lines().iter().map(|l| format!("{}{}", if l.on { '+' } else { '-' }, l.name)).collect()
    }
}

/// Serves the archives over HTTP, the way GitHub does for the mods that live there.
fn serve(dir: PathBuf) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buffer = [0u8; 4096];
            let count = stream.read(&mut buffer).unwrap_or(0);
            let text = String::from_utf8_lossy(&buffer[..count]).into_owned();
            let name = text.split(' ').nth(1).unwrap_or("/").rsplit('/').next().unwrap().to_string();
            let _ = match fs::read(dir.join(name)) {
                Ok(bytes) => write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).and_then(|()| stream.write_all(&bytes)),
                Err(_) => write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    port
}

fn moddb(id: u32, dirs: &str, title: &str, md5: &str) -> String {
    format!("https://www.moddb.com/addons/start/{id}\t{dirs}\t - X\t {title}\thttps://p/{id}\t{id}.zip\t{md5}")
}

/// The list as in the file: the highest priority first.
fn file_list(shown: &[&str]) -> String {
    let lines: Vec<&str> = shown.iter().rev().copied().collect();
    format!("# x\n{}\n", lines.join("\n"))
}

fn world() -> (World, Vec<String>) {
    let tmp = tempfile::tempdir().unwrap();
    let (root, game, archives) = (tmp.path().join("GAMMA"), tmp.path().join("Anomaly"), tmp.path().join("archives"));
    fs::create_dir_all(&archives).unwrap();
    fs::create_dir_all(game.join("bin")).unwrap();
    put(root.join("ModOrganizer.ini"), "[General]\r\nselected_profile=@ByteArray(G.A.M.M.A)\r\n");
    put(root.join("profiles/G.A.M.M.A/modlist.txt"), "# x\r\n+Mine\r\n+Tweaks\r\n+Old one\r\n-3- B - X\r\n+2- A - X\r\n-1- Audio_separator\r\n");
    for (path, text) in [
        ("1- Audio_separator/meta.ini", ""), ("2- A - X/gamedata/a.ltx", "a1"), ("2- A - X/gamedata/over.ltx", "over1\r\nx\r\n"),
        ("3- B - X/gamedata/b.ltx", "b1"), ("3- B - X/gamedata/gone.ltx", "gone"), ("Tweaks/gamedata/configs/t.ltx", "t1"),
        ("Tweaks/gamedata/configs/dropped.ltx", "d1"), ("Tweaks/gamedata/configs/edited.ltx", "player"), ("Tweaks/gamedata/extra.ltx", "player's"),
        ("Old one/gamedata/o.ltx", "o"), ("Mine/gamedata/m.ltx", "mine"),
    ] {
        put(root.join("mods").join(path), text);
    }
    put(root.join("mods").join(MCM).join("gamedata/configs/axr_options.ltx"), "player's settings");
    put(game.join("bin/Anomaly.exe"), "co-op exe");
    put(game.join("bin/x.ini"), "x1");
    put(game.join("appdata/shaders_cache/s"), "cache");
    let tools = root.join(".Grok's Modpack Installer/resources/7zip");
    fs::create_dir_all(&tools).unwrap();
    for file in ["7z.exe", "7z.dll"] {
        fs::copy(seven_zip().with_file_name(file), tools.join(file)).unwrap();
    }
    let port = serve(archives.clone());
    let (store, _) = Store::open(Instance::open(&root).unwrap()).unwrap();
    let world = World { tmp, store, archives, port, visits: 0.into() };
    let addon = |p: &str| format!("G.A.M.M.A/modpack_addons/{p}");
    let old_list = file_list(&["-1- Audio_separator", "+2- A - X", "+3- B - X", "+Old one", "+Tweaks"]);
    for repo in [DEF, "gamma_large_files_v2", "teivaz_anomaly_gunslinger"] {
        let dir = world.tmp.path().join("remote").join(repo);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
    }
    world.commit(DEF, &[
        ("G.A.M.M.A/modpack_data/modlist.txt", Some(&old_list)),
        ("G.A.M.M.A/modpack_data/modpack_maker_list.txt", Some("unused")),
        (&addon("2- A - X/gamedata/over.ltx"), Some("over1\nx\n")),
        (&addon("Tweaks/gamedata/configs/t.ltx"), Some("t1")),
        (&addon("Tweaks/gamedata/configs/dropped.ltx"), Some("d1")),
        (&addon("Tweaks/gamedata/configs/edited.ltx"), Some("e1")),
        (&addon("Old one/gamedata/o.ltx"), Some("o")),
        (&addon(&format!("{MCM}/gamedata/configs/axr_options.ltx")), Some("theirs 1")),
        ("G.A.M.M.A/modpack_patches/bin/Anomaly.exe", Some("exe 1")),
        ("G.A.M.M.A/modpack_patches/bin/x.ini", Some("x1")),
    ]);
    world.commit("gamma_large_files_v2", &[("2- A - X/gamedata/big.ogg", Some("big 1")), ("README.md", Some("r"))]);
    world.commit("teivaz_anomaly_gunslinger", &[("AEK/gamedata/aek.ltx", Some("aek"))]);
    let resources = world.root().join(".Grok's Modpack Installer/resources");
    for repo in [DEF, "gamma_large_files_v2", "teivaz_anomaly_gunslinger"] {
        git(&resources, &["clone", "-q", &world.tmp.path().join("remote").join(repo).to_string_lossy(), repo]);
    }
    let a = world.pack("1.zip", &[("Main/gamedata/a.ltx", "a1"), ("readme.txt", "r")]);
    let b = world.pack("b.zip", &[("gamedata/b.ltx", "b1"), ("gamedata/gone.ltx", "gone")]);
    let rows = vec![
        " Audio".to_string(),
        moddb(1, "Main", "A", &a),
        format!("http://127.0.0.1:{port}/b.zip\t0\t - X\t B\thttps://p/b\tb.zip\t{b}"),
    ];
    put(world.root().join(".Grok's Modpack Installer/mods.txt"), rows.join("\r\n"));
    (world, rows)
}

#[test]
fn an_update_keeps_what_the_player_changed() {
    let (mut world, mut rows) = world();
    let list = world.write_rows(&rows);
    let before = (all(&world.root()), all(&world.store.inst.game_dir), world.list());

    // Nothing new yet.
    let (preview, _) = world.update(&list).unwrap();
    assert!(preview.nothing, "{preview:?}");

    let addon = |p: &str| format!("G.A.M.M.A/modpack_addons/{p}");
    world.commit(DEF, &[
        ("G.A.M.M.A/modpack_data/modlist.txt", Some(&file_list(&["-1- Audio_separator", "+2- A - X", "+3- B - X", "+4- C - X", "+5- D - X", "-New group_separator", "+Fresh", "+Tweaks"]))),
        (&addon("2- A - X/gamedata/over.ltx"), Some("over2")),
        (&addon("4- C - X/gamedata/c.ltx"), Some("c from the team")),
        (&addon("Tweaks/gamedata/configs/t.ltx"), Some("t2")),
        (&addon("Tweaks/gamedata/configs/dropped.ltx"), None),
        (&addon("Tweaks/gamedata/configs/edited.ltx"), Some("e2")),
        (&addon("Tweaks/gamedata/shaders/r3/s.ps"), Some("shader")),
        (&addon("Fresh/gamedata/f.ltx"), Some("fresh")),
        (&addon(&format!("{MCM}/gamedata/configs/axr_options.ltx")), Some("theirs 2")),
        ("G.A.M.M.A/modpack_patches/bin/Anomaly.exe", Some("exe 2")),
        ("G.A.M.M.A/modpack_patches/bin/x.ini", Some("x2")),
        ("G.A.M.M.A/modpack_patches/bin/new.ini", Some("new")),
    ]);
    fs::remove_file(world.tmp.path().join("src/b.zip/gamedata/gone.ltx")).unwrap();
    let b = world.pack("b.zip", &[("gamedata/b.ltx", "b2")]);
    let c = world.pack("3.zip", &[("One/gamedata/c.ltx", "one"), ("One/gamedata/c1.ltx", "one"), ("Two/configs/c2.ltx", "two"), ("Three/gamedata/no.ltx", "no")]);
    rows[2] = format!("http://127.0.0.1:{}/b.zip\t0\t - X\t B\thttps://p/b\tb.zip\t{b}", world.port);
    rows.push(moddb(3, "One:Two", "C", &c));
    rows.push(moddb(4, "0", "D", "00"));
    let list = world.write_rows(&rows);
    let stop = AtomicBool::new(false);
    assert!(gamma::check(&world.store.inst, &list, &Job::new(&stop, &|_| {})).unwrap());

    let (preview, left) = world.update(&list).unwrap();
    assert_eq!(preview.new_mods, ["4- C - X", "5- D - X", "Fresh"]);
    assert_eq!(preview.changed_mods, ["3- B - X"]);
    let mut kept = vec![format!("{MCM}/gamedata/configs/axr_options.ltx"), format!("{}/bin/Anomaly.exe", world.store.inst.game_dir.to_string_lossy().replace('\\', "/"))];
    let mut got = preview.kept.clone();
    kept.sort();
    got.sort();
    assert_eq!(got, kept);
    assert_eq!(preview.replaced, ["Tweaks/gamedata/configs/edited.ltx"]);
    assert_eq!(left.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["5- D - X"]);

    for (path, text) in [
        ("2- A - X/gamedata/a.ltx", Some("a1")), ("2- A - X/gamedata/over.ltx", Some("over2")),
        ("3- B - X/gamedata/b.ltx", Some("b2")), ("3- B - X/gamedata/gone.ltx", None),
        ("4- C - X/gamedata/c.ltx", Some("c from the team")), ("4- C - X/gamedata/c1.ltx", Some("one")),
        ("4- C - X/gamedata/configs/c2.ltx", Some("two")), ("4- C - X/gamedata/no.ltx", None),
        ("Tweaks/gamedata/configs/t.ltx", Some("t2")), ("Tweaks/gamedata/configs/dropped.ltx", None),
        ("Tweaks/gamedata/configs/edited.ltx", Some("e2")), ("Tweaks/gamedata/extra.ltx", Some("player's")),
        ("Fresh/gamedata/f.ltx", Some("fresh")), ("Old one/gamedata/o.ltx", Some("o")), ("Mine/gamedata/m.ltx", Some("mine")),
    ] {
        assert_eq!(world.mod_file(path).as_deref(), text, "{path}");
    }
    assert_eq!(world.mod_file(&format!("{MCM}/gamedata/configs/axr_options.ltx")).unwrap(), "player's settings");
    let game = world.store.inst.game_dir.clone();
    let bin = |name: &str| fs::read_to_string(game.join("bin").join(name)).unwrap();
    assert_eq!((bin("Anomaly.exe"), bin("x.ini"), bin("new.ini")), ("co-op exe".into(), "x2".into(), "new".into()));
    assert!(!game.join("appdata/shaders_cache").exists());
    assert_eq!(world.list(), ["-1- Audio_separator", "+2- A - X", "-3- B - X", "+4- C - X", "+5- D - X", "-New group_separator", "+Fresh", "-Old one", "+Tweaks", "+Mine", &format!("-{MCM}")]);
    assert!(gamma::names(&world.store.inst).unwrap().contains("fresh"));

    // The one that failed is offered again, and nothing else is.
    let d = world.pack("4.zip", &[("gamedata/d.ltx", "d")]);
    rows[4] = moddb(4, "0", "D", &d);
    let list = world.write_rows(&rows);
    let (preview, left) = world.update(&list).unwrap();
    assert_eq!((preview.new_mods.len(), preview.changed_mods.len() + preview.mended.len(), preview.files, left.len()), (0, 1, 0, 0), "{preview:?}");
    assert_eq!(world.mod_file("5- D - X/gamedata/d.ltx").unwrap(), "d");
    assert!(world.update(&list).unwrap().0.nothing);

    // Both updates can be taken back, to the last byte, also when the game has run in between. The
    // shader cache is the game's own and does not count.
    put(game.join("appdata/shaders_cache/s"), "cache");
    world.store.undo().unwrap();
    world.store.undo().unwrap();
    assert_eq!(world.list(), before.2);
    let now = (all(&world.root()), all(&world.store.inst.game_dir));
    let differs = |a: &HashMap<String, Vec<u8>>, b: &HashMap<String, Vec<u8>>| {
        a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k)).cloned().collect::<Vec<_>>()
    };
    assert_eq!(differs(&before.0, &now.0), Vec::<String>::new());
    assert_eq!(differs(&before.1, &now.1), Vec::<String>::new());
    assert!(!gamma::names(&world.store.inst).unwrap().contains("fresh"));
}

/// A line put in at the top of the download list gives every mod after it another number.
#[test]
fn new_numbers_bring_everything_along() {
    let (mut world, rows) = world();
    let before = (all(&world.root()), world.list());
    let addon = |p: &str| format!("G.A.M.M.A/modpack_addons/{p}");
    world.commit(DEF, &[
        ("G.A.M.M.A/modpack_data/modlist.txt", Some(&file_list(&["-1- Audio_separator", "+2- First - X", "+3- A - X", "+4- B - X", "+Old one", "+Tweaks"]))),
        (&addon("2- A - X/gamedata/over.ltx"), None),
        (&addon("3- A - X/gamedata/over.ltx"), Some("over2")),
        (&addon("3- A - X/gamedata/needed.ltx"), Some("needed fix")),
    ]);
    let first = world.pack("9.zip", &[("gamedata/first.ltx", "first")]);
    let list = world.write_rows(&[rows[0].clone(), moddb(9, "0", "First", &first), rows[1].clone(), rows[2].clone()]);
    let (preview, left) = world.update(&list).unwrap();
    assert_eq!((preview.new_mods, preview.changed_mods.len(), preview.mended.len(), left.len()), (vec!["2- First - X".to_string()], 0, 0, 0));
    for (path, text) in [("a.ltx", "a1"), ("over.ltx", "over2"), ("needed.ltx", "needed fix")] {
        assert_eq!(world.mod_file(&format!("3- A - X/gamedata/{path}")).as_deref(), Some(text), "{path}");
    }
    assert_eq!(world.mod_file("4- B - X/gamedata/b.ltx").unwrap(), "b1");
    // The big file still lies under the old number in its clone, and belongs to the mod all the same.
    assert!(!world.root().join("mods/2- A - X").exists() && !world.root().join("mods/3- B - X").exists());
    assert_eq!(world.list(), ["-1- Audio_separator", "+2- First - X", "+3- A - X", "-4- B - X", "+Old one", "+Tweaks", "+Mine", &format!("-{MCM}")]);
    let (again, _) = world.update(&list).unwrap();
    assert!(again.nothing, "{again:?}");
    world.store.undo().unwrap();
    assert_eq!((all(&world.root()), world.list()), before);
}

/// New number and new files, but the download fails: the mod goes on working as it was.
#[test]
fn a_mod_that_could_not_be_fetched_stays_in_use() {
    let (mut world, rows) = world();
    world.store.set_on(&["3- B - X".into()], true).unwrap();
    let first = world.pack("9.zip", &[("gamedata/first.ltx", "first")]);
    world.commit(DEF, &[("G.A.M.M.A/modpack_data/modlist.txt", Some(&file_list(&["-1- Audio_separator", "+2- First - X", "+3- A - X", "+4- B - X", "+Old one", "+Tweaks"])))]);
    let mut new = vec![rows[0].clone(), moddb(9, "0", "First", &first), rows[1].clone(), moddb(77, "0", "B", "00")];
    let list = world.write_rows(&new);
    let (_, left) = world.update(&list).unwrap();
    assert_eq!(left.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["4- B - X"]);
    assert_eq!(world.list(), ["-1- Audio_separator", "+2- First - X", "+3- A - X", "+3- B - X", "+Old one", "+Tweaks", "+Mine", &format!("-{MCM}")]);
    assert_eq!(world.mod_file("3- B - X/gamedata/b.ltx").unwrap(), "b1");

    let b = world.pack("77.zip", &[("gamedata/b.ltx", "b2")]);
    new[3] = moddb(77, "0", "B", &b);
    let list = world.write_rows(&new);
    let (preview, left) = world.update(&list).unwrap();
    assert_eq!((preview.changed_mods, left.len()), (vec!["4- B - X".to_string()], 0));
    assert_eq!(world.list(), ["-1- Audio_separator", "+2- First - X", "+3- A - X", "+4- B - X", "+Old one", "+Tweaks", "+Mine", &format!("-{MCM}")]);
    assert_eq!(world.mod_file("4- B - X/gamedata/b.ltx").unwrap(), "b2");
    assert!(!world.root().join("mods/3- B - X").exists());
    assert!(world.update(&list).unwrap().0.nothing);
}

/// Several lines take parts of one archive; and what the player threw out does not come back.
#[test]
fn one_visit_for_one_archive_and_none_for_a_mod_thrown_out() {
    let (mut world, mut rows) = world();
    let c = world.pack("3.zip", &[("One/gamedata/1.ltx", "1"), ("Two/gamedata/2.ltx", "2")]);
    rows.push(moddb(3, "One", "C", &c));
    rows.push(moddb(3, "Two", "D", &c));
    fs::remove_dir_all(world.root().join("mods/3- B - X")).unwrap();
    let list = fs::read_to_string(world.store.inst.modlist_path()).unwrap().replace("-3- B - X\r\n", "");
    fs::write(world.store.inst.modlist_path(), list).unwrap();
    world.store = Store::open(Instance::open(&world.root()).unwrap()).unwrap().0;
    let list = world.write_rows(&rows);
    let (preview, left) = world.update(&list).unwrap();
    assert_eq!((preview.new_mods.len(), preview.mended.len(), left.len()), (2, 0, 0));
    assert_eq!(world.visits.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!((world.mod_file("4- C - X/gamedata/1.ltx").unwrap(), world.mod_file("5- D - X/gamedata/2.ltx").unwrap()), ("1".into(), "2".into()));
    assert!(!world.root().join("mods/3- B - X").exists());

    // Nor in parts, when only the files laid over it change.
    fs::remove_dir_all(world.root().join("mods/2- A - X")).unwrap();
    let list = fs::read_to_string(world.store.inst.modlist_path()).unwrap();
    let list: String = list.split_inclusive('\n').filter(|l| !l.contains("2- A - X")).collect();
    fs::write(world.store.inst.modlist_path(), list).unwrap();
    world.store = Store::open(Instance::open(&world.root()).unwrap()).unwrap().0;
    world.commit(DEF, &[("G.A.M.M.A/modpack_addons/2- A - X/gamedata/over.ltx", Some("over2\nx\n"))]);
    let list = world.write_rows(&rows);
    world.update(&list).unwrap();
    assert!(!world.root().join("mods/2- A - X").exists());
    assert!(!world.list().iter().any(|l| l.contains("2- A - X")));
}

/// The installer lost a download and left an empty folder, as happened on 25/12/2026.
#[test]
fn a_mod_without_files_is_mended() {
    let (mut world, rows) = world();
    fs::remove_dir_all(world.root().join("mods/2- A - X/gamedata")).unwrap();
    let list = world.write_rows(&rows);
    let (preview, left) = world.update(&list).unwrap();
    assert_eq!((preview.mended, left.len()), (vec!["2- A - X".to_string()], 0));
    assert_eq!(world.mod_file("2- A - X/gamedata/a.ltx").unwrap(), "a1");
    assert_eq!(world.mod_file("2- A - X/gamedata/over.ltx").unwrap(), "over1\nx\n");
    assert_eq!(world.mod_file("2- A - X/gamedata/big.ogg").unwrap(), "big 1");
}

/// When the G.A.M.M.A. Launcher runs in between, its state counts, not this app's.
#[test]
fn the_other_launcher_may_run_in_between() {
    let (mut world, rows) = world();
    let list = world.write_rows(&rows);
    world.commit(DEF, &[("G.A.M.M.A/modpack_addons/Tweaks/gamedata/configs/t.ltx", Some("t2"))]);
    world.update(&list).unwrap();
    assert_eq!(world.mod_file("Tweaks/gamedata/configs/t.ltx").unwrap(), "t2");
    world.commit(DEF, &[("G.A.M.M.A/modpack_addons/Tweaks/gamedata/configs/t.ltx", Some("t3"))]);
    let clone = world.root().join(".Grok's Modpack Installer/resources").join(DEF);
    git(&clone, &["pull", "-q", "origin", "main"]);
    put(world.root().join("mods/Tweaks/gamedata/configs/t.ltx"), "t3");
    assert!(world.update(&list).unwrap().0.nothing);
}
