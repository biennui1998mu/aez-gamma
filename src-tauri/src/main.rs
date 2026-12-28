#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod helper;
mod jobs;
mod moddb;
mod setup;

use aez_core::about::{self, About};
use aez_core::extras::Extras;
use aez_core::files::{Conflicts, ModConflicts};
use aez_core::fomod::View;
use aez_core::instance::Busy;
use aez_core::package::{self, Package, Part, Plan};
use aez_core::store::{check_name, Finding, Line};
use aez_core::sync::{DEFAULT_REPO, RAZOM_LABEL};
use aez_core::razom::Shop;
use aez_core::setup::Order;
use aez_core::upgrade::UPGRADE_LABEL;
use aez_core::{gamma, launch, Error, Instance, Result, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    root: Option<PathBuf>,
    /// `None`: whatever the game's own settings window chose.
    exe: Option<String>,
    /// Shows the game to Steam friends as Spacewar, which invitations need. `None`: as in Mod Organizer.
    spacewar: Option<bool>,
    /// Where lists are shared, as `owner/name` on GitHub or any address Git knows. `None`: the group's own.
    repo: Option<String>,
    /// What goes up with the list, and what comes along with somebody else's. `None`: not asked yet.
    along: Option<Extras>,
    take: Option<Extras>,
    /// Whose list was taken last and how old that list was, to tell when there is a newer one.
    followed: Option<Followed>,
    /// An installation from nothing that was chosen, and maybe begun.
    setup: Option<Order>,
    /// Where the download list of G.A.M.M.A. comes from. Only tests set this.
    list: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Followed {
    by: String,
    time: u64,
}

#[derive(Default)]
struct Inner {
    settings: Settings,
    store: Option<Store>,
    conflicts: Option<Conflicts>,
    package: Option<Package>,
    /// Mods without files when the package was opened: it may be meant to mend one of them.
    broken: Vec<String>,
    running: bool,
    /// Uploading, downloading or updating. One at a time, and the list stays as it is meanwhile.
    job: bool,
    /// Which G.A.M.M.A. is installed, in words. Asking Git takes a moment, so it is kept.
    gamma: String,
}

#[derive(Default)]
struct App {
    inner: Mutex<Inner>,
    stop: Arc<AtomicBool>,
    jobs: jobs::Jobs,
}

impl App {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while the lock was held leaves plain data behind; the files are guarded by the journal.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Inner {
    fn store(&mut self) -> Result<&mut Store> {
        self.store.as_mut().ok_or_else(|| Error::new("Hãy chọn thư mục GAMMA trước."))
    }

    /// The store, for changing it. From the click on play until the game's window appears there is
    /// no game process yet, but the mods are being loaded from the very folders a change would move.
    fn store_to_change(&mut self) -> Result<&mut Store> {
        if self.running {
            return Err(Error::new("Game đang mở. Hãy thoát game rồi làm lại."));
        }
        if self.job {
            return Err(Error::new("App đang tải hoặc đồng bộ. Hãy chờ xong, hoặc bấm Dừng ở Nhật ký."));
        }
        self.store()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    /// The version of this app.
    app: &'static str,
    install: Option<Install>,
    /// An installation from nothing was begun and is not finished.
    unfinished: bool,
    lines: Vec<Line>,
    undo: Option<String>,
    redo: Option<String>,
    busy: Option<Busy>,
    running: bool,
    exe: Option<String>,
    exes: Vec<String>,
    spacewar: bool,
    repo: String,
    along: Option<Extras>,
    take: Option<Extras>,
    /// A change that was cut off and has just been put back.
    recovered: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    root: PathBuf,
    game_dir: PathBuf,
    version: Option<String>,
    /// The day and the short name of the installed state; the version number hardly ever moves.
    gamma: String,
    /// The release of xrRazom, as far as it is known without asking anybody.
    xrrazom: Option<String>,
}

fn steam_id(settings: &Settings, inst: &Instance) -> Option<String> {
    match settings.spacewar {
        Some(true) => Some("480".into()),
        Some(false) => None,
        None => inst.steam_app_id.clone(),
    }
}

fn snapshot(inner: &Inner) -> Snapshot {
    let inst = inner.store.as_ref().map(|s| &s.inst);
    Snapshot {
        app: VERSION,
        install: inst.map(|i| Install { root: i.root.clone(), game_dir: i.game_dir.clone(), version: i.gamma_version(), gamma: inner.gamma.clone(),
            xrrazom: Shop::open(i).known(&i.game_dir).map(|r| r.version().to_string()) }),
        unfinished: inner.store.is_none() && inner.settings.setup.as_ref().is_some_and(|o| o.begun || aez_core::setup::is_unfinished(&o.root)),
        lines: inner.store.as_ref().map(Store::lines).unwrap_or_default(),
        undo: inner.store.as_ref().and_then(|s| s.undo_label().map(str::to_string)),
        redo: inner.store.as_ref().and_then(|s| s.redo_label().map(str::to_string)),
        busy: inst.and_then(Instance::busy),
        running: inner.running,
        exe: inner.settings.exe.clone(),
        exes: inst.map(|i| launch::choices(&i.game_dir)).unwrap_or_default(),
        spacewar: inst.is_some_and(|i| steam_id(&inner.settings, i).as_deref() == Some("480")),
        repo: inner.settings.repo.clone().unwrap_or_else(|| DEFAULT_REPO.into()),
        along: inner.settings.along,
        take: inner.settings.take,
        recovered: None,
    }
}

/// Work with files stays off the thread that draws the window.
async fn work<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&AppHandle, &App) -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || job(&app, &app.state::<App>()))
        .await
        .map_err(|e| Error::with("App gặp lỗi khi làm việc này.", e))?
}

