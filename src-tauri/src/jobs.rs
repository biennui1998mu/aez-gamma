//! The long work: sharing lists over GitHub, and bringing G.A.M.M.A., xrRazom and the app up to date. Everything it does is shown in
//! the window as it happens, and can be stopped.
use crate::{moddb, steam_id, save_settings, snapshot, work, App, Followed, Settings, Snapshot, VERSION};
use aez_core::extras::Extras;
use aez_core::gamma::{self, Left};
use aez_core::git::{github_name, Access};
use aez_core::job::{Event, Job, Tone};
use aez_core::razom::Shop;
use aez_core::sync::{self, Lines, Player, Pushed, Sync, DEFAULT_REPO};
use aez_core::web::Reach;
use aez_core::{app, art, upgrade, Error, Instance, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
pub struct Jobs {
    stop: AtomicBool,
    /// The store of the shared repository takes one user at a time.
    repo: Mutex<()>,
    list: Mutex<Option<sync::Plan>>,
    update: Mutex<Option<gamma::Plan>>,
    /// The release of xrRazom the player was shown, as `upgrade::Plan::target`.
    razom: Mutex<Option<String>>,
}

fn hold<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Frees the place for the next job, however this one ended.
struct Turn<'a>(&'a App);
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.lock().job = false;
    }
}

/// Runs one long job and shows it. The mods cannot be changed meanwhile.
async fn long<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&AppHandle, &App, &Instance, &Job) -> Result<T> + Send + 'static) -> Result<T> {
    work(app, move |app, state| {
        let inst = {
            let mut inner = state.lock();
            let inst = inner.store_to_change()?.inst.clone();
            inner.job = true;
            inst
        };
        shown(app, state, Some(&inst), |running| job(app, state, &inst, running))
    })
    .await
}

/// The caller has taken the place for the job; it is free again afterwards.
pub(crate) fn shown<T>(app: &AppHandle, state: &App, inst: Option<&Instance>, job: impl FnOnce(&Job) -> Result<T>) -> Result<T> {
    let _turn = Turn(state);
    let _awake = aez_core::job::Awake::new();
    state.jobs.stop.store(false, Ordering::Relaxed);
    // The same lines in a file, for when somebody else has to find out what happened.
    let file = Mutex::new(inst.and_then(|inst| {
        let logs = inst.own_dir().join("logs");
        let _ = std::fs::create_dir_all(&logs);
        std::fs::OpenOptions::new().create(true).append(true).open(logs.join("nhat-ky.txt")).ok()
    }));
    let send = |event: Event| {
        if let (Event::Log { text, again: false, .. }, Some(file)) = (&event, hold(&file).as_mut()) {
            let _ = writeln!(file, "{text}");
        }
        let _ = app.emit("job", event);
    };
    let running = Job::new(&state.jobs.stop, &send);
    let result = job(&running);
    if let Err(e) = &result {
        running.log(Tone::Bad, e.to_string());
    }
    result
}

/// Runs a quiet question that nobody can stop, so it stops itself: without an end it would keep
/// everything after it waiting.
fn briefly<T>(job: impl FnOnce(&Job) -> Result<T>) -> Result<T> {
    let stop = AtomicBool::new(false);
    let (done, over) = std::sync::mpsc::channel::<()>();
    let flag = &stop;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            if over.recv_timeout(std::time::Duration::from_secs(90)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                flag.store(true, Ordering::Relaxed);
            }
        });
        let result = job(&Job::new(&stop, &|_| {}));
        drop(done);
        if result.is_err() && stop.load(Ordering::Relaxed) {
            return Err(Error::new("GitHub không trả lời. Kiểm tra mạng rồi làm lại."));
        }
        result
    })
}

fn address(app: &App) -> String {
    app.lock().settings.repo.clone().unwrap_or_else(|| DEFAULT_REPO.into())
}

fn list_address(app: &App) -> String {
    app.lock().settings.list.clone().unwrap_or_else(|| gamma::LIST_ADDRESS.into())
}

