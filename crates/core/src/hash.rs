//! Fingerprints of files, the same ones Git uses, remembered between runs.
use crate::error::{Error, Explain, Result};
use crate::job::Job;
use rayon::prelude::*;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The name Git gives to a file with this content.
pub fn of_bytes(bytes: &[u8]) -> String {
    let mut sha = Sha1::new();
    sha.update(format!("blob {}\0", bytes.len()));
    sha.update(bytes);
    hex(&sha.finalize())
}

pub fn of_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).explain(format!("Không đọc được {}.", path.display()))?;
    let size = file.metadata().explain("Không đọc được file.")?.len();
    let mut sha = Sha1::new();
    sha.update(format!("blob {size}\0"));
    let mut buffer = vec![0u8; 1 << 18];
    let mut read = 0;
    loop {
        match file.read(&mut buffer).explain(format!("Không đọc được {}.", path.display()))? {
            0 => break,
            count => {
                read += count as u64;
                sha.update(&buffer[..count]);
            }
        }
    }
    if read != size {
        return Err(Error::with("Có file đang được ghi dở. Hãy làm lại sau.", path.display()));
    }
    Ok(hex(&sha.finalize()))
}

/// What Git for Windows makes of a file when it checks it out, by its own rule (`core.autocrlf`).
/// The G.A.M.M.A. Launcher installs such files, and co-op compares configs byte by byte.
/// `None`: the file stays as it is.
pub fn for_windows(bytes: &[u8]) -> Option<Vec<u8>> {
    let (mut lines, mut printable, mut other) = (0, 0usize, 0usize);
    for (i, byte) in bytes.iter().enumerate() {
        match byte {
            // Windows or old Mac line ends, or no text at all.
            b'\r' | 0 => return None,
            b'\n' => lines += 1,
            0x1a if i + 1 == bytes.len() => {}
            8 | b'\t' | 0x1b | 0x0c | 32..=126 | 128.. => printable += 1,
            _ => other += 1,
        }
    }
    if lines == 0 || printable >> 7 < other {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() + lines);
    for byte in bytes {
        if *byte == b'\n' {
            out.push(b'\r');
        }
        out.push(*byte);
    }
    Some(out)
}

/// Whether these bytes are what `for_windows` makes of the file with this fingerprint.
pub fn is_for_windows(bytes: &[u8], sha: &str) -> bool {
    if of_bytes(bytes) == sha {
        return for_windows(bytes).is_none();
    }
    let plain = without_cr(bytes);
    of_bytes(&plain) == sha && for_windows(&plain).is_some_and(|b| b == bytes)
}

/// Text files come with Windows or Unix line ends depending on who unpacked them.
pub fn without_cr(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(b);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct Wanted {
    pub path: PathBuf,
    pub size: u64,
    time: u64,
}

impl Wanted {
    pub fn new(path: PathBuf) -> Option<Self> {
        let meta = fs::metadata(&path).ok()?;
        let time = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_micros() as u64;
        Some(Self { size: meta.len(), time, path })
    }
    /// Path, size and time in one line, to notice a change without reading the file.
    pub fn print(&self) -> String {
        format!("{} {} {}\n", self.size, self.time, key(&self.path))
    }
    pub fn seconds(&self) -> u64 {
        self.time / 1_000_000
    }
}

/// Reading 14 GB takes minutes, so a file with the same size and time is not read again.
#[derive(Default)]
pub struct Cache {
    file: PathBuf,
    known: HashMap<String, (u64, u64, String)>,
}

fn key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

impl Cache {
    pub fn open(file: PathBuf) -> Self {
        let text = fs::read_to_string(&file).unwrap_or_default();
        let known = text.lines().filter_map(|line| {
            let mut parts = line.splitn(4, ' ');
            let (sha, size, time, path) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            (sha.len() == 40).then_some((path.to_string(), (size.parse().ok()?, time.parse().ok()?, sha.to_string())))
        });
        Self { known: known.collect(), file }
    }

    pub fn save(&self) {
        let mut lines: Vec<String> = self.known.iter().map(|(p, (size, time, sha))| format!("{sha} {size} {time} {p}\n")).collect();
        lines.sort_unstable();
        // Losing the cache costs time, nothing else.
        if let Some(dir) = self.file.parent() {
            let _ = fs::create_dir_all(dir);
            let _ = crate::journal::write_whole(&self.file, lines.concat().as_bytes());
        }
    }

    /// The fingerprints of all files, in the order given.
    pub fn of_all(&mut self, files: &[Wanted], job: &Job, title: &str) -> Result<Vec<String>> {
        let mut found: Vec<Option<String>> = files
            .iter()
            .map(|f| self.known.get(&key(&f.path)).filter(|(size, time, _)| (*size, *time) == (f.size, f.time)).map(|(_, _, sha)| sha.clone()))
            .collect();
        let todo: Vec<usize> = (0..files.len()).filter(|&i| found[i].is_none()).collect();
        let total: u64 = todo.iter().map(|&i| files[i].size).sum();
        let done = AtomicU64::new(0);
        let shown = Mutex::new(std::time::Instant::now());
        let fresh: Vec<(usize, String)> = todo
            .par_iter()
            .map(|&i| {
                job.check()?;
                let sha = of_file(&files[i].path)?;
                let now = done.fetch_add(files[i].size, Ordering::Relaxed) + files[i].size;
                if let Ok(mut last) = shown.try_lock() {
                    if last.elapsed().as_millis() > 100 {
                        *last = std::time::Instant::now();
                        job.step(title, now, total);
                    }
                }
                Ok((i, sha))
            })
            .collect::<Result<_>>()?;
        for (i, sha) in fresh {
            self.known.insert(key(&files[i].path), (files[i].size, files[i].time, sha.clone()));
            found[i] = Some(sha);
        }
        if !todo.is_empty() {
            self.save();
        }
        Ok(found.into_iter().map(Option::unwrap_or_default).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_git() {
        assert_eq!(of_bytes(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
        assert_eq!(of_bytes(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        assert_eq!(without_cr(b"a\r\nb\rc\r\n"), b"a\nb\rc\n");
    }
}
