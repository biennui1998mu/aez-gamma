//! Git as a file store: whole folders of mods go up and come down without a working copy.
use crate::error::{Error, Explain, Result};
use crate::hash;
use crate::instance::Instance;
use crate::job::{quiet, Job, Output, Tone};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct Git {
    program: PathBuf,
    /// The copy the G.A.M.M.A. installer brings asks which sign-in helper to use; this app answers.
    bundled: bool,
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Whether this Git can say which files are missing without fetching them one by one.
fn is_recent(program: &Path) -> bool {
    // By size too: the bundled one may be replaced while the app runs.
    static KNOWN: Mutex<Vec<(PathBuf, u64, bool)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let size = fs::metadata(program).map_or(0, |m| m.len());
    if let Some((.., answer)) = known.iter().find(|(p, s, _)| p == program && *s == size) {
        return *answer;
    }
    let out = quiet(Command::new(program).arg("--version")).stdin(Stdio::null()).output();
    let answer = out.is_ok_and(|o| version_of(&String::from_utf8_lossy(&o.stdout)) >= OLDEST);
    known.push((program.to_path_buf(), size, answer));
    answer
}

/// The first to know GIT_NO_LAZY_FETCH.
const OLDEST: (u32, u32) = (2, 45);

fn version_of(text: &str) -> (u32, u32) {
    let mut parts = text.trim().strip_prefix("git version ").unwrap_or_default().split('.').map(|p| p.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

impl Git {
    pub fn find(inst: &Instance) -> Result<Self> {
        let usual = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Git/cmd/git.exe")).filter(|p| p.is_file());
        let own = inst.installer_dir().join("resources/cmd/git.exe");
        let all: Vec<Self> = on_path("git.exe").into_iter().chain(usual).map(|program| Self { program, bundled: false })
            .chain(own.is_file().then_some(Self { program: own, bundled: true })).collect();
        // An older one still does for an installation whose clones are whole.
        if let Some(git) = all.iter().find(|g| g.is_recent()).or(all.first()) {
            return Ok(git.clone());
        }
        Err(Error::new("Không thấy Git. Hãy mở GAMMA Launcher một lần để nó tải Git về, hoặc cài Git for Windows."))
    }

    /// An installation from nothing needs this.
    pub fn is_recent(&self) -> bool {
        is_recent(&self.program)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command.args(["-c", "safe.directory=*", "-c", "core.quotepath=false", "-c", "core.longpaths=true"]);
        // The app's store is a bare one, opened on purpose; Git may have been told to ignore those.
        command.args(["-c", "safe.bareRepository=all"]);
        command.args(["-c", "pack.window=0", "-c", "pack.useSparse=false", "-c", "core.compression=1", "-c", "gc.auto=0", "-c", "maintenance.auto=false"]);
        if self.bundled {
            command.args(["-c", "credential.helper=", "-c", "credential.helper=manager"]);
        }
        command.args(args).env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never");
        // A repository this app was started from must not get in between.
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES"] {
            command.env_remove(name);
        }
        command
    }

    /// The name and token for GitHub from Git's own sign-in store. With `ask` a browser may open.
    fn stored(&self, ask: bool, job: &Job) -> Result<Option<(String, String)>> {
        let mut command = self.command(&["credential", "fill"]);
        if ask {
            command.env_remove("GCM_INTERACTIVE");
        }
        let mut feed = |to: &mut dyn Write| to.write_all(b"protocol=https\nhost=github.com\n\n").explain("Git dừng giữa chừng.");
        // Runs like the long work, so the stop button also ends a sign-in nobody finishes.
        let out = job.run(&mut command, None, Some(&mut feed));
        job.check()?;
        let Some(out) = out.ok().filter(|o| o.ok) else { return Ok(None) };
        let text = out.text();
        let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).map(str::to_string);
        Ok(value("username").zip(value("password")))
    }

    /// Tells the sign-in store that a sign-in works (`approve`) or no longer does (`reject`).
    fn tell(&self, verdict: &str, name: &str, token: &str) {
        let mut command = self.command(&["credential", verdict]);
        quiet(&mut command).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Ok(mut child) = command.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = write!(stdin, "protocol=https\nhost=github.com\nusername={name}\npassword={token}\n\n");
            }
            let _ = child.wait();
        }
    }
}

