//! Starts a program that sees the mods inside the game folder, without copying anything there.
//!
//! The work is done by `usvfs_x64.dll`, the library Mod Organizer 2 uses, loaded from the
//! player's own Mod Organizer folder. The mapping matches what Mod Organizer does for Anomaly.
use crate::error::{Error, Explain, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Everything the helper process needs to start the game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub usvfs: PathBuf,
    pub game_dir: PathBuf,
    /// Mod folders from the lowest priority to the highest.
    pub mods: Vec<PathBuf>,
    /// Receives the files the game creates.
    pub overwrite: PathBuf,
    pub exe: PathBuf,
    pub args: String,
    pub working_dir: PathBuf,
    pub steam_app_id: Option<String>,
    pub log: PathBuf,
}

/// Programs that must not be drawn into the virtual folder when the game starts them.
#[cfg(windows)]
const LEFT_ALONE: &[&str] = &[
    "Chrome.exe", "Firefox.exe", "msedge.exe", "Brave.exe", "TSVNCache.exe", "TGitCache.exe",
    "Steam.exe", "GameOverlayUI.exe", "Discord.exe", "GalaxyClient.exe", "Spotify.exe",
];

#[cfg(windows)]
mod sys {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::io::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_INFORMATION,
        PROCESS_SYNCHRONIZE, STARTUPINFOW,
    };

    const CREATE_TARGET: u32 = 4;
    const RECURSIVE: u32 = 8;
    const LOG_WARNING: u8 = 2;
    const NO_CRASH_DUMP: u8 = 0;

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }

    fn wide_path(path: &Path) -> Vec<u16> {
        // usvfs compares paths by text, so they must all use backslashes.
        wide(std::ffi::OsStr::new(&path.to_string_lossy().replace('/', "\\")))
    }

    struct Api {
        lib: libloading::Library,
    }

    impl Api {
        fn load(path: &Path) -> Result<Self> {
            let lib = unsafe { libloading::Library::new(path) }
                .explain(format!("Không mở được bộ nạp mod {}.", path.display()))?;
            Ok(Self { lib })
        }
        unsafe fn get<T: Copy>(&self, name: &str) -> Result<T> {
            let symbol = self.lib.get::<T>(name.as_bytes())
                .explain("Bộ nạp mod của Mod Organizer không đúng phiên bản.")?;
            Ok(*symbol)
        }
    }

    /// Starts the program and waits until it and everything it started have closed.
    /// `started` runs once, as soon as the program is up.
    pub fn run(plan: &LaunchPlan, started: impl FnOnce(u32)) -> Result<u32> {
        if let Some(dir) = plan.log.parent() {
            std::fs::create_dir_all(dir).explain("Không tạo được thư mục nhật ký.")?;
        }
        let mut log = std::fs::File::create(&plan.log).explain("Không ghi được nhật ký.")?;
        let api = Api::load(&plan.usvfs)?;
        unsafe {
            let create_params: extern "C" fn() -> *mut c_void = api.get("usvfsCreateParameters")?;
            let free_params: extern "C" fn(*mut c_void) = api.get("usvfsFreeParameters")?;
            let set_name: extern "C" fn(*mut c_void, *const c_char) = api.get("usvfsSetInstanceName")?;
            let set_debug: extern "C" fn(*mut c_void, c_int) = api.get("usvfsSetDebugMode")?;
            let set_level: extern "C" fn(*mut c_void, u8) = api.get("usvfsSetLogLevel")?;
            let set_dump: extern "C" fn(*mut c_void, u8) = api.get("usvfsSetCrashDumpType")?;
            let set_dump_path: extern "C" fn(*mut c_void, *const c_char) = api.get("usvfsSetCrashDumpPath")?;
            let init_logging: extern "C" fn(bool) = api.get("usvfsInitLogging")?;
            let get_log: extern "C" fn(*mut c_char, usize, bool) -> bool = api.get("usvfsGetLogMessages")?;
            let create_vfs: extern "C" fn(*const c_void) -> c_int = api.get("usvfsCreateVFS")?;
            let disconnect: extern "C" fn() = api.get("usvfsDisconnectVFS")?;
            let clear: extern "C" fn() = api.get("usvfsClearVirtualMappings")?;
            let link_dir: extern "C" fn(*const u16, *const u16, u32) -> c_int = api.get("usvfsVirtualLinkDirectoryStatic")?;
            let skip_suffix: extern "C" fn(*const u16) = api.get("usvfsAddSkipFileSuffix")?;
            let skip_dir: extern "C" fn(*const u16) = api.get("usvfsAddSkipDirectory")?;
            let blacklist: extern "C" fn(*const u16) = api.get("usvfsBlacklistExecutable")?;
            let list: extern "C" fn(*mut usize, *mut u32) -> c_int = api.get("usvfsGetVFSProcessList")?;
            #[allow(clippy::type_complexity)]
            let create_process: extern "C" fn(
                *const u16, *mut u16, *const c_void, *const c_void, c_int, u32, *const c_void,
                *const u16, *const STARTUPINFOW, *mut PROCESS_INFORMATION,
            ) -> c_int = api.get("usvfsCreateProcessHooked")?;

            let name = CString::new(format!("aez_launcher_{}", std::process::id())).expect("no zero byte");
            let empty = CString::default();
            let params = create_params();
            set_name(params, name.as_ptr());
            set_debug(params, 0);
            set_level(params, LOG_WARNING);
            set_dump(params, NO_CRASH_DUMP);
            set_dump_path(params, empty.as_ptr());
            init_logging(false);
            let ok = create_vfs(params);
            free_params(params);
            if ok == 0 {
                return Err(Error::with("Không tạo được thư mục ảo cho mod.", GetLastError()));
            }

            // The library fills a small queue; drain it so the game never waits on it.
            let stop = Arc::new(AtomicBool::new(false));
            let drain = {
                let stop = stop.clone();
                let mut log = log.try_clone().explain("Không ghi được nhật ký.")?;
                std::thread::spawn(move || {
                    let mut buffer = vec![0u8; 4096];
                    loop {
                        let got = get_log(buffer.as_mut_ptr() as *mut c_char, buffer.len(), false);
                        if got {
                            let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
                            let _ = log.write_all(&buffer[..end]);
                            let _ = log.write_all(b"\r\n");
                        } else if stop.load(Ordering::Relaxed) {
                            break;
                        } else {
                            std::thread::sleep(std::time::Duration::from_millis(50));
                        }
                    }
                })
            };

            let result = (|| -> Result<u32> {
                clear();
                for exe in LEFT_ALONE {
                    blacklist(wide(std::ffi::OsStr::new(exe)).as_ptr());
                }
                skip_suffix(wide(std::ffi::OsStr::new(".mohidden")).as_ptr());
                skip_dir(wide(std::ffi::OsStr::new(".git")).as_ptr());
                let game = wide_path(&plan.game_dir);
                for dir in &plan.mods {
                    if link_dir(wide_path(dir).as_ptr(), game.as_ptr(), RECURSIVE) == 0 {
                        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        return Err(Error::with(format!("Không nạp được mod {name}."), GetLastError()));
                    }
                }
                std::fs::create_dir_all(&plan.overwrite).explain("Không tạo được thư mục overwrite.")?;
                if link_dir(wide_path(&plan.overwrite).as_ptr(), game.as_ptr(), CREATE_TARGET | RECURSIVE) == 0 {
                    return Err(Error::with("Không nạp được thư mục overwrite.", GetLastError()));
                }
                // Saves, settings and shader cache stay in the real appdata.
                let appdata = wide_path(&plan.game_dir.join("appdata"));
                if link_dir(appdata.as_ptr(), appdata.as_ptr(), CREATE_TARGET | RECURSIVE) == 0 {
                    return Err(Error::with("Không nạp được thư mục appdata.", GetLastError()));
                }

                if let Some(id) = &plan.steam_app_id {
                    std::env::set_var("SteamAppId", id);
                }
                let exe = plan.exe.to_string_lossy().replace('/', "\\");
                let line = format!("\"{exe}\" {}", plan.args);
                let mut line = wide(std::ffi::OsStr::new(line.trim_end()));
                let mut startup: STARTUPINFOW = std::mem::zeroed();
                startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
                let mut info: PROCESS_INFORMATION = std::mem::zeroed();
                let cwd = wide_path(&plan.working_dir);
                let ok = create_process(
                    std::ptr::null(), line.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, 0,
                    std::ptr::null(), cwd.as_ptr(), &startup, &mut info,
                );
                if ok == 0 {
                    return Err(Error::with("Không mở được game.", format!("mã lỗi Windows {}", GetLastError())));
                }
                started(info.dwProcessId);
                WaitForSingleObject(info.hProcess, INFINITE);
                let mut code = 0u32;
                GetExitCodeProcess(info.hProcess, &mut code);
                CloseHandle(info.hThread);
                CloseHandle(info.hProcess);

                // The game's own launcher starts the game and closes: wait for whatever is left.
                loop {
                    let mut pids = [0u32; 256];
                    let mut count = pids.len();
                    if list(&mut count, pids.as_mut_ptr()) == 0 {
                        break;
                    }
                    let me = std::process::id();
                    let mut waited = false;
                    for &pid in pids[..count.min(pids.len())].iter().filter(|&&p| p != 0 && p != me) {
                        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
                        if handle.is_null() {
                            continue;
                        }
                        if WaitForSingleObject(handle, 1000) != WAIT_OBJECT_0 {
                            waited = true;
                        }
                        CloseHandle(handle);
                    }
                    if !waited {
                        break;
                    }
                }
                Ok(code)
            })();

            stop.store(true, Ordering::Relaxed);
            let _ = drain.join();
            disconnect();
            if let Err(e) = &result {
                let _ = writeln!(log, "{e}");
            }
            // Unloading the library while its threads wind down is not supported.
            std::mem::forget(api);
            result
        }
    }
}

#[cfg(windows)]
pub use sys::run;

#[cfg(not(windows))]
pub fn run(_plan: &LaunchPlan, _started: impl FnOnce(u32)) -> Result<u32> {
    Err(Error::new("Chỉ chạy được trên Windows."))
}

/// Where Mod Organizer keeps the library.
pub fn library(mo2_dir: &Path) -> PathBuf {
    mo2_dir.join("usvfs_x64.dll")
}
