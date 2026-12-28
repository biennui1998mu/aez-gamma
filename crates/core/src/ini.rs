//! The few values this app needs from Mod Organizer's `.ini` files.
//!
//! These are Qt files: `key=value` lines with Qt's own escapes. They are only ever read; the one
//! file written is a new mod's `meta.ini`.
use std::collections::HashMap;

/// `section/key` (both lower case) to the raw text after `=`.
pub struct Ini(HashMap<String, String>);

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut values = HashMap::new();
        let mut section = String::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.to_lowercase();
            } else if let Some((key, value)) = line.split_once('=') {
                values.entry(format!("{section}/{}", key.trim().to_lowercase())).or_insert_with(|| value.trim().to_string());
            }
        }
        Self(values)
    }

    pub fn raw(&self, key: &str) -> Option<&str> {
        self.0.get(&key.to_lowercase()).map(String::as_str)
    }

    /// The value without Qt's `@ByteArray(...)` wrapper, quotes and escapes. Empty counts as absent.
    pub fn text(&self, key: &str) -> Option<String> {
        let raw = self.raw(key)?;
        let raw = raw.strip_prefix("@ByteArray(").and_then(|r| r.strip_suffix(')')).unwrap_or(raw);
        let raw = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(raw);
        let bytes = unescape(raw);
        let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        (!text.is_empty()).then_some(text)
    }
}

/// Qt escapes: `\\`, `\"`, `\n`, `\t`, and `\x` with up to four hexadecimal digits. A one-byte `\x`
/// in a byte array is a raw byte of UTF-8 text; a longer one is a character.
fn unescape(raw: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.extend(c.to_string().as_bytes());
            continue;
        }
        match chars.next() {
            Some('x') => {
                let mut digits = String::new();
                while digits.len() < 4 && chars.peek().is_some_and(char::is_ascii_hexdigit) {
                    digits.extend(chars.next());
                }
                let code = u32::from_str_radix(&digits, 16).unwrap_or(0);
                if code <= 0xff {
                    out.push(code as u8);
                } else if let Some(c) = char::from_u32(code) {
                    out.extend(c.to_string().as_bytes());
                }
            }
            Some('n') => out.push(b'\n'),
            Some('t') => out.push(b'\t'),
            Some('r') => out.push(b'\r'),
            Some(other) => out.extend(other.to_string().as_bytes()),
            None => {}
        }
    }
    out
}

/// The `meta.ini` Mod Organizer expects beside a mod's files.
pub fn new_meta(archive: &str, version: Option<&str>) -> String {
    let archive = archive.replace('\\', "/").replace(['\r', '\n'], " ");
    let archive: String = archive
        .chars()
        .map(|c| if c.is_ascii() { c.to_string() } else {
            let mut units = [0u16; 2];
            c.encode_utf16(&mut units).iter().map(|u| format!("\\x{u:04x}")).collect()
        })
        .collect();
    let version = plain_version(version.unwrap_or_default());
    format!(
        "[General]\r\ngameName=stalkeranomaly\r\nmodid=0\r\nversion={version}\r\nnewestVersion=\r\ncategory=\"-1,\"\r\ninstallationFile=\"{archive}\"\r\nrepository=\r\n\r\n[installedFiles]\r\nsize=0\r\n"
    )
}

fn plain_version(version: &str) -> String {
    version.chars().filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c)).collect()
}

/// A mod's `meta.ini` for a newer version of it: what the player set there stays.
pub fn newer_meta(old: &str, archive: &str, version: &str) -> String {
    let mut general = false;
    old.lines().map(|line| {
        if line.trim_start_matches('\u{feff}').starts_with('[') {
            general = line.trim_start_matches('\u{feff}').trim().eq_ignore_ascii_case("[general]");
        }
        let line = match line.split_once('=').map(|(key, _)| key.trim()) {
            Some("version") if general => format!("version={}", plain_version(version)),
            Some("newestVersion") if general => "newestVersion=".to_string(),
            Some("installationFile") if general => format!("installationFile={archive}"),
            _ => line.to_string(),
        };
        line + "\r\n"
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_values_mod_organizer_writes() {
        let ini = Ini::parse("[General]\r\ngamePath=@ByteArray(G:\\\\Anomaly)\r\nselected_profile=@ByteArray(G.A.M.M.A)\r\nversion=\r\n[customExecutables]\r\n1\\binary=G:/Anomaly/a.exe\r\n1\\steamAppID=480\r\n");
        assert_eq!(ini.text("general/gamepath").as_deref(), Some("G:\\Anomaly"));
        assert_eq!(ini.text("General/selected_profile").as_deref(), Some("G.A.M.M.A"));
        assert_eq!(ini.text("customexecutables/1\\steamappid").as_deref(), Some("480"));
        assert_eq!(ini.text("general/version"), None);
    }

    #[test]
    fn reads_accented_paths() {
        let ini = Ini::parse("[General]\ngamePath=@ByteArray(D:\\\\Ch\\xc6\\xa1i)\n");
        assert_eq!(ini.text("general/gamepath").as_deref(), Some("D:\\Chơi"));
    }

    #[test]
    fn a_newer_meta_keeps_the_rest() {
        let old = "[General]\nversion=1.5\ninstallationFile=G:/a.zip\nnotes=mine\n\n[other]\nversion=9\n";
        assert_eq!(newer_meta(old, "b.zip", "1.6"), "[General]\r\nversion=1.6\r\ninstallationFile=b.zip\r\nnotes=mine\r\n\r\n[other]\r\nversion=9\r\n");
    }

    #[test]
    fn a_new_meta_reads_back() {
        let ini = Ini::parse(&new_meta("D:\\Tải về\\a mod.zip", Some("1.2\n[x]")));
        assert_eq!(ini.text("general/installationfile").as_deref(), Some("D:/Tải về/a mod.zip"));
        assert_eq!(ini.text("general/version").as_deref(), Some("1.2x"));
    }
}
