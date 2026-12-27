//! The long work: sharing lists over GitHub and updating G.A.M.M.A. Everything it does is shown in
//! the window as it happens, and can be stopped.
use crate::{moddb, steam_id, save_settings, snapshot, work, App, Settings, Snapshot};
use aez_core::extras::Extras;
use aez_core::gamma::{self, Left};
use aez_core::git::github_name;
use aez_core::job::{Event, Job, Tone};
use aez_core::sync::{self, Lines, Player, Pushed, Sync, DEFAULT_REPO};
use aez_core::web::Reach;
use aez_core::{art, Error, Instance, Result};
use serde::Serialize;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
pub struct Jobs {
    stop: AtomicBool,
    /// The store of the shared repository takes one user at a time.
    repo: Mutex<()>,
    list: Mutex<Option<sync::Plan>>,
    update: Mutex<Option<gamma::Plan>>,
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
        let _turn = Turn(state);
        state.jobs.stop.store(false, Ordering::Relaxed);
        // The same lines in a file, for when somebody else has to find out what happened.
        let logs = inst.own_dir().join("logs");
        let _ = std::fs::create_dir_all(&logs);
        let file = Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(logs.join("nhat-ky.txt")).ok());
        let send = |event: Event| {
            if let (Event::Log { text, again: false, .. }, Some(file)) = (&event, hold(&file).as_mut()) {
                let _ = writeln!(file, "{text}");
            }
            let _ = app.emit("job", event);
        };
        let running = Job::new(&state.jobs.stop, &send);
        let result = job(app, state, &inst, &running);
        if let Err(e) = &result {
            running.log(Tone::Bad, e.to_string());
        }
        result
    })
    .await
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
        inner.settings.repo = (!repo.is_empty() && repo != DEFAULT_REPO).then_some(repo);
        save_settings(app, &inner.settings)?;
        Ok(snapshot(&inner))
    })
    .await
}

#[tauri::command]
pub async fn open_repo(app: AppHandle) -> Result<()> {
    work(app, |app, state| {
        let address = address(state);
        let name = github_name(&address).ok_or_else(|| Error::new("Repo này không nằm trên GitHub."))?;
        app.opener().open_url(format!("https://github.com/{name}"), None::<&str>).map_err(|e| Error::with("Không mở được trình duyệt.", e))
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
    /// `false`: signed in, but not invited to the repository.
    may_push: Option<bool>,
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
            let may_push = me.is_some().then(|| sync.may_push(job)).flatten();
            Ok(People { players, me, may_push })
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
        sync.push(&lines, drop_gone, along, job)
    })
    .await
}

#[tauri::command]
pub async fn sync_plan(app: AppHandle, name: String) -> Result<sync::Preview> {
    long(app, move |_, state, inst, job| {
        let _one = hold(&state.jobs.repo);
        let lines = Lines::of(state.lock().store()?);
        let steam = steam_id(&state.lock().settings, inst);
        let plan = Sync::open(inst, &address(state))?.steam(steam).plan(&lines, &name, job)?;
        let preview = plan.preview.clone();
        *hold(&state.jobs.list) = Some(plan);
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
        Ok(Taken { snapshot: snapshot(&inner), undoable })
    })
    .await
}

// ------------------------------------------------------------------ G.A.M.M.A.

/// Whether a newer G.A.M.M.A. is out. Asked quietly after the start.
#[tauri::command]
pub async fn gamma_check(app: AppHandle) -> Result<bool> {
    work(app, |_, state| {
        let inst = state.lock().store()?.inst.clone();
        briefly(|job| gamma::check(&inst, &list_address(state), job))
    })
    .await
}

#[derive(Serialize)]
pub struct Update {
    preview: gamma::Preview,
    /// How ModDB can be reached, when files have to come from there.
    reach: Option<Reach>,
}

#[tauri::command]
pub async fn gamma_plan(app: AppHandle) -> Result<Update> {
    long(app, |_, state, inst, job| {
        let (lines, broken) = {
            let mut inner = state.lock();
            let store = inner.store()?;
            (Lines::of(store), store.broken())
        };
        let plan = gamma::plan(&lines, inst, &broken, &list_address(state), job)?;
        let preview = plan.preview.clone();
        let reach = plan.needs_moddb().then(moddb::reach);
        *hold(&state.jobs.update) = Some(plan);
        Ok(Update { preview, reach })
    })
    .await
}

#[derive(Serialize)]
pub struct Updated {
    snapshot: Snapshot,
    left: Vec<Left>,
}

#[tauri::command]
pub async fn gamma_update(app: AppHandle) -> Result<Updated> {
    long(app, |app, state, inst, job| {
        let mut slot = hold(&state.jobs.update);
        let plan = slot.as_mut().ok_or_else(|| Error::new("Hãy bấm Cập nhật GAMMA lại."))?;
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
        Ok(Updated { snapshot: snapshot(&inner), left })
    })
    .await
}
