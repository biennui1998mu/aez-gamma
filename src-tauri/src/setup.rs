//! Installing the game and G.A.M.M.A. from nothing, or finishing what was begun.
use crate::jobs::shown;
use crate::{moddb, open_store, save_settings, snapshot, work, App, Inner, Snapshot};
use aez_core::gamma::Left;
use aez_core::setup::{self, Game, Look, Order, Sources, WindowsPart};
use aez_core::web::Reach;
use aez_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn sources(inner: &Inner) -> Sources {
    let mut sources = Sources::default();
    if let Some(list) = &inner.settings.list {
        sources.list = list.clone();
    }
    sources
}

/// What the player chose, or a proposal: the drive with the most room, and an archive that is here already.
fn order(app: &AppHandle, inner: &mut Inner) -> Order {
    if let Some(order) = &inner.settings.setup {
        return order.clone();
    }
    let mut order = Order::in_folder(&setup::best_place());
    if !setup::is_anomaly(&order.game) {
        let folders: Vec<PathBuf> = app.path().download_dir().into_iter().chain(app.path().desktop_dir()).collect();
        order.archive = setup::find_archive(&folders, &sources(inner));
    }
    inner.settings.setup = Some(order.clone());
    order
}

fn free_to_choose(inner: &Inner) -> Result<()> {
    if inner.job {
        return Err(Error::new("App đang cài. Hãy bấm Dừng trước rồi đổi."));
    }
    Ok(())
}

/// Keeps the choice and looks at it anew. The look walks through folders, so the lock is not held.
fn choose(app: &AppHandle, state: &App, order: Order) -> Result<Look> {
    {
        let mut inner = state.lock();
        free_to_choose(&inner)?;
        inner.settings.setup = Some(order.clone());
        save_settings(app, &inner.settings)?;
    }
    Ok(setup::look(&order))
}

#[tauri::command]
pub async fn setup_look(app: AppHandle) -> Result<Look> {
    work(app, |app, state| {
        let order = order(app, &mut state.lock());
        Ok(setup::look(&order))
    })
    .await
}

fn pick_folder(app: &AppHandle, title: &str) -> Result<Option<PathBuf>> {
    let Some(folder) = app.dialog().file().set_title(title).blocking_pick_folder() else { return Ok(None) };
    folder.into_path().map(Some).map_err(|e| Error::with("Không mở được thư mục này.", e))
}

/// Where it goes. A game that was chosen somewhere else stays the chosen one.
/// `title`: of the window for choosing, in the language of the page. So too below.
#[tauri::command]
pub async fn setup_place(app: AppHandle, title: String) -> Result<Option<Look>> {
    work(app, move |app, state| {
        let Some(folder) = pick_folder(app, &title)? else { return Ok(None) };
        let old = order(app, &mut state.lock());
        let new = if setup::is_unfinished(&folder) {
            setup::order_for(&folder)
        } else {
            let mut new = Order::in_folder(&folder);
            if setup::is_anomaly(&old.game) && !setup::is_anomaly(&new.game) {
                new.game = old.game;
            }
            new
        };
        choose(app, state, Order { archive: old.archive, ..new }).map(Some)
    })
    .await
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    File,
    Folder,
    /// Neither: download it.
    Net,
}

/// Where Anomaly comes from. `path`: a file or folder that was dragged in.
#[tauri::command]
pub async fn setup_anomaly(app: AppHandle, from: From, path: Option<PathBuf>, title: String) -> Result<Option<Look>> {
    work(app, move |app, state| {
        let (mut order, sources) = {
            let mut inner = state.lock();
            (order(app, &mut inner), sources(&inner))
        };
        let beside = order.root.parent().unwrap_or(&order.root).join("Anomaly");
        match from {
            From::File => {
                let picked = match path {
                    Some(path) => Some(path),
                    None => app.dialog().file().set_title(&title).add_filter("Anomaly", &["7z"]).blocking_pick_file()
                        .and_then(|f| f.into_path().ok()),
                };
                let Some(file) = picked else { return Ok(None) };
                setup::check_archive(&file, &sources)?;
                order.archive = Some(file);
                // Chosen in place of a folder that was chosen before.
                if setup::is_anomaly(&order.game) {
                    order.game = beside;
                }
            }
            From::Folder => {
                let Some(folder) = path.map_or_else(|| pick_folder(app, &title), |p| Ok(Some(p)))? else { return Ok(None) };
                let folder = [folder.clone(), folder.join("Anomaly")].into_iter().find(|f| setup::is_anomaly(f))
                    .ok_or_else(|| Error::new("Thư mục này không có Anomaly. Chọn thư mục có file AnomalyLauncher.exe."))?;
                order.game = folder;
            }
            From::Net => {
                order.archive = None;
                order.game = beside.clone();
                // The one beside may be the very copy that is not clean.
                for n in 2..10 {
                    if !setup::is_anomaly(&order.game) {
                        break;
                    }
                    order.game = beside.with_file_name(format!("Anomaly-{n}"));
                }
            }
        }
        choose(app, state, order).map(Some)
    })
    .await
}

