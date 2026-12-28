//! Long work with outside programs, shown as it happens: what runs, what it says, how far it is.
use crate::error::{Error, Explain, Result};
use serde::Serialize;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    /// A program this app starts, as it would be typed.
    Command,
    /// What the program says.
    Output,
    Good,
    Bad,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Log {
        tone: Tone,
        text: String,
        /// Takes the place of the last line, as a progress meter does in a terminal.
        again: bool,
    },
    Step { title: String, done: u64, total: u64 },
}

pub struct Job<'a> {
    pub stop: &'a AtomicBool,
    send: &'a (dyn Fn(Event) + Sync),
}

/// No window flashes up for programs that write to a console.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// While this lives the PC does not fall asleep over the work. The screen may still go dark.
/// Windows remembers the wish for the thread that made it, so it ends on the same one.
pub struct Awake(std::marker::PhantomData<*const ()>);

impl Awake {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self::wish(true);
        Self(std::marker::PhantomData)
    }
    fn wish(_on: bool) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
            // SAFETY: takes flags only.
            unsafe { SetThreadExecutionState(if _on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
        }
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        Self::wish(false);
    }
}

pub struct Output {
    pub ok: bool,
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    /// The last lines of what it said on the side, without meters.
    pub said: String,
}

impl Output {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

/// A program with everything it starts itself. Git leaves the talking and the signing in to others,
/// and those would live on, holding the pipes open, if only Git were ended.
struct Family {
    child: Child,
    #[cfg(windows)]
    group: windows_sys::Win32::Foundation::HANDLE,
}
impl Family {
    fn of(child: Child) -> Self {
        #[cfg(windows)]
        // SAFETY: plain calls with a handle that `child` keeps open; a group that could not be made is null.
        let group = unsafe {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};
            let group = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if !group.is_null() {
                AssignProcessToJobObject(group, child.as_raw_handle());
            }
            group
        };
        Self { child, #[cfg(windows)] group }
    }
    fn end(&mut self) {
        #[cfg(windows)]
        // SAFETY: the group is this value's own and open until it is dropped.
        unsafe {
            if !self.group.is_null() {
                windows_sys::Win32::System::JobObjects::TerminateJobObject(self.group, 1);
            }
        }
        let _ = self.child.kill();
    }
}
/// Ends the program when the work is given up on the way, so nothing goes on unseen.
impl Drop for Family {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            self.end();
            let _ = self.child.wait();
        }
        #[cfg(windows)]
        // SAFETY: closed once, here.
        unsafe {
            if !self.group.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.group);
            }
        }
    }
}

pub type Feed<'f> = &'f mut dyn FnMut(&mut dyn Write) -> Result<()>;

