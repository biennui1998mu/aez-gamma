//! A newer xrRazom: the programs in the game folder and the mod that belongs to them, as one change.
//! Either of them alone does not work.
use crate::error::{Error, Explain, Result};
use crate::fomod::{FileState, Fomod};
use crate::ini;
use crate::instance::Instance;
use crate::job::{Job, Tone};
use crate::journal::Move;
use crate::modlist::key;
use crate::package::{Package, Plan as Contents, RECORD};
use crate::razom::{crc_of, Change, Found, Piece, Razom, Shop};
use crate::store::{Kind, Line, Store};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// How an upgrade is called in the undo history.
pub const UPGRADE_LABEL: &str = "Cập nhật xrRazom lên";
/// The name the author gives the mod.
const MOD_NAME: &str = "xrRazom Co-op";
const SCRIPTS: &str = "gamedata/scripts/xrr";

/// What is here and what could be, for a quiet look after the start.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub here: Option<String>,
    /// xrRazom is here, but as in no release of its author.
    pub own_build: bool,
    /// Worth telling the player about without being asked.
    pub new: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub version: String,
    /// The day it came out, as `2026-12-26`.
    pub day: String,
    pub old: Option<String>,
    pub own_build: bool,
    /// The release here is gone from the page, and might even be the newer one.
    pub unsure: bool,
    /// The mod is switched off, and stays so.
    pub off: bool,
    /// Not installed so far.
    pub fresh: bool,
    /// Files that change in the game folder.
    pub files: usize,
    /// The mod that is replaced, or the name it will get.
    pub mod_name: String,
    pub bytes: u64,
    /// Files of the mod the player has changed or added. They go aside with the old mod.
    pub edited: Vec<String>,
    /// Mods that lie over files the new version changes, and may not fit it.
    pub over: Vec<Over>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Over {
    pub name: String,
    pub files: Vec<String>,
}

pub struct Plan {
    pub preview: Preview,
    razom: Razom,
    change: Option<Change>,
    /// The mod to replace, with its files as the release has them.
    old: Option<String>,
    files: Files,
}

/// The files of the mod by path in lower case. Some come in more than one version, of which the
/// installer picks one.
#[derive(Default)]
struct Files {
    all: HashMap<String, Vec<u32>>,
    /// Those G.A.M.M.A. always gets.
    must: HashSet<String>,
}

impl Files {
    fn of(pieces: &[Piece]) -> Self {
        let mut found = Self::default();
        for piece in pieces.iter().filter(|p| !p.path.ends_with('/')) {
            let path = piece.path.to_lowercase();
            let (rel, must) = if path.starts_with("gamedata/") {
                (path.as_str(), true)
            } else if let Some(rel) = path.strip_prefix("gamma/").filter(|r| r.starts_with("gamedata/")) {
                (rel, true)
            } else if let Some((_, rel)) = path.strip_prefix("options/").and_then(|r| r.split_once('/')).filter(|(_, r)| r.starts_with("gamedata/")) {
                (rel, false)
            } else {
                continue;
            };
            found.all.entry(rel.to_string()).or_default().push(piece.crc);
            if must {
                found.must.insert(rel.to_string());
            }
        }
        found
    }

    fn fits(&self, dir: &Path, rel: &str) -> bool {
        self.all.get(rel).is_some_and(|crcs| crc_of(&dir.join(rel)).is_some_and(|crc| crcs.contains(&crc)))
    }
    /// The first file of the mod that is not in `dir` as it should be.
    fn lacks(&self, dir: &Path) -> Option<&String> {
        self.must.par_iter().find_any(|rel| !self.fits(dir, rel))
    }
    fn scripts(&self) -> Vec<&String> {
        self.must.iter().filter(|r| r.starts_with(SCRIPTS)).collect()
    }
    /// Whether a file is the same in both releases.
    fn same(&self, other: &Self, rel: &str) -> bool {
        let sorted = |f: &Self| f.all.get(rel).map(|c| { let mut c = c.clone(); c.sort_unstable(); c });
        sorted(self) == sorted(other)
    }
}

/// The mod of xrRazom among the installed ones, whatever it is called: the one with its scripts.
/// Patches for it bring a few of them, never most.
fn find_mod(inst: &Instance, lines: &[Line], releases: &[&Files]) -> Option<String> {
    let score = |name: &str| {
        let dir = inst.mod_dir(name);
        releases.iter().map(|files| {
            let scripts = files.scripts();
            let here = scripts.iter().filter(|s| dir.join(s).is_file()).count();
            if here * 2 > scripts.len() { here } else { 0 }
        }).max().unwrap_or(0)
    };
    let mods: Vec<&Line> = lines.iter().filter(|l| l.kind == Kind::Mod && !l.missing).collect();
    let found = mods.par_iter().enumerate().map(|(at, l)| (score(&l.name), l.on, at)).filter(|(s, ..)| *s > 0)
        // Two copies: the one in use counts, then the one that wins.
        .max_by_key(|&(score, on, at)| (on, score, at));
    let named = || lines.iter().rev().find(|l| l.kind == Kind::Mod && key(&l.name) == key(MOD_NAME));
    found.map(|(.., at)| mods[at]).or_else(named).map(|l| l.name.clone())
}

