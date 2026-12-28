//! What a mod says about itself: pictures, a description, its page. Taken from the files authors put
//! next to the game's folders, and from the README of mods that live on GitHub.
//!
//! Names, addresses and paths in here may come from strangers: a `meta.ini` travels with the list of
//! a friend, a README is whatever its author wrote. So nothing is opened or asked for on their word.
use crate::archive::safe_path;
use crate::files::is_game_dir;
use crate::fomod::{decode, info_text};
use crate::ini::Ini;
use crate::instance::Instance;
use crate::package::{Record, INSIDE_GAMEDATA, RECORD};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Where an installed mod keeps what came with its archive. The dot keeps it out of the shared list.
pub const KEPT: &str = ".aez-about";
const DESCRIPTION: &str = "description.txt";
const MOST_PICTURES: usize = 12;
const LARGEST_PICTURE: u64 = 5 * 1024 * 1024;
const LARGEST_TEXT: u64 = 200 * 1024;
const LONGEST_TEXT: usize = 20_000;
const SHORTEST_TEXT: usize = 16;
const LONGEST_LINE: usize = 4_000;
/// A README changes rarely, and the game is played offline, too.
const FRESH: Duration = Duration::from_secs(7 * 86400);
/// These hold the files of many mods, so their README is about none of them.
const STORES: &[&str] = &["grokitach/gamma_large_files_v2", "grokitach/stalker_gamma"];

#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize)]
pub struct About {
    pub text: Option<String>,
    /// Paths in the mod folder, or `https:` addresses of GitHub.
    pub pictures: Vec<String>,
    /// The mod's own page.
    pub page: Option<String>,
    /// The file it was installed from, while that is still there.
    pub archive: Option<PathBuf>,
    /// That file is as large as the one installed. Another mod may have taken its name since.
    pub same: bool,
}

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

fn is_picture(path: &Path) -> bool {
    ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&extension(path).as_str())
}

/// Text in whatever way it was saved. Old readme files of this game are often in the Russian code page.
fn read_text(path: &Path) -> Option<String> {
    if fs::metadata(path).ok()?.len() > LARGEST_TEXT {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let marked = matches!(bytes[..], [0xff, 0xfe, ..] | [0xfe, 0xff, ..]);
    let text = if marked || std::str::from_utf8(&bytes).is_ok() {
        decode(&bytes)
    } else {
        let russian = bytes.iter().filter(|b| **b >= 0xc0).count() * 5 > bytes.len();
        bytes.iter().map(|&b| match b {
            0xc0.. if russian => char::from_u32(0x410 + u32::from(b - 0xc0)).unwrap_or(' '),
            0xa8 if russian => 'Ё',
            0xb8 if russian => 'ё',
            _ => char::from(b),
        }).collect()
    };
    let text = tidy(&text);
    (!text.is_empty()).then_some(text)
}

/// No more than one empty line in a row, none at the ends, no drawn rules, and not without end.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim_end) {
        let bare = line.trim();
        let rule = bare.len() > 2 && bare.chars().all(|c| "_=-*#~".contains(c));
        if bare.is_empty() || rule || (out.is_empty() && bare.eq_ignore_ascii_case("description")) {
            gap = true;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if gap { "\n\n" } else { "\n" });
        }
        gap = false;
        out.push_str(line);
        if out.len() > LONGEST_TEXT {
            let end = (0..=LONGEST_TEXT).rev().find(|i| out.is_char_boundary(*i)).unwrap_or(0);
            out.truncate(end);
            out.push('…');
            break;
        }
    }
    out
}

/// Which text to read first, the smallest first. `None`: it is not about the mod.
fn rank(path: &Path) -> Option<u8> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    if !["txt", "md"].contains(&extension(path).as_str())
        || ["fomod folder", "changelog", "credits", "thanks", "license", "licence"].iter().any(|w| name.contains(w)) {
        return None;
    }
    let russian = ["_ru", "-ru", ".ru", "rus"].iter().any(|w| name.contains(w));
    match name.contains("read") && name.contains("me") {
        true => Some(u8::from(russian)),
        false => Some(2),
    }
}