/// The rehearsal of a release names another place. What comes from there has to be signed all the same.
fn releases() -> String {
    std::env::var("AEZ_RELEASES").unwrap_or_else(|_| app::RELEASES.into())
}

/// Before files are swapped in: the game may have been started during the download.
fn may_change(inner: &crate::Inner) -> Result<()> {
    if inner.running {
        return Err(Error::new("Đã tải xong, nhưng game đang mở nên chưa lắp vào được. Thoát game rồi bấm lại, app không tải lại từ đầu."));
    }
    Ok(())
}

#[tauri::command]
pub fn stop_job(state: State<'_, App>) {
    state.jobs.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn set_repo(app: AppHandle, repo: String) -> Result<Snapshot> {
    work(app, move |app, state| {
        let repo = repo.trim().to_string();
        let known = repo.is_empty() || github_name(&repo).is_some() || std::path::Path::new(&repo).is_dir();
        if !known {
            return Err(Error::new("Ghi địa chỉ repo dạng ten/repo, hoặc dán link GitHub của repo."));
        }
        let mut inner = state.lock();
        if inner.job {
            return Err(Error::new("App đang tải hoặc đồng bộ. Hãy chờ xong rồi đổi."));
        }
        let repo = github_name(&repo).map(str::to_string).unwrap_or(repo);
        let repo = (!repo.is_empty() && repo != DEFAULT_REPO).then_some(repo);
        if repo != inner.settings.repo {
            inner.settings.followed = None;
        }
        inner.settings.repo = repo;
        save_settings(app, &inner.settings)?;
        Ok(snapshot(&inner))
    })
    .await
}

/// `invitation`: the page where the player says yes to it.
#[tauri::command]
pub async fn open_repo(app: AppHandle, invitation: bool) -> Result<()> {
    work(app, move |app, state| {
        let address = address(state);
        let name = github_name(&address).ok_or_else(|| Error::new("Repo này không nằm trên GitHub."))?;
        let page = if invitation { "/invitations" } else { "" };
        app.opener().open_url(format!("https://github.com/{name}{page}"), None::<&str>).map_err(|e| Error::with("Không mở được trình duyệt.", e))
    })
    .await
}

#[derive(Serialize)]
pub struct Scene {
    src: String,
    place: Option<&'static str>,
}

/// A view of the Zone from the player's own game, another one each time.
#[tauri::command]
pub async fn scene(app: AppHandle) -> Result<Option<Scene>> {
    work(app, |_, state| {
        let active: Vec<_> = {
            let mut inner = state.lock();
            let store = inner.store()?;
            store.active().iter().map(|n| store.inst.mod_dir(n)).collect()
        };
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as usize);
        use base64::Engine;
        Ok(art::scene(&active, seed).map(|s| Scene {
            src: format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(s.jpeg)),
            place: s.place,
        }))
    })
    .await
}

// ------------------------------------------------------------------ sharing

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct People {
    players: Vec<Player>,
    /// Who is signed in on this PC, if anybody.
    me: Option<String>,
    #[serde(flatten)]
    access: Access,
}

/// Everybody's lists. Small enough to stay out of the log.
#[tauri::command]
pub async fn sync_people(app: AppHandle) -> Result<People> {
    work(app, |_, state| {
        let inst = state.lock().store()?.inst.clone();
        let _one = hold(&state.jobs.repo);
        briefly(|job| {
            let sync = Sync::open(&inst, &address(state))?;
            let players = sync.players(job)?;
            let me = sync.person(false, job).ok().map(|p| p.login);
            let access = if me.is_some() { sync.access(job) } else { Access::default() };
            Ok(People { players, me, access })
        })
    })
    .await
}

