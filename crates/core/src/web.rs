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

/// Only encrypted connections, except to a server on this PC, which tests use.
fn only(url: &str) -> &'static str {
    if url.starts_with("http://127.0.0.1:") { "=http" } else { "=https" }
}

/// The last bytes of a large file, at most `count` of them.
pub fn end_of(url: &str, size: u64, count: u64) -> Result<Vec<u8>> {
    let mut command = curl();
    let count = count.min(size);
    quiet(&mut command).args(["-sSL", "--fail", "--proto", only(url), "--proto-redir", only(url), "-m", "60", "-A", AGENT, "-r"])
        .arg(format!("{}-", size - count)).args(["--max-filesize", &count.to_string(), "--", url]);
    let out = command.output().explain("Không chạy được curl.")?;
    if !out.status.success() || out.stdout.len() as u64 != count {
        return Err(Error::with("Không lấy được dữ liệu từ mạng.", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

/// GitHub answers an address only so often in an hour, and many homes can share one address.
fn refusal(answer: &str) -> &'static str {
    if answer.contains("rate limit") {
        "GitHub chỉ cho mỗi mạng hỏi một số lần trong một giờ, và mạng này vừa hết lượt. Chờ tối đa một giờ rồi thử lại."
    } else {
        "Không lấy được dữ liệu từ mạng."
    }
}

/// Asks for a page of an API. The token goes in on the side, where no list of programs shows it.
pub fn get(url: &str, token: Option<&str>) -> Result<String> {
    get_up_to(url, token, 64 * 1024 * 1024)
}

/// The same for a page from a stranger, which may be of any size.
pub fn get_up_to(url: &str, token: Option<&str>, most: u64) -> Result<String> {
    let mut command = curl();
    quiet(&mut command).args(["-sSL", "--max-filesize", &most.to_string(), "--fail-with-body", "--proto", only(url), "-m", "30", "-A", AGENT, "-K", "-", "--", url])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().explain("Không chạy được curl.")?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Some(token) = token.filter(|t| t.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')) {
            let _ = writeln!(stdin, "header = \"Authorization: Bearer {token}\"");
        }
    }
    let out = child.wait_with_output().explain("curl dừng giữa chừng.")?;
    if !out.status.success() {
        return Err(Error::with(refusal(&String::from_utf8_lossy(&out.stdout)), String::from_utf8_lossy(&out.stderr).trim()));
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

/// The address of a site, asked of a name server that hides nothing.
pub fn address_of(host: &str) -> Option<String> {
    let mut command = curl();
    quiet(&mut command).args(["-sS", "-m", "12", "-H", "accept: application/dns-json", "--"]).arg(format!("{NAMES}?name={host}&type=A"));
    let answer: serde_json::Value = serde_json::from_slice(&command.output().ok()?.stdout).ok()?;
    let found = answer["Answer"].as_array()?.iter().filter_map(|a| a["data"].as_str()).find(|a| a.parse::<std::net::Ipv4Addr>().is_ok())?;
    Some(found.to_string())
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
        // Without the table curl draws.
        last = out.said.lines().filter(|l| l.starts_with("curl:")).collect::<Vec<_>>().join("\n");
        // The server knows what it wants: asking again changes nothing.
        if out.code == Some(22) && ["400", "401", "403", "404", "410"].iter().any(|code| last.contains(&format!("error: {code}"))) {
            break;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_used_up_allowance_is_called_that() {
        assert!(refusal(r#"{"message":"API rate limit exceeded for 1.2.3.4."}"#).contains("một giờ"));
        assert!(!refusal(r#"{"message":"Not Found"}"#).contains("một giờ"));
    }
}
