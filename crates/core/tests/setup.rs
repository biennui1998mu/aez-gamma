//! From an empty folder to an installation, with small made-up packages in place of the real ones.
mod common;
use aez_core::error::{Error, Result};
use aez_core::gamma::{Left, Row};
use aez_core::job::{Event, Job};
use aez_core::setup::{self, Game, Order, Parcel, Sources};
use aez_core::{Instance, Store};
use common::{git, put, serve, seven_zip};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

struct World {
    tmp: tempfile::TempDir,
    order: Order,
    sources: Sources,
    /// Pages of ModDB that were opened, by number.
    visits: Mutex<Vec<String>>,
    /// Pages that give no file.
    dead: Mutex<Vec<&'static str>>,
    /// The page that ends the app, as far as the disk can tell.
    stop_at: Mutex<Option<&'static str>>,
    log: Mutex<Vec<String>>,
}

fn sha256(file: &Path) -> String {
    Sha256::digest(fs::read(file).unwrap()).iter().map(|b| format!("{b:02x}")).collect()
}

const ADDONS: &str = "G.A.M.M.A/modpack_addons";
const DB: &str = "the levels of the game";

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let at = |p: &str| tmp.path().join(p);
        fs::create_dir_all(at("web")).unwrap();
        let world_pack = |name: &str, files: &[(&str, &str)]| {
            let dir = at("src").join(name);
            for (path, text) in files {
                put(dir.join(path), text);
            }
            let file = at("web").join(name);
            assert!(Command::new(seven_zip()).args(["a", "-bso0", "-bsp0"]).arg(&file).arg(".").current_dir(&dir).status().unwrap().success());
            file
        };
        let organizer = world_pack("organizer.7z", &[("ModOrganizer.exe", "mo"), ("usvfs_x64.dll", "vfs"), ("dlls/a.dll", "a")]);
        let sums = format!("{:x} *db\\levels.db0\r\n{:x} *fsgame.ltx\r\n", md5::compute(DB), md5::compute("other"));
        let anomaly = world_pack("277404.zip", &[
            ("AnomalyLauncher.exe", "l"), ("fsgame.ltx", "f"), ("bin/AnomalyDX11AVX.exe", "stock exe"), ("bin/stay.dll", "s"),
            ("db/levels.db0", DB), ("tools/checksums.md5", &sums), ("appdata/user.ltx.update", ""),
        ]);
        let mods: Vec<String> = [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")].iter().map(|(id, letter)| {
            let file = world_pack(&format!("{id}.zip"), &[(&format!("Main/gamedata/{letter}.ltx"), letter), ("Main/gamedata/over.ltx", "archive"), ("Main/patch/gamedata/over.ltx", "patch")]);
            // The real list has lines that begin the folder with a slash.
            let slash = if *id == 3 { "\\" } else { "" };
            // And lines with a folder inside the one before it, which the G.A.M.M.A. Launcher never installs.
            let inside = if *id == 4 { ":Main\\patch" } else { "" };
            format!("https://www.moddb.com/addons/start/{id}\t{slash}Main{inside}\t - X\t {}\thttps://p/{id}\t{id}.zip\t{:x}", letter.to_uppercase(), md5::compute(fs::read(file).unwrap()))
        }).collect();
        // Its author took the mod back and left an archive with an empty folder.
        fs::create_dir_all(at("src/6.zip/Gone/gamedata")).unwrap();
        let gone = world_pack("6.zip", &[]);
        let gone = format!("https://www.moddb.com/addons/start/6\tGone\t - X\t F\thttps://p/6\t6.zip\t{:x}", md5::compute(fs::read(gone).unwrap()));
        fs::write(at("list.txt"), format!(" Group\n{}\n{gone}\n", mods.join("\n"))).unwrap();

        let commit = |repo: &str, files: &[(&str, &str)]| {
            let dir = at("remote").join(repo);
            if !dir.is_dir() {
                fs::create_dir_all(&dir).unwrap();
                git(&dir, &["init", "-q", "-b", "main"]);
                git(&dir, &["config", "uploadpack.allowFilter", "true"]);
                git(&dir, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
            }
            for (path, text) in files {
                put(dir.join(path), text);
            }
            git(&dir, &["add", "-A"]);
            git(&dir, &["commit", "-qm", "x"]);
        };
        commit("Stalker_GAMMA", &[("old", "history")]);
        commit("Stalker_GAMMA", &[
            ("G.A.M.M.A/modpack_data/modlist.txt", "# x\n+G.A.M.M.A. Own\n-Nowhere\n-7- F - X\n+6- E - X\n+5- D - X\n+4- C - X\n+3- B - X\n+2- A - X\n-1- Group_separator\n"),
            ("G.A.M.M.A/modpack_data/modpack_maker_list.txt", "unused"),
            (&format!("{ADDONS}/2- A - X/gamedata/over.ltx"), "GAMMA's"),
            (&format!("{ADDONS}/G.A.M.M.A. Own/gamedata/own.ltx"), "own"), (&format!("{ADDONS}/G.A.M.M.A. Own/gamedata/lines.ltx"), "a\nb\n"), (&format!("{ADDONS}/G.A.M.M.A. Own/meta.ini"), ""),
            ("G.A.M.M.A/modpack_patches/bin/AnomalyDX11AVX.exe", "GAMMA's exe"), ("G.A.M.M.A/modpack_patches/appdata/user.ltx", "GAMMA's settings"),
            ("G.A.M.M.A/modpack_patches/gamedata/configs/g.ltx", "g"), ("G.A.M.M.A/modpack_patches/bin/dxgi.dll", "ReShade"), ("G.A.M.M.A_definition_version.txt", "920"),
        ]);
        commit("gamma_large_files_v2", &[("Big mod/gamedata/big.ltx", "big")]);
        commit("teivaz_anomaly_gunslinger", &[("README.md", "no guns")]);

        let port = serve(at("web"));
        let parcel = |file: &Path| Parcel { url: format!("http://127.0.0.1:{port}/{}", file.file_name().unwrap().to_string_lossy()), sha256: sha256(file) };
        let never = Parcel { url: "http://127.0.0.1:1/never".into(), sha256: String::new() };
        let sources = Sources {
            seven_small: never.clone(), seven: never.clone(), git: never,
            organizer: parcel(&organizer),
            anomaly: Parcel { url: "https://www.moddb.com/downloads/start/277404".into(), sha256: sha256(&anomaly) },
            anomaly_size: fs::metadata(&anomaly).unwrap().len(),
            gamma: format!("file:///{}", at("remote").to_string_lossy().replace('\\', "/")),
            list: at("list.txt").to_string_lossy().into_owned(),
            real: false,
        };
        let order = Order::in_folder(&at("STALKER"));
        let tools = order.root.join(".Grok's Modpack Installer/resources/7zip");
        fs::create_dir_all(&tools).unwrap();
        for file in ["7z.exe", "7z.dll"] {
            fs::copy(seven_zip().with_file_name(file), tools.join(file)).unwrap();
        }
        World { order, sources, visits: Mutex::default(), dead: Mutex::default(), stop_at: Mutex::default(), log: Mutex::default(), tmp }
    }

    fn run(&self) -> Result<Vec<Left>> {
        self.visits.lock().unwrap().clear();
        let stop = AtomicBool::new(false);
        let send = |e: Event| if let Event::Log { text, .. } = e { eprintln!("{text}"); self.log.lock().unwrap().push(text) };
        let browser = |row: &Row, to: &Path| {
            let id = row.url.rsplit('/').next().unwrap();
            self.visits.lock().unwrap().push(id.into());
            if *self.stop_at.lock().unwrap() == Some(id) {
                // Unpacking runs beside this. Let it finish what it was given.
                let before = self.order.root.join("mods/5- D - X");
                let since = std::time::Instant::now();
                while id == "5" && !before.exists() && since.elapsed().as_secs() < 20 {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                stop.store(true, Ordering::Relaxed);
                return Err(Error::new("Đã dừng."));
            }
            if self.dead.lock().unwrap().contains(&id) {
                return Err(Error::new("Trang mod báo không còn file."));
            }
            let name = format!("{id}.zip");
            fs::copy(self.tmp.path().join("web").join(&name), to.join(&name)).unwrap();
            Ok(to.join(name))
        };
        setup::run(&self.order, &self.sources, &browser, &Job::new(&stop, &send))
    }
    fn visited(&self) -> String {
        self.visits.lock().unwrap().join(" ")
    }
    fn root(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.order.root.join(path)).ok()
    }
    fn game(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.order.game.join(path)).ok()
    }
    /// The installation as the rest of the app sees it.
    fn opened(&self) -> Store {
        let inst = Instance::open(&self.order.root).unwrap();
        assert_eq!(inst.game_dir, self.order.game);
        assert_eq!(inst.steam_app_id.as_deref(), Some("480"));
        Store::open(inst).unwrap().0
    }
    fn unpack_anomaly(&self) {
        let game = &self.order.game;
        assert!(Command::new(seven_zip()).args(["x", "-bso0", "-bsp0"]).arg(self.tmp.path().join("web/277404.zip")).arg(format!("-o{}", game.display())).status().unwrap().success());
    }
}

