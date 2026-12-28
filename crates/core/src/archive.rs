//! Reading archives with 7-Zip, treating what is inside as untrusted.
use crate::error::{Error, Explain, Result};
use crate::instance::Instance;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct SevenZip(PathBuf);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: String,
    pub size: u64,
    pub folder: bool,
}

/// A path inside an archive or an installer script, made relative and safe, or `None`.
pub fn safe_path(path: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => return None,
            _ => {}
        }
        // A colon means a drive or a hidden stream. A name ending in a dot or space is another file to Windows.
        if part.contains([':', '\0']) || part.trim_end_matches(['.', ' ']).is_empty() {
            return None;
        }
        out.push(part.trim_end_matches(['.', ' ']));
    }
    let absolute = path.starts_with(['/', '\\']);
    let plain = out.components().all(|c| matches!(c, Component::Normal(_)));
    (plain && !absolute).then_some(out)
}

fn is_link(attributes: &str) -> bool {
    attributes.split_whitespace().any(|word| word.len() >= 10 && word.starts_with('l'))
        || attributes.split_whitespace().next().is_some_and(|w| w.len() < 10 && w.contains('L'))
}

fn parse_listing(text: &str) -> Result<Vec<Item>> {
    let mut items: Vec<Item> = Vec::new();
    let refuse = |why: &str, path: &str| Err(Error::with(format!("File này {why}, nên app không mở."), path));
    for line in text.lines() {
        let Some((key, value)) = line.split_once(" = ") else { continue };
        if key == "Path" {
            if safe_path(value).is_none() {
                return refuse("chứa đường dẫn trỏ ra ngoài thư mục mod", value);
            }
            items.push(Item { path: value.to_string(), size: 0, folder: false });
            continue;
        }
        let Some(item) = items.last_mut() else { continue };
        match key {
            "Size" => item.size = value.parse().unwrap_or(0),
            "Folder" => item.folder = value == "+",
            "Attributes" => {
                item.folder |= value.split_whitespace().next().is_some_and(|w| w.len() < 10 && w.contains('D'));
                if is_link(value) {
                    return refuse("chứa lối tắt trỏ đi nơi khác", &item.path);
                }
            }
            "Symbolic Link" | "Hard Link" | "Copy Link" if !value.is_empty() => {
                return refuse("chứa lối tắt trỏ đi nơi khác", &item.path);
            }
            "Encrypted" if value == "+" => return Err(Error::new("File này có mật khẩu. Hãy giải nén ra rồi kéo thư mục vào.")),
            _ => {}
        }
    }
    Ok(items)
}