/// Who pushes. Never holds the mail address of the account.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Person {
    pub login: String,
    #[serde(skip)]
    mail: String,
}

/// Somebody the owner of the repository let in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Writer {
    pub name: String,
    /// Invited, but has not said yes yet.
    pub waiting: bool,
}

/// What GitHub says about the signed-in account and this repository.
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    /// `None` when that cannot be asked.
    pub may_push: Option<bool>,
    /// An invitation waits for this account.
    pub invited: bool,
    /// GitHub tells only those who may push themselves.
    pub writers: Option<Vec<Writer>>,
}

/// The accounts in a list of collaborators that may push.
fn writers(list: &serde_json::Value) -> Option<Vec<Writer>> {
    let fine = |who: &&serde_json::Value| who["permissions"]["push"] == true;
    Some(list.as_array()?.iter().filter(fine).filter_map(|w| Some(Writer { name: w["login"].as_str()?.into(), waiting: false })).collect())
}

/// The invitations in a list that still count and let somebody push.
fn invitations(list: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    let fine = |i: &&serde_json::Value| i["expired"] != true && ["write", "maintain", "admin"].iter().any(|p| i["permissions"] == *p);
    list.as_array().into_iter().flatten().filter(fine)
}

/// `owner/name` of an address on GitHub.
pub fn github_name(address: &str) -> Option<&str> {
    let rest = address.trim().strip_prefix("https://github.com/").unwrap_or(address.trim());
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let fine = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let (owner, name) = rest.split_once('/')?;
    (fine(owner) && fine(name)).then_some(rest)
}

pub struct Repo {
    git: Git,
    dir: PathBuf,
    /// Where `fetch` and `push` go.
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFile {
    pub path: String,
    pub sha: String,
}

const MAIN: &str = "refs/heads/main";
const SEEN: &str = "refs/aez/main";

impl Repo {
    /// Opens the store kept under `dir`, making it when it is not there yet.
    pub fn open(git: Git, dir: &Path, address: &str) -> Result<Self> {
        let address = match github_name(address) {
            Some(name) => format!("https://github.com/{name}.git"),
            None => address.to_string(),
        };
        let repo = Self { git, dir: dir.to_path_buf(), address };
        if !dir.join("HEAD").is_file() {
            fs::create_dir_all(dir).explain("Không tạo được thư mục .aez.")?;
            repo.ask(&["init", "-q", "--bare", "."])?;
        }
        for (name, value) in [
            ("remote.origin.url", repo.address.as_str()), ("remote.origin.promisor", "true"),
            ("remote.origin.partialclonefilter", "blob:none"), ("core.repositoryformatversion", "1"),
            ("extensions.partialclone", "origin"),
        ] {
            if repo.ask(&["config", "--get", name]).ok().as_deref().map(str::trim) != Some(value) {
                repo.ask(&["config", name, value])?;
            }
        }
        // What was cut off last time is only taking room.
        for left in ["aez-up", "aez-down"] {
            let _ = fs::remove_dir_all(dir.join(left));
        }
        Ok(repo)
    }

    /// Opens a clone another program keeps, which is only read and fetched into.
    pub fn of_others(git: Git, dir: &Path) -> Self {
        Self { git, dir: dir.to_path_buf(), address: "origin".into() }
    }

    /// Begins a clone in `dir` that knows every name and fetches the files later, a few at a time.
    /// One that is there already stays as it is.
    pub fn start(git: Git, dir: &Path, address: &str) -> Result<Self> {
        let repo = Self::of_others(git, dir);
        // Left by a Git that was cut off. Nobody else works in here while this app installs.
        for lock in ["shallow.lock", "config.lock", "HEAD.lock", "packed-refs.lock", "refs/aez/new.lock", "refs/heads/main.lock"] {
            let _ = fs::remove_file(dir.join(".git").join(lock));
        }
        // Written last, so a start that was cut off begins again.
        if repo.is_started() {
            return Ok(repo);
        }
        let _ = fs::remove_dir_all(dir.join(".git"));
        fs::create_dir_all(dir).explain("Không tạo được thư mục cho kho của GAMMA.")?;
        repo.ask(&["init", "-q", "-b", "main"])?;
        for (name, value) in [
            ("core.repositoryformatversion", "1"), ("extensions.partialclone", "origin"), ("remote.origin.promisor", "true"),
            ("remote.origin.partialclonefilter", "blob:none"), ("remote.origin.url", address),
        ] {
            repo.ask(&["config", name, value])?;
        }
        Ok(repo)
    }