#[test]
fn from_nothing_to_ready() {
    let world = World::new();
    assert_eq!(setup::look(&world.order).game, Game::Wanted);
    assert!(world.run().unwrap().is_empty());
    assert!(world.game("bin/dxgi.dll").is_none(), "ReShade is not switched on for anybody");
    assert_eq!(world.root("mods/G.A.M.M.A. Own/gamedata/lines.ltx").as_deref(), Some("a\r\nb\r\n"), "as the G.A.M.M.A. Launcher writes it");
    assert_eq!(world.visited(), "277404 1 2 3 4 5 6");

    let store = world.opened();
    let shown: Vec<String> = store.lines().iter().map(|l| format!("{}{}", if l.on { '+' } else { '-' }, l.name)).collect();
    assert_eq!(shown, ["-1- Group_separator", "+2- A - X", "+3- B - X", "+4- C - X", "+5- D - X", "+6- E - X", "-7- F - X", "+G.A.M.M.A. Own", "-Big mod"],
        "without the line that has no files anywhere");
    assert!(store.broken().is_empty());
    assert_eq!(store.inst.gamma_version().as_deref(), Some("920"));

    assert_eq!(world.root("mods/2- A - X/gamedata/a.ltx").as_deref(), Some("a"));
    assert_eq!(world.root("mods/2- A - X/gamedata/over.ltx").as_deref(), Some("GAMMA's"), "G.A.M.M.A. lies over the archive");
    assert_eq!(world.root("mods/3- B - X/gamedata/over.ltx").as_deref(), Some("archive"));
    assert_eq!(world.root("mods/5- D - X/gamedata/over.ltx").as_deref(), Some("archive"), "as with the G.A.M.M.A. Launcher");
    assert_eq!(world.root("mods/Big mod/gamedata/big.ltx").as_deref(), Some("big"));
    assert_eq!(world.game("bin/AnomalyDX11AVX.exe").as_deref(), Some("GAMMA's exe"));
    assert_eq!(world.game(".aez/trash/goc/bin/AnomalyDX11AVX.exe").as_deref(), Some("stock exe"));
    assert_eq!(world.game("bin/stay.dll").as_deref(), Some("s"));
    assert_eq!(world.game("gamedata/configs/g.ltx").as_deref(), Some("g"));
    assert!(world.order.root.join("usvfs_x64.dll").is_file());
    // Nothing of the work is left, and nothing is unfinished any more.
    assert!(!world.order.root.join(".aez/setup").exists() && !world.order.game.join(".aez/goc").exists());
    assert!(!setup::is_unfinished(&world.order.root));
    // The usual look for something newer works from here on.
    let stop = AtomicBool::new(false);
    let job = Job::new(&stop, &|_| ());
    assert!(!aez_core::gamma::check(&store.inst, &world.sources.list, &job).unwrap());
}