/// The makers' own pages, for those who would rather download by hand, and those of this app.
#[tauri::command]
pub async fn open_page(app: AppHandle, page: String) -> Result<()> {
    work(app, move |app, _| {
        let url = match page.as_str() {
            "anomaly" => "https://www.moddb.com/mods/stalker-anomaly/downloads/stalker-anomaly-153",
            "gamma" => "https://github.com/Grokitach/Stalker_GAMMA/wiki/Installing-GAMMA",
            "organizer" => "https://github.com/ModOrganizer2/modorganizer/releases/tag/v2.5.2",
            "author" => "https://github.com/biennui1998mu",
            "source" => "https://github.com/biennui1998mu/aez-gamma",
            "issues" => "https://github.com/biennui1998mu/aez-gamma/issues",
            "visual_c" => "https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist",
            "direct_x" => "https://www.microsoft.com/download/details.aspx?id=8109",
            _ => return Err(Error::new("Không có trang này.")),
        };
        app.opener().open_url(url, None::<&str>).map_err(|e| Error::with("Không mở được trình duyệt.", e))
    })
    .await
}

#[derive(Serialize)]
pub struct Ready {
    snapshot: Snapshot,
    /// Mods that could not be had.
    left: Vec<Left>,
    /// Parts of Windows that are still missing.
    windows: Vec<WindowsPart>,
}

/// Starts, or goes on.
#[tauri::command]
pub async fn setup_run(app: AppHandle) -> Result<Ready> {
    work(app, |app, state| {
        let (order, sources) = {
            let mut inner = state.lock();
            (order(app, &mut inner), sources(&inner))
        };
        let look = setup::look(&order);
        if let Some(problem) = look.problem {
            return Err(problem);
        }
        {
            let mut inner = state.lock();
            if inner.store.is_some() {
                return Err(Error::new("Đã có GAMMA rồi."));
            }
            free_to_choose(&inner)?;
            inner.settings.setup = Some(Order { begun: true, ..order.clone() });
            save_settings(app, &inner.settings)?;
            inner.job = true;
        }
        let left = shown(app, state, Some(&order.instance()), |job| {
            let from_moddb = look.game == Game::Wanted || look.mods.is_none_or(|(done, all)| done < all);
            job.step("Hỏi thử ModDB", 0, 0);
            let reach = if from_moddb { moddb::reach() } else { Reach::Open };
            if reach == Reach::Closed {
                return Err(Error::new("Mạng đang chặn ModDB, nơi để Anomaly và gần hết mod. Hãy bật VPN rồi bấm lại."));
            }
            let browser = moddb::Browser::new(app, reach);
            setup::run(&order, &sources, &|row, folder| browser.get(row, folder, job), job)
        })?;
        let mut inner = state.lock();
        open_store(&mut inner, &order.root)?;
        inner.settings.root = Some(order.root);
        inner.settings.setup = None;
        save_settings(app, &inner.settings)?;
        Ok(Ready { snapshot: snapshot(&inner), left, windows: setup::missing_in_windows() })
    })
    .await
}

/// Whether the folder the player pointed at still wants installing. Then it becomes the order.
pub fn take_unfinished(app: &AppHandle, inner: &mut Inner, folder: &Path) -> Result<bool> {
    // The folder that holds both is what a person thinks of, too.
    let Some(folder) = [folder.to_path_buf(), folder.join("GAMMA")].into_iter().find(|f| setup::is_unfinished(f)) else { return Ok(false) };
    if inner.store.is_some() {
        return Err(Error::new("GAMMA ở đây chưa cài xong nên chưa dùng được. App vẫn giữ GAMMA đang dùng."));
    }
    free_to_choose(inner)?;
    inner.settings.setup = Some(setup::order_for(&folder));
    save_settings(app, &inner.settings)?;
    Ok(true)
}