    fn is_started(&self) -> bool {
        self.dir.join(".git").is_dir() && self.ask(&["config", "--local", "--get", "remote.origin.url"]).is_ok()
    }

    /// The newest `main` under a name of this app's own, without its past where nothing is here yet.
    pub fn fetch_newest(&self, name: &str, shown: &str, job: &Job) -> Result<String> {
        let spec = format!("+{MAIN}:{name}");
        let head = || self.ask(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]);
        if head().is_ok() {
            self.fetch_into(&spec, shown, job)?;
        } else {
            let args = ["fetch", "--progress", "--no-tags", "--depth=1", "--no-write-fetch-head", "--filter=blob:none", "origin", &spec];
            let out = job.run(&mut self.command(&args), Some(&format!("git fetch --depth=1 origin main  # {shown}")), None)?;
            if !out.ok {
                return Err(self.fetch_failed(&out));
            }
            self.ask(&["update-ref", MAIN, name])?;
        }
        Ok(self.ask(&["rev-parse", name])?.trim().to_string())
    }

    /// Which of these files are not here yet.
    fn missing(&self, wanted: &[String], job: &Job) -> Result<Vec<String>> {
        let mut command = self.command(&["cat-file", "--batch-check"]);
        command.env("GIT_NO_LAZY_FETCH", "1");
        let mut feed = |to: &mut dyn Write| to.write_all((wanted.join("\n") + "\n").as_bytes()).explain("Git dừng giữa chừng.");
        let out = job.run(&mut command, None, Some(&mut feed))?;
        if !out.ok {
            return Err(Error::with("Git báo lỗi.", out.said));
        }
        Ok(out.text().lines().filter_map(|l| l.strip_suffix(" missing")).map(str::to_string).collect())
    }