/// Opens GitHub's own sign-in in the browser, through the helper that comes with Git.
#[tauri::command]
pub async fn sign_in(app: AppHandle) -> Result<()> {
    long(app, |_, state, inst, job| {
        let _one = hold(&state.jobs.repo);
        job.say("Mở trình duyệt để đăng nhập GitHub. Đăng nhập xong thì quay lại đây.");
        let person = Sync::open(inst, &address(state))?.person(true, job)?;
        job.log(Tone::Good, format!("Đã đăng nhập GitHub: {}.", person.login));
        Ok(())
    })
    .await
}

/// Keeps what the player chose, for the next time.
fn remember(app: &AppHandle, state: &App, change: impl FnOnce(&mut Settings)) -> Result<()> {
    let mut inner = state.lock();
    let mut settings = inner.settings.clone();
    change(&mut settings);
    save_settings(app, &settings)?;
    inner.settings = settings;
    Ok(())
}

/// `drop_gone`: the player agreed that mods missing on this PC leave the repository.
#[tauri::command]
pub async fn sync_push(app: AppHandle, drop_gone: bool, along: Extras) -> Result<Pushed> {
    long(app, move |app, state, inst, job| {
        remember(app, state, |s| s.along = Some(along))?;
        let _one = hold(&state.jobs.repo);
        let lines = Lines::of(state.lock().store()?);
        let steam = steam_id(&state.lock().settings, inst);
        let mut sync = Sync::open(inst, &address(state))?.steam(steam);
        if sync.may_push(job) == Some(false) {
            return Err(Error::new("Tài khoản GitHub này chưa được mời vào repo. Nhờ chủ repo thêm bạn ở Settings, Collaborators."));
        }
        let pushed = sync.push(&lines, drop_gone, along, job)?;
        // What this PC sent itself is no news to it.
        if state.lock().settings.followed.as_ref().is_some_and(|f| f.by == pushed.by) {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let _ = remember(app, state, |s| s.followed = Some(Followed { by: pushed.by.clone(), time: now }));
        }
        Ok(pushed)
    })
    .await
}

#[tauri::command]
pub async fn sync_plan(app: AppHandle, name: String) -> Result<sync::Preview> {
    long(app, move |app, state, inst, job| {
        let _one = hold(&state.jobs.repo);
        let lines = Lines::of(state.lock().store()?);
        let steam = steam_id(&state.lock().settings, inst);
        let plan = Sync::open(inst, &address(state))?.steam(steam).plan(&lines, &name, job)?;
        let preview = plan.preview.clone();
        *hold(&state.jobs.list) = Some(plan);
        // Nothing to take: this PC has that list already. Only looking at another one changes nothing.
        let here = state.lock().settings.followed.clone();
        if preview.nothing && here.is_none_or(|f| f.by == preview.by) {
            let _ = remember(app, state, |s| s.followed = Some(Followed { by: preview.by.clone(), time: preview.time }));
        }
        Ok(preview)
    })
    .await
}

#[derive(Serialize)]
pub struct Taken {
    snapshot: Snapshot,
    /// Whether undo would take this back, and not something before it.
    undoable: bool,
}

#[tauri::command]
pub async fn sync_take(app: AppHandle, along: Extras) -> Result<Taken> {
    long(app, move |app, state, inst, job| {
        remember(app, state, |s| s.take = Some(along))?;
        let _one = hold(&state.jobs.repo);
        let plan = hold(&state.jobs.list).take().ok_or_else(|| Error::new("Hãy chọn lại list muốn lấy."))?;
        let sync = Sync::open(inst, &address(state))?;
        sync.fetch(&plan, along, job)?;
        let mut inner = state.lock();
        may_change(&inner)?;
        inner.conflicts = None;
        let undoable = sync.apply(inner.store()?, &plan, along, job)?;
        let mut settings = inner.settings.clone();
        settings.followed = Some(Followed { by: plan.preview.by.clone(), time: plan.preview.time });
        // The list is in place; not being told of the next one is no reason to call that a failure.
        if save_settings(app, &settings).is_ok() {
            inner.settings = settings;
        }
        Ok(Taken { snapshot: snapshot(&inner), undoable })
    })
    .await
}