#[test]
fn goes_on_where_it_was_stopped() {
    let mut world = World::new();
    *world.stop_at.lock().unwrap() = Some("4");
    assert!(world.run().is_err());
    assert!(Instance::open(&world.order.root).is_err(), "half an installation must not look like a whole one");
    assert!(setup::is_unfinished(&world.order.root));
    let look = setup::look(&world.order);
    assert_eq!((look.game, look.tools), (Game::Here, true));
    assert!(look.mods.is_some_and(|(done, all)| done <= 3 && all == 6), "{:?}", look.mods);

    // Meanwhile G.A.M.M.A. changes its list: this installation stays with the one it began with.
    let list = fs::read_to_string(&world.sources.list).unwrap();
    fs::write(&world.sources.list, list.replace("\t A\t", "\t Other\t")).unwrap();
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.visited(), "4 5 6", "what was fetched is not fetched again");
    assert!(world.root("mods/2- A - X/gamedata/a.ltx").is_some());
    world.order.begun = true;
    assert!(world.opened().broken().is_empty());
}

#[test]
fn a_power_cut_costs_only_the_last_mods() {
    let world = World::new();
    *world.stop_at.lock().unwrap() = Some("5");
    assert!(world.run().is_err());
    // The name is there, the content never reached the disk; and the app had no time to say goodbye.
    fs::write(world.order.root.join("mods/3- B - X/gamedata/b.ltx"), "").unwrap();
    fs::write(world.order.root.join(".aez/setup/running"), "").unwrap();
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.visited(), "5 6");
    assert_eq!(world.root("mods/3- B - X/gamedata/b.ltx").as_deref(), Some("b"));
    assert!(!world.order.root.join(".aez/trash").exists(), "its own work is not worth keeping twice");
}

