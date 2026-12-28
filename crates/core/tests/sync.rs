//! Two PCs sharing lists through a repository on this one.
use aez_core::error::Result;
use aez_core::extras::Extras;
use aez_core::job::{Event, Job};
use aez_core::sync::{Lines, Preview, Pushed, Sync};
use aez_core::razom::Shop as Author;
use aez_core::upgrade;
use aez_core::app;
use aez_core::{Instance, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

const NONE: Extras = Extras { xrrazom: false, mcm: false, saves: false };
const ALL: Extras = Extras { xrrazom: true, mcm: true, saves: true };
const GAMMA: &str = "-Old - Z\n+2- Sounds - B\n+1- Guns - A\n-GAMMA_separator\n";

fn put(path: PathBuf, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(["-c", "safe.directory=*", "-c", "core.quotepath=false"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{args:?} {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

struct Pc {
    _tmp: tempfile::TempDir,
    store: Store,
    server: PathBuf,
    /// Where releases of xrRazom are. By default nobody answers there.
    shop: String,
    /// The number the app starts the game under.
    steam: Option<String>,
}

impl Pc {
    fn new(server: &Path, list: &str, mods: &[(&str, &[u8])]) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("GAMMA");
        fs::create_dir_all(tmp.path().join("Anomaly/bin")).unwrap();
        put(root.join("ModOrganizer.ini"), "[General]\r\nselected_profile=@ByteArray(G.A.M.M.A)\r\n");
        put(root.join("profiles/G.A.M.M.A/modlist.txt"), list);
        put(root.join(".Grok's Modpack Installer/resources/Stalker_GAMMA/G.A.M.M.A/modpack_data/modlist.txt"), GAMMA);
        put(root.join("mods/1- Guns - A/gamedata/configs/a.ltx"), "guns\r\n");
        put(root.join("mods/2- Sounds - B/gamedata/configs/b.ltx"), "sounds");
        fs::create_dir_all(root.join("mods/GAMMA_separator")).unwrap();
        for (path, bytes) in mods {
            put(root.join("mods").join(path), bytes);
        }
        let (store, _) = Store::open(Instance::open(&root).unwrap()).unwrap();
        Self { _tmp: tmp, store, server: server.to_path_buf(), shop: "http://127.0.0.1:9".into(), steam: None }
    }
    fn job<T>(&mut self, f: impl FnOnce(&mut Store, &mut Sync, &Job) -> Result<T>) -> Result<T> {
        let log = std::sync::Mutex::new(Vec::new());
        let stop = AtomicBool::new(false);
        let send = |e: Event| if let Event::Log { text, .. } = e { log.lock().unwrap().push(text) };
        let mut sync = Sync::open(&self.store.inst, &self.server.to_string_lossy()).unwrap().shop_at(&self.shop).steam(self.steam.clone());
        let result = f(&mut self.store, &mut sync, &Job::new(&stop, &send));
        if result.is_err() {
            eprintln!("{}", log.lock().unwrap().join("\n"));
        }
        result
    }
    fn push(&mut self) -> Result<Pushed> {
        self.push_with(NONE)
    }
    fn push_with(&mut self, along: Extras) -> Result<Pushed> {
        self.job(|store, sync, job| sync.push(&Lines::of(store), false, along, job))
    }
    fn game(&self, path: &str) -> PathBuf {
        self.store.inst.game_dir.join(path)
    }
    fn saves(&self) -> Vec<(String, String)> {
        let mut all: Vec<_> = fs::read_dir(self.game("appdata/savedgames")).into_iter().flatten().flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read_to_string(e.path()).unwrap())).collect();
        all.sort();
        all
    }
    fn take(&mut self, name: &str) -> Result<Preview> {
        self.take_with(name, NONE)
    }
    fn take_with(&mut self, name: &str, along: Extras) -> Result<Preview> {
        self.job(|store, sync, job| {
            let plan = sync.plan(&Lines::of(store), name, job)?;
            sync.fetch(&plan, along, job)?;
            sync.apply(store, &plan, along, job)?;
            Ok(plan.preview)
        })
    }
    fn list(&self) -> Vec<String> {
        self.store.lines().iter().map(|l| format!("{}{}", if l.on { '+' } else { '-' }, l.name)).collect()
    }
    fn file(&self, path: &str) -> Option<String> {
        fs::read(self.store.inst.mods_dir().join(path)).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

struct Server(tempfile::TempDir);
impl Server {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        git(tmp.path(), &["init", "-q", "--bare", "."]);
        git(tmp.path(), &["config", "uploadpack.allowFilter", "true"]);
        git(tmp.path(), &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        Self(tmp)
    }
    fn files(&self) -> Vec<String> {
        git(self.0.path(), &["ls-tree", "-r", "--name-only", "main"]).lines().map(str::to_string).collect()
    }
}

fn me() -> String {
    std::env::var("USERNAME").unwrap().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

const MINE: &str = "# x\r\n+Súng mới\r\n-Tắt sẵn\r\n-Mods of Mod_separator\r\n+1- Guns - A\r\n+2- Sounds - B\r\n-GAMMA_separator\r\n";
const MINE_MODS: &[(&str, &[u8])] = &[
    ("Súng mới/gamedata/configs/gun.ltx", b"dame = 1"),
    ("Súng mới/gamedata/textures/a.dds", &[0, 1, 2, 255, 10, 13]),
    ("Súng mới/gamedata/tool.exe", b"MZ"),
    ("Súng mới/meta.ini", b"[General]\ninstallationFile=C:/Users/Somebody/x.zip\nversion=1\n"),
    ("Súng mới/gamedata/.git/config", b"token"),
    ("Súng mới/gamedata/configs/axr_options.ltx", b"settings"),
    ("Súng mới/appdata/savedgames/Admin - quicksave.scop", b"save"),
    ("Súng mới/appdata/user.ltx", b"keys"),
    ("Súng mới/bin/x.ini", b"x"),
    ("Tắt sẵn/gamedata/configs/off.ltx", b"off"),
    ("Mods of Mod_separator/meta.ini", b"[General]\n"),
];

#[test]
fn a_list_goes_up_and_comes_down_on_another_pc() {
    let server = Server::new();
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    let before = a.list();
    let pushed = a.push().unwrap();
    assert_eq!((pushed.mods, pushed.files, pushed.sent_files, pushed.same), (1, 3, 3, false));
    assert_eq!(a.list(), before);
    let base = format!("nguoi-choi/{}", me());
    let files = server.files();
    assert!(files.contains(&format!("{base}/mods/Súng mới/gamedata/textures/a.dds")), "{files:?}");
    assert!(!files.iter().any(|f| f.contains(".exe") || f.contains("dang-tai") || f.contains("Tắt sẵn")), "{files:?}");
    assert!(files.contains(&"README.md".to_string()));
    let all = git(server.0.path(), &["log", "--format=%ae %an", "main"]);
    assert!(all.lines().all(|l| l.contains("@localhost")), "{all}");
    let meta = git(server.0.path(), &["cat-file", "blob", &format!("main:{base}/mods/Súng mới/meta.ini")]);
    assert!(meta.contains("installationFile=x.zip") && !meta.contains("Somebody"), "{meta}");

    // Nothing new: nothing is sent and no commit is made.
    let tip = git(server.0.path(), &["rev-parse", "main"]);
    assert!(a.push().unwrap().same);
    assert_eq!(git(server.0.path(), &["rev-parse", "main"]), tip);

    // Another PC with the same G.A.M.M.A., another order, and a mod of its own.
    let mut b = Pc::new(server.0.path(), "+Của B\r\n+2- Sounds - B\r\n-1- Guns - A\r\n-GAMMA_separator\r\n", &[("Của B/gamedata/x.ltx", b"b")]);
    let was = b.list();
    let preview = b.take(&me()).unwrap();
    assert_eq!(preview.new_mods, ["Súng mới"]);
    assert_eq!(preview.off, ["Của B"]);
    assert_eq!(preview.on, ["1- Guns - A"]);
    assert_eq!(preview.missing, Vec::<String>::new());
    assert_eq!(preview.differs, Vec::<String>::new());
    assert_eq!(b.file("Súng mới/gamedata/configs/gun.ltx").unwrap(), "dame = 1");
    assert_eq!(b.list(), ["-GAMMA_separator", "+2- Sounds - B", "+1- Guns - A", "-Mods of Mod_separator", "+Súng mới", "-Của B"]);
    assert!(b.store.inst.mod_dir("Mods of Mod_separator").is_dir());
    let again = b.job(|store, sync, job| sync.plan(&Lines::of(store), &me(), job)).unwrap().preview;
    assert!(again.nothing, "{again:?}");
    b.store.undo().unwrap();
    assert_eq!(b.list(), was);
    assert!(b.file("Súng mới/gamedata/configs/gun.ltx").is_none());
    b.store.redo().unwrap();

    // A changed mod: only the difference travels, a file that is gone goes there too.
    put(a.store.inst.mods_dir().join("Súng mới/gamedata/configs/gun.ltx"), "dame = 2");
    put(a.store.inst.mods_dir().join("Súng mới/gamedata/configs/new.ltx"), "new");
    fs::remove_file(a.store.inst.mods_dir().join("Súng mới/gamedata/textures/a.dds")).unwrap();
    let pushed = a.push().unwrap();
    assert_eq!((pushed.sent_files, pushed.files), (2, 3));
    put(b.store.inst.mods_dir().join("Súng mới/gamedata/mine.exe"), "kept");
    let preview = b.take(&me()).unwrap();
    assert_eq!((preview.new_mods.len(), preview.changed_mods.len(), preview.download_files), (0, 1, 2));
    assert_eq!(b.file("Súng mới/gamedata/configs/gun.ltx").unwrap(), "dame = 2");
    assert_eq!(b.file("Súng mới/gamedata/configs/new.ltx").unwrap(), "new");
    assert!(b.file("Súng mới/gamedata/textures/a.dds").is_none());
    assert!(b.file("Súng mới/gamedata/mine.exe").is_some());
    b.store.undo().unwrap();
    assert_eq!(b.file("Súng mới/gamedata/configs/gun.ltx").unwrap(), "dame = 1");
    assert!(b.file("Súng mới/gamedata/textures/a.dds").is_some());
}

#[test]
fn others_keep_their_folder() {
    let server = Server::new();
    let work = tempfile::tempdir().unwrap();
    git(work.path(), &["clone", "-q", &server.0.path().to_string_lossy(), "."]);
    put(work.path().join("nguoi-choi/other/mods/M/gamedata/x.ltx"), "dame = 1");
    git(work.path(), &["add", "."]);
    git(work.path(), &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qm", "x"]);
    git(work.path(), &["push", "-q", "origin", "HEAD:main"]);
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    // One file has the same content as a file of the other player, so it need not travel.
    assert_eq!(a.push().unwrap().sent_files, 2);
    assert!(server.files().contains(&"nguoi-choi/other/mods/M/gamedata/x.ltx".to_string()));
    // Someone without a finished list is not shown.
    let players = a.job(|_, sync, job| sync.players(job)).unwrap();
    assert_eq!(players.iter().map(|p| (p.name.clone(), p.on, p.own)).collect::<Vec<_>>(), [(me(), 3, 1)]);
}

/// What is only one player's never leaves the PC, not even for a moment in the history.
#[test]
fn private_files_stay_here() {
    let server = Server::new();
    let list = MINE.replace("+Súng mới", "+Súng mới\r\n+Của riêng");
    let mut mods = MINE_MODS.to_vec();
    mods.push(("Của riêng/gamedata/configs/axr_options.ltx", b"settings"));
    let mut a = Pc::new(server.0.path(), &list, &mods);
    assert_eq!(a.push().unwrap().mods, 1);
    let ever = git(server.0.path(), &["log", "--all", "--name-only", "--format="]).to_lowercase();
    for part in ["appdata", "quicksave", "user.ltx", "axr_options", ".git", "/bin/", "của riêng"] {
        assert!(!ever.contains(part), "{part}: {ever}");
    }
    let objects = git(server.0.path(), &["cat-file", "--batch-check", "--batch-all-objects"]);
    for secret in ["token", "settings", "save", "keys"] {
        assert!(!objects.contains(&aez_core::hash::of_bytes(secret.as_bytes())), "{secret}");
    }
}

/// A mod of G.A.M.M.A. under last month's number is not the player's to give away.
#[test]
fn an_old_number_does_not_make_a_mod_ones_own() {
    let server = Server::new();
    let list = MINE.replace("+1- Guns - A", "+7- Guns - A\r\n+8- My own");
    let mut mods = MINE_MODS.to_vec();
    mods.push(("7- Guns - A/gamedata/configs/a.ltx", b"older guns"));
    mods.push(("8- My own/gamedata/configs/m.ltx", b"mine"));
    let mut a = Pc::new(server.0.path(), &list, &mods);
    assert_eq!(a.push().unwrap().mods, 2);
    assert!(!server.files().iter().any(|f| f.contains("Guns")));
    assert!(server.files().iter().any(|f| f.contains("8- My own")));
}

/// The same person on a PC without the mods, for example after Windows was set up again.
#[test]
fn another_pc_does_not_wipe_out_the_mods() {
    let server = Server::new();
    Pc::new(server.0.path(), MINE, MINE_MODS).push().unwrap();
    let files = server.files();
    let mut fresh = Pc::new(server.0.path(), "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n", &[]);
    let pushed = fresh.push().unwrap();
    assert_eq!((pushed.gone, pushed.same), (vec!["Súng mới".to_string()], false));
    assert_eq!(server.files(), files);
    let pushed = fresh.job(|store, sync, job| sync.push(&Lines::of(store), true, NONE, job)).unwrap();
    assert!(pushed.gone.is_empty());
    assert!(!server.files().iter().any(|f| f.contains("Súng mới")));
}

/// A list from the internet is not trusted.
#[test]
fn refuses_a_list_that_reaches_outside() {
    for (own, path) in [("Mod", "gamedata/run.exe"), ("Mod", "appdata/user.ltx"), ("Mod", "gamedata/.git"), ("CON", "gamedata/a.ltx"), ("a:b", "gamedata/a.ltx")] {
        let server = Server::new();
        let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
        a.push().unwrap();
        // Built with plumbing, since Windows would not hold such a file.
        let dir = server.0.path();
        let blob = |text: &str| {
            use std::io::Write;
            let mut child = Command::new("git").args(["hash-object", "-w", "--stdin"]).current_dir(dir)
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap().trim().to_string()
        };
        let list = blob(&format!("{{\"format\":1,\"own\":[\"{own}\"],\"list\":[{{\"name\":\"{own}\",\"on\":true}}]}}"));
        let evil = blob("x");
        let mk = |lines: String| {
            use std::io::Write;
            let mut child = Command::new("git").args(["mktree"]).current_dir(dir)
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(lines.as_bytes()).unwrap();
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap().trim().to_string()
        };
        let (folder, file) = path.split_once('/').unwrap();
        let t = mk(format!("100644 blob {evil}\t{file}\n"));
        let t = mk(format!("040000 tree {t}\t{folder}\n"));
        let t = mk(format!("040000 tree {t}\t{own}\n"));
        let t = mk(format!("100644 blob {evil}\tfiles.txt\n100644 blob {list}\tlist.json\n040000 tree {t}\tmods\n"));
        let t = mk(format!("040000 tree {t}\tbad\n"));
        let t = mk(format!("040000 tree {t}\tnguoi-choi\n"));
        let commit = git(dir, &["-c", "user.name=o", "-c", "user.email=o@o", "commit-tree", &t, "-m", "x"]);
        git(dir, &["update-ref", "refs/heads/main", commit.trim()]);
        let before = a.list();
        let error = a.take("bad").unwrap_err();
        assert!(error.message.contains("không hợp lệ"), "{error}");
        assert_eq!(a.list(), before);
    }
}

fn save(pc: &Pc, name: &str, text: &str, time: u64) {
    let path = pc.game("appdata/savedgames").join(name);
    put(path.clone(), text);
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(time);
    fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
}
fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn saves_are_added_and_never_replace_one() {
    let server = Server::new();
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    for i in 1..=6 {
        save(&a, &format!("game {i}.scop"), &format!("game {i}"), 1_700_000_000 + i);
    }
    save(&a, "game 6.scoc", "script 6", 1_700_000_006);
    save(&a, "lonely.dds", "picture", 1_700_000_009);
    save(&a, "game 6.txt", "note", 1_700_000_009);
    // Nothing goes without being asked for.
    assert_eq!(a.push().unwrap().saves, 0);
    assert!(!git(server.0.path(), &["log", "--all", "--name-only", "--format="]).contains("scop"));
    let pushed = a.push_with(ALL).unwrap();
    assert_eq!((pushed.saves, pushed.same, pushed.sent_files), (5, false, 7)); // with the settings of MCM
    let files: Vec<String> = server.files().into_iter().filter_map(|f| Some(f.split_once("/save/")?.1.to_string())).collect();
    assert_eq!(files, ["game 2.scop", "game 3.scop", "game 4.scop", "game 5.scop", "game 6.scoc", "game 6.scop"]);
    assert!(a.push_with(ALL).unwrap().same);

    let mut b = Pc::new(server.0.path(), "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n", &[]);
    save(&b, "GAME 6.scop", "my own game", 1_600_000_000);
    save(&b, "other name.scop", "game 5", 1_600_000_000);
    save(&b, "game 4.dds", "my picture", 1_600_000_000);
    let preview = b.take_with(&me(), ALL).unwrap();
    let second = |n: &str| format!("{n} - {}", me());
    assert_eq!(preview.saves, ["game 2".to_string(), "game 3".into(), second("game 4"), second("game 6")]);
    let (four, six, script) = (format!("{}.scop", second("game 4")), format!("{}.scop", second("game 6")), format!("{}.scoc", second("game 6")));
    let mut all = pairs(&[("GAME 6.scop", "my own game"), ("game 2.scop", "game 2"), ("game 3.scop", "game 3"), ("game 4.dds", "my picture"),
        (&four, "game 4"), (&script, "script 6"), (&six, "game 6"), ("other name.scop", "game 5")]);
    all.sort();
    assert_eq!(b.saves(), all);
    let time = fs::metadata(b.game("appdata/savedgames/game 2.scop")).unwrap().modified().unwrap();
    assert_eq!(time.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), 1_700_000_002);
    assert!(b.job(|store, sync, job| sync.plan(&Lines::of(store), &me(), job)).unwrap().preview.nothing);

    // What was played after taking the list stays when the list is taken back.
    save(&b, "game 2.scop", "played on", 1_800_000_000);
    b.store.undo().unwrap();
    assert!(b.saves().contains(&("game 2.scop".into(), "played on".into())));

    // A new PC of the same player has no saves yet: the ones up there stay.
    let mut fresh = Pc::new(server.0.path(), MINE, MINE_MODS);
    assert_eq!(fresh.push_with(ALL).unwrap().saves, 5);
    assert_eq!(server.files().iter().filter(|f| f.contains("/save/")).count(), 6);
    // Without the wish for saves they leave the folder, when the PC that sent them says so.
    assert_eq!(fresh.push().unwrap().others.len(), 5);
    assert_eq!(server.files().iter().filter(|f| f.contains("/save/")).count(), 6);
    let pushed = a.push().unwrap();
    assert_eq!((pushed.saves, pushed.others.len()), (0, 0));
    assert!(!server.files().iter().any(|f| f.contains("/save/")));
}

#[test]
fn settings_of_mcm_replace_the_file_the_game_reads() {
    let server = Server::new();
    const FILE: &str = "gamedata/configs/axr_options.ltx";
    let own = format!("Của riêng/{FILE}");
    let guns = format!("1- Guns - A/{FILE}");
    // On both PCs two mods have such a file and another one wins.
    let mut a = Pc::new(server.0.path(), "+1- Guns - A\r\n+Của riêng\r\n-GAMMA_separator\r\n", &[(&own, b"a loses"), (&guns, b"a wins")]);
    assert!(a.push_with(ALL).unwrap().mcm);
    let blob = git(server.0.path(), &["cat-file", "blob", &format!("main:nguoi-choi/{}/mcm.ltx", me())]);
    assert_eq!(blob, "a wins");
    let mut b = Pc::new(server.0.path(), "+2- Sounds - B\r\n-1- Guns - A\r\n-GAMMA_separator\r\n",
        &[(&guns, b"b guns"), (&format!("2- Sounds - B/{FILE}"), b"b sounds")]);
    // Not wanted: nothing changes.
    assert!(b.take(&me()).unwrap().mcm);
    assert_eq!(b.file(&guns).unwrap(), "b guns");
    b.store.undo().unwrap();
    // The list switches `1- Guns - A` on, and that is the file the game will read.
    assert!(b.take_with(&me(), ALL).unwrap().mcm);
    assert_eq!((b.file(&guns).unwrap(), b.file(&format!("2- Sounds - B/{FILE}")).unwrap()), ("a wins".into(), "b sounds".into()));
    assert!(b.job(|store, sync, job| sync.plan(&Lines::of(store), &me(), job)).unwrap().preview.nothing);
    b.store.undo().unwrap();
    assert_eq!(b.file(&guns).unwrap(), "b guns");
    b.store.redo().unwrap();
    assert_eq!(b.file(&guns).unwrap(), "a wins");

    // Settings the game wrote by itself lie in the overwrite folder and win everywhere.
    put(a.store.inst.overwrite_dir().join(FILE), "a overwrites");
    a.push_with(ALL).unwrap();
    let mut c = Pc::new(server.0.path(), "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n", &[]);
    c.take_with(&me(), ALL).unwrap();
    assert_eq!(fs::read_to_string(c.store.inst.overwrite_dir().join(FILE)).unwrap(), "a overwrites");
}

/// The author's page: the releases, their archives, and what was asked for.
struct Shop {
    tmp: tempfile::TempDir,
    address: String,
    asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

fn seven_zip() -> PathBuf {
    [r"G:\GAMMA\.Grok's Modpack Installer\resources\7zip\7z.exe", r"C:\Program Files\7-Zip\7z.exe"]
        .into_iter().map(PathBuf::from).find(|p| p.is_file()).expect("7-Zip")
}

impl Shop {
    fn new(releases: &[(&str, &[(&str, &str)])]) -> Self {
        use sha2::{Digest, Sha256};
        let tmp = tempfile::tempdir().unwrap();
        let mut all = Vec::new();
        for (at, (tag, files)) in releases.iter().enumerate() {
            let dir = tmp.path().join(format!("{tag}-files"));
            for (path, text) in *files {
                put(dir.join(path), text);
            }
            let name = format!("xrRazom-{tag}-Slim.zip");
            assert!(Command::new(seven_zip()).args(["a", "-bso0", "-bsp0"]).arg(tmp.path().join(&name)).arg(".").current_dir(&dir).status().unwrap().success());
            let bytes = fs::read(tmp.path().join(&name)).unwrap();
            let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            // The newest comes first, as on the page. A build for trying out says so in its name.
            let (day, trial) = (28 - at, tag.contains("dev"));
            let release = format!("{{\"tag_name\":\"{tag}\",\"prerelease\":{trial},\"published_at\":\"2026-12-{day}T10:00:00Z\",\"assets\":[{{\"name\":\"big.zip\",\"size\":1}},{{\"name\":\"{name}\",\"size\":{},\"digest\":\"sha256:{sha}\"}}]}}", bytes.len());
            put(tmp.path().join(tag), &release);
            all.push(release);
        }
        put(tmp.path().join("releases"), format!("[{}]", all.join(",")));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (dir, heard) = (tmp.path().to_path_buf(), asked.clone());
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for mut stream in listener.incoming().flatten() {
                let mut buffer = [0u8; 4096];
                let count = stream.read(&mut buffer).unwrap_or(0);
                let text = String::from_utf8_lossy(&buffer[..count]).into_owned();
                let path = text.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap().to_string();
                let from = text.lines().find_map(|l| l.strip_prefix("Range: bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
                heard.lock().unwrap().push(format!("{path}{}", if from.is_some() { " end" } else { "" }));
                let _ = match fs::read(dir.join(path.rsplit('/').next().unwrap())) {
                    Ok(bytes) => {
                        let (code, bytes) = match from { Some(at) => ("206 Partial Content", &bytes[at..]), None => ("200 OK", &bytes[..]) };
                        write!(stream, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).and_then(|()| stream.write_all(bytes))
                    }
                    Err(_) => write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                };
            }
        });
        Self { tmp, address, asked }
    }
    /// How many whole archives were downloaded since the last question.
    fn downloads(&self) -> usize {
        std::mem::take(&mut *self.asked.lock().unwrap()).iter().filter(|a| a.ends_with(".zip")).count()
    }
}

const NET: &str = "Anomaly/bin/GameNetworkingSockets.dll";
const EXE: &str = "Anomaly/bin/AnomalyDX11.exe";
const V1: &[(&str, &str)] = &[(EXE, "exe one"), (NET, "net"), ("Anomaly/bin/old.dll", "old"), ("Anomaly/bin/kept.dll", "kept"), ("Anomaly/bin/steam_appid.txt", "111"),
    ("Anomaly/gamedata/shaders/a.ps", "shader"), ("gamedata/scripts/mod.script", "part of a mod")];
const V2: &[(&str, &str)] = &[(EXE, "exe two"), (NET, "net"), ("Anomaly/bin/steam_appid.txt", "111"),
    ("Anomaly/gamedata/shaders/a.ps", "shader"), ("Anomaly/gamedata/shaders/b.ps", "shader b"), ("gamedata/scripts/mod.script", "part of a mod")];

/// What the launcher of G.A.M.M.A. keeps beside the mods. It lays one of the engine's files itself.
fn gamma_data(pc: &Pc) {
    let resources = pc.store.inst.installer_dir().join("resources");
    for (name, file) in [("Stalker_GAMMA", "G.A.M.M.A/modpack_patches/bin/kept.dll"), ("gamma_large_files_v2", "x"), ("teivaz_anomaly_gunslinger", "x")] {
        let dir = resources.join(name);
        put(dir.join(file), "G.A.M.M.A.");
        git(&dir, &["init", "-q", "-b", "main"]);
        git(&dir, &["add", "."]);
        git(&dir, &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qm", "x"]);
    }
}

/// Installs a release by hand, as players did so far.
fn by_hand(pc: &Pc, files: &[(&str, &str)], app_id: &str) {
    for (path, text) in files {
        if let Some(path) = path.strip_prefix("Anomaly/") {
            put(pc.game(path), text);
        }
    }
    put(pc.game("bin/steam_appid.txt"), app_id);
}
fn text(path: PathBuf) -> Option<String> {
    fs::read_to_string(path).ok()
}

#[test]
fn the_engine_comes_from_its_author() {
    let server = Server::new();
    let shop = Shop::new(&[("v2", V2), ("v1", V1)]);
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    a.shop = shop.address.clone();
    by_hand(&a, V2, "480\r\n");
    let pushed = a.push_with(ALL).unwrap();
    assert_eq!((pushed.xrrazom.as_deref(), pushed.notes.len()), (Some("2"), 0), "{:?}", pushed.notes);
    assert_eq!(shop.downloads(), 0);
    let ever = git(server.0.path(), &["log", "--all", "--name-only", "--format="]);
    assert!(!ever.contains(".exe") && !ever.contains(".dll"), "{ever}");
    // Known by now, so the author is not asked again.
    assert!(a.push_with(ALL).unwrap().same);
    assert!(shop.asked.lock().unwrap().is_empty());

    let clean = "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n";
    let mut b = Pc::new(server.0.path(), clean, &[]);
    b.shop = shop.address.clone();
    by_hand(&b, V1, "111");
    gamma_data(&b);
    put(b.game("bin/mine.dll"), "mine");
    put(b.game("appdata/shaders_cache/x"), "drawn");
    let preview = b.take(&me()).unwrap();
    assert_eq!(preview.xrrazom.as_ref().map(|r| (r.version.as_str(), r.files)), Some(("2", 2)));
    assert_eq!(preview.xrrazom.unwrap().old.as_deref(), Some("1"));
    assert_eq!((shop.downloads(), text(b.game("bin/AnomalyDX11.exe")).unwrap()), (0, "exe one".into()));
    b.store.undo().unwrap();

    b.take_with(&me(), ALL).unwrap();
    assert_eq!(shop.downloads(), 1);
    let now = |pc: &Pc| ["bin/AnomalyDX11.exe", "bin/old.dll", "bin/mine.dll", "bin/steam_appid.txt", "gamedata/shaders/a.ps", "gamedata/shaders/b.ps"]
        .map(|p| text(pc.game(p)).unwrap_or_default());
    assert_eq!(now(&b), ["exe two", "", "mine", "480", "shader", "shader b"]);
    assert!(!b.game("appdata/shaders_cache").exists() && !b.game("gamedata/scripts").exists());
    assert!(b.store.undo_label().unwrap().starts_with(aez_core::sync::RAZOM_LABEL));
    assert!(b.job(|store, sync, job| sync.plan(&Lines::of(store), &me(), job)).unwrap().preview.nothing);
    b.store.undo().unwrap();
    assert_eq!(now(&b), ["exe one", "old", "mine", "111", "shader", ""]);
    assert_eq!(text(b.game("bin/kept.dll")).unwrap(), "kept");
    b.store.redo().unwrap();
    assert_eq!(now(&b), ["exe two", "", "mine", "480", "shader", "shader b"]);
    assert_eq!(text(b.game("bin/kept.dll")).unwrap(), "kept");

    // Without the data of G.A.M.M.A. nobody knows which files it needs, so none is taken away.
    let mut c = Pc::new(server.0.path(), clean, &[]);
    c.shop = shop.address.clone();
    by_hand(&c, V1, "111");
    c.take_with(&me(), ALL).unwrap();
    assert_eq!(now(&c), ["exe two", "old", "", "480", "shader", "shader b"]);
}

/// The app can start the game under another number than the one in the file.
#[test]
fn the_steam_number_is_the_one_the_game_runs_under() {
    let server = Server::new();
    let shop = Shop::new(&[("v2", V2)]);
    let clean = "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n";
    let mut a = Pc::new(server.0.path(), clean, &[]);
    a.shop = shop.address.clone();
    a.steam = Some("480".into());
    by_hand(&a, V2, "41700");
    a.push_with(ALL).unwrap();
    let look = |steam: Option<&str>, file: &str| {
        let mut b = Pc::new(server.0.path(), clean, &[]);
        b.shop = shop.address.clone();
        b.steam = steam.map(str::to_string);
        by_hand(&b, V2, file);
        let preview = b.take_with(&me(), ALL).unwrap();
        (preview.xrrazom.is_some(), preview.notes.len(), text(b.game("bin/steam_appid.txt")).unwrap())
    };
    assert_eq!(look(None, "480"), (false, 0, "480".into()));
    assert_eq!(look(None, "41700"), (true, 0, "480".into()));
    assert_eq!(look(Some("480"), "41700"), (false, 0, "41700".into()));
    // Here the file changes nothing, so the player is told where to switch.
    assert_eq!(look(Some("41700"), "41700"), (false, 1, "41700".into()));
}

#[test]
fn a_release_nobody_answers_for_is_not_called_somebodys_own() {
    let server = Server::new();
    let shop = Shop::new(&[("v2", V2)]);
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    a.shop = shop.address.clone();
    by_hand(&a, V2, "480");
    fs::remove_file(shop.tmp.path().join("xrRazom-v2-Slim.zip")).unwrap();
    let pushed = a.push_with(ALL).unwrap();
    assert!(pushed.xrrazom.is_none() && pushed.notes.len() == 1 && pushed.notes[0].starts_with("Chưa ghi được"), "{:?}", pushed.notes);
}

/// A second PC of the same player, or the first one after Windows was set up again.
#[test]
fn another_pc_asks_before_it_replaces_saves_and_settings() {
    const FILE: &str = "gamedata/configs/axr_options.ltx";
    let settings = format!("1- Guns - A/{FILE}");
    let clean = "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n";
    let server = Server::new();
    let mut a = Pc::new(server.0.path(), clean, &[(&settings, b"chosen with care")]);
    save(&a, "long.scop", "a hundred hours", 1_700_000_000);
    assert!(a.push_with(ALL).unwrap().others.is_empty());
    // What this PC sent itself may be replaced without a word.
    save(&a, "long.scop", "a hundred and one", 1_700_000_100);
    assert!(a.push_with(ALL).unwrap().others.is_empty());
    let files = server.files();

    let mut b = Pc::new(server.0.path(), clean, &[(&settings, b"as installed")]);
    save(&b, "player - autosave.scop", "new", 1_800_000_000);
    let pushed = b.push_with(ALL).unwrap();
    assert_eq!((pushed.others, pushed.gone.len(), pushed.same), (vec!["Cài đặt MCM".to_string(), "Save long".into()], 0, false));
    assert_eq!(server.files(), files);
    // Nor does leaving them out take them away.
    assert_eq!(b.push().unwrap().others.len(), 2);
    // After taking the own list both PCs hold the same, and nothing is asked.
    b.take_with(&me(), ALL).unwrap();
    let pushed = b.push_with(ALL).unwrap();
    assert_eq!((pushed.others.len(), pushed.saves), (0, 2));
    // The game was installed again: what this PC sent itself may now be the only copy.
    fs::remove_dir_all(b.game("appdata/savedgames")).unwrap();
    save(&b, "fresh start.scop", "fresh", 1_900_000_000);
    assert_eq!(b.push_with(ALL).unwrap().others.len(), 2);
    // And with a yes they are replaced.
    let mut c = Pc::new(server.0.path(), clean, &[(&settings, b"as installed")]);
    save(&c, "c.scop", "c", 1_800_000_000);
    assert_eq!(c.push_with(ALL).unwrap().others.len(), 3);
    assert_eq!(c.job(|store, sync, job| sync.push(&Lines::of(store), true, ALL, job)).unwrap().saves, 1);
    // Without a settings file here, the one up there stays.
    let mut d = Pc::new(server.0.path(), clean, &[]);
    let pushed = d.push_with(ALL).unwrap();
    assert_eq!((pushed.others.len(), pushed.mcm, pushed.saves, pushed.same), (0, true, 1, true));
}

#[test]
fn only_new_saves_leave_nothing_to_take_back() {
    let clean = "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n";
    let server = Server::new();
    let mut a = Pc::new(server.0.path(), clean, &[]);
    // The game's scripts write their part in lower case.
    save(&a, "Test.scop", "test", 1_700_000_000);
    save(&a, "test.scoc", "script", 1_700_000_000);
    a.push_with(ALL).unwrap();
    // A friend: other login, so the folder is renamed.
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["clone", "-q", "-b", "main", "-c", "core.autocrlf=false", &server.0.path().to_string_lossy(), "."]);
    git(dir.path(), &["mv", &format!("nguoi-choi/{}", me()), "nguoi-choi/friend"]);
    let list = dir.path().join("nguoi-choi/friend/list.json");
    let mut json: serde_json::Value = serde_json::from_str(&fs::read_to_string(&list).unwrap()).unwrap();
    json["saves"][0]["time"] = u64::MAX.into();
    fs::write(&list, json.to_string()).unwrap();
    git(dir.path(), &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qam", "x"]);
    git(dir.path(), &["push", "-q", "origin", "HEAD:main"]);

    let mut b = Pc::new(server.0.path(), clean, &[]);
    b.store.set_on(&["1- Guns - A".into()], false).unwrap();
    b.store.set_on(&["1- Guns - A".into()], true).unwrap();
    let was = b.store.last_change();
    let undoable = b.job(|store, sync, job| {
        let plan = sync.plan(&Lines::of(store), "friend", job)?;
        sync.fetch(&plan, ALL, job)?;
        sync.apply(store, &plan, ALL, job)
    }).unwrap();
    assert_eq!((undoable, b.store.last_change()), (false, was));
    assert_eq!(b.saves(), pairs(&[("Test.scoc", "script"), ("Test.scop", "test")]));
    // A friend's save is not passed on as one's own.
    save(&b, "mine.scop", "mine", 1_600_000_000);
    assert_eq!(b.push_with(ALL).unwrap().saves, 1);
    assert_eq!(server.files().iter().filter(|f| f.contains("/save/") && !f.contains("friend")).count(), 1);
    // Played on, it is.
    save(&b, "Test.scop", "played on", 1_900_000_000);
    assert_eq!(b.push_with(ALL).unwrap().saves, 2);
}

#[test]
fn no_other_program_gets_in() {
    let server = Server::new();
    let shop = Shop::new(&[("v2", V2)]);
    let mut a = Pc::new(server.0.path(), MINE, MINE_MODS);
    a.shop = shop.address.clone();
    // Somebody's own build: said, not sent, and the list goes up all the same.
    by_hand(&a, V2, "480");
    put(a.game("bin/AnomalyDX11.exe"), "exe 2.0");
    let pushed = a.push_with(ALL).unwrap();
    assert!(pushed.xrrazom.is_none() && pushed.notes.iter().any(|n| n.contains("không giống bản phát hành nào")), "{:?}", pushed.notes);
    by_hand(&a, V2, "480");
    assert!(a.push_with(ALL).unwrap().xrrazom.is_some());

    let clean = "+2- Sounds - B\r\n+1- Guns - A\r\n-GAMMA_separator\r\n";
    let mut b = Pc::new(server.0.path(), clean, &[]);
    b.shop = shop.address.clone();
    // The archive on the way is not the one the author published.
    let zip = shop.tmp.path().join("xrRazom-v2-Slim.zip");
    let mut bytes = fs::read(&zip).unwrap();
    let good = bytes.clone();
    bytes[40] ^= 1;
    fs::write(&zip, &bytes).unwrap();
    let before = b.list();
    let error = b.take_with(&me(), ALL).unwrap_err();
    assert!(error.message.contains("không đúng bản của tác giả"), "{error}");
    assert_eq!((b.list(), b.game("bin/AnomalyDX11.exe").exists()), (before, false));
    fs::write(&zip, &good).unwrap();

    // A list that names other content than the author's page is refused, the mods still come.
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["clone", "-q", "-b", "main", "-c", "core.autocrlf=false", &server.0.path().to_string_lossy(), "."]);
    let list = dir.path().join(format!("nguoi-choi/{}/list.json", me()));
    let honest = fs::read_to_string(&list).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&honest).unwrap();
    for (field, value) in [("sha256", "0".repeat(64)), ("tag", "../../../evil/repo/releases/download/v2".into()), ("file", "x/../evil.zip".into()), ("app_id", "480\n1".into())] {
        let was = json["xrrazom"][field].clone();
        assert!(was.is_string(), "{field}");
        json["xrrazom"][field] = value.into();
        fs::write(&list, json.to_string()).unwrap();
        json["xrrazom"][field] = was;
        git(dir.path(), &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qam", field]);
        git(dir.path(), &["push", "-q", "origin", "HEAD:main"]);
        let preview = b.job(|store, sync, job| sync.plan(&Lines::of(store), &me(), job)).unwrap().preview;
        assert!(preview.xrrazom.is_none() && preview.notes.len() == 1 && !preview.new_mods.is_empty(), "{field}: {preview:?}");
    }
    assert!(!shop.asked.lock().unwrap().iter().any(|a| a.contains("evil")));
}

/// A save goes into the game folder under a name from the internet.
#[test]
fn refuses_saves_with_other_names() {
    for bad in ["run.exe", "deep/x.scop", ".scop"] {
        let server = Server::new();
        Pc::new(server.0.path(), MINE, MINE_MODS).push().unwrap();
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["clone", "-q", "-b", "main", "-c", "core.autocrlf=false", &server.0.path().to_string_lossy(), "."]);
        put(dir.path().join(format!("nguoi-choi/{}/save/{bad}", me())), "x");
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qm", "x"]);
        git(dir.path(), &["push", "-q", "origin", "HEAD:main"]);
        let mut b = Pc::new(server.0.path(), MINE, MINE_MODS);
        assert!(b.take_with(&me(), ALL).unwrap_err().message.contains("không hợp lệ"), "{bad}");
    }
}

// ------------------------------------------------------------------ newer versions

/// The author's installer, shortened: the same questions in the same order.
const ASKS: &str = r#"<config><moduleName>xrRazom Co-op</moduleName>
<requiredInstallFiles><folder source="gamedata" destination="gamedata"/></requiredInstallFiles>
<installSteps order="Explicit">
<installStep name="Engine files"><optionalFileGroups order="Explicit"><group name="Copy both" type="SelectAny"><plugins order="Explicit">
<plugin name="I've copied the bin folder / A"><description/><conditionFlags><flag name="bin">On</flag></conditionFlags><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
<plugin name="I've copied the gamedata folder / B"><description/><conditionFlags><flag name="data">On</flag></conditionFlags><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
</plugins></group></optionalFileGroups></installStep>
<installStep name="Your install"><optionalFileGroups order="Explicit"><group name="What is this?" type="SelectExactlyOne"><plugins order="Explicit">
<plugin name="Anomaly"><description/><conditionFlags><flag name="gamma">Off</flag></conditionFlags><typeDescriptor><type name="Recommended"/></typeDescriptor></plugin>
<plugin name="G.A.M.M.A."><description/><conditionFlags><flag name="gamma">On</flag></conditionFlags><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
</plugins></group></optionalFileGroups></installStep>
<installStep name="Grass"><visible><flagDependency flag="gamma" value="On"/></visible><optionalFileGroups order="Explicit"><group name="For GAMMA" type="SelectAny"><plugins order="Explicit">
<plugin name="Grass fix for GAMMA"><description/><files><folder source="options\Grass\gamedata" destination="gamedata"/></files><typeDescriptor><type name="Recommended"/></typeDescriptor></plugin>
</plugins></group></optionalFileGroups></installStep>
</installSteps>
<conditionalFileInstalls><patterns><pattern><dependencies><flagDependency flag="gamma" value="On"/></dependencies>
<files><folder source="gamma\gamedata" destination="gamedata"/></files></pattern></patterns></conditionalFileInstalls></config>"#;
const FULL_1: &[(&str, &str)] = &[(EXE, "exe one"), (NET, "net"), ("Anomaly/bin/old.dll", "old"), ("Anomaly/bin/steam_appid.txt", "111"), ("Anomaly/gamedata/shaders/a.ps", "shader"),
    ("fomod/ModuleConfig.xml", ASKS), ("gamedata/scripts/xrr_a.script", "a one"), ("gamedata/scripts/xrr_b.script", "b"), ("gamedata/textures/t.dds", "t"),
    ("gamma/gamedata/configs/guns.ltx", "guns one"), ("options/Grass/gamedata/shaders/grass.ps", "grass one")];
const FULL_2: &[(&str, &str)] = &[(EXE, "exe two"), (NET, "net"), ("Anomaly/bin/steam_appid.txt", "111"), ("Anomaly/gamedata/shaders/a.ps", "shader two"),
    ("fomod/ModuleConfig.xml", ASKS), ("gamedata/scripts/xrr_a.script", "a two"), ("gamedata/scripts/xrr_b.script", "b"), ("gamedata/scripts/xrr_c.script", "c"), ("gamedata/textures/t.dds", "t"),
    ("gamma/gamedata/configs/guns.ltx", "guns two"), ("options/Grass/gamedata/shaders/grass.ps", "grass two")];
/// The mod as the author's installer makes it for G.A.M.M.A.
const MOD_1: &[(&str, &str)] = &[("gamedata/scripts/xrr_a.script", "a one"), ("gamedata/scripts/xrr_b.script", "b"), ("gamedata/textures/t.dds", "t"),
    ("gamedata/configs/guns.ltx", "guns one"), ("gamedata/shaders/grass.ps", "grass one"), ("meta.ini", "[General]\nversion=1\ninstallationFile=old.zip\nnotes=mine\n")];
const MOD_2: &[(&str, &str)] = &[("gamedata/scripts/xrr_a.script", "a two"), ("gamedata/scripts/xrr_b.script", "b"), ("gamedata/scripts/xrr_c.script", "c"), ("gamedata/textures/t.dds", "t"),
    ("gamedata/configs/guns.ltx", "guns two"), ("gamedata/shaders/grass.ps", "grass two")];
const COOP_LIST: &str = "+Patch\r\n+Co-op của tôi\r\n+Súng mới\r\n-Mods of Mod_separator\r\n+1- Guns - A\r\n+2- Sounds - B\r\n-GAMMA_separator\r\n";

/// A PC with release 1 of xrRazom, its mod under a name of the player's own, and a mod over it.
fn with_xrrazom(server: &Server, shop: &Shop) -> Pc {
    let mut pc = Pc::new(server.0.path(), COOP_LIST, &[("Súng mới/gamedata/configs/gun.ltx", b"dame = 1"),
        ("Patch/gamedata/scripts/xrr_a.script", b"patched"), ("Patch/gamedata/textures/t.dds", b"mine")]);
    pc.shop = shop.address.clone();
    by_hand(&pc, FULL_1, "480");
    gamma_data(&pc);
    lay_mod(&pc, "Co-op của tôi", MOD_1);
    // The list was read before the mod was there.
    pc.store = Store::open(pc.store.inst.clone()).unwrap().0;
    pc
}
fn lay_mod(pc: &Pc, name: &str, files: &[(&str, &str)]) {
    for (path, text) in files {
        put(pc.store.inst.mod_dir(name).join(path), text);
    }
}
/// All files below a folder.
fn all_in(dir: &Path) -> Vec<(String, String)> {
    let mut all: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"), String::from_utf8_lossy(&fs::read(e.path()).unwrap()).into_owned())).collect();
    all.sort();
    all
}
impl Pc {
    fn author(&self) -> Author {
        Author::open(&self.store.inst).at(&self.shop)
    }
    fn look(&mut self) -> Result<upgrade::State> {
        let author = self.author();
        self.job(|store, _, job| upgrade::check(&author, &store.inst, Some("480"), job))
    }
    fn plan_upgrade(&mut self) -> Result<Option<upgrade::Plan>> {
        let author = self.author();
        self.job(|store, _, job| upgrade::plan(&author, &store.inst, &store.lines(), Some("480"), job))
    }
    fn upgrade(&mut self, plan: &upgrade::Plan) -> Result<()> {
        let author = self.author();
        self.job(|store, _, job| {
            let place = upgrade::Place::of(store)?;
            let made = plan.make(&author, place, job)?;
            plan.put(&author, store, made, job)
        })
    }
    /// Everything an upgrade may touch.
    fn state(&self) -> Vec<(String, String)> {
        let mut all = all_in(&self.store.inst.mod_dir("Co-op của tôi"));
        all.extend(all_in(&self.game("bin")));
        all.extend(all_in(&self.game("gamedata")));
        all.push(("list".into(), fs::read_to_string(self.store.inst.root.join("profiles/G.A.M.M.A/modlist.txt")).unwrap()));
        all
    }
}

#[test]
fn xrrazom_goes_up_with_its_mod() {
    let server = Server::new();
    let shop = Shop::new(&[("v3-dev.abc", V1), ("v2", FULL_2), ("v1", FULL_1)]);
    let mut pc = with_xrrazom(&server, &shop);
    put(pc.store.inst.mod_dir("Co-op của tôi").join("gamedata/scripts/xrr_b.script"), "b, but mine");
    put(pc.game("appdata/shaders_cache/r4/x"), "old");
    let before = pc.state();

    // The build for trying out is newer still, and not offered.
    let state = pc.look().unwrap();
    assert_eq!((state.here.as_deref(), state.own_build, state.new.as_deref()), (Some("1"), false, Some("2")));
    let plan = pc.plan_upgrade().unwrap().unwrap();
    let p = &plan.preview;
    assert_eq!((p.version.as_str(), p.day.as_str(), p.old.as_deref(), p.mod_name.as_str()), ("2", "2026-12-27", Some("1"), "Co-op của tôi"));
    assert_eq!((p.fresh, p.own_build, p.edited.clone()), (false, false, vec!["gamedata/scripts/xrr_b.script".to_string()]));
    // The picture is the same in both releases, so the patch for it still fits.
    assert_eq!(p.over, vec![upgrade::Over { name: "Patch".into(), files: vec!["gamedata/scripts/xrr_a.script".into()] }]);
    assert_eq!(shop.downloads(), 0);
    assert!(p.bytes > 0);
    assert_eq!(pc.state(), before);

    pc.upgrade(&plan).unwrap();
    assert_eq!(shop.downloads(), 1);
    let mut files = all_in(&pc.store.inst.mod_dir("Co-op của tôi"));
    let meta = files.iter().position(|(p, _)| p == "meta.ini").map(|at| files.remove(at).1).unwrap();
    let mut wanted: Vec<_> = MOD_2.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
    wanted.sort();
    files.retain(|(p, _)| p.starts_with("gamedata/"));
    assert_eq!(files, wanted);
    assert_eq!(meta, "[General]\r\nversion=2\r\ninstallationFile=xrRazom-v2-Slim.zip\r\nnotes=mine\r\n");
    assert_eq!(text(pc.game("bin/AnomalyDX11.exe")).as_deref(), Some("exe two"));
    assert_eq!(text(pc.game("gamedata/shaders/a.ps")).as_deref(), Some("shader two"));
    assert!(!pc.game("bin/old.dll").exists());
    assert_eq!(text(pc.game("bin/steam_appid.txt")).as_deref(), Some("480"));
    assert!(!pc.game("appdata/shaders_cache/r4/x").exists());
    assert_eq!(pc.state().last(), before.last(), "the list stays");
    // Nothing is left behind, and nothing is newer now.
    assert!(!pc.game(".aez/ready").read_dir().is_ok_and(|mut d| d.next().is_some()));
    assert!(!pc.store.inst.own_dir().join("sync/xrrazom/xrRazom-v2-Slim.zip").exists());
    let state = pc.look().unwrap();
    assert_eq!((state.here.as_deref(), state.new), (Some("2"), None));
    assert!(pc.plan_upgrade().unwrap().is_none());

    // One step back brings back both parts, and one forward again.
    let after = pc.state();
    assert!(pc.store.undo_label().unwrap().starts_with(upgrade::UPGRADE_LABEL));
    pc.store.undo().unwrap();
    assert_eq!(pc.state(), before);
    assert_eq!(pc.look().unwrap().new.as_deref(), Some("2"));
    pc.store.redo().unwrap();
    assert_eq!(pc.state(), after);
}

#[test]
fn only_a_newer_release_for_everybody_is_offered() {
    let server = Server::new();
    // Somebody on a build that came out after the last release is not sent back.
    let shop = Shop::new(&[("v3-dev.abc", FULL_1), ("v2", FULL_2)]);
    let mut pc = with_xrrazom(&server, &shop);
    let state = pc.look().unwrap();
    assert_eq!((state.here.as_deref(), state.new), (Some("3-dev.abc"), None));
    assert!(pc.plan_upgrade().unwrap().is_none());

    // His own build: quiet, until he asks.
    let shop = Shop::new(&[("v2", FULL_2)]);
    let mut pc = with_xrrazom(&server, &shop);
    let state = pc.look().unwrap();
    assert_eq!((state.here, state.own_build, state.new), (None, true, None));
    assert!(pc.plan_upgrade().unwrap().unwrap().preview.own_build);

    // The programs are there already, the mod was forgotten.
    let shop = Shop::new(&[("v2", FULL_2), ("v1", FULL_1)]);
    let mut pc = with_xrrazom(&server, &shop);
    fs::remove_file(pc.game("bin/old.dll")).unwrap();
    by_hand(&pc, FULL_2, "480");
    assert_eq!(pc.look().unwrap().new, None);
    let plan = pc.plan_upgrade().unwrap().unwrap();
    assert_eq!((plan.preview.version.as_str(), plan.preview.files), ("2", 0));
    pc.upgrade(&plan).unwrap();
    assert_eq!(text(pc.store.inst.mod_dir("Co-op của tôi").join("gamedata/scripts/xrr_a.script")).as_deref(), Some("a two"));
    assert!(pc.plan_upgrade().unwrap().is_none());

    // Nobody answers: an error, and not "nothing new".
    let mut pc = with_xrrazom(&server, &shop);
    pc.shop = "http://127.0.0.1:9".into();
    assert!(pc.look().is_err() && pc.plan_upgrade().is_err());
}

#[test]
fn xrrazom_can_be_put_in_for_the_first_time() {
    let server = Server::new();
    let shop = Shop::new(&[("v2", FULL_2)]);
    let mut pc = Pc::new(server.0.path(), MINE, MINE_MODS);
    pc.shop = shop.address.clone();
    gamma_data(&pc);
    put(pc.game("bin/AnomalyDX11.exe"), "the game's own");
    let state = pc.look().unwrap();
    assert_eq!((state.here, state.own_build, state.new), (None, false, None));
    let plan = pc.plan_upgrade().unwrap().unwrap();
    assert_eq!((plan.preview.fresh, plan.preview.mod_name.as_str()), (true, "xrRazom Co-op"));
    pc.upgrade(&plan).unwrap();
    // It wins over everything, and is on.
    let last = pc.store.lines().pop().unwrap();
    assert_eq!((last.name.as_str(), last.on), ("xrRazom Co-op", true));
    assert_eq!(text(pc.game("bin/AnomalyDX11.exe")).as_deref(), Some("exe two"));
    // Without a number the game would not find Steam.
    assert_eq!(text(pc.game("bin/steam_appid.txt")).as_deref(), Some("111"));
    pc.store.undo().unwrap();
    assert_eq!(text(pc.game("bin/AnomalyDX11.exe")).as_deref(), Some("the game's own"));
    assert!(!pc.store.inst.mod_dir("xrRazom Co-op").exists() && !pc.game("bin/steam_appid.txt").exists());
}

#[test]
fn an_installer_nobody_knows_changes_nothing() {
    let server = Server::new();
    let other = ASKS.replace("<folder source=\"gamma\\gamedata\" destination=\"gamedata\"/>", "<folder source=\"gamma\\gamedata\" destination=\"elsewhere\"/>");
    let files: Vec<(&str, &str)> = FULL_2.iter().map(|&(p, t)| (p, if p.starts_with("fomod/") { other.as_str() } else { t })).collect();
    let none: Vec<(&str, &str)> = FULL_2.iter().filter(|(p, _)| !p.starts_with("fomod/")).copied().collect();
    for files in [files, none] {
        let shop = Shop::new(&[("v2", &files), ("v1", FULL_1)]);
        let mut pc = with_xrrazom(&server, &shop);
        let before = pc.state();
        let plan = pc.plan_upgrade().unwrap().unwrap();
        let error = pc.upgrade(&plan).unwrap_err();
        assert!(error.message.contains("kéo vào app"), "{}", error.message);
        assert_eq!(pc.state(), before);
        assert_eq!(pc.store.undo_label(), None);
    }
}

/// Puts a version of the app into the repository, signed with `key`.
fn publish(server: &Server, key: &minisign::SecretKey, version: &str, setup: &[u8], claimed: &[u8]) {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let sha: String = Sha256::digest(claimed).iter().map(|b| format!("{b:02x}")).collect();
    let about = format!("{{\"version\":\"{version}\",\"file\":\"aez-{version}.exe\",\"sha256\":\"{sha}\",\"size\":{},\"notes\":[\"Mới\"]}}", claimed.len());
    let signature = minisign::sign(None, key, about.as_bytes(), None, None).unwrap().into_string();
    let tmp = tempfile::tempdir().unwrap();
    git(tmp.path(), &["clone", "-q", "-b", "main", &server.0.path().to_string_lossy(), "x"]);
    let clone = tmp.path().join("x");
    put(clone.join("app/app.json"), about);
    put(clone.join("app/app.json.sig"), base64::engine::general_purpose::STANDARD.encode(signature));
    put(clone.join(format!("app/aez-{version}.exe")), setup);
    git(&clone, &["add", "-A"]);
    git(&clone, &["-c", "user.name=o", "-c", "user.email=o@o", "commit", "-qm", version]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);
}

#[test]
fn the_app_only_takes_what_its_maker_signed() {
    use base64::Engine;
    let server = Server::new();
    let minisign::KeyPair { pk, sk } = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let key = base64::engine::general_purpose::STANDARD.encode(pk.to_box().unwrap().to_string());
    let mut pc = Pc::new(server.0.path(), MINE, MINE_MODS);
    // Nobody has put an app there yet; then a list, which must live beside it.
    let ask = |pc: &mut Pc, here: &str| pc.job(|_, sync, job| app::check(sync, &key, here, job));
    assert!(ask(&mut pc, "0.4.0").unwrap().is_none());
    pc.push().unwrap();
    assert!(ask(&mut pc, "0.4.0").unwrap().is_none());

    publish(&server, &sk, "0.10.0", b"setup", b"setup");
    let offer = ask(&mut pc, "0.9.9").unwrap().unwrap();
    assert_eq!((offer.version.as_str(), offer.notes.len()), ("0.10.0", 1));
    let setup = pc.job(|store, sync, job| app::fetch(sync, &store.inst, &offer, job)).unwrap();
    assert_eq!(fs::read(setup).unwrap(), b"setup");
    // The same or an older one is not news, however well it is signed.
    assert!(ask(&mut pc, "0.10.0").unwrap().is_none() && ask(&mut pc, "1.0.0").unwrap().is_none());

    // The installer was swapped for another.
    publish(&server, &sk, "0.11.0", b"evil!", b"setup");
    let offer = ask(&mut pc, "0.10.0").unwrap().unwrap();
    assert!(pc.job(|store, sync, job| app::fetch(sync, &store.inst, &offer, job)).is_err());
    assert!(!pc.store.inst.own_dir().join("app").exists());

    // Somebody else's key.
    let other = minisign::KeyPair::generate_unencrypted_keypair().unwrap().sk;
    publish(&server, &other, "0.12.0", b"evil!", b"evil!");
    assert!(ask(&mut pc, "0.10.0").is_err());

    // A list pushed afterwards leaves the folder of the app alone.
    fs::write(pc.store.inst.mod_dir("Súng mới").join("gamedata/configs/gun.ltx"), "dame = 5").unwrap();
    pc.push().unwrap();
    assert!(git(server.0.path(), &["ls-tree", "-r", "--name-only", "main"]).contains("app/app.json.sig"));
}

#[test]
fn a_release_taken_down_is_not_taken_for_an_old_one() {
    let server = Server::new();
    let without = |shop: &Shop, tag: &str| {
        // The author deletes it: gone from the page, and its archive too.
        let page: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(shop.tmp.path().join("releases")).unwrap()).unwrap();
        let page: Vec<_> = page.into_iter().filter(|r| r["tag_name"] != tag).collect();
        put(shop.tmp.path().join("releases"), serde_json::to_vec(&page).unwrap());
        fs::remove_file(shop.tmp.path().join(tag)).unwrap();
        fs::remove_file(shop.tmp.path().join(format!("xrRazom-{tag}-Slim.zip"))).unwrap();
    };
    // A newer build for trying out: known to be newer, so going back is not offered as going up.
    let shop = Shop::new(&[("v3-dev.abc", FULL_1), ("v2", FULL_2)]);
    let mut pc = with_xrrazom(&server, &shop);
    assert_eq!(pc.look().unwrap().new, None);
    without(&shop, "v3-dev.abc");
    assert_eq!(pc.look().unwrap().new, None);
    assert!(pc.plan_upgrade().unwrap().is_none());
    // As version 0.3.0 left it, without the day and the full table: only on asking, and not as a sure thing.
    let dir = pc.store.inst.own_dir().join("sync/xrrazom");
    let known: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(dir.join("here.json")).unwrap()).unwrap();
    put(dir.join("here.json"), serde_json::to_vec(&known[..2]).unwrap());
    for file in fs::read_dir(&dir).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().ends_with("-all.json")) {
        fs::remove_file(file.path()).unwrap();
    }
    let state = pc.look().unwrap();
    assert_eq!((state.here.as_deref(), state.new), (Some("3-dev.abc"), None));
    let plan = pc.plan_upgrade().unwrap().unwrap();
    assert!(plan.preview.unsure);
    pc.upgrade(&plan).unwrap();
    assert_eq!(text(pc.game("bin/AnomalyDX11.exe")).as_deref(), Some("exe two"));

    // An older one that is gone does not stand in the way either.
    let shop = Shop::new(&[("v2", FULL_2), ("v1", FULL_1)]);
    let mut pc = with_xrrazom(&server, &shop);
    pc.look().unwrap();
    without(&shop, "v1");
    assert_eq!(pc.look().unwrap().new.as_deref(), Some("2"));
    let plan = pc.plan_upgrade().unwrap().unwrap();
    assert!(!plan.preview.unsure);
    pc.upgrade(&plan).unwrap();
    assert_eq!(text(pc.game("bin/AnomalyDX11.exe")).as_deref(), Some("exe two"));
}
