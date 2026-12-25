//! Pictures of the Zone for the first screen, taken from the player's own game: its loading screens.
use crate::error::{Explain, Result};
use std::path::{Path, PathBuf};

const FOLDER: &str = "gamedata/textures/intro";

/// The loading screens of the mod that wins, in order of name.
pub fn pictures(active: &[PathBuf]) -> Vec<PathBuf> {
    let found = active.iter().rev().filter_map(|dir| std::fs::read_dir(dir.join(FOLDER)).ok()).map(|entries| {
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds")) && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("intro_"))).collect();
        files.sort();
        files
    });
    found.into_iter().find(|files| files.len() > 3).unwrap_or_default()
}

/// The part inside the dark frame that all these screens share, in shares of the whole.
const INSIDE: (f32, f32, f32, f32) = (0.035, 0.07, 0.93, 0.62);
/// Below this mean brightness a picture is a black hole behind the text.
const DARK: f32 = 46.0;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Scene {
    #[serde(skip)]
    pub jpeg: Vec<u8>,
    /// Where in the Zone this is, when the file name tells.
    pub place: Option<&'static str>,
}

/// One picture that is light enough, starting the search at `seed`.
pub fn scene(active: &[PathBuf], seed: usize) -> Option<Scene> {
    let files = pictures(active);
    let chosen = (0..files.len().min(12)).find_map(|n| {
        // A step that shares no factor with the usual counts, so tries do not stay on one level.
        let file = &files[seed.wrapping_add(n * 37) % files.len()];
        let picture = read(file).ok()?;
        (brightness(&picture) >= DARK).then(|| (picture, file.clone()))
    });
    let (picture, file) = chosen?;
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 86).encode_image(&picture).ok()?;
    Some(Scene { jpeg, place: place(&file.file_stem()?.to_string_lossy()) })
}

fn read(file: &Path) -> Result<image::RgbImage> {
    let sorry = "Không mở được hình của game.";
    let bytes = std::fs::read(file).explain(sorry)?;
    let picture = image::load_from_memory_with_format(&bytes, image::ImageFormat::Dds).explain(sorry)?.to_rgb8();
    let part = |share: f32, whole: u32| (share * whole as f32) as u32;
    let (w, h) = picture.dimensions();
    Ok(image::imageops::crop_imm(&picture, part(INSIDE.0, w), part(INSIDE.1, h), part(INSIDE.2, w), part(INSIDE.3, h)).to_image())
}

fn brightness(picture: &image::RgbImage) -> f32 {
    let (sum, count) = picture.pixels().step_by(97).fold((0u64, 0u64), |(s, c), p| (s + p.0.iter().map(|v| u64::from(*v)).sum::<u64>(), c + 3));
    sum as f32 / count.max(1) as f32
}

/// What players call the level in a file name such as `intro_l01_escape_3`.
fn place(stem: &str) -> Option<&'static str> {
    const PLACES: &[(&str, &str)] = &[
        ("jupiter_underground", "Hầm Jupiter"), ("jupiter", "Jupiter"), ("marsh", "Đầm lầy"), ("darkscape", "Darkscape"),
        ("trucks_cemetery", "Nghĩa địa xe tải"), ("escape", "Cordon"), ("garbage", "Bãi rác"), ("agr_underground", "Hầm Agroprom"),
        ("agroprom", "Agroprom"), ("darkvalley", "Thung lũng Tối"), ("labx18", "Phòng thí nghiệm X-18"), ("_bar", "Bar"), ("rostok", "Rostok"),
        ("military", "Kho quân sự"), ("yantar", "Yantar"), ("brainlab", "Phòng thí nghiệm X-16"), ("deadcity", "Thành phố Chết"),
        ("limansk", "Limansk"), ("radar", "Radar"), ("red_forest", "Rừng Đỏ"), ("bunker", "Phòng thí nghiệm X-10"), ("hospital", "Bệnh viện"),
        ("pripyat", "Pripyat"), ("stancia", "Nhà máy Chernobyl"), ("control_monolith", "Phòng điều khiển Monolith"), ("sarcofag", "Quan tài đá"),
        ("generators", "Máy phát"), ("labx8", "Phòng thí nghiệm X-8"), ("pole", "Đồng cỏ"), ("zaton", "Zaton"),
    ];
    PLACES.iter().find(|(part, _)| stem.contains(part)).map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_places() {
        assert_eq!(place("intro_l01_escape_3"), Some("Cordon"));
        assert_eq!(place("intro_jupiter_underground_1"), Some("Hầm Jupiter"));
        assert_eq!(place("intro_l05_bar_7"), Some("Bar"));
        assert_eq!(place("intro_1"), None);
    }

    #[test]
    fn no_pictures_is_no_problem() {
        assert!(scene(&[PathBuf::from("Z:/nowhere")], 5).is_none());
    }
}