#[test]
fn a_dead_link_is_named_and_a_dead_site_ends_it() {
    let world = World::new();
    world.dead.lock().unwrap().push("2");
    let left = world.run().unwrap();
    assert_eq!(left.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["3- B - X"]);
    // It stays in the list, where the app offers to fetch it again.
    assert_eq!(world.opened().broken(), ["3- B - X"]);

    let world = World::new();
    world.dead.lock().unwrap().extend(["2", "3", "4"]);
    let error = world.run().unwrap_err();
    assert!(error.message.contains("ModDB ngừng trả lời"), "{error}");
    assert_eq!(world.visited(), "277404 1 2 3 4");
    // The same three again are three dead links, not a dead site, or this would never end.
    assert_eq!(world.run().unwrap().len(), 3);
    assert_eq!(world.visited(), "2 3 4 5 6");
}

#[test]
fn takes_the_archive_the_player_has() {
    let mut world = World::new();
    let own = world.tmp.path().join("Anomaly-1.5.3-Full.2.7z");
    fs::copy(world.tmp.path().join("web/277404.zip"), &own).unwrap();
    assert_eq!(setup::find_archive(&[world.tmp.path().join("none"), world.tmp.path().into()], &world.sources).as_ref(), Some(&own));
    setup::check_archive(&own, &world.sources).unwrap();
    world.order.archive = Some(own.clone());
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.visited(), "1 2 3 4 5 6");
    assert!(own.is_file(), "the player's own file stays");

    let mut world = World::new();
    let mut bytes = fs::read(world.tmp.path().join("web/277404.zip")).unwrap();
    bytes[40] ^= 1;
    fs::write(own_in(&world), bytes).unwrap();
    world.order.archive = Some(own_in(&world));
    assert!(world.run().unwrap_err().message.contains("không đúng bản gốc"));
    assert!(own_in(&world).is_file() && !setup::is_anomaly(&world.order.game));
}
fn own_in(world: &World) -> PathBuf {
    world.tmp.path().join("own.7z")
}

