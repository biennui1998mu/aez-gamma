//! A newer version of this app. It comes through the shared repository, the only place everybody in
//! the group can read, but many can write there. So nothing from it is believed unless it was signed
//! with the key of the app's maker, whose other half is built in here.
use crate::error::{Error, Explain, Result};
use crate::instance::Instance;
use crate::job::{Job, Tone};
use crate::razom::sha256_of;
use crate::sync::Sync;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// The public half of the key, as `tauri signer generate` writes it.
pub const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI5QUU3NUNFQTRGNEY4M0EKUldRNitQU2t6bld1dVMxMzVqRU5raWVhaFVxNWYyU2hwYk9zdzJwNjcrcnE1ZGhJN1BkTHZXZVMK";
const FOLDER: &str = "app/";
const ABOUT: &str = "app/app.json";
const SIGNATURE: &str = "app/app.json.sig";
/// The installer has 2 MB. Far more than that is no installer of this app.
const LARGEST: u64 = 200 * 1024 * 1024;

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

/// The newer version in the repository, if there is one. `here` is the version that is running.
pub fn check(sync: &Sync, key: &str, here: &str, job: &Job) -> Result<Option<Offer>> {
    let repo = sync.repo();
    let Some(tip) = repo.look(job)? else { return Ok(None) };
    let tree = repo.files(&tip, FOLDER)?;
    let sha = |path: &str| tree.iter().find(|f| f.path == path).map(|f| f.sha.clone());
    let Some(about) = sha(ABOUT) else { return Ok(None) };
    let strange = |detail: &str| Error::with("Bản app mới trong repo không có chữ ký đúng nên app không cài. Hãy hỏi người làm app.", detail);
    let signature = sha(SIGNATURE).ok_or_else(|| strange("no signature"))?;
    let wanted = [about.clone(), signature.clone()];
    repo.fetch_small(&wanted, job)?;
    let read = repo.read(&wanted)?;
    if !signed(&read[&about], &read[&signature], key) {
        return Err(strange("wrong signature"));
    }
    let offer: Offer = serde_json::from_slice(&read[&about]).map_err(|e| strange(&e.to_string()))?;
    let (Some(new), Some(old)) = (numbers(&offer.version), numbers(here)) else { return Err(strange("version")) };
    // An old version that was signed once must not come back.
    Ok((new > old).then_some(offer))
}

/// Downloads the installer and makes sure that it is the signed one.
pub fn fetch(sync: &Sync, inst: &Instance, offer: &Offer, job: &Job) -> Result<PathBuf> {
    let repo = sync.repo();
    let gone = || Error::new("Không thấy bộ cài của bản app mới trong repo. Hãy thử lại sau.");
    let tip = repo.tip().ok_or_else(gone)?;
    let path = format!("{FOLDER}{}", offer.file);
    let sha = repo.files(&tip, FOLDER)?.into_iter().find(|f| f.path == path).ok_or_else(gone)?.sha;
    if offer.size > LARGEST {
        return Err(gone());
    }
    let dir = inst.own_dir().join("app");
    let _ = fs::remove_dir_all(&dir);
    repo.download("Tải bản app mới", &[(sha.clone(), offer.size)], &dir, u64::MAX, job)?;
    let got = dir.join(sha);
    if sha256_of(&got, job)? != offer.sha256.to_lowercase() {
        let _ = fs::remove_dir_all(&dir);
        return Err(Error::new("Bộ cài tải về không đúng bản đã ký nên app đã bỏ. Hãy hỏi người làm app."));
    }
    // Named here and not by the repository.
    let setup = dir.join("aez-setup.exe");
    crate::journal::rename_patiently(&got, &setup).explain("Không ghi được bộ cài.")?;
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