impl<'a> Job<'a> {
    pub fn new(stop: &'a AtomicBool, send: &'a (dyn Fn(Event) + Sync)) -> Self {
        Self { stop, send }
    }
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.stopped() { Err(Error::new("Đã dừng.")) } else { Ok(()) }
    }
    pub fn send(&self, event: Event) {
        (self.send)(event);
    }
    pub fn log(&self, tone: Tone, text: impl Into<String>) {
        (self.send)(Event::Log { tone, text: text.into(), again: false });
    }
    pub fn say(&self, text: impl Into<String>) {
        self.log(Tone::Output, text);
    }
    pub fn step(&self, title: &str, done: u64, total: u64) {
        (self.send)(Event::Step { title: title.to_string(), done, total });
    }

    /// Runs a program, shows its messages, and gives it `feed` on its input. `shown` is the line for
    /// the log; `None` keeps small questions out of it.
    pub fn run(&self, command: &mut Command, shown: Option<&str>, mut feed: Option<Feed>) -> Result<Output> {
        self.check()?;
        if let Some(shown) = shown {
            self.log(Tone::Command, shown);
        }
        let name = command.get_program().to_string_lossy().rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        quiet(command).stdout(Stdio::piped()).stderr(Stdio::piped())
            .stdin(if feed.is_some() { Stdio::piped() } else { Stdio::null() });
        let mut family = Family::of(command.spawn().explain(format!("Không chạy được {name}."))?);
        let mut stdout = family.child.stdout.take().expect("piped");
        let mut stderr = family.child.stderr.take().expect("piped");
        let stdin = family.child.stdin.take();
        let said: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let (bytes, fed) = std::thread::scope(|scope| {
            let out = scope.spawn(move || {
                let mut bytes = Vec::new();
                let _ = stdout.read_to_end(&mut bytes);
                bytes
            });
            let said = &said;
            let err = scope.spawn(move || {
                let mut meter = false;
                read_lines(&mut stderr, |line, is_meter| {
                    if shown.is_some() {
                        (self.send)(Event::Log { tone: Tone::Output, text: line.to_string(), again: meter });
                    }
                    meter = is_meter;
                    if !is_meter {
                        let mut said = said.lock().unwrap_or_else(|e| e.into_inner());
                        said.push(line.to_string());
                        if said.len() > 30 {
                            said.remove(0);
                        }
                    }
                });
            });
            // The input is closed at the end of this block, which tells the program that was all.
            let fed = match (feed.as_mut(), stdin) {
                (Some(feed), Some(stdin)) => {
                    let mut stdin = std::io::BufWriter::with_capacity(1 << 20, stdin);
                    let fed = feed(&mut stdin);
                    if fed.is_err() {
                        family.end();
                        let _ = stdin.into_parts();
                        fed
                    } else {
                        stdin.flush().map_err(|e| Error::with(format!("{name} dừng giữa chừng."), e))
                    }
                }
                _ => Ok(()),
            };
            // Wait here, watching for the stop button, until nobody holds the pipes any more.
            while matches!(family.child.try_wait(), Ok(None)) || !out.is_finished() || !err.is_finished() {
                if self.stopped() {
                    family.end();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            (out.join().unwrap_or_default(), fed)
        });
        let status = family.child.wait().explain(format!("{name} dừng giữa chừng."))?;
        self.check()?;
        let said = said.into_inner().unwrap_or_else(|e| e.into_inner()).join("\n");
        if status.success() {
            fed?;
        } else if let Err(e) = fed {
            return Err(Error::with(e.message, format!("{} {said}", e.detail)));
        }
        Ok(Output { ok: status.success(), code: status.code(), stdout: bytes, said })
    }
}

/// Calls `each` with every line and whether it was a meter: ended by a lone carriage return.
fn read_lines(from: &mut dyn Read, mut each: impl FnMut(&str, bool)) {
    let mut buffer = [0u8; 4096];
    let mut line: Vec<u8> = Vec::new();
    let mut held = false;
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut end = |line: &mut Vec<u8>, meter: bool| {
        let text = String::from_utf8_lossy(line).trim_end().to_string();
        line.clear();
        // A meter moves many times a second; ten are plenty to look at.
        if text.trim().is_empty() || (meter && last.elapsed().as_millis() < 100) {
            return;
        }
        if meter {
            last = std::time::Instant::now();
        }
        each(&text, meter);
    };
    while let Ok(count @ 1..) = from.read(&mut buffer) {
        for &byte in &buffer[..count] {
            // Only the byte after a carriage return tells a meter from the end of a Windows line.
            if held {
                held = false;
                end(&mut line, byte != b'\n');
                if byte == b'\n' {
                    continue;
                }
            }
            match byte {
                b'\r' => held = true,
                b'\n' => end(&mut line, false),
                _ => line.push(byte),
            }
        }
    }
    end(&mut line, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The program that hangs is not the one that was started, as with Git and its sign-in window.
    #[test]
    #[cfg(windows)]
    fn stops_what_the_program_started_too() {
        let stop = AtomicBool::new(false);
        let start = std::time::Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(700));
                stop.store(true, Ordering::Relaxed);
            });
            let mut command = Command::new("cmd");
            command.args(["/c", "ping -n 20 127.0.0.1"]);
            assert!(Job::new(&stop, &|_| ()).run(&mut command, None, None).is_err());
        });
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }

    #[test]
    fn tells_meters_from_lines() {
        let mut got = Vec::new();
        read_lines(&mut "one\r\ntwo\n 10%\r 20%\rdone\n".as_bytes(), |l, m| got.push((l.to_string(), m)));
        assert_eq!(got, [("one".into(), false), ("two".into(), false), (" 10%".into(), true), ("done".into(), false)]);
    }
}