/// The files next to the game's folders, the nearest to the top first. An archive may start inside
/// `gamedata`, and the pictures there are the game's.
fn beside(dir: &Path) -> Vec<PathBuf> {
    let of_game = |name: &str| is_game_dir(name) || INSIDE_GAMEDATA.iter().any(|g| g.eq_ignore_ascii_case(name));
    let mut list: Vec<PathBuf> = walkdir::WalkDir::new(dir).max_depth(6).into_iter()
        .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_dir() && of_game(&e.file_name().to_string_lossy())))
        .flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
    list.sort_by_cached_key(|p| (p.components().count(), p.to_string_lossy().to_lowercase()));
    list
}

fn pictures(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut sizes = Vec::new();
    files.iter().filter(|p| is_picture(p)).filter(|p| {
        let Ok(size) = fs::metadata(p).map(|m| m.len()) else { return false };
        // The same picture may lie there twice, as a file of the mod and as one kept by this app.
        let fine = size > 0 && size <= LARGEST_PICTURE && !sizes.contains(&size);
        sizes.push(size);
        fine
    }).take(MOST_PICTURES).cloned().collect()
}

fn description(files: &[PathBuf]) -> Option<String> {
    let named = |name: &str| files.iter().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    if let Some(text) = named(DESCRIPTION).and_then(|p| read_text(p)) {
        return Some(text);
    }
    let path = named("info.xml").filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= LARGEST_TEXT))?;
    let text = tidy(&info_text(&fs::read(path).ok()?)?);
    (!text.is_empty()).then_some(text)
}

/// Authors write markdown in plain text files, too.
fn as_words(text: String, path: &Path) -> String {
    if extension(path) == "md" || text.starts_with("# ") || text.contains("\n# ") || text.contains("](http") { plain(&text).0 } else { text }
}

/// The description and the readme, one after the other when there are both.
fn words(files: &[PathBuf]) -> Option<String> {
    let mut readme: Vec<(u8, usize, &PathBuf)> = files.iter()
        .filter(|p| !p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DESCRIPTION)))
        .filter_map(|p| Some((rank(p)?, p.components().count(), p))).collect();
    // Other texts only count at the top, where an author puts what to read.
    let top = readme.iter().map(|(_, depth, _)| *depth).min().unwrap_or(0);
    readme.retain(|(rank, depth, _)| *rank < 2 || *depth == top);
    readme.sort_by_key(|(rank, depth, _)| (*rank, *depth));
    let readme = readme.iter().find_map(|(_, _, p)| read_text(p).map(|t| as_words(t, p)));
    let text = match (description(files).map(|t| as_words(t, Path::new(DESCRIPTION))), readme) {
        (Some(a), Some(b)) if !b.contains(&a) => Some(tidy(&format!("{a}\n\n{b}"))),
        (a, b) => b.or(a),
    };
    // "v2.0.1" tells nobody anything.
    text.filter(|t| t.chars().count() >= SHORTEST_TEXT)
}

/// Only what a browser would open as a page.
fn page_of(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let fine = host.contains('.') && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    (fine && !text.contains(|c: char| c.is_whitespace() || c.is_control() || "\"'<>\\".contains(c))).then(|| text.to_string())
}

