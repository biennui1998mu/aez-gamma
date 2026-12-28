//! ModDB hands out files to people, not to programs: its pages check for one. So they open in a
//! window of the app, where the player can answer that check, and the download lands in the right
//! place by itself.
use aez_core::gamma::Row;
use aez_core::job::{Event, Job, Tone};
use aez_core::web::{self, Reach};
use aez_core::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "moddb";
const HOST: &str = "www.moddb.com";
/// Without a download by then, the page most likely waits for the person in front of it.
const REMIND: Duration = Duration::from_secs(45);
const GIVE_UP: Duration = Duration::from_secs(15 * 60);

/// What Tauri passes to WebView2 by itself; giving own arguments takes these away.
const USUAL: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

struct Visit {
    folder: PathBuf,
    file: Option<PathBuf>,
    done: Sender<bool>,
}

pub struct Browser {
    app: AppHandle,
    names: Option<String>,
    visit: Arc<Mutex<Option<Visit>>>,
}

/// Whether ModDB answers from here.
pub fn reach() -> Reach {
    web::reach(&format!("https://{HOST}/"))
}

impl Browser {
    pub fn new(app: &AppHandle, reach: Reach) -> Self {
        let names = (reach == Reach::OpenWithOtherNames).then(|| web::address_of(HOST)).flatten();
        Self { app: app.clone(), names, visit: Arc::default() }
    }

    /// Opens the page of one mod and waits for its file.
    pub fn get(&self, row: &Row, folder: &Path, job: &Job) -> Result<PathBuf> {
        let (done, wait) = channel();
        *self.visit.lock().unwrap_or_else(|e| e.into_inner()) = Some(Visit { folder: folder.to_path_buf(), file: None, done });
        job.log(Tone::Command, format!("mở {}", row.url));
        self.open(row)?;
        let start = Instant::now();
        let (mut reminded, mut metering) = (false, false);
        loop {
            match wait.recv_timeout(Duration::from_millis(500)) {
                Ok(true) => {
                    let file = self.visit.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|v| v.file);
                    return file.filter(|f| f.is_file()).ok_or_else(|| Error::new("Tải xong mà không thấy file."));
                }
                Ok(false) => return Err(Error::new(format!("ModDB ngắt giữa chừng khi tải {}.", row.title))),
                Err(RecvTimeoutError::Disconnected) => return Err(Error::new("Cửa sổ ModDB không trả lời.")),
                Err(RecvTimeoutError::Timeout) => {}
            }
            job.check()?;
            if self.app.get_webview_window(LABEL).is_none() {
                job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                job.log(Tone::Bad, "Cửa sổ ModDB đã đóng nên việc tải dừng lại. Các file đã tải xong vẫn giữ.");
                return job.check().map(|()| folder.to_path_buf());
            }
            let started = self.visit.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|v| v.file.is_some());
            if started {
                let bytes: u64 = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
                job.send(Event::Log { tone: Tone::Output, text: format!("đã tải {:.1} MB", bytes as f64 / 1e6), again: metering });
                // Only the game itself is large enough to deserve the bar.
                if let Some(size) = row.size {
                    job.step(&format!("Tải {}", row.title), bytes.min(size), size);
                }
                metering = true;
            } else if start.elapsed() > GIVE_UP {
                return Err(Error::new(format!("Trang ModDB của {} không đưa file ra.", row.title)));
            } else if start.elapsed() > REMIND && !reminded {
                reminded = true;
                job.log(Tone::Bad, "Trang ModDB đang chờ. Hãy xem cửa sổ ModDB: nếu trang hỏi có phải người không thì tích vào, rồi bấm nút tải.");
                if let Some(window) = self.app.get_webview_window(LABEL) {
                    let _ = window.set_focus();
                }
            }
        }
    }

    fn open(&self, row: &Row) -> Result<()> {
        let sorry = "Không mở được cửa sổ ModDB.";
        let url: tauri::Url = row.url.parse().map_err(|e| Error::with(sorry, e))?;
        let title = format!("ModDB: {}", row.title);
        if let Some(window) = self.app.get_webview_window(LABEL) {
            let _ = window.set_title(&title);
            return window.navigate(url).map_err(|e| Error::with(sorry, e));
        }
        let visit = self.visit.clone();
        let mut builder = WebviewWindowBuilder::new(&self.app, LABEL, WebviewUrl::External(url))
            .title(title)
            .inner_size(980.0, 720.0)
            // Pages of others get no way into the app, and none to open more windows.
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_navigation(|url| matches!(url.scheme(), "https" | "about" | "blob"))
            .on_download(move |_, event| {
                let mut visit = visit.lock().unwrap_or_else(|e| e.into_inner());
                let Some(visit) = visit.as_mut() else { return false };
                match event {
                    DownloadEvent::Requested { destination, .. } => {
                        if visit.file.is_some() {
                            return false;
                        }
                        let name = destination.file_name().map_or_else(|| "mod.zip".into(), |n| n.to_os_string());
                        *destination = visit.folder.join(name);
                        visit.file = Some(destination.clone());
                    }
                    DownloadEvent::Finished { success, .. } => {
                        let _ = visit.done.send(success);
                    }
                    _ => {}
                }
                true
            });
        let data = self.app.path().app_local_data_dir().map_err(|e| Error::with(sorry, e))?;
        builder = match &self.names {
            Some(address) => builder
                .additional_browser_args(&format!("{USUAL} --host-resolver-rules=\"MAP {HOST} {address}, MAP moddb.com {address}\""))
                .data_directory(data.join("moddb-names")),
            None => builder.data_directory(data.join("moddb")),
        };
        builder.build().map(|_| ()).map_err(|e| Error::with(sorry, e))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(window) = self.app.get_webview_window(LABEL) {
            let _ = window.destroy();
        }
    }
}
