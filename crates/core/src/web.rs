//! Fetching over the network with the `curl.exe` that Windows brings.
use crate::error::{Error, Explain, Result};
use crate::job::{quiet, Job, Tone};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AGENT: &str = "AnhEmZoneLauncher";
/// Asked when the provider's own name server hides a site.
const NAMES: &str = "https://1.1.1.1/dns-query";

fn curl() -> Command {
    let own = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/curl.exe")).filter(|p| p.is_file());
    Command::new(own.unwrap_or_else(|| "curl".into()))
}

/// Asks for a page of an API. The token goes in on the side, where no list of programs shows it.
pub fn get(url: &str, token: Option<&str>) -> Result<String> {
    let mut command = curl();
    quiet(&mut command).args(["-sSL", "--fail-with-body", "--proto", "=https", "-m", "30", "-A", AGENT, "-K", "-", "--", url])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().explain("Không chạy được curl.")?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Some(token) = token.filter(|t| t.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')) {
            let _ = writeln!(stdin, "header = \"Authorization: Bearer {token}\"");
        }
    }
    let out = child.wait_with_output().explain("curl dừng giữa chừng.")?;
    if !out.status.success() {
        return Err(Error::with("Không lấy được dữ liệu từ mạng.", String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8(out.stdout).explain("Dữ liệu tải về không đọc được.")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    Open,
    /// Only the provider's name server is in the way; another one gets there.
    OpenWithOtherNames,
    Closed,
}

/// Whether a site can be reached at all. Any answer counts, also one that asks for a person.
pub fn reach(url: &str) -> Reach {
    let answers = |extra: &[&str]| {
        let mut command = curl();
        quiet(&mut command).args(["-sS", "-m", "12", "-A", AGENT, "-o", "NUL", "-w", "%{http_code}"]).args(extra).args(["--", url]);
        command.output().is_ok_and(|o| o.stdout.len() == 3 && o.stdout != b"000")
    };
    if answers(&[]) {
        Reach::Open
    } else if answers(&["--doh-url", NAMES]) {
        Reach::OpenWithOtherNames
    } else {
        Reach::Closed
    }
}

/// Downloads to `to`, going on where an earlier try stopped.
pub fn download(url: &str, to: &Path, job: &Job) -> Result<()> {
    let mut part = to.as_os_str().to_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).explain("Không tạo được thư mục tải.")?;
    }
    let mut last = String::new();
    for attempt in 0..4 {
        job.check()?;
        let mut command = curl();
        command.args(["-L", "--fail", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-A", AGENT, "-C", "-", "-o"])
            .arg(&part).args(["--", url]);
        let out = job.run(&mut command, Some(&format!("curl -L {url}")), None)?;
        if out.ok && part.is_file() {
            return std::fs::rename(&part, to).explain("Không lưu được file vừa tải.");
        }
        last = out.said;
        // 33 and 416: the server cannot go on from the middle, so start again.
        if out.code == Some(33) || last.contains("416") {
            let _ = std::fs::remove_file(&part);
        }
        if attempt < 3 {
            job.log(Tone::Output, "Mạng ngắt, thử tải tiếp...");
            std::thread::sleep(std::time::Duration::from_secs(2 << attempt));
        }
    }
    Err(Error::with(format!("Không tải được {url}."), last))
}
