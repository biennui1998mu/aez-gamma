//! Stands in for the game: `aez-probe <game dir> <report file>`.
//! Reads a few files under the game folder, writes new ones, and reports what it saw.
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn main() {
    let mut args = std::env::args().skip(1);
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
    let _ = writeln!(out, "appid={}", std::env::var("SteamAppId").unwrap_or_default());
    fs::write(game.join("gamedata").join("made_by_game.txt"), "new").expect("write into gamedata");
    fs::write(game.join("appdata").join("save.txt"), "save").expect("write into appdata");
    fs::write(report, out).expect("write the report");
}