/// A change to the list, and the list as it is afterwards.
async fn change(app: AppHandle, job: impl FnOnce(&mut Store) -> Result<()> + Send + 'static) -> Result<Snapshot> {
    work(app, |_, state| {
        let mut inner = state.lock();
        inner.conflicts = None;
        job(inner.store_to_change()?)?;
        Ok(snapshot(&inner))
    })
    .await
}

fn settings_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

fn save_settings(app: &AppHandle, settings: &Settings) -> Result<()> {
    let file = settings_file(app).ok_or_else(|| Error::new("Không lưu được cài đặt."))?;
    let bytes = serde_json::to_vec_pretty(settings).map_err(|e| Error::with("Không lưu được cài đặt.", e))?;
    std::fs::create_dir_all(file.parent().expect("has a folder"))
        .and_then(|()| aez_core::journal::write_whole(&file, &bytes))
        .map_err(|e| Error::with("Không lưu được cài đặt.", e))
}

fn open_store(inner: &mut Inner, folder: &Path) -> Result<Option<String>> {
    if inner.running {
        return Err(Error::new("Game đang mở. Hãy thoát game rồi làm lại."));
    }
    if inner.job {
        return Err(Error::new("App đang tải hoặc đồng bộ. Hãy chờ xong, hoặc bấm Dừng ở Nhật ký."));
    }
    let (store, recovered) = Store::open(Instance::open(folder)?)?;
    package::clear_work(&store.inst);
    // The installer this very version came from.
    let _ = std::fs::remove_dir_all(store.inst.own_dir().join("app"));
    inner.gamma = gamma::state_name(&store.inst);
    inner.conflicts = None;
    inner.package = None;
    inner.store = Some(store);
    Ok(recovered)
}

/// Folders where G.A.M.M.A. usually sits, tried when none was chosen yet.
fn likely_folders() -> Vec<PathBuf> {
    ('C'..='Z').flat_map(|d| ["GAMMA", "Games\\GAMMA", "STALKER\\GAMMA"].map(|p| PathBuf::from(format!("{d}:\\{p}"))))
        .filter(|p| p.join("ModOrganizer.ini").is_file()).collect()
}

#[derive(Serialize)]
struct Start {
    snapshot: Snapshot,
    /// A change that was cut off and has been put back.
    recovered: Option<String>,
    problem: Option<Error>,
}