/// The file a mod was installed from. Asking for a file on another computer makes Windows send the
/// player's sign-in there, so an address of that kind is not even looked at.
fn archive_of(inst: &Instance, text: &str) -> Option<PathBuf> {
    let text = text.trim().replace('\\', "/");
    let path = match text.as_bytes() {
        [drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => PathBuf::from(&text[..3]).join(safe_path(&text[3..])?),
        _ if !text.is_empty() && !text.contains('/') => inst.root.join("downloads").join(safe_path(&text)?),
        _ => return None,
    };
    path.is_file().then_some(path)
}

/// What is known about an installed mod without the network.
pub fn of(inst: &Instance, name: &str) -> About {
    let dir = inst.mod_dir(name);
    let files = beside(&dir);
    let meta = Ini::parse(&String::from_utf8_lossy(&fs::read(dir.join("meta.ini")).unwrap_or_default()));
    let archive = meta.text("general/installationfile").and_then(|f| archive_of(inst, &f));
    let size = fs::read(dir.join(RECORD)).ok().and_then(|b| serde_json::from_slice::<Record>(&b).ok()).map(|r| r.size);
    About {
        text: words(&files),
        pictures: pictures(&files).iter().filter_map(|p| Some(p.strip_prefix(&dir).ok()?.to_string_lossy().replace('\\', "/"))).collect(),
        page: meta.text("general/url").and_then(|u| page_of(&u)),
        same: archive.as_ref().and_then(|a| fs::metadata(a).ok()).is_some_and(|m| Some(m.len()) == size),
        archive,
    }
}

/// A picture named by [`of`].
pub fn picture(inst: &Instance, name: &str, path: &str) -> Option<PathBuf> {
    let path = inst.mod_dir(name).join(safe_path(path)?);
    (is_picture(&path) && fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= LARGEST_PICTURE)).then_some(path)
}

/// Keeps the pictures and texts of an unpacked archive in the mod put together from it.
/// Never a reason to fail: the mod plays without them.
pub fn keep(from: &Path, to: &Path) {
    let files = beside(from);
    let kept = to.join(KEPT);
    // The archive may bring a folder of that name; what is in it now must be ours.
    let _ = fs::remove_dir_all(&kept);
    let mut wanted = pictures(&files);
    let small = |p: &Path| fs::metadata(p).is_ok_and(|m| m.len() <= LARGEST_TEXT);
    wanted.extend(files.iter().filter(|p| rank(p).is_some_and(|r| r < 2) && small(p)).take(3).cloned());
    let about = description(&files);
    if (wanted.is_empty() && about.is_none()) || fs::create_dir_all(&kept).is_err() {
        return;
    }
    for (i, path) in wanted.iter().enumerate() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let _ = fs::copy(path, kept.join(format!("{:02}-{name}", i + 1)));
    }
    if let Some(text) = about {
        let _ = fs::write(kept.join(DESCRIPTION), text);
    }
}

// ---------------------------------------------------------------- GitHub

/// `owner/name` of a page somewhere in a repository.
fn repository(page: &str) -> Option<String> {
    let mut parts = page.strip_prefix("https://github.com/").or_else(|| page.strip_prefix("http://github.com/"))?.split(['/', '?', '#']);
    let name = format!("{}/{}", parts.next()?, parts.next()?);
    let name = crate::git::github_name(&name)?.to_string();
    (!STORES.contains(&name.to_lowercase().as_str())).then_some(name)
}

/// The README of a mod on GitHub as text and pictures. An older copy is better than none.
pub fn from_github(inst: &Instance, page: &str) -> Option<About> {
    let name = repository(page)?;
    let file = inst.own_dir().join("pages").join(format!("{}.md", name.replace('/', "--").to_lowercase()));
    let fresh = fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d < FRESH));
    if !fresh {
        let mut found = None;
        for f in ["README.md", "readme.md", "Readme.md"] {
            match crate::web::get_up_to(&format!("https://raw.githubusercontent.com/{name}/HEAD/{f}"), None, LARGEST_TEXT) {
                Ok(text) => found = Some(text),
                // None there, or a giant one: remembered as an empty page, so not asked for again and again.
                Err(e) if e.detail.contains("404") || e.detail.contains("(63)") => continue,
                Err(_) => {
                    found = None;
                    break;
                }
            }
            break;
        }
        let nothing = (found.is_none() && !file.exists() && crate::web::reach("https://raw.githubusercontent.com/") != crate::web::Reach::Closed).then(String::new);
        if let Some(text) = found.or(nothing) {
            let _ = fs::create_dir_all(file.parent()?);
            let _ = fs::write(&file, text);
        }
    }
    let (text, pictures) = plain(&read_text(&file)?);
    let pictures = pictures.iter().filter_map(|p| shown_from(&name, p)).take(MOST_PICTURES).collect();
    Some(About { text: (!text.is_empty()).then_some(text), pictures, page: Some(page.into()), ..About::default() })
}

