//! Two PCs sharing lists through a repository on this one.
use aez_core::error::Result;
use aez_core::job::{Event, Job};
use aez_core::sync::{Lines, Preview, Pushed, Sync};
use aez_core::{Instance, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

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
        Self { _tmp: tmp, store, server: server.to_path_buf() }
    }
    fn job<T>(&mut self, f: impl FnOnce(&mut Store, &mut Sync, &Job) -> Result<T>) -> Result<T> {
        let log = std::sync::Mutex::new(Vec::new());
        let stop = AtomicBool::new(false);
        let send = |e: Event| if let Event::Log { text, .. } = e { log.lock().unwrap().push(text) };
        let mut sync = Sync::open(&self.store.inst, &self.server.to_string_lossy()).unwrap();
        let result = f(&mut self.store, &mut sync, &Job::new(&stop, &send));
        if result.is_err() {
            eprintln!("{}", log.lock().unwrap().join("\n"));
        }
        result
    }
    fn push(&mut self) -> Result<Pushed> {
        self.job(|store, sync, job| sync.push(&Lines::of(store), false, job))
    }
    fn take(&mut self, name: &str) -> Result<Preview> {
        self.job(|store, sync, job| {
            let plan = sync.plan(&Lines::of(store), name, job)?;
            sync.fetch(&plan, job)?;
            sync.apply(store, &plan, job)?;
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
    let pushed = fresh.job(|store, sync, job| sync.push(&Lines::of(store), true, job)).unwrap();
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