impl SevenZip {
    /// A copy that is not installed yet.
    pub(crate) fn at(program: &Path) -> Self {
        Self(program.to_path_buf())
    }
    /// The copy that comes with the G.A.M.M.A. installer, else the one installed in Windows.
    pub fn find(inst: &Instance) -> Result<Self> {
        let mut places = vec![inst.installer_dir().join("resources/7zip/7z.exe")];
        for var in ["ProgramFiles", "ProgramW6432"] {
            if let Some(dir) = std::env::var_os(var) {
                places.push(Path::new(&dir).join("7-Zip/7z.exe"));
            }
        }
        places
            .into_iter()
            .find(|p| p.is_file())
            .map(Self)
            .ok_or_else(|| Error::new("Không thấy 7-Zip để giải nén. Hãy cài 7-Zip rồi thử lại."))
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.0);
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }

    /// What is in it. An archive without a single file is refused.
    pub fn list(&self, archive: &Path) -> Result<Vec<Item>> {
        let items = self.items(archive)?;
        if items.iter().all(|i| i.folder) {
            return Err(Error::new("File này trống, chỉ có thư mục mà không có file nào."));
        }
        Ok(items)
    }

    /// The same, with archives that hold nothing but folders. Some authors take a mod back that way.
    pub fn items(&self, archive: &Path) -> Result<Vec<Item>> {
        let out = self.command().args(["l", "-slt", "-ba", "-sccUTF-8", "--"]).arg(archive).output()
            .explain("Không chạy được 7-Zip.")?;
        let text = String::from_utf8_lossy(&out.stdout);
        if text.contains("Enter password") {
            return Err(Error::new("File này có mật khẩu. Hãy giải nén ra rồi kéo thư mục vào."));
        }
        let items = parse_listing(&text)?;
        if items.is_empty() {
            return Err(Error::with(
                "File này hỏng, tải chưa xong, hoặc không phải zip, 7z hay rar.",
                String::from_utf8_lossy(&out.stderr).trim(),
            ));
        }
        Ok(items)
    }

    /// Unpacks everything into `to`, a new folder, and makes sure all of it arrived.
    pub fn unpack(&self, archive: &Path, items: &[Item], to: &Path, stop: &AtomicBool, progress: &dyn Fn(u8)) -> Result<()> {
        std::fs::create_dir_all(to).explain("Không tạo được thư mục tạm.")?;
        let mut target = std::ffi::OsString::from("-o");
        target.push(to);
        let mut child = self.command()
            .args(["x", "-y", "-aoa", "-bso0", "-bse2", "-bsp1", "-sccUTF-8"])
            .arg(target).arg("--").arg(archive)
            .spawn().explain("Không chạy được 7-Zip.")?;
        // Read errors on the side: a full pipe would stop 7-Zip.
        let mut stderr = child.stderr.take().expect("piped");
        let errors = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.read_to_end(&mut text);
            String::from_utf8_lossy(&text).trim().to_string()
        });
        let mut stdout = child.stdout.take().expect("piped");
        let mut buffer = [0u8; 512];
        while let Ok(count @ 1..) = stdout.read(&mut buffer) {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::new("Đã dừng."));
            }
            let text = String::from_utf8_lossy(&buffer[..count]);
            let percent = text.rsplit_once('%').and_then(|(head, _)| {
                let digits: String = head.chars().rev().take_while(char::is_ascii_digit).collect();
                digits.chars().rev().collect::<String>().parse().ok()
            });
            if let Some(percent) = percent {
                progress(percent);
            }
        }
        let status = child.wait().explain("7-Zip dừng giữa chừng.")?;
        let errors = errors.join().unwrap_or_default();
        // 1 is a warning, such as data after the end of the archive; the check below decides.
        if !matches!(status.code(), Some(0 | 1)) {
            return Err(Error::with("Không giải nén được. File có thể tải chưa xong, hoặc ổ đĩa đầy.", errors));
        }
        let expected: HashSet<PathBuf> = items.iter().filter(|i| !i.folder)
            .filter_map(|i| safe_path(&i.path.to_lowercase())).collect();
        let mut arrived = 0;
        for entry in walkdir::WalkDir::new(to) {
            let entry = entry.explain("Không đọc được thư mục vừa giải nén.")?;
            if entry.path_is_symlink() {
                return Err(Error::new("File này chứa lối tắt trỏ đi nơi khác, nên app không mở."));
            }
            if entry.file_type().is_file() {
                arrived += 1;
                // A read-only file could not be replaced or removed later.
                if let Ok(meta) = entry.metadata() {
                    let mut permissions = meta.permissions();
                    if permissions.readonly() {
                        #[allow(clippy::permissions_set_readonly_false)]
                        permissions.set_readonly(false);
                        let _ = std::fs::set_permissions(entry.path(), permissions);
                    }
                }
            }
        }
        if arrived < expected.len() {
            return Err(Error::with("Giải nén bị thiếu file.", format!("{arrived} trên {}", expected.len())));
        }
        Ok(())
    }
}

/// Free bytes on the drive that holds `path`.
#[cfg(windows)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut())
    };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_space(_path: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_that_stay_inside_are_safe() {
        for bad in ["..\\x", "a/../../x", "C:\\x", "C:x", "/x", "\\\\server\\x", "a/b:stream", "a/. ./x", "a/.../x"] {
            assert_eq!(safe_path(bad), None, "{bad}");
        }
        assert_eq!(safe_path("a//b/./c.ltx"), Some(["a", "b", "c.ltx"].iter().collect()));
        assert_eq!(safe_path(""), Some(PathBuf::new()));
        assert_eq!(safe_path("a..b/c.").unwrap(), ["a..b", "c"].iter().collect::<PathBuf>());
    }

    #[test]
    fn refuses_links_passwords_and_escapes() {
        let item = |more: &str| parse_listing(&format!("Path = a\\x.ltx\r\nFolder = -\r\nSize = 3\r\n{more}\r\n"));
        assert_eq!(item("Attributes = A").unwrap(), [Item { path: "a\\x.ltx".into(), size: 3, folder: false }]);
        assert!(item("Attributes = A_ -rw-r--r--").is_ok());
        assert!(item("Attributes = RD").unwrap()[0].folder);
        assert!(!item("Attributes = A_ -rw-r--r--").unwrap()[0].folder);
        assert!(item("Attributes = _ lrwxrwxrwx").is_err());
        assert!(item("Attributes = AL").is_err());
        assert!(item("Symbolic Link = C:\\Windows").is_err());
        assert!(item("Symbolic Link = ").is_ok());
        assert!(item("Encrypted = +").is_err());
        assert!(parse_listing("Path = ..\\..\\x\n").is_err());
    }
}