/// The address of a README's picture, when it lies with GitHub.
fn shown_from(name: &str, address: &str) -> Option<String> {
    // Little signs with a version or a count are no pictures of the mod.
    let lower = address.to_lowercase();
    if lower.contains(".svg") || lower.contains("badge") {
        return None;
    }
    if let Some(rest) = address.strip_prefix("https://") {
        let host = rest.split('/').next()?;
        if host == "github.com" {
            return page_of(&address.replacen("/blob/", "/raw/", 1));
        }
        return page_of(address).filter(|_| host.ends_with(".githubusercontent.com"));
    }
    if address.contains(':') || address.starts_with("//") {
        return None;
    }
    let path = safe_path(address.split(['?', '#']).next()?)?.to_string_lossy().replace('\\', "/").replace(' ', "%20");
    page_of(&format!("https://raw.githubusercontent.com/{name}/HEAD/{path}")).filter(|_| !path.is_empty())
}

/// Markdown as the words a person would read, and the addresses of its pictures.
fn plain(text: &str) -> (String, Vec<String>) {
    let (mut out, mut pictures) = (String::new(), Vec::new());
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        // Nobody reads a line of this length, and brackets without end would take forever.
        let line = line.char_indices().nth(LONGEST_LINE).map_or(line, |(end, _)| &line[..end]);
        let bare = line.trim_start().trim_start_matches('#').trim_start_matches('>').trim_start();
        // The rule below a heading or a table's head.
        if !bare.is_empty() && bare.chars().all(|c| "-=*_|: ".contains(c)) {
            continue;
        }
        let said = without_links(bare, &mut pictures).replace("**", "").replace("__", "").replace('`', "");
        // A line that held only pictures or tags leaves no hole.
        if said.trim().is_empty() && !line.trim().is_empty() {
            continue;
        }
        if let Some(point) = said.strip_prefix("* ").or_else(|| said.strip_prefix("+ ")) {
            out.push_str("- ");
            out.push_str(point.trim_end());
        } else {
            out.push_str(said.trim_end());
        }
        out.push('\n');
    }
    (tidy(&out), pictures)
}