/// Everything below the mod folder that is a file of the mod, as on disk. What this app wrote is none.
fn files_in(dir: &Path) -> Vec<String> {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file())
        .filter_map(|e| Some(e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/")))
        .filter(|rel| !rel.eq_ignore_ascii_case("meta.ini") && !rel.eq_ignore_ascii_case(RECORD)
            && !rel.split('/').next().is_some_and(|top| top.eq_ignore_ascii_case(crate::about::KEPT))).collect()
}

/// Looks quietly whether there is a newer release than the one here.
pub fn check(shop: &Shop, inst: &Instance, steam: Option<&str>, job: &Job) -> Result<State> {
    let here = shop.here(&inst.game_dir, steam, job)?;
    let new = match &here {
        Found::Release(_) => shop.newer(&here)?.filter(|n| n.sure).map(|n| n.razom.version().to_string()),
        // Nobody asked for xrRazom, or somebody builds it: neither wants to hear about releases.
        Found::None | Found::Other => None,
    };
    let version = match &here { Found::Release(r) => Some(r.version().to_string()), _ => None };
    Ok(State { here: version, own_build: here == Found::Other, new })
}

/// What it takes to get the newest release here. `None` when nothing is newer.
pub fn plan(shop: &Shop, inst: &Instance, lines: &[Line], steam: Option<&str>, job: &Job) -> Result<Option<Plan>> {
    job.say("Xem bản xrRazom mới nhất trên trang của tác giả");
    let here = shop.here(&inst.game_dir, steam, job)?;
    let was = match &here { Found::Release(r) => Some(r.clone()), _ => None };
    let (razom, day, sure) = match shop.newer(&here)? {
        Some(newer) => (newer.razom, newer.day, newer.sure),
        // The programs are the newest ones, but the mod may have been left behind.
        None => match &was { Some(r) => (r.clone(), String::new(), true), None => return Ok(None) },
    };
    let razom = Razom { app_id: None, ..razom };
    let same = was.as_ref().is_some_and(|w| w.sha256 == razom.sha256);
    let unknown = || Error::new(format!("App không đọc được gói xrRazom {}. Hãy tải nó về rồi kéo vào app.", razom.version()));
    let files = Files::of(&shop.all_pieces(&razom)?.ok_or_else(unknown)?);
    if files.must.is_empty() {
        return Err(unknown());
    }
    let before = match was.as_ref().filter(|_| !same) {
        // The release here may be gone from the page. Then only the preview says less.
        Some(was) => shop.all_pieces(was).ok().flatten().map(|p| Files::of(&p)),
        None => None,
    };
    job.check()?;
    let old = find_mod(inst, lines, &before.iter().chain([&files]).collect::<Vec<_>>());
    if same && old.as_ref().is_some_and(|name| files.lacks(&inst.mod_dir(name)).is_none()) {
        return Ok(None);
    }
    let laid = || crate::gamma::in_game(inst).ok();
    let change = if same { None } else { shop.change(&razom, &inst.game_dir, steam, laid, job)? };

    let mut preview = Preview {
        version: razom.version().into(), day, old: was.as_ref().map(|w| w.version().to_string()), own_build: here == Found::Other, unsure: !sure, fresh: here == Found::None,
        files: change.as_ref().map_or(0, |c| c.files), mod_name: old.clone().unwrap_or_else(|| MOD_NAME.into()), bytes: shop.to_download(&razom), ..Preview::default()
    };
    if let (Some(name), Some(before)) = (&old, &before) {
        let dir = inst.mod_dir(name);
        let all = files_in(&dir);
        let edited: Vec<String> = all.par_iter().filter(|rel| !before.fits(&dir, &rel.to_lowercase())).cloned().collect();
        // Most of it: then the mod is simply of another release than the programs.
        if edited.len() * 2 < all.len() {
            preview.edited = edited;
        }
    }
    if let Some(at) = old.as_ref().and_then(|name| lines.iter().position(|l| l.name == *name)) {
        let changed: Vec<&String> = files.all.keys().filter(|rel| !before.as_ref().is_some_and(|b| b.same(&files, rel))).collect();
        let above = lines[at + 1..].iter().filter(|l| l.kind == Kind::Mod && l.on && !l.missing).map(|l| (l.title.clone(), inst.mod_dir(&l.name)));
        let above: Vec<(String, PathBuf)> = above.chain([("overwrite".to_string(), inst.overwrite_dir())]).collect();
        preview.off = !lines[at].on;
        preview.over = above.par_iter().filter_map(|(name, dir)| {
            let mut files: Vec<String> = changed.iter().filter(|rel| dir.join(rel).is_file()).map(|rel| rel.to_string()).collect();
            files.sort_unstable();
            (!files.is_empty()).then(|| Over { name: name.clone(), files })
        }).collect();
    }
    Ok(Some(Plan { preview, razom, change, old, files }))
}

/// Answers the author's questions the way everybody with G.A.M.M.A. has to: the programs are in
/// place, and it is G.A.M.M.A. The rest stays as the author recommends.
fn answer(fomod: &mut Fomod, files: FileState) {
    let plain = |name: &str| name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let wanted = |name: &str| { let name = plain(name); name == "gamma" || name.contains("copied") };
    let mut asked = HashSet::new();
    // An answer can bring up further questions.
    while let Some(pick) = fomod.view(files).steps.iter().find_map(|step| {
        step.groups.iter().enumerate().find_map(|(g, group)| {
            group.choices.iter().enumerate().find(|(c, choice)| !choice.picked && wanted(&choice.name) && !asked.contains(&(step.index, g, *c))).map(|(c, _)| (step.index, g, c))
        })
    }) {
        asked.insert(pick);
        fomod.pick(pick.0, pick.1, pick.2);
    }
}

/// A change of xrRazom that only has to be put in place.
pub struct Made {
    id: u64,
    ready: PathBuf,
    game_ready: PathBuf,
    moves: Vec<Move>,
}

/// What `Plan::make` needs to know about the store, so that the store is free meanwhile.
pub struct Place {
    inst: Instance,
    id: u64,
    ready: PathBuf,
    files: Box<dyn Fn(&str) -> &'static str + Send>,
}

impl Place {
    pub fn of(store: &mut Store) -> Result<Self> {
        store.prepare()?;
        let id = store.next_id();
        Ok(Self { inst: store.inst.clone(), id, ready: store.ready_dir(id), files: Box::new(store.file_state()) })
    }
}

impl Plan {
    /// Tells one release from another: what is put in must be what the player saw.
    pub fn target(&self) -> &str {
        &self.razom.sha256
    }
    pub fn fetch(&self, shop: &Shop, job: &Job) -> Result<()> {
        shop.bring(&self.razom, job).map(|_| ())
    }

    /// Makes everything ready, which takes a while and changes nothing yet.
    pub fn make(&self, shop: &Shop, place: Place, job: &Job) -> Result<Made> {
        let Place { inst, id, ready, files } = place;
        let archive = shop.bring(&self.razom, job)?;
        let game_ready = inst.game_dir.join(".aez/ready").join(id.to_string());
        let title = "Chuẩn bị mod xrRazom";
        job.step(title, 0, 100);
        let mut package = Package::open(&inst, id, &archive, job.stop, &|percent| job.step(title, u64::from(percent), 100))?;
        let moves = self.mod_ready(&mut package, &files, &inst, &ready).and_then(|()| {
            job.check()?;
            match &self.change {
                Some(change) => shop.moves(change, &inst, id, &game_ready, job),
                None => Ok(vec![]),
            }
        });
        package.close();
        match moves {
            Ok(moves) => Ok(Made { id, ready, game_ready, moves }),
            Err(e) => {
                let _ = fs::remove_dir_all(&ready);
                let _ = fs::remove_dir_all(&game_ready);
                Err(e)
            }
        }
    }

    /// Puts it in, as one change.
    pub fn put(&self, shop: &Shop, store: &mut Store, made: Made, job: &Job) -> Result<()> {
        let label = format!("{UPGRADE_LABEL} {}", self.razom.version());
        // From here on it is quick, and stopping would only leave work behind.
        job.step("Lắp xrRazom", 0, 0);
        if let Err(e) = store.put_in_with(made.id, &self.preview.mod_name, made.moves, Some(label)) {
            store.drop_ready(&made.ready);
            store.drop_ready(&made.game_ready);
            return Err(e);
        }
        let _ = fs::remove_dir_all(&made.game_ready);
        shop.done(&self.razom, &store.inst.game_dir);
        crate::gamma::clear_shaders(&store.inst);
        job.log(Tone::Good, format!("xrRazom đã lên bản {}.", self.razom.version()));
        Ok(())
    }

    /// Puts the mod together with the author's own installer, and checks that nothing is missing.
    fn mod_ready(&self, package: &mut Package, files: FileState, inst: &Instance, ready: &Path) -> Result<()> {
        let changed = |detail: String| Error::with(
            format!("Bộ cài của xrRazom {} đã khác các bản trước nên app chưa tự cài được. Hãy tải nó về rồi kéo vào app để tự chọn.", self.razom.version()), detail);
        let Contents::Questions(fomod) = &mut package.plan else { return Err(changed("no questions".into())) };
        answer(fomod, files);
        package.build(ready, files)?;
        if let Some(rel) = self.files.lacks(ready) {
            return Err(changed(rel.clone()));
        }
        let meta = self.old.as_ref().and_then(|name| fs::read(inst.mod_dir(name).join("meta.ini")).ok());
        let (file, version) = (&self.razom.file, self.razom.version());
        let meta = match meta {
            Some(old) => ini::newer_meta(&String::from_utf8_lossy(&old), file, version),
            None => ini::new_meta(file, Some(version)),
        };
        fs::write(ready.join("meta.ini"), meta).explain("Không ghi được thông tin mod.")
    }
}