    /// Fetches the files of a commit that are not here yet, a part at a time: what has arrived stays
    /// when this is stopped. A clone that was made whole has them all.
    pub fn bring(&self, title: &str, wanted: &[String], job: &Job) -> Result<()> {
        const PART: usize = 250;
        if wanted.is_empty() {
            return Ok(());
        }
        let missing = self.missing(wanted, job)?;
        let have = wanted.len() - missing.len();
        for (i, part) in missing.chunks(PART).enumerate() {
            job.step(title, (have + i * PART) as u64, wanted.len() as u64);
            let shown = format!("git fetch origin ({} file, phần {}/{})", part.len(), i + 1, missing.len().div_ceil(PART));
            self.patiently(job, || self.fetch_blobs(part, None, job, Some(&shown)))?;
        }
        // Halves of parts that were cut off only take room.
        for entry in fs::read_dir(self.dir.join(".git/objects/pack")).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("tmp_") {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }

    /// A network that drops for a moment is no reason to give up.
    fn patiently(&self, job: &Job, step: impl Fn() -> Result<()>) -> Result<()> {
        let mut attempt = 0;
        loop {
            match step() {
                Err(e) if attempt < 2 => {
                    job.check()?;
                    job.log(Tone::Bad, format!("{} Thử lại.", e.message));
                    std::thread::sleep(std::time::Duration::from_secs(3 << attempt));
                    attempt += 1;
                }
                other => return other,
            }
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = self.git.command(args);
        command.current_dir(&self.dir);
        command
    }

    /// A small question; the answer as text.
    pub fn ask(&self, args: &[&str]) -> Result<String> {
        let out = quiet(&mut self.command(args)).stdin(Stdio::null()).output().explain("Không chạy được Git.")?;
        if !out.status.success() {
            return Err(Error::with("Git báo lỗi.", format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())));
        }
        String::from_utf8(out.stdout).explain("Git trả lời không đọc được.")
    }

    fn fetch_failed(&self, out: &Output) -> Error {
        let said = out.said.to_lowercase();
        let message = if said.contains("could not read username") || said.contains("authentication failed") || said.contains("not found") || said.contains("access denied") {
            "GitHub không cho mở repo này. Repo có thể đang để riêng tư: hãy đăng nhập, và nhờ chủ repo mời tài khoản của bạn."
        } else if said.contains("could not resolve") || said.contains("failed to connect") || said.contains("timed out") || said.contains("connection") {
            "Không vào được GitHub. Kiểm tra mạng rồi làm lại."
        } else {
            "Không lấy được dữ liệu từ GitHub."
        };
        Error::with(message, &out.said)
    }

    /// Learns the newest state of `main`: names and fingerprints of all files, but not the files.
    /// `None` while nothing was ever put there.
    pub fn look(&self, job: &Job) -> Result<Option<String>> {
        let refs = job.run(&mut self.command(&["ls-remote", &self.address, MAIN]), None, None)?;
        if !refs.ok {
            return Err(self.fetch_failed(&refs));
        }
        let Some(tip) = refs.text().split_whitespace().next().map(str::to_string) else { return Ok(None) };
        if self.tip().as_deref() == Some(&tip) {
            return Ok(Some(tip));
        }
        let into = format!("+{MAIN}:{SEEN}");
        let args = ["fetch", "--progress", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head", "origin", &into];
        let out = job.run(&mut self.command(&args), Some("git fetch origin main"), None)?;
        if !out.ok {
            return Err(self.fetch_failed(&out));
        }
        self.tip().map(Some).ok_or_else(|| Error::new("Không lấy được dữ liệu từ GitHub."))
    }

    /// Brings a clone's history up to date under a name of this app's own.
    pub fn fetch_into(&self, spec: &str, shown: &str, job: &Job) -> Result<()> {
        let args = ["fetch", "--progress", "--no-tags", "--no-write-fetch-head", "origin", spec];
        let out = job.run(&mut self.command(&args), Some(&format!("git fetch origin main  # {shown}")), None)?;
        if out.ok { Ok(()) } else { Err(self.fetch_failed(&out)) }
    }

    /// The newest state seen, without asking the network.
    pub fn tip(&self) -> Option<String> {
        self.ask(&["rev-parse", "-q", "--verify", SEEN]).ok().map(|t| t.trim().to_string()).filter(|t| t.len() == 40)
    }

    pub fn files(&self, commit: &str, below: &str) -> Result<Vec<TreeFile>> {
        let mut args = vec!["ls-tree", "-r", "-z", commit];
        if !below.is_empty() {
            args.extend(["--", below]);
        }
        let text = self.ask(&args)?;
        Ok(text.split('\0').filter_map(|line| {
            let (about, path) = line.split_once('\t')?;
            let mut about = about.split(' ');
            let (mode, kind, sha) = (about.next()?, about.next()?, about.next()?);
            // Links and other repositories are not files of a mod.
            (kind == "blob" && mode.starts_with("100")).then(|| TreeFile { path: path.to_string(), sha: sha.to_string() })
        }).collect())
    }

    pub fn folders(&self, commit: &str, below: &str) -> Result<Vec<String>> {
        let text = self.ask(&["ls-tree", "-z", "-d", "--name-only", commit, "--", below])?;
        Ok(text.split('\0').filter(|n| !n.is_empty()).map(|n| n.trim_end_matches('/').rsplit('/').next().unwrap_or(n).to_string()).collect())
    }

    /// Gives every wanted blob to `take`, reading them from the store at `objects` or the usual one.
    fn read_blobs(&self, wanted: &[String], objects: Option<&Path>, mut take: impl FnMut(&str, &mut dyn Read, u64) -> Result<()>) -> Result<()> {
        let mut command = self.command(&["cat-file", "--batch"]);
        if let Some(objects) = objects {
            command.env("GIT_OBJECT_DIRECTORY", objects).env("GIT_ALTERNATE_OBJECT_DIRECTORIES", self.dir.join("objects"));
        }
        // Whatever is missing must not be fetched one by one.
        command.env("GIT_NO_LAZY_FETCH", "1");
        let mut child = quiet(&mut command).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().explain("Không chạy được Git.")?;
        let mut stdin = child.stdin.take().expect("piped");
        let mut stdout = BufReader::with_capacity(1 << 20, child.stdout.take().expect("piped"));
        let asked: Vec<String> = wanted.to_vec();
        let asking = std::thread::spawn(move || {
            for sha in asked {
                if stdin.write_all(format!("{sha}\n").as_bytes()).is_err() {
                    break;
                }
            }
        });
        let result = (|| {
            for sha in wanted {
                let mut head = String::new();
                stdout.read_line(&mut head).explain("Git dừng giữa chừng.")?;
                let size: u64 = head.trim().strip_prefix(&format!("{sha} blob "))
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| Error::with("Thiếu file trong dữ liệu vừa tải.", head.trim()))?;
                let mut content = (&mut stdout).take(size);
                take(sha, &mut content, size)?;
                std::io::copy(&mut content, &mut std::io::sink()).explain("Git dừng giữa chừng.")?;
                stdout.read_exact(&mut [0u8; 1]).explain("Git dừng giữa chừng.")?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = child.kill();
        }
        drop(stdout);
        let _ = child.wait();
        let _ = asking.join();
        result
    }

    /// The content of blobs that are already here.
    pub fn read(&self, wanted: &[String]) -> Result<HashMap<String, Vec<u8>>> {
        let mut found = HashMap::new();
        self.read_blobs(wanted, None, |sha, from, size| {
            let mut bytes = Vec::with_capacity(size as usize);
            from.read_to_end(&mut bytes).explain("Git dừng giữa chừng.")?;
            found.insert(sha.to_string(), bytes);
            Ok(())
        })?;
        Ok(found)
    }

    /// Writes blobs that are already here to `dir`, one file named after each fingerprint,
    /// with the line ends Git for Windows would give them.
    pub fn write_out(&self, wanted: &[String], dir: &Path, job: &Job) -> Result<()> {
        fs::create_dir_all(dir).explain("Không tạo được thư mục tạm.")?;
        self.read_blobs(wanted, None, |sha, from, size| {
            job.check()?;
            let mut bytes = Vec::with_capacity(size as usize);
            from.read_to_end(&mut bytes).explain("Git dừng giữa chừng.")?;
            if bytes.len() as u64 != size {
                return Err(Error::new("Git dừng giữa chừng."));
            }
            let bytes = hash::for_windows(&bytes).unwrap_or(bytes);
            let part = dir.join(format!("{sha}.part"));
            fs::write(&part, bytes).explain("Không ghi được file tạm. Ổ đĩa có thể đã đầy.")?;
            crate::journal::rename_patiently(&part, &dir.join(sha)).explain("Không ghi được file tạm.")
        })
    }

    fn write_from(&self, wanted: &[String], objects: Option<&Path>, dir: &Path, job: &Job) -> Result<()> {
        fs::create_dir_all(dir).explain("Không tạo được thư mục tạm.")?;
        self.read_blobs(wanted, objects, |sha, from, size| {
            job.check()?;
            let part = dir.join(format!("{sha}.part"));
            let mut file = fs::File::create(&part).explain("Không ghi được file tạm. Ổ đĩa có thể đã đầy.")?;
            let wrote = std::io::copy(from, &mut file).explain("Không ghi được file tạm. Ổ đĩa có thể đã đầy.")?;
            drop(file);
            if wrote != size {
                return Err(Error::new("Git dừng giữa chừng."));
            }
            crate::journal::rename_patiently(&part, &dir.join(sha)).explain("Không ghi được file tạm.")
        })
    }

    /// Fetches a few small blobs into the store, for reading straight away.
    pub fn fetch_small(&self, wanted: &[String], job: &Job) -> Result<()> {
        if wanted.is_empty() {
            return Ok(());
        }
        self.fetch_blobs(wanted, None, job, None)
    }

    fn fetch_blobs(&self, wanted: &[String], objects: Option<&Path>, job: &Job, shown: Option<&str>) -> Result<()> {
        let args = ["-c", "fetch.negotiationAlgorithm=noop", "fetch", "--progress", "--no-tags", "--no-write-fetch-head", "--filter=blob:none", "--stdin", "origin"];
        let mut command = self.command(&args);
        if let Some(objects) = objects {
            command.env("GIT_OBJECT_DIRECTORY", objects).env("GIT_ALTERNATE_OBJECT_DIRECTORIES", self.dir.join("objects"));
        }
        let mut feed = |to: &mut dyn Write| {
            to.write_all((wanted.join("\n") + "\n").as_bytes()).explain("Git dừng giữa chừng.")
        };
        let out = job.run(&mut command, shown, Some(&mut feed))?;
        if out.ok { Ok(()) } else { Err(self.fetch_failed(&out)) }
    }

    /// Downloads blobs to `dir`, one file named after each fingerprint. What is there already from an
    /// earlier try stays. `wanted` comes with sizes.
    pub fn download(&self, title: &str, wanted: &[(String, u64)], dir: &Path, batch: u64, job: &Job) -> Result<()> {
        fs::create_dir_all(dir).explain("Không tạo được thư mục tạm.")?;
        let total: u64 = wanted.iter().map(|(_, size)| size).sum();
        let missing: Vec<&(String, u64)> = wanted.iter().filter(|(sha, _)| !dir.join(sha).is_file()).collect();
        let mut done = total - missing.iter().map(|(_, size)| size).sum::<u64>();
        job.step(title, done, total);
        let batches = split(&missing, batch, |(_, size)| *size);
        let count = batches.len();
        for (i, group) in batches.into_iter().enumerate() {
            let shas: Vec<String> = group.iter().map(|(sha, _)| sha.clone()).collect();
            let size: u64 = group.iter().map(|(_, size)| size).sum();
            let objects = self.dir.join("aez-down");
            let _ = fs::remove_dir_all(&objects);
            fs::create_dir_all(&objects).explain("Không tạo được thư mục tạm.")?;
            let shown = format!("git fetch origin ({} file, phần {}/{count})", shas.len(), i + 1);
            self.patiently(job, || self.fetch_blobs(&shas, Some(&objects), job, Some(&shown)))?;
            self.write_from(&shas, Some(&objects), dir, job)?;
            let _ = fs::remove_dir_all(&objects);
            done += size;
            job.step(title, done, total);
        }
        Ok(())
    }

    // -------------------------------------------------------------- putting up

    /// Signs in to GitHub through Git's own helper and says who that is.
    pub fn person(&self, ask: bool, job: &Job) -> Result<Person> {
        if github_name(&self.address).is_none() {
            // A shared folder or another server: there is no account to ask, so go by the name in Windows.
            let name = std::env::var("USERNAME").unwrap_or_default();
            let login: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
            let login = if login.trim_matches('-').is_empty() { "nguoi-choi".into() } else { login };
            return Ok(Person { mail: format!("{login}@localhost"), login });
        }
        let none = || Error::new("Chưa đăng nhập GitHub.");
        let user = |token: &str| crate::web::get("https://api.github.com/user", Some(token));
        let (mut name, mut token) = self.git.stored(ask, job)?.ok_or_else(none)?;
        let mut about = user(&token);
        if ask && about.as_ref().is_err_and(|e| e.detail.contains("error: 401")) {
            // The store would hand out the same dead sign-in for ever.
            self.git.tell("reject", &name, &token);
            (name, token) = self.git.stored(true, job)?.ok_or_else(none)?;
            about = user(&token);
        }
        let about = about.map_err(|e| {
            if e.detail.contains("error: 401") { Error::with("Đăng nhập GitHub đã hết hạn. Hãy đăng nhập lại.", e.detail) } else { e }
        })?;
        let about: serde_json::Value = serde_json::from_str(&about).explain("GitHub trả lời không đọc được.")?;
        let login = about["login"].as_str().unwrap_or_default().to_string();
        let fine = !login.is_empty() && login.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        let (true, Some(id)) = (fine, about["id"].as_u64()) else { return Err(Error::new("GitHub trả lời không đọc được.")) };
        if ask {
            self.git.tell("approve", &name, &token);
        }
        Ok(Person { mail: format!("{id}+{login}@users.noreply.github.com"), login })
    }

    /// Whether the signed-in account may write here. `None` when that cannot be asked.
    pub fn may_push(&self, job: &Job) -> Option<bool> {
        let name = github_name(&self.address)?;
        let (_, token) = self.git.stored(false, job).ok()??;
        let about: serde_json::Value = serde_json::from_str(&crate::web::get(&format!("https://api.github.com/repos/{name}"), Some(&token)).ok()?).ok()?;
        about["permissions"]["push"].as_bool()
    }

    /// Who may put lists up, as far as the signed-in account may know.
    pub fn access(&self, job: &Job) -> Access {
        let mut access = Access::default();
        let Some(name) = github_name(&self.address) else { return access };
        let Ok(Some((_, token))) = self.git.stored(false, job) else { return access };
        let ask = |path: &str| -> Option<serde_json::Value> {
            serde_json::from_str(&crate::web::get(&format!("https://api.github.com/{path}"), Some(&token)).ok()?).ok()
        };
        let Some(about) = ask(&format!("repos/{name}")) else { return access };
        access.may_push = about["permissions"]["push"].as_bool();
        if access.may_push == Some(false) {
            let mine = ask("user/repository_invitations?per_page=100").unwrap_or_default();
            access.invited = invitations(&mine).any(|i| i["repository"]["full_name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)));
        } else if access.may_push == Some(true) {
            access.writers = ask(&format!("repos/{name}/collaborators?per_page=100")).as_ref().and_then(writers);
            if let (Some(all), true) = (&mut access.writers, about["permissions"]["admin"] == true) {
                let sent = ask(&format!("repos/{name}/invitations?per_page=100")).unwrap_or_default();
                all.extend(invitations(&sent).filter_map(|i| Some(Writer { name: i["invitee"]["login"].as_str()?.into(), waiting: true })));
            }
        }
        access
    }

    /// Starts a change on top of the newest state.
    pub fn change<'r>(&'r self, person: &Person) -> Result<Change<'r>> {
        let objects = self.dir.join("aez-up");
        let _ = fs::remove_dir_all(&objects);
        fs::create_dir_all(objects.join("pack")).explain("Không tạo được thư mục tạm.")?;
        Ok(Change { repo: self, person: person.clone(), objects })
    }
}

/// Splits so that no part is larger than `limit`, one oversized item excepted.
pub fn split<T: Copy>(items: &[T], limit: u64, size: impl Fn(T) -> u64) -> Vec<Vec<T>> {
    let mut parts: Vec<Vec<T>> = Vec::new();
    let mut room = 0;
    for &item in items {
        let need = size(item);
        // Many small files cost time each, so their number is limited too.
        if parts.last().is_none_or(|p| need > room || p.len() >= 8000) {
            parts.push(Vec::new());
            room = limit;
        }
        room = room.saturating_sub(need);
        parts.last_mut().expect("just made").push(item);
    }
    parts
}

pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

/// Objects on their way up. They live in a folder of their own that goes away afterwards.
pub struct Change<'r> {
    repo: &'r Repo,
    person: Person,
    objects: PathBuf,
}

impl Drop for Change<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.objects);
    }
}