/// `[words](address)` becomes the words; pictures go to the list; tags go away.
fn without_links(line: &str, pictures: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(['!', '[', '<']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with('<') {
            let tag = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
            if let Some(end) = rest.find('>').filter(|_| tag) {
                let inside = &rest[1..end];
                if inside.to_lowercase().starts_with("img") {
                    pictures.extend(value_of(inside, "src"));
                }
                rest = &rest[end + 1..];
                continue;
            }
        } else if let Some((words, address, after)) = rest.strip_prefix('!').unwrap_or(rest).strip_prefix('[').and_then(link) {
            if rest.starts_with('!') {
                pictures.push(address.to_string());
            } else {
                // A picture may itself be a link.
                let (inner, found) = one_picture(words);
                pictures.extend(found);
                out.push_str(inner);
            }
            rest = after;
            continue;
        }
        out.push_str(&rest[..1]);
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

/// The words of a link, unless they are a picture.
fn one_picture(words: &str) -> (&str, Option<String>) {
    match words.trim().strip_prefix("![").and_then(link) {
        Some((_, address, after)) => (after, Some(address.to_string())),
        None => (words, None),
    }
}

/// What follows the first `[` of a link: the words, the address, and the rest of the line.
fn link(text: &str) -> Option<(&str, &str, &str)> {
    let mut open = 1;
    let end = text.char_indices().find(|(_, c)| {
        open += match c { '[' => 1, ']' => -1, _ => 0 };
        open == 0
    })?.0;
    let after = text[end + 1..].strip_prefix('(')?;
    let close = after.find(')')?;
    // `(address "title")`
    let address = after[..close].split_whitespace().next().unwrap_or_default().trim_matches(['<', '>']);
    Some((&text[..end], address, &after[close + 1..]))
}

fn value_of(tag: &str, name: &str) -> Option<String> {
    let after = tag.split_once(&format!("{name}="))?.1;
    let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    Some(after[1..].split(quote).next()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_markdown_as_words() {
        let (text, pictures) = plain(
            "# Better Scopes\n===\n[![Build](https://img.shields.io/badge/x.svg)](https://ci)\n<p align=\"center\"><img src='shots/a b.png' width=10></p>\n\n\n\
             Needs **MCM**, see [the page](https://a.b/c \"x\") and `x < 3`.\n* one\n![two](https://user-images.githubusercontent.com/1/2.png)\n```\n[raw] **code**\n```\nArray[1] stays",
        );
        assert_eq!(text, "Better Scopes\n\nNeeds MCM, see the page and x < 3.\n- one\n[raw] **code**\nArray[1] stays");
        assert_eq!(pictures, ["https://img.shields.io/badge/x.svg", "shots/a b.png", "https://user-images.githubusercontent.com/1/2.png"]);
        // Never without end, whatever the brackets do.
        for odd in ["[", "![", "[a](", "[[[]", "<", "<img src=", "![](", "[é](ü", "!é", "<img src='", "[](a)b"] {
            plain(odd);
        }
        plain(&"[".repeat(200_000));
    }

    #[test]
    fn shows_pictures_of_github_only() {
        let from = |a: &str| shown_from("a/b", a);
        assert_eq!(from("./shots/a b.png").as_deref(), Some("https://raw.githubusercontent.com/a/b/HEAD/shots/a%20b.png"));
        assert_eq!(from("https://github.com/a/b/blob/main/x.png").as_deref(), Some("https://github.com/a/b/raw/main/x.png"));
        assert_eq!(from("https://user-images.githubusercontent.com/1/2.png").as_deref(), Some("https://user-images.githubusercontent.com/1/2.png"));
        for other in ["https://evil.example/x.png", "https://evilgithubusercontent.com/x.png", "//host/x.png", "file:///c:/x.png", "../../x.png",
            "data:image/png;base64,x", "https://github.com/a/b/actions/badge.svg", "", "x\"y.png"] {
            assert_eq!(from(other), None, "{other}");
        }
    }

    #[test]
    fn opens_only_pages() {
        assert_eq!(page_of(" https://www.moddb.com/mods/x ").as_deref(), Some("https://www.moddb.com/mods/x"));
        for other in ["file:///C:/Windows", "javascript:alert(1)", "C:\\x.exe", "https://", "https://user@evil.example/", "\\\\host\\x", "ms-settings:"] {
            assert_eq!(page_of(other), None, "{other}");
        }
        assert_eq!(repository("https://github.com/Verdatim25/Non-linear-ADS/tree/main").as_deref(), Some("Verdatim25/Non-linear-ADS"));
        assert_eq!(repository("https://github.com/Grokitach/gamma_large_files_v2"), None);
        assert_eq!(repository("https://github.com.evil.example/a/b"), None);
    }

    #[test]
    fn leaves_out_what_is_only_drawn() {
        assert_eq!(tidy("___________\nDESCRIPTION\n___________\n\nNew guns.\n=====\n---Notes---\n- one"), "New guns.\n\n---Notes---\n- one");
    }

    #[test]
    fn reads_old_russian_files() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("readme.txt");
        fs::write(&path, [0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2, b'\r', b'\n', b'\r', b'\n', b'\r', b'\n', b'o', b'k']).unwrap();
        assert_eq!(read_text(&path).as_deref(), Some("Привет\n\nok"));
    }
}
