//! A newer version of this app, from its page of releases. Nothing from there is believed unless it
//! was signed with the key of the app's makers, whose other half is built in here.
use crate::error::{Error, Result};
use crate::job::{Job, Tone};
use crate::razom::sha256_of;
use crate::web;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// The public half of the key, as `tauri signer generate` writes it.
pub const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI5QUU3NUNFQTRGNEY4M0EKUldRNitQU2t6bld1dVMxMzVqRU5raWVhaFVxNWYyU2hwYk9zdzJwNjcrcnE1ZGhJN1BkTHZXZVMK";
/// Its files answer without the hourly limit GitHub puts on questions.
pub const RELEASES: &str = "https://github.com/biennui1998mu/aez-gamma/releases";
const ABOUT: &str = "app.json";
const SIGNATURE: &str = "app.json.sig";

/// What the signature covers. The installer itself is covered through its fingerprint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    /// What is new, a line each.
    #[serde(default)]
    pub notes: Vec<String>,
}

/// `1.10.0` is newer than `1.9.3`. Anything that is not three numbers is not a version.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn signed(about: &[u8], signature: &[u8], key: &str) -> bool {
    let text = |coded: &str| String::from_utf8(base64::engine::general_purpose::STANDARD.decode(coded.trim()).ok()?).ok();
    let key = text(key).and_then(|t| minisign_verify::PublicKey::decode(&t).ok());
    let signature = std::str::from_utf8(signature).ok().and_then(text).and_then(|t| minisign_verify::Signature::decode(&t).ok());
    matches!((key, signature), (Some(key), Some(signature)) if key.verify(about, &signature, false).is_ok())
}

/// The newer version, if there is one. `releases` is the page of releases, `here` the version that is running.
pub fn check(releases: &str, key: &str, here: &str) -> Result<Option<Offer>> {
    let get = |file: &str| match web::get(&format!("{releases}/latest/download/{file}"), None) {
        // Nothing was released yet.
        Err(e) if e.detail.contains("error: 404") => Ok(None),
        other => other.map(Some),
    };
    let Some(about) = get(ABOUT)? else { return Ok(None) };
    let strange = |detail: &str| Error::with("Bản app mới trên GitHub không có chữ ký đúng nên app không cài. Hãy hỏi người làm app.", detail);
    let signature = get(SIGNATURE)?.ok_or_else(|| strange("no signature"))?;
    if !signed(about.as_bytes(), signature.as_bytes(), key) {
        return Err(strange("wrong signature"));
    }
    let offer: Offer = serde_json::from_str(&about).map_err(|e| strange(&e.to_string()))?;
    let (Some(new), Some(old)) = (numbers(&offer.version), numbers(here)) else { return Err(strange("version")) };
    // An old version that was signed once must not come back.
    Ok((new > old).then_some(offer))
}

/// Downloads the installer into `dir`, which is only for that, and makes sure that it is the signed one.
pub fn fetch(releases: &str, dir: &Path, offer: &Offer, job: &Job) -> Result<PathBuf> {
    let _ = fs::remove_dir_all(dir);
    // Named here and not by the release.
    let setup = dir.join("aez-setup.exe");
    job.say("Tải bản app mới");
    web::download(&format!("{releases}/download/v{}/{}", offer.version, offer.file), &setup, job)?;
    if sha256_of(&setup, job)? != offer.sha256.to_lowercase() {
        let _ = fs::remove_dir_all(dir);
        return Err(Error::new("Bộ cài tải về không đúng bản đã ký nên app đã bỏ. Hãy hỏi người làm app."));
    }
    job.log(Tone::Good, format!("Đã tải app {}, chữ ký đúng.", offer.version));
    Ok(setup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_numbers() {
        assert!(numbers("0.10.0") > numbers("0.9.9"));
        assert_eq!([numbers("1.0"), numbers("1.0.0-dev"), numbers("")], [None, None, None]);
    }

    #[test]
    fn the_key_is_one() {
        let text = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(KEY).unwrap()).unwrap();
        assert!(minisign_verify::PublicKey::decode(&text).is_ok());
    }
}
