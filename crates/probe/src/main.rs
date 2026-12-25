//! Stands in for the game: `aez-probe <game dir> <report file> [seconds]`.
//! Reads a few files under the game folder, writes new ones, and reports what it saw.
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Started by the launcher itself, it gets the game's arguments and stands in `bin`.
    if args.first().is_none_or(|a| a.starts_with('-')) {
        args = ["..", "../../report.txt", "14"].map(String::from).to_vec();
    }
    let mut args = args.into_iter();
    let game = args.next().expect("game folder");
    let report = args.next().expect("report file");
    let game = Path::new(&game);
    let mut out = String::new();
    for name in ["shared.txt", "only_a.txt", "only_b.txt", "only_game.txt", "off.txt"] {
        let text = fs::read_to_string(game.join("gamedata").join(name)).unwrap_or_else(|_| "MISSING".into());
        let _ = writeln!(out, "{name}={}", text.trim());
    }
    let mut names: Vec<String> = fs::read_dir(game.join("gamedata"))
        .map(|dir| dir.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect())
        .unwrap_or_default();
    names.sort();
    let _ = writeln!(out, "list={}", names.join(","));
    let _ = writeln!(out, "args={}", std::env::args().skip(1).collect::<Vec<_>>().join(" "));
    let _ = writeln!(out, "appid={}", std::env::var("SteamAppId").unwrap_or_default());
    fs::write(game.join("gamedata").join("made_by_game.txt"), "new").expect("write into gamedata");
    fs::write(game.join("appdata").join("save.txt"), "save").expect("write into appdata");
    fs::write(report, out).expect("write the report");
    // Stays open for a while when asked, as a game does.
    if let Some(seconds) = args.next().and_then(|s| s.parse().ok()) {
        std::thread::sleep(std::time::Duration::from_secs(seconds));
    }
}