#[test]
fn takes_the_game_the_player_has_unless_it_was_changed() {
    let world = World::new();
    world.unpack_anomaly();
    put(world.order.game.join("appdata/user.ltx"), "my settings");
    put(world.order.game.join("appdata/savedgames/one.scop"), "my save");
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.visited(), "1 2 3 4 5 6");
    assert_eq!(world.game("appdata/savedgames/one.scop").as_deref(), Some("my save"));
    assert_eq!(world.game("appdata/user.ltx").as_deref(), Some("GAMMA's settings"));
    assert_eq!(world.game(".aez/trash/goc/appdata/user.ltx").as_deref(), Some("my settings"));

    // Mods inside the game folder. The files G.A.M.M.A. puts there itself do not count as such.
    let world = World::new();
    world.unpack_anomaly();
    put(world.order.game.join("gamedata/configs/g.ltx"), "from an earlier G.A.M.M.A.");
    put(world.order.game.join("gamedata/scripts/mine.script"), "mine");
    let error = world.run().unwrap_err();
    assert!(error.message.contains("1 file mod riêng") && error.detail.contains("mine.script"), "{error}");
    assert_eq!(world.game("bin/AnomalyDX11AVX.exe").as_deref(), Some("stock exe"), "not touched");
    assert_eq!(world.visited(), "", "and found out before anything large was fetched");

    let world = World::new();
    world.unpack_anomaly();
    fs::write(world.order.game.join("db/levels.db0"), "changed").unwrap();
    assert!(world.run().unwrap_err().message.contains("không phải bản 1.5.3 gốc"));
}

#[test]
fn goes_on_after_a_stop_while_the_game_moves_in() {
    let world = World::new();
    *world.stop_at.lock().unwrap() = Some("1");
    assert!(world.run().is_err());
    let game = &world.order.game;
    // As if it had ended between two of the moves.
    fs::create_dir_all(game.join(".aez/goc")).unwrap();
    for name in ["db", "AnomalyLauncher.exe"] {
        fs::rename(game.join(name), game.join(".aez/goc").join(name)).unwrap();
    }
    for mark in ["goc-du", "goc-dang-dat"] {
        fs::write(game.join(".aez").join(mark), "").unwrap();
    }
    assert_eq!(setup::look(&world.order).game, Game::Wanted);
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.visited(), "1 2 3 4 5 6");
}

#[test]
fn knows_a_package_that_was_only_unpacked() {
    let world = World::new();
    let root = &world.order.root;
    put(root.join("ModOrganizer.exe"), "mo");
    put(root.join("ModOrganizer.ini"), "[General]\r\ngamePath=@ByteArray(Z:\\\\nowhere)\r\n");
    put(root.join("profiles/G.A.M.M.A/modlist.txt"), "# x\r\n+2- A - X\r\n");
    put(root.join("mods/2- A - X/readme.txt"), "a failed download");
    assert!(setup::is_unfinished(root));
    assert_eq!(setup::order_for(root), world.order);
    assert!(world.run().unwrap().is_empty());
    assert!(world.opened().broken().is_empty());
    assert!(world.order.root.join("ModOrganizer.ini.truoc-aez").is_file());
    assert_eq!(world.root(".aez/trash/goc/mods/2- A - X/readme.txt").as_deref(), Some("a failed download"), "what others put there is kept");
}