impl Change<'_> {
    fn command(&self, args: &[&str]) -> Command {
        let mut command = self.repo.command(args);
        command.env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", self.repo.dir.join("objects"))
            .env("GIT_INDEX_FILE", self.objects.join("index"));
        for who in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{who}_NAME"), &self.person.login).env(format!("GIT_{who}_EMAIL"), &self.person.mail);
        }
        command
    }

    fn must(&self, job: &Job, args: &[&str], feed: Option<crate::job::Feed>) -> Result<String> {
        let out = job.run(&mut self.command(args), None, feed)?;
        if !out.ok {
            return Err(Error::with("Git báo lỗi.", format!("git {}: {}", args.join(" "), out.said)));
        }
        Ok(out.text().trim().to_string())
    }

    /// Takes files into the store. Their fingerprints must still be the ones given.
    pub fn add(&self, files: &[(String, Source)], job: &Job, mut progress: impl FnMut(u64)) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let mut feed = |to: &mut dyn Write| -> Result<()> {
            for (sha, source) in files {
                job.check()?;
                let read;
                let bytes = match source {
                    Source::Bytes(bytes) => bytes,
                    Source::File(path) => {
                        read = fs::read(path).explain(format!("Không đọc được {}.", path.display()))?;
                        &read
                    }
                };
                if hash::of_bytes(bytes) != *sha {
                    return Err(Error::new("Có mod vừa thay đổi trong lúc đẩy lên. Hãy bấm đồng bộ lại."));
                }
                let sent = write!(to, "blob\ndata {}\n", bytes.len()).and_then(|()| to.write_all(bytes)).and_then(|()| to.write_all(b"\n"));
                sent.explain("Git dừng giữa chừng.")?;
                progress(bytes.len() as u64);
            }
            Ok(())
        };
        self.must(job, &["-c", "fastimport.unpackLimit=0", "fast-import", "--quiet", "--depth=0"], Some(&mut feed)).map(|_| ())
    }

    /// Makes a commit on `parent`: everything below the folders in `drop` goes, the files in `put` come.
    pub fn commit(&self, parent: Option<&str>, drop: &[String], put: &[TreeFile], message: &str, job: &Job) -> Result<String> {
        match parent {
            Some(parent) => self.must(job, &["read-tree", parent], None)?,
            None => self.must(job, &["read-tree", "--empty"], None)?,
        };
        let mut lines: Vec<u8> = Vec::new();
        if let Some(parent) = parent {
            for folder in drop {
                for file in self.repo.files(parent, folder)? {
                    lines.extend(format!("0 {}\t{}\0", "0".repeat(40), file.path).bytes());
                }
            }
        }
        for file in put {
            lines.extend(format!("100644 {}\t{}\0", file.sha, file.path).bytes());
        }
        let mut feed = |to: &mut dyn Write| to.write_all(&lines).explain("Git dừng giữa chừng.");
        self.must(job, &["update-index", "-z", "--index-info"], Some(&mut feed))?;
        // The rest of the tree stays on the server, so its files are not looked for here.
        let tree = self.must(job, &["write-tree", "--missing-ok"], None)?;
        let mut args = vec!["commit-tree", &tree, "-m", message];
        if let Some(parent) = parent {
            args.extend(["-p", parent]);
        }
        self.must(job, &args, None)
    }

    /// Sends a commit to `main`. `false` when somebody else was faster.
    pub fn push(&self, commit: &str, job: &Job) -> Result<bool> {
        let to = format!("{commit}:{MAIN}");
        let out = job.run(&mut self.command(&["push", "--progress", &self.repo.address, &to]), Some("git push origin main"), None)?;
        if out.ok {
            return Ok(true);
        }
        let said = out.said.to_lowercase();
        if said.contains("fetch first") || said.contains("non-fast-forward") || said.contains("cannot lock ref") {
            return Ok(false);
        }
        let message = if said.contains("403") || said.contains("permission") || said.contains("not found") || said.contains("could not read username") {
            "GitHub không cho tài khoản này đẩy lên. Hãy nhờ chủ repo mời tài khoản của bạn làm cộng tác viên."
        } else {
            "Không đẩy lên GitHub được."
        };
        Err(Error::with(message, out.said))
    }
}

