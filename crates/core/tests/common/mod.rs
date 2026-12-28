//! What the made-up installations in these tests are built with.
#![allow(dead_code)]
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn put(path: PathBuf, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
pub fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=true"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{args:?} {}", String::from_utf8_lossy(&out.stderr));
}
pub fn seven_zip() -> PathBuf {
    [r"G:\GAMMA\.Grok's Modpack Installer\resources\7zip\7z.exe", r"C:\Program Files\7-Zip\7z.exe"]
        .iter().map(PathBuf::from).find(|p| p.exists()).expect("these tests need 7-Zip")
}

/// Serves the archives over HTTP, the way GitHub does for the mods that live there.
pub fn serve(dir: PathBuf) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buffer = [0u8; 4096];
            let count = stream.read(&mut buffer).unwrap_or(0);
            let text = String::from_utf8_lossy(&buffer[..count]).into_owned();
            let name = text.split(' ').nth(1).unwrap_or("/").rsplit('/').next().unwrap().to_string();
            let _ = match fs::read(dir.join(name)) {
                Ok(bytes) => write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).and_then(|()| stream.write_all(&bytes)),
                Err(_) => write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    port
}