#[tauri::command]
async fn start(app: AppHandle) -> Result<Start> {
    work(app, |app, state| {
        let mut inner = state.lock();
        let (mut recovered, mut problem) = (None, None);
        if inner.store.is_none() {
            let saved = settings_file(app).and_then(|f| std::fs::read(f).ok());
            inner.settings = saved.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            // Finished, but closed before that was written down.
            let made = inner.settings.setup.as_ref().filter(|o| o.begun && !aez_core::setup::is_unfinished(&o.root) && Instance::open(&o.root).is_ok()).map(|o| o.root.clone());
            let folder = inner.settings.root.clone().or(made).or_else(|| match &likely_folders()[..] {
                [only] => Some(only.clone()),
                _ => None,
            });
            // Half an installation is no broken one: the first screen offers to go on with it.
            let half = inner.settings.root.is_none() && folder.as_ref().is_some_and(|f| aez_core::setup::is_unfinished(f));
            if let Some(folder) = folder.as_ref().filter(|_| half) {
                inner.settings.setup.get_or_insert_with(|| aez_core::setup::order_for(folder));
            } else if let Some(folder) = folder {
                match open_store(&mut inner, &folder) {
                    Ok(label) => {
                        recovered = label;
                        if inner.store.as_ref().is_some_and(Store::history_lost) {
                            problem = Some(Error::new("Nhật ký hoàn tác bị hỏng nên không hoàn tác được các lần đổi trước đây. Danh sách mod vẫn nguyên; bản cũ của mod còn trong .aez\\trash."));
                        }
                    }
                    Err(e) => problem = Some(e),
                }
            }
        }
        Ok(Start { snapshot: snapshot(&inner), recovered, problem })
    })
    .await
}

/// `title`: of the window, in the language of the page.
#[tauri::command]
async fn choose_folder(app: AppHandle, title: String) -> Result<Option<Snapshot>> {
    work(app, move |app, state| {
        let Some(folder) = app.dialog().file().set_title(&title).blocking_pick_folder() else { return Ok(None) };
        let folder = folder.into_path().map_err(|e| Error::with("Không mở được thư mục này.", e))?;
        let mut inner = state.lock();
        if setup::take_unfinished(app, &mut inner, &folder)? {
            return Ok(Some(snapshot(&inner)));
        }
        open_store(&mut inner, &folder)?;
        inner.settings.root = inner.store.as_ref().map(|s| s.inst.root.clone());
        save_settings(app, &inner.settings)?;
        Ok(Some(snapshot(&inner)))
    })
    .await
}

/// Lets the player pick mods to install instead of dragging them.
#[tauri::command]
async fn choose_archives(app: AppHandle, title: String) -> Result<Vec<PathBuf>> {
    work(app, move |app, _| {
        let files = app.dialog().file().set_title(&title).add_filter("zip, 7z, rar", &["zip", "7z", "rar"]).blocking_pick_files();
        Ok(files.unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect())
    })
    .await
}

/// Reads the list again; the window asks for this when it comes to the front.
#[tauri::command]
async fn refresh(app: AppHandle) -> Result<Snapshot> {
    work(app, |_, state| {
        let mut inner = state.lock();
        let (mut recovered, mut gamma) = (None, None);
        let running = inner.running;
        if let Some(store) = inner.store.as_mut() {
            if !running {
                recovered = store.settle()?;
            }
            if store.reload()? || recovered.is_some() {
                // The G.A.M.M.A. Launcher may have run in between.
                gamma = Some(gamma::state_name(&store.inst));
            }
        }
        if let Some(gamma) = gamma {
            inner.conflicts = None;
            inner.gamma = gamma;
        }
        Ok(Snapshot { recovered, ..snapshot(&inner) })
    })
    .await
}

#[tauri::command]
async fn set_on(app: AppHandle, names: Vec<String>, on: bool) -> Result<Snapshot> {
    change(app, move |s| s.set_on(&names, on)).await
}
#[tauri::command]
async fn move_mods(app: AppHandle, names: Vec<String>, before: Option<String>) -> Result<Snapshot> {
    change(app, move |s| s.move_before(&names, before.as_deref())).await
}
#[tauri::command]
async fn add_group(app: AppHandle, title: String, before: Option<String>) -> Result<Snapshot> {
    change(app, move |s| s.add_group(&title, before.as_deref())).await
}
#[tauri::command]
async fn rename(app: AppHandle, name: String, title: String) -> Result<Snapshot> {
    change(app, move |s| s.rename(&name, &title)).await
}
#[tauri::command]
async fn remove(app: AppHandle, names: Vec<String>) -> Result<Snapshot> {
    change(app, move |s| s.remove(&names)).await
}
/// Taking a change back or doing it again may also bring back another G.A.M.M.A. or xrRazom.
async fn step_back(app: AppHandle, job: impl FnOnce(&mut Store) -> Result<Option<String>> + Send + 'static) -> Result<Snapshot> {
    work(app, |_, state| {
        let mut inner = state.lock();
        inner.conflicts = None;
        let store = inner.store_to_change()?;
        if job(store)?.is_some_and(|l| [gamma::UPDATE_LABEL, RAZOM_LABEL, UPGRADE_LABEL].iter().any(|own| l.starts_with(own))) {
            gamma::clear_shaders(&store.inst);
        }
        let gamma = gamma::state_name(&store.inst);
        inner.gamma = gamma;
        Ok(snapshot(&inner))
    })
    .await
}