/// Fingerprints that need not be sent because the server has them.
pub fn known(files: &[TreeFile]) -> HashSet<&str> {
    files.iter().map(|f| f.sha.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses() {
        assert_eq!(github_name("biennui1998mu/gamma-mods"), Some("biennui1998mu/gamma-mods"));
        assert_eq!(github_name("https://github.com/a/b.git"), Some("a/b"));
        for other in ["G:\\share", "a/b/c", "https://example.com/a/b", "../x", "a", "a/b?x"] {
            assert_eq!(github_name(other), None, "{other}");
        }
    }

    #[test]
    fn reads_who_may_push() {
        let list = serde_json::json!([
            { "login": "chu-repo", "permissions": { "admin": true, "push": true, "pull": true } },
            { "login": "Ban-1", "permissions": { "push": true, "pull": true } },
            { "login": "chi-xem", "permissions": { "push": false, "pull": true } },
        ]);
        let names: Vec<_> = writers(&list).unwrap().into_iter().map(|w| w.name).collect();
        assert_eq!(names, ["chu-repo", "Ban-1"]);
        assert_eq!(writers(&serde_json::json!({ "message": "Must have push access" })), None);

        let list = serde_json::json!([
            { "permissions": "write", "expired": false, "invitee": { "login": "moi" } },
            { "permissions": "write", "expired": true, "invitee": { "login": "qua-han" } },
            { "permissions": "read", "expired": false, "invitee": { "login": "chi-xem" } },
        ]);
        let names: Vec<_> = invitations(&list).map(|i| i["invitee"]["login"].as_str().unwrap()).collect();
        assert_eq!(names, ["moi"]);
        assert_eq!(invitations(&serde_json::json!({ "message": "Not Found" })).count(), 0);
    }

    #[test]
    fn splits_by_size() {
        assert_eq!(split(&[5u64, 5, 5, 20, 1], 10, |n| n), vec![vec![5, 5], vec![5], vec![20], vec![1]]);
        assert!(split::<u64>(&[], 10, |n| n).is_empty());
    }
}