// ------------------------------------------------------------------ newer versions

/// Everything that has versions, as a quiet look after the start finds it. What could not be asked
/// is left out: nobody wants to hear about it before he asked.
#[derive(Serialize)]
pub struct News {
    gamma: Option<bool>,
    xrrazom: Option<upgrade::State>,
    launcher: Option<gamma::Launcher>,
    /// A newer list of the player whose list is in use here.
    list: Option<Followed>,
}

#[tauri::command]
pub async fn updates_check(app: AppHandle) -> Result<News> {
    work(app, |_, state| {
        let (inst, steam) = {
            let mut inner = state.lock();
            let inst = inner.store()?.inst.clone();
            let steam = steam_id(&inner.settings, &inst);
            (inst, steam)
        };
        let inst = &inst;
        Ok(std::thread::scope(|scope| {
            let gamma = scope.spawn(|| briefly(|job| gamma::check(inst, &list_address(state), job)).ok());
            let xrrazom = scope.spawn(|| briefly(|job| upgrade::check(&Shop::open(inst), inst, steam.as_deref(), job)).ok());
            let launcher = scope.spawn(|| gamma::launcher(inst, gamma::LAUNCHER_PAGE).ok().flatten());
            let list = scope.spawn(|| {
                state.lock().settings.followed.as_ref()?;
                let _one = hold(&state.jobs.repo);
                let players = briefly(|job| Sync::open(inst, &address(state))?.players(job)).ok()?;
                // Read only now: that list may have been taken while GitHub was answering.
                let followed = state.lock().settings.followed.clone()?;
                players.into_iter().find(|p| p.name == followed.by && p.time > followed.time).map(|p| Followed { by: p.name, time: p.time })
            });
            News {
                gamma: gamma.join().ok().flatten(),
                xrrazom: xrrazom.join().ok().flatten(),
                launcher: launcher.join().ok().flatten(),
                list: list.join().ok().flatten(),
            }
        }))
    })
    .await
}

#[derive(Serialize)]
pub struct GammaUpdate {
    preview: gamma::Preview,
    /// How ModDB can be reached, when files have to come from there.
    reach: Option<Reach>,
}

/// What went wrong with one of them. The others go on.
#[derive(Serialize)]
pub struct Trouble {
    what: &'static str,
    error: Error,
}

/// Everything there is a newer version of, in full.
#[derive(Serialize)]
pub struct Updates {
    gamma: Option<GammaUpdate>,
    xrrazom: Option<upgrade::Preview>,
    app: Option<app::Offer>,
    launcher: Option<gamma::Launcher>,
    troubles: Vec<Trouble>,
}

const GAMMA: &str = "gamma";
const XRRAZOM: &str = "xrrazom";
const APP: &str = "app";

#[tauri::command]
pub async fn updates_plan(app: AppHandle) -> Result<Updates> {
    long(app, |_, state, inst, job| {
        let (lines, own, broken, steam) = {
            let mut inner = state.lock();
            let steam = steam_id(&inner.settings, inst);
            let store = inner.store()?;
            (store.lines(), Lines::of(store), store.broken(), steam)
        };
        let mut troubles = Vec::new();
        let mut note = |what, error| troubles.push(Trouble { what, error });

        *hold(&state.jobs.update) = None;
        let gamma = match gamma::plan(&own, inst, &broken, &list_address(state), job) {
            Ok(plan) if plan.preview.nothing => None,
            Ok(plan) => {
                let update = GammaUpdate { preview: plan.preview.clone(), reach: plan.needs_moddb().then(moddb::reach) };
                *hold(&state.jobs.update) = Some(plan);
                Some(update)
            }
            Err(error) => { job.check()?; note(GAMMA, error); None }
        };
        let xrrazom = match upgrade::plan(&Shop::open(inst), inst, &lines, steam.as_deref(), job) {
            Ok(plan) => {
                *hold(&state.jobs.razom) = plan.as_ref().map(|p| p.target().to_string());
                plan.map(|p| p.preview)
            }
            Err(error) => { job.check()?; note(XRRAZOM, error); None }
        };
        let offer = match app::check(&releases(), app::KEY, VERSION) {
            Ok(offer) => offer,
            Err(error) => { job.check()?; note(APP, error); None }
        };
        // Only a word on the side, so not worth a complaint.
        let launcher = gamma::launcher(inst, gamma::LAUNCHER_PAGE).ok().flatten();
        Ok(Updates { gamma, xrrazom, app: offer, launcher, troubles })
    })
    .await
}