#[tauri::command]
async fn undo(app: AppHandle) -> Result<Snapshot> {
    step_back(app, |s| s.undo()).await
}
#[tauri::command]
async fn redo(app: AppHandle) -> Result<Snapshot> {
    step_back(app, |s| s.redo()).await
}

#[tauri::command]
async fn check(app: AppHandle) -> Result<Vec<Finding>> {
    work(app, |_, state| Ok(state.lock().store()?.check())).await
}

#[tauri::command]
async fn conflicts(app: AppHandle, name: String) -> Result<Option<ModConflicts>> {
    work(app, move |_, state| {
        let mut inner = state.lock();
        if inner.conflicts.is_none() {
            inner.conflicts = Some(inner.store()?.conflicts());
        }
        Ok(inner.conflicts.as_ref().and_then(|c| c.of(&name)))
    })
    .await
}

// ------------------------------------------------------------------ installing

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageView {
    id: u64,
    name: String,
    file: String,
    parts: Option<Vec<Part>>,
    questions: Option<View>,
    /// Installed mods this looks like a newer copy of.
    older: Vec<String>,
    /// Installed mods that have no files, which this may be meant to mend.
    broken: Vec<String>,
    notes: Vec<String>,
}

fn view_package(inner: &mut Inner) -> Result<PackageView> {
    let store = inner.store.as_ref().ok_or_else(|| Error::new("Hãy chọn thư mục GAMMA trước."))?;
    let package = inner.package.as_mut().ok_or_else(|| Error::new("Hãy kéo lại file mod vào."))?;
    let older = package.older_copies(store);
    let (parts, questions) = match &mut package.plan {
        Plan::Parts(parts) => (Some(parts.clone()), None),
        Plan::Questions(fomod) => (None, Some(fomod.view(&store.file_state()))),
    };
    Ok(PackageView {
        id: package.id,
        name: package.name.clone(),
        file: package.source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        parts, questions, older,
        broken: inner.broken.clone(),
        notes: package.notes.clone(),
    })
}

#[tauri::command]
async fn open_package(app: AppHandle, path: PathBuf) -> Result<PackageView> {
    work(app, move |app, state| {
        let (inst, id) = {
            let mut inner = state.lock();
            if let Some(old) = inner.package.take() {
                old.close();
            }
            let store = inner.store_to_change()?;
            store.prepare()?;
            let broken = store.broken();
            let found = (store.inst.clone(), store.next_id());
            inner.broken = broken;
            found
        };
        // Unpacking can take minutes; the list stays usable meanwhile.
        state.stop.store(false, Ordering::Relaxed);
        let package = Package::open(&inst, id, &path, &state.stop, &|percent| {
            let _ = app.emit("unpacked", percent);
        })?;
        let mut inner = state.lock();
        inner.package = Some(package);
        view_package(&mut inner)
    })
    .await
}

