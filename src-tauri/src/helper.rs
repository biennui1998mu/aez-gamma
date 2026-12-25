//! The game runs under a second copy of this program, started with `--run <plan>`.
//!
//! The mods stay loaded as long as that copy lives, so closing or crashing the window does not
//! touch a running game. It reports in short lines on its standard output.
use aez_core::vfs::{self, LaunchPlan};
use aez_core::{Error, Result};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

fn say(line: &str) {
    // Nobody listens any more once the window is closed; that is fine.
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// Runs in the second copy.
pub fn run(plan: &Path) -> i32 {
    let result = std::fs::read(plan)
        .map_err(|e| Error::with("Không đọc được kế hoạch mở game.", e))
        .and_then(|bytes| serde_json::from_slice::<LaunchPlan>(&bytes).map_err(|e| Error::with("Không đọc được kế hoạch mở game.", e)))
        .and_then(|plan| vfs::run(&plan, |pid| say(&format!("started {pid}"))));
    match result {
        Ok(code) => {
            say(&format!("exit {code}"));
            0
        }
        Err(e) => {
            say(&format!("error {}", serde_json::to_string(&e).unwrap_or_default()));
            1
        }
    }
}

pub enum Report {
    Started,
    Closed(u32),
    Failed(Error),
}

/// Starts the second copy and passes on what it reports, from a thread of its own.
pub fn start(plan: &LaunchPlan, tell: impl Fn(Report) + Send + 'static) -> Result<()> {
    let folder = plan.log.parent().expect("the log has a folder");
    std::fs::create_dir_all(folder).map_err(|e| Error::with("Không tạo được thư mục nhật ký.", e))?;
    let file = folder.join("play-plan.json");
    let bytes = serde_json::to_vec_pretty(plan).map_err(|e| Error::with("Không ghi được kế hoạch mở game.", e))?;
    std::fs::write(&file, bytes).map_err(|e| Error::with("Không ghi được kế hoạch mở game.", e))?;
    let me = std::env::current_exe().map_err(|e| Error::with("Không mở được game.", e))?;
    let mut child: Child = Command::new(me).arg("--run").arg(&file).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| Error::with("Không mở được game.", e))?;
    let out = child.stdout.take().expect("piped");
    std::thread::spawn(move || {
        let mut ended = false;
        for line in BufReader::new(out).lines().map_while(std::result::Result::ok) {
            if line.starts_with("started ") {
                tell(Report::Started);
            } else if let Some(code) = line.strip_prefix("exit ") {
                ended = true;
                tell(Report::Closed(code.trim().parse().unwrap_or(0)));
            } else if let Some(error) = line.strip_prefix("error ") {
                ended = true;
                tell(Report::Failed(serde_json::from_str::<Told>(error).map(Into::into).unwrap_or_else(|_| Error::new("Không mở được game."))));
            }
        }
        let _ = child.wait();
        if !ended {
            tell(Report::Failed(Error::new("Phần nạp mod dừng đột ngột. Hãy thử lại; nếu vẫn vậy, kiểm tra phần mềm diệt virus có chặn app không.")));
        }
    });
    Ok(())
}

#[derive(serde::Deserialize)]
struct Told {
    message: String,
    detail: String,
}
impl From<Told> for Error {
    fn from(t: Told) -> Self {
        Error { message: t.message, detail: t.detail }
    }
}