#[derive(Clone, Copy, Deserialize)]
pub struct Wanted {
    gamma: bool,
    xrrazom: bool,
    app: bool,
}

#[derive(Serialize)]
pub struct Updated {
    snapshot: Snapshot,
    /// What is newer now, in the order it was done.
    done: Vec<&'static str>,
    /// Mods of G.A.M.M.A. that could not be downloaded.
    left: Vec<Left>,
    /// Where it ended early. What is in `done` stays done.
    failed: Option<Trouble>,
}

fn update_gamma(app: &AppHandle, state: &App, inst: &Instance, job: &Job) -> Result<Vec<Left>> {
    let mut slot = hold(&state.jobs.update);
    let plan = slot.as_mut().ok_or_else(|| Error::new("Hãy bấm Kiểm tra bản mới lại."))?;
    let reach = if plan.needs_moddb() { moddb::reach() } else { Reach::Open };
    if reach == Reach::Closed {
        return Err(Error::new("Mạng đang chặn ModDB. Hãy bật VPN rồi bấm Cập nhật lại."));
    }
    {
        let browser = moddb::Browser::new(app, reach);
        plan.fetch(inst, &|row, folder| browser.get(row, folder, job), job)?;
    }
    let mut inner = state.lock();
    may_change(&inner)?;
    inner.conflicts = None;
    let left = plan.apply(inner.store()?, job)?;
    *slot = None;
    inner.gamma = gamma::state_name(inst);
    Ok(left)
}

/// Looked at anew: G.A.M.M.A. may just have changed files of the game.
fn update_xrrazom(state: &App, inst: &Instance, job: &Job) -> Result<()> {
    let (lines, steam) = {
        let mut inner = state.lock();
        let steam = steam_id(&inner.settings, inst);
        (inner.store()?.lines(), steam)
    };
    let shop = Shop::open(inst);
    let shown = hold(&state.jobs.razom).clone();
    let plan = upgrade::plan(&shop, inst, &lines, steam.as_deref(), job)?.filter(|p| shown.as_deref() == Some(p.target()));
    let plan = plan.ok_or_else(|| Error::new("Bản xrRazom cần cài đã khác lúc xem, nên app chưa đổi gì. Hãy bấm Kiểm tra bản mới lại."))?;
    plan.fetch(&shop, job)?;
    // The window stays alive during the long part: only the job flag keeps the mods as they are.
    let place = {
        let mut inner = state.lock();
        may_change(&inner)?;
        upgrade::Place::of(inner.store()?)?
    };
    let made = plan.make(&shop, place, job)?;
    let mut inner = state.lock();
    may_change(&inner)?;
    inner.conflicts = None;
    plan.put(&shop, inner.store()?, made, job)
}