#[tauri::command]
fn stop_package(state: State<'_, App>) {
    state.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn close_package(app: AppHandle) -> Result<()> {
    work(app, |_, state| {
        let package = state.lock().package.take();
        if let Some(package) = package {
            package.close();
        }
        Ok(())
    })
    .await
}

#[tauri::command]
async fn pick_option(app: AppHandle, step: usize, group: usize, choice: usize) -> Result<PackageView> {
    work(app, move |_, state| {
        let mut inner = state.lock();
        if let Some(Package { plan: Plan::Questions(fomod), .. }) = inner.package.as_mut() {
            fomod.pick(step, group, choice);
        }
        view_package(&mut inner)
    })
    .await
}

#[tauri::command]
async fn pick_part(app: AppHandle, index: usize, on: bool) -> Result<PackageView> {
    work(app, move |_, state| {
        let mut inner = state.lock();
        if let Some(Package { plan: Plan::Parts(parts), .. }) = inner.package.as_mut() {
            if let Some(part) = parts.get_mut(index) {
                part.picked = on;
            }
        }
        view_package(&mut inner)
    })
    .await
}

/// A picture as a `data:` address, or nothing for formats the window cannot show.
fn as_data(file: Option<PathBuf>) -> Result<Option<String>> {
    let Some(file) = file else { return Ok(None) };
    let kind = match file.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        "bmp" => "bmp",
        _ => return Ok(None),
    };
    const LARGEST: u64 = 20 * 1024 * 1024;
    if std::fs::metadata(&file).map_or(true, |m| m.len() > LARGEST) {
        return Ok(None);
    }
    use base64::Engine;
    let bytes = std::fs::read(&file).map_err(|e| Error::with("Không mở được hình.", e))?;
    Ok(Some(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

/// A picture from the archive that is being installed.
#[tauri::command]
async fn picture(app: AppHandle, path: String) -> Result<Option<String>> {
    work(app, move |_, state| {
        let file = state.lock().package.as_ref().and_then(|p| p.picture(&path));
        as_data(file)
    })
    .await
}

/// The installation, if this mod is in its list. Names from the page are never taken as paths.
fn holder(state: &App, name: &str) -> Result<Instance> {
    let mut inner = state.lock();
    let store = inner.store()?;
    if store.lines().iter().any(|l| l.name == name) { Ok(store.inst.clone()) } else { Err(Error::new("Không thấy mod này.")) }
}

/// What a mod says about itself. `net`: ask its page on GitHub, which takes a moment.
#[tauri::command]
async fn about(app: AppHandle, name: String, net: bool) -> Result<Option<About>> {
    work(app, move |_, state| {
        let inst = holder(state, &name)?;
        let here = about::of(&inst, &name);
        Ok(if net { here.page.as_deref().and_then(|p| about::from_github(&inst, p)) } else { Some(here) })
    })
    .await
}

#[tauri::command]
async fn mod_picture(app: AppHandle, name: String, path: String) -> Result<Option<String>> {
    work(app, move |_, state| as_data(about::picture(&holder(state, &name)?, &name, &path))).await
}

/// Opens the mod's own page in the browser.
#[tauri::command]
async fn mod_page(app: AppHandle, name: String) -> Result<()> {
    work(app, move |app, state| {
        let page = about::of(&holder(state, &name)?, &name).page.ok_or_else(|| Error::new("Mod này không ghi trang nào."))?;
        app.opener().open_url(page, None::<&str>).map_err(|e| Error::with("Không mở được trình duyệt.", e))
    })
    .await
}

#[derive(Serialize)]
struct Installed {
    snapshot: Snapshot,
    name: String,
    notes: Vec<String>,
}

/// `over` names the installed mod to replace; without it the mod goes in under a new name.
#[tauri::command]
async fn install(app: AppHandle, name: String, over: Option<String>) -> Result<Installed> {
    work(app, move |_, state| {
        let mut inner = state.lock();
        let inner = &mut *inner;
        inner.store_to_change()?.prepare()?;
        let store = inner.store.as_mut().ok_or_else(|| Error::new("Hãy chọn thư mục GAMMA trước."))?;
        let package = inner.package.as_mut().ok_or_else(|| Error::new("Hãy kéo lại file mod vào."))?;
        let name = match over {
            Some(old) => old,
            None => {
                let name = check_name(&name)?;
                if store.lines().iter().any(|l| l.name.to_lowercase() == name.to_lowercase()) {
                    return Err(Error::new("Đã có mod tên này. Đổi tên khác, hoặc chọn thay bản cũ."));
                }
                name
            }
        };
        let ready = store.ready_dir(package.id);
        let state = store.file_state();
        let built = package.build(&ready, &state).and_then(|()| store.put_in(package.id, &name));
        if let Err(e) = built {
            // Nothing went in, so what was put together is of no use. The unpacked copy stays for another try.
            let _ = std::fs::remove_dir_all(&ready);
            return Err(e);
        }
        inner.conflicts = None;
        let notes = inner.package.take().map(|p| { let notes = p.notes.clone(); p.close(); notes }).unwrap_or_default();
        Ok(Installed { snapshot: snapshot(inner), name, notes })
    })
    .await
}

// ------------------------------------------------------------------ playing

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum GameEvent {
    Started,
    Closed { code: u32 },
    Failed { error: Error },
}

#[tauri::command]
async fn play(app: AppHandle, settings_window: bool) -> Result<Snapshot> {
    work(app, move |app, state| {
        let mut inner = state.lock();
        let inner = &mut *inner;
        let settings = inner.settings.clone();
        let store = inner.store.as_mut().ok_or_else(|| Error::new("Hãy chọn thư mục GAMMA trước."))?;
        if inner.running {
            return Err(Error::new("Game đang mở rồi."));
        }
        store.prepare()?;
        store.reload()?;
        let exe = if settings_window {
            launch::SETTINGS_WINDOW.to_string()
        } else {
            settings.exe.clone().unwrap_or_else(|| launch::chosen_exe(&store.inst.game_dir))
        };
        let plan = launch::plan(&store.inst, &store.active(), &exe, steam_id(&settings, &store.inst))?;
        let handle = app.clone();
        helper::start(&plan, move |report| {
            let window = handle.get_webview_window("main");
            let event = match report {
                helper::Report::Started => {
                    if let Some(w) = &window { let _ = w.minimize(); }
                    GameEvent::Started
                }
                helper::Report::Closed(code) => GameEvent::Closed { code },
                helper::Report::Failed(error) => GameEvent::Failed { error },
            };
            if !matches!(event, GameEvent::Started) {
                handle.state::<App>().lock().running = false;
                if let Some(w) = &window { let _ = w.unminimize(); }
            }
            let _ = handle.emit("game", event);
        })?;
        inner.running = true;
        Ok(snapshot(inner))
    })
    .await
}

#[tauri::command]
async fn set_play_options(app: AppHandle, exe: Option<String>, spacewar: bool) -> Result<Snapshot> {
    work(app, move |app, state| {
        let mut inner = state.lock();
        inner.settings.exe = exe;
        inner.settings.spacewar = Some(spacewar);
        save_settings(app, &inner.settings)?;
        Ok(snapshot(&inner))
    })
    .await
}

/// Opens a mod's folder, or the whole installation, in Explorer.
#[tauri::command]
async fn show_folder(app: AppHandle, name: Option<String>) -> Result<()> {
    work(app, move |app, state| {
        let mut inner = state.lock();
        let store = inner.store()?;
        let folder = match name {
            // Only names from the list, never a path from the page.
            Some(name) if store.lines().iter().any(|l| l.name == name) => store.inst.mod_dir(&name),
            Some(_) => return Err(Error::new("Không thấy mod này.")),
            None => store.inst.root.clone(),
        };
        app.opener().open_path(folder.to_string_lossy(), None::<&str>).map_err(|e| Error::with("Không mở được thư mục.", e))
    })
    .await
}

#[tauri::command]
async fn old_copies(app: AppHandle) -> Result<u64> {
    work(app, |_, state| Ok(state.lock().store()?.old_copies_size())).await
}

#[tauri::command]
async fn delete_old_copies(app: AppHandle) -> Result<Snapshot> {
    change(app, Store::delete_old_copies).await
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, plan] = &args[..] {
        if flag == "--run" {
            std::process::exit(helper::run(Path::new(plan)));
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            start, choose_folder, choose_archives, refresh, set_on, move_mods, add_group, rename, remove, undo, redo, check, conflicts,
            open_package, stop_package, close_package, pick_option, pick_part, picture, install, about, mod_picture, mod_page,
            play, set_play_options, show_folder, old_copies, delete_old_copies,
            jobs::stop_job, jobs::set_repo, jobs::open_repo, jobs::scene, jobs::sync_people, jobs::sign_in, jobs::sync_push,
            jobs::sync_plan, jobs::sync_take, jobs::updates_check, jobs::updates_plan, jobs::updates_run, jobs::app_check, jobs::app_update,
            setup::setup_look, setup::setup_place, setup::setup_anomaly, setup::open_page, setup::setup_run
        ])
        .on_window_event(|window, event| {
            // The download window is part of the app and goes with it.
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("the window opens");
}