#[test]
fn a_damaged_mod_is_not_forgotten_when_the_next_try_is_stopped_too() {
    let world = World::new();
    *world.stop_at.lock().unwrap() = Some("5");
    assert!(world.run().is_err());
    fs::write(world.order.root.join("mods/3- B - X/gamedata/b.ltx"), "").unwrap();
    fs::write(world.order.root.join(".aez/setup/running"), "").unwrap();
    // Everything has to come anew from ModDB, and that is stopped at once.
    fs::remove_dir_all(world.order.root.join("downloads")).unwrap();
    *world.stop_at.lock().unwrap() = Some("1");
    assert!(world.run().is_err());
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.root("mods/3- B - X/gamedata/b.ltx").as_deref(), Some("b"));
}

#[test]
fn a_git_that_was_cut_off_does_not_block_the_next_try() {
    let world = World::new();
    *world.stop_at.lock().unwrap() = Some("277404");
    assert!(world.run().is_err());
    let repo = world.order.root.join(".Grok's Modpack Installer/resources/Stalker_GAMMA/.git");
    // As after a cut in the very first fetch: nothing here yet but the lock.
    git(&repo, &["update-ref", "-d", "refs/aez/new"]);
    git(&repo, &["update-ref", "-d", "refs/heads/main"]);
    let _ = fs::remove_file(repo.join("shallow"));
    fs::remove_file(world.order.root.join(".aez/setup/mods.txt")).unwrap();
    fs::write(repo.join("shallow.lock"), "").unwrap();
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
}

#[test]
fn never_goes_over_an_installation_that_works() {
    let world = World::new();
    assert!(world.run().unwrap().is_empty());
    let root = &world.order.root;
    assert!(!setup::is_unfinished(root));
    let problem = setup::check_empty(&world.order, Game::Here).unwrap_err();
    assert!(problem.message.contains("đã có GAMMA"), "{problem}");
    // A line more at the top of the list moves every number. It is the same installation still.
    let list = root.join(".Grok's Modpack Installer/mods.txt");
    let text = fs::read_to_string(&list).unwrap();
    fs::write(&list, format!("https://x/start/9\tMain\t - X\t New\thttps://p/9\t9.zip\t\n{text}")).unwrap();
    assert!(!setup::is_unfinished(root));

    // Should it happen all the same, nothing of the player's is lost.
    let played = "# mine\r\n+3- B - X\r\n-2- A - X\r\n";
    fs::write(root.join("profiles/G.A.M.M.A/modlist.txt"), played).unwrap();
    put(world.order.game.join("appdata/user.ltx"), "my keys");
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.root("profiles/G.A.M.M.A/modlist.txt.truoc-aez").as_deref(), Some(played));
    assert_eq!(world.game("appdata/user.ltx").as_deref(), Some("GAMMA's settings"));
    assert_eq!(world.game(".aez/trash/goc/appdata/user.ltx").as_deref(), Some("my keys"));
    put(world.order.game.join("appdata/user.ltx"), "my new keys");
    assert!(world.run().unwrap().is_empty());
    assert_eq!(world.game(".aez/trash/goc/appdata/user.ltx-2").as_deref(), Some("my new keys"), "beside the older copy");
}

#[test]
fn unpacks_the_game_again_when_a_scanner_ate_a_file() {
    let world = World::new();
    *world.stop_at.lock().unwrap() = Some("277404");
    assert!(world.run().is_err());
    // The state in which it stops then: moved in, still marked, one file short, the archive kept.
    world.unpack_anomaly();
    let game = &world.order.game;
    fs::remove_file(game.join("AnomalyLauncher.exe")).unwrap();
    put(game.join("appdata/savedgames/one.scop"), "my save");
    put(game.join(".aez/goc-dang-dat"), "");
    assert_eq!(setup::look(&world.order).game, Game::Wanted);
    setup::check_empty(&world.order, Game::Wanted).unwrap();
    *world.stop_at.lock().unwrap() = None;
    assert!(world.run().unwrap().is_empty());
    assert!(game.join("AnomalyLauncher.exe").is_file());
    assert_eq!(world.game(".aez/trash/goc/appdata/savedgames/one.scop").as_deref(), Some("my save"));
}