/// Downloads the newest version and starts its installer, which opens the app again when it is done.
/// Asked again each time: what was found earlier may have been mended or replaced since.
fn update_app(app: &AppHandle, ready: impl FnOnce() -> Result<()>, job: &Job) -> Result<()> {
    let releases = releases();
    let offer = app::check(&releases, app::KEY, VERSION)?.ok_or_else(|| Error::new("Bản mới vừa được gỡ xuống. App bạn đang dùng vẫn là bản mới nhất."))?;
    let dir = app.path().app_local_data_dir().map_err(|e| Error::with("Không tìm được chỗ để tải bản mới.", e))?.join("update");
    let setup = app::fetch(&releases, &dir, &offer, job)?;
    job.check()?;
    ready()?;
    job.say("Đóng app để cài bản mới. App tự mở lại sau vài giây.");
    // The same words Tauri's own updater uses: a small window with a bar, no questions, start again.
    std::process::Command::new(&setup).args(["/P", "/R", "/UPDATE"]).spawn()
        .map_err(|e| Error::with("Không mở được bộ cài. Phần mềm diệt virus có thể đã chặn.", e))?;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(800));
        app.exit(0);
    });
    Ok(())
}

/// The installer closes everything that runs from this program, a game started from here included.
fn may_close(state: &App, inst: Option<&Instance>) -> Result<()> {
    may_change(&state.lock())?;
    inst.map_or(Ok(()), Instance::check_can_change)
}

/// A newer version of the app, asked quietly. Touches nothing else of the app, so that it also works
/// when the start failed or hangs: that is when a mended version is needed most.
#[tauri::command]
pub async fn app_check(app: AppHandle) -> Result<Option<app::Offer>> {
    work(app, |_, _| app::check(&releases(), app::KEY, VERSION)).await
}

/// `alone`: the window never got to the mods, so nothing of them is asked, not even whether they are free.
#[tauri::command]
pub async fn app_update(app: AppHandle, alone: bool) -> Result<()> {
    work(app, move |app, state| {
        if alone {
            state.jobs.stop.store(false, Ordering::Relaxed);
            let send = |event: Event| { let _ = app.emit("job", event); };
            return update_app(app, || Ok(()), &Job::new(&state.jobs.stop, &send));
        }
        let inst = {
            let mut inner = state.lock();
            if inner.running || inner.job {
                return Err(Error::new("Game đang mở hoặc app đang bận. Hãy chờ xong rồi cập nhật."));
            }
            inner.job = true;
            inner.store.as_ref().map(|s| s.inst.clone())
        };
        shown(app, state, inst.as_ref(), |job| update_app(app, || may_close(state, inst.as_ref()), job))
    })
    .await
}

/// Brings up to date what the player chose. G.A.M.M.A. goes first, as the author of xrRazom asks,
/// and the app last, because it has to close for that.
#[tauri::command]
pub async fn updates_run(app: AppHandle, wanted: Wanted) -> Result<Updated> {
    long(app, move |app, state, inst, job| {
        let (mut done, mut left, mut failed) = (Vec::new(), Vec::new(), None);
        for (what, on) in [(GAMMA, wanted.gamma), (XRRAZOM, wanted.xrrazom), (APP, wanted.app)] {
            if !on {
                continue;
            }
            // Mods that could not be fetched do not hold this up: the first screen names them after the restart.
            let result = job.check().and_then(|()| match what {
                GAMMA => update_gamma(app, state, inst, job).map(|l| left = l),
                XRRAZOM => update_xrrazom(state, inst, job),
                _ => update_app(app, || may_close(state, Some(inst)), job),
            });
            match result {
                Ok(()) => done.push(what),
                // With nothing changed it is a plain failure.
                Err(error) if done.is_empty() => return Err(error),
                Err(error) => {
                    job.log(Tone::Bad, error.to_string());
                    failed = Some(Trouble { what, error });
                    break;
                }
            }
        }
        Ok(Updated { snapshot: snapshot(&state.lock()), done, left, failed })
    })
    .await
}

/// The G.A.M.M.A. Launcher only comes from places a program should not fetch programs from.
#[tauri::command]
pub async fn open_launcher_page(app: AppHandle) -> Result<()> {
    work(app, |app, _| {
        app.opener().open_url("https://github.com/Grokitach/Stalker_GAMMA/wiki/Installing-GAMMA", None::<&str>).map_err(|e| Error::with("Không mở được trình duyệt.", e))
    })
    .await
}
