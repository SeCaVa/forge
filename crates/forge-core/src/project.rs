//! A Forge project: a pokeemerald-expansion checkout plus a `forge/` folder.
//!
//! The decomp stays a normal decomp (Porymap can open it). Forge's own sources
//! (scenes, fakemon...) live under `forge/` and are turned into engine files at
//! build time.

use crate::error::{cause, ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::progress::{self, Git, Progress, Stage};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const ENGINE_REPO: &str = "https://github.com/rh-hideout/pokeemerald-expansion";
/// Engine version new projects are pinned to. Updating it is a deliberate change.
/// Projects made before keep the version their manifest names.
pub const ENGINE_TAG: &str = "expansion/1.18.0";
/// The same engine version with the whole game in Castilian Spanish.
pub const SPANISH_REPO: &str = "https://github.com/SeCaVa/pokeemerald-expansion-castellano";
pub const SPANISH_TAG: &str = "v0.3";
/// What takes to download either of the two, in bytes: git does not know it until it ends. To be looked at again when
/// their version changes (it is the size of `.git/objects/pack` in a new project).
const ENGINE_SIZE: u64 = 68_700_000;
/// The version of an engine that Forge did not download: nobody has said which it is.
pub const UNKNOWN_TAG: &str = "desconocida";
pub const MANIFEST: &str = "forge/proyecto.json";
pub const MANIFEST_FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Emerald,
    Firered,
}

impl Game {
    /// `make` goal for this game (empty = default target).
    pub fn make_goal(self) -> Option<&'static str> {
        match self {
            Game::Emerald => None,
            Game::Firered => Some("firered"),
        }
    }

    pub fn rom_name(self) -> &'static str {
        match self {
            Game::Emerald => "pokeemerald.gba",
            Game::Firered => "pokefirered.gba",
        }
    }

    /// ROM written by `make RELEASE=1`.
    pub fn release_rom_name(self) -> &'static str {
        match self {
            Game::Emerald => "pokeemerald-release.gba",
            Game::Firered => "pokefirered-release.gba",
        }
    }

    /// What the maps of this game have as their `region`.
    pub fn region(self) -> &'static str {
        match self {
            Game::Emerald => "REGION_HOENN",
            Game::Firered => "REGION_KANTO",
        }
    }

    /// Whether a map (its `map.json`) is part of this game. The engine carries the maps of the two games and
    /// builds only the ones of the game it is making: the rest are not in the ROM, and a door or an edge that
    /// leads to one of them leads nowhere. A map that does not say its region is built into both.
    pub fn has(self, map: &serde_json::Value) -> bool {
        map["region"].as_str().is_none_or(|r| r.is_empty() || r == self.region())
    }
}

/// The game a project starts from: the engine as it is published, or already translated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    /// The whole game in Castilian Spanish.
    #[default]
    Castellano,
    /// The engine as its authors publish it, in English.
    Ingles,
}

impl Base {
    /// Where a new project of this base is downloaded from.
    pub fn engine(self) -> Engine {
        let (repo, tag) = match self {
            Base::Castellano => (SPANISH_REPO, SPANISH_TAG),
            Base::Ingles => (ENGINE_REPO, ENGINE_TAG),
        };
        Engine { repo: repo.into(), tag: tag.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Engine {
    pub repo: String,
    pub tag: String,
}

impl Engine {
    /// The language of the game, going by where the engine came from. Anything
    /// that is not the Castilian translation counts as the English original.
    pub fn base(&self) -> Base {
        let from = |url: &str| url.trim().trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase();
        // Also when it was cloned some other way (`git@github.com:…`).
        let spanish = from(SPANISH_REPO);
        let path = spanish.trim_start_matches("https://github.com/");
        if from(&self.repo).ends_with(path) {
            Base::Castellano
        } else {
            Base::Ingles
        }
    }

    /// What takes to download it, in bytes, if it is one of the two that new projects are made from.
    fn size(&self) -> Option<u64> {
        let same = |e: Engine| e.repo == self.repo && e.tag == self.tag;
        [Base::Castellano, Base::Ingles].into_iter().any(|b| same(b.engine())).then_some(ENGINE_SIZE)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub name: String,
    pub game: Game,
    pub engine: Engine,
}

/// An open project. `root` is a path inside the host (see [`Host`]).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub root: String,
    pub manifest: Manifest,
    /// The language of the game it started from, told by the manifest.
    #[serde(default)]
    pub base: Base,
    /// How many files Forge has written to finish a change that was cut short, which the person has not been
    /// told of yet (see [`fs::together`]). Only [`open`] says it.
    #[serde(default)]
    pub finished: usize,
    /// What keeps a change that was cut short from being finished, if anything does (see
    /// [`fs::Saving::stuck`]). Only [`open`] says it.
    #[serde(default, skip_deserializing)]
    pub unfinished: Option<ForgeError>,
}

impl Project {
    pub fn new(root: String, manifest: Manifest) -> Self {
        let base = manifest.engine.base();
        Project { root, manifest, base, finished: 0, unfinished: None }
    }
}

/// Folder name for a project title: lowercase ASCII, digits and dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        let ch = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            c => c,
        };
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "proyecto".into()
    } else {
        out
    }
}

fn join(dir: &str, name: &str) -> String {
    format!("{}/{}", dir.trim_end_matches('/'), name)
}

pub(crate) fn read_manifest(host: &Host, root: &str) -> Result<Option<Manifest>> {
    let path = host.host_path(&join(root, MANIFEST));
    match fs::read_to_string(&path) {
        Ok(s) => Ok(Some(serde_json::from_str(&s)?)),
        Err(e) if fs::absent(&e) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn write_manifest(host: &Host, root: &str, m: &Manifest) -> Result<()> {
    fs::together(host, root, || {
        let mut text = serde_json::to_string_pretty(m)?;
        text.push('\n');
        fs::write(host.host_path(&join(root, MANIFEST)), text)?;
        Ok(())
    })
}

/// What a folder is called while the engine is being downloaded into it. No project can be called so: see [`slug`].
const DOWNLOADING: &str = ".descarga-de-forge";

/// Downloads the engine of `base` into `<parent>/<slug(name)>` and writes the manifest.
/// `on_line` receives git's progress output.
pub fn create(
    host: &Host,
    parent: &str,
    name: &str,
    game: Game,
    base: Base,
    on_line: impl FnMut(&str),
) -> Result<Project> {
    let engine = base.engine();
    download(host, parent, Manifest { format: MANIFEST_FORMAT, name: name.trim().to_string(), game, engine }, on_line)
}

fn download(host: &Host, parent: &str, manifest: Manifest, on_line: impl FnMut(&str)) -> Result<Project> {
    let root = placed(host, parent, &manifest.name, |half| {
        fetch(host, &manifest.engine, half, on_line)?;
        write_manifest(host, half, &manifest)
    })?;
    Ok(Project::new(root, manifest))
}

/// Makes the folder of a project called `name` in `parent`. It is filled next to where it goes (`fill` is told where)
/// and put in its place when it is whole: whatever cuts it short, there is no half project with the name the person
/// will ask for again.
pub(crate) fn placed(host: &Host, parent: &str, name: &str, fill: impl FnOnce(&str) -> Result<()>) -> Result<String> {
    let root = join(parent, &slug(name));
    let free = || match fs::exists(host.host_path(&root)) {
        false => Ok(()),
        true if whole(host, &root) => Err(ForgeError::new("project_exists", &root)),
        true => Err(ForgeError::new("folder_taken", &root)),
    };
    free()?;
    let half = format!("{root}{DOWNLOADING}");
    let made = host.command("mkdir", &["-p", "--", parent], None).output()?;
    if !made.status.success() {
        let said = String::from_utf8_lossy(&made.stderr).trim().to_string();
        return Err(ForgeError::new(cause(&said).unwrap_or("projects_folder"), said));
    }
    // Of a download that was cut short.
    let clean = || host.command("rm", &["-rf", "--", &half], None).status();
    clean()?;
    let done = fill(&half).and_then(|()| {
        free()?;
        // `-T`: never into a folder that has turned up there.
        let moved = host.command("mv", &["-T", "--", &half, &root], None).status()?;
        if moved.success() {
            Ok(())
        } else {
            Err(ForgeError::new("io", &root))
        }
    });
    if let Err(e) = done {
        let _ = clean();
        return Err(e);
    }
    Ok(root)
}

/// Downloads an engine, only its last version, into a folder that is not there yet.
pub(crate) fn fetch(host: &Host, engine: &Engine, into: &str, on_line: impl FnMut(&str)) -> Result<()> {
    let args = ["clone", "--progress", "--depth", "1", "--branch", &engine.tag, &engine.repo, into];
    run_git(host, &args, engine, on_line)
}

/// Runs a git that goes to the internet for an engine, telling what it says as it goes.
pub(crate) fn run_git(host: &Host, args: &[&str], engine: &Engine, mut on_line: impl FnMut(&str)) -> Result<()> {
    let mut git = host.command("git", args, None);
    // In English whatever the language of the computer is, to know how it goes and what it says when it fails.
    git.env("LC_ALL", "C.UTF-8").env("GIT_TERMINAL_PROMPT", "0");
    if matches!(host, Host::Wsl { .. }) {
        // What is set in Windows only gets into WSL if this says so.
        let theirs = std::env::var("WSLENV").map(|theirs| theirs + ":").unwrap_or_default();
        git.env("WSLENV", format!("{theirs}LC_ALL/u:GIT_TERMINAL_PROMPT/u"));
    }
    progress::tell(Some(Progress::at(Stage::Ask)));
    let hears = Git::new(engine.size());
    let mut why = engine.repo.clone();
    let ended = crate::build::follow(git, &mut |line| {
        progress::tell(hears.hear(line));
        if line.starts_with("fatal: ") {
            why = line.to_string();
        }
        on_line(line);
    })
    .map_err(|e| ForgeError::new("git_missing", e.to_string()))?;
    if ended.success() {
        return Ok(());
    }
    let denied = why.contains("Permission denied") || why.contains("Read-only file system");
    Err(ForgeError::new(cause(&why).unwrap_or(if denied { "projects_folder" } else { "clone_failed" }), why))
}

/// If there is a project in `root`, of Forge or a plain checkout of the engine.
fn whole(host: &Host, root: &str) -> bool {
    fs::exists(host.host_path(&join(root, MANIFEST))) || is_engine(host, root)
}

pub(crate) fn is_engine(host: &Host, root: &str) -> bool {
    ["Makefile", "data/maps/map_groups.json"].iter().all(|file| fs::exists(host.host_path(&join(root, file))))
}

/// Where a checkout that Forge did not make was downloaded from, if git knows.
pub(crate) fn origin(host: &Host, root: &str) -> Option<String> {
    if !fs::exists(host.host_path(&join(root, ".git"))) {
        return None;
    }
    let out = host.command("git", &["-C", root, "config", "--get", "remote.origin.url"], None).output().ok()?;
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !url.is_empty()).then_some(url)
}

/// Opens a project to show it to the person: [`open`], and then [`presented`].
pub fn present(host: &Host, root: &str) -> Result<Project> {
    Ok(presented(host, open(host, root)?))
}

/// A project that has been opened and is now going to be shown to the person: how its saving stands is asked
/// again, this time waiting for whoever is at the project, and what that says has been written counts as
/// seen. The next change they ask for is made, because they ask for it looking at the project as it now is.
///
/// It is the last thing done before the project is handed over: if anything fails after it, the person has
/// not seen what they are counted as having seen.
pub fn presented(host: &Host, project: Project) -> Project {
    // It opens all the same if it cannot be done now: it is tried again before the game is made.
    let _ = crate::owntiles::settled(host, &project.root);
    let fs::Saving { finished, stuck: unfinished } = fs::told(host, &project.root);
    Project { finished, unfinished, ..project }
}

/// Opens a Forge project, or adopts a plain expansion checkout.
///
/// It is also how the rest of Forge reads what a project is, in the middle of whatever it was asked: so it
/// does not count as telling the person anything (see [`present`]).
pub fn open(host: &Host, root: &str) -> Result<Project> {
    let root = root.trim_end_matches('/').to_string();
    if !fs::exists(host.host_path(&root)) {
        return Err(ForgeError::new("project_gone", root));
    }
    // Before anything of it is read: a change that was cut short is finished, so that what is shown is whole.
    let fs::Saving { finished, stuck: unfinished } = fs::finish(host, &root);
    if let Some(manifest) = read_manifest(host, &root)? {
        if manifest.format > MANIFEST_FORMAT {
            return Err(ForgeError::new("project_too_new", root));
        }
        return Ok(Project { finished, unfinished, ..Project::new(root, manifest) });
    }
    if !is_engine(host, &root) {
        return Err(ForgeError::new("not_a_project", root));
    }
    let name =
        Path::new(&root).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "proyecto".into());
    // Its own git says where it came from, and with that whether the game is already translated.
    // Downloaded without git, what its first town is called tells.
    let repo = origin(host, &root).unwrap_or_else(|| {
        let places = fs::read_to_string(host.host_path(&join(&root, "src/data/region_map/region_map_sections.json")));
        let spanish = places.is_ok_and(|text| text.to_lowercase().contains("\"villa raíz\""));
        if spanish { SPANISH_REPO } else { ENGINE_REPO }.into()
    });
    let manifest = Manifest {
        format: MANIFEST_FORMAT,
        name,
        game: Game::Emerald,
        engine: Engine { repo, tag: UNKNOWN_TAG.into() },
    };
    write_manifest(host, &root, &manifest)?;
    Ok(Project { finished, unfinished, ..Project::new(root, manifest) })
}

/// The language of the game of the project at `root`: English unless its manifest says otherwise.
pub fn base_of(host: &Host, root: &str) -> Base {
    kind_of(host, root).1
}

/// The game of the project at `root`: Emerald unless its manifest says otherwise.
pub fn game_of(host: &Host, root: &str) -> Game {
    kind_of(host, root).0
}

/// The game of the project at `root` and the language it started from, read in one go.
pub fn kind_of(host: &Host, root: &str) -> (Game, Base) {
    match read_manifest(host, root.trim_end_matches('/')) {
        Ok(Some(manifest)) => (manifest.game, manifest.engine.base()),
        _ => (Game::Emerald, Base::Ingles),
    }
}

impl Project {
    pub fn rom_path(&self) -> String {
        join(&self.root, self.manifest.game.rom_name())
    }

    /// The ROM that gets exported: no debug menus, optimised.
    pub fn release_rom_path(&self) -> String {
        join(&self.root, self.manifest.game.release_rom_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("Mi Aventura en Hoenn"), "mi-aventura-en-hoenn");
        assert_eq!(slug("  ¡Pequeño Año!  "), "pequeno-ano");
        assert_eq!(slug("***"), "proyecto");
    }

    #[test]
    fn adopts_plain_decomp_and_reopens() {
        let tmp = std::env::temp_dir().join(format!("forge-test-{}", std::process::id()));
        fs::create_dir_all(tmp.join("data/maps")).unwrap();
        fs::write(tmp.join("Makefile"), "").unwrap();
        fs::write(tmp.join("data/maps/map_groups.json"), "{}").unwrap();
        let host = Host::Native;
        let root = tmp.to_string_lossy().into_owned();
        let p = open(&host, &root).unwrap();
        assert_eq!((p.manifest.game, p.base), (Game::Emerald, Base::Ingles));
        assert!(tmp.join(MANIFEST).exists());
        let again = open(&host, &root).unwrap();
        assert_eq!(again.manifest.name, p.manifest.name);
        // The translated one without its git, as it comes in a ZIP file.
        fs::remove_dir_all(tmp.join("forge")).unwrap();
        fs::create_dir_all(tmp.join("src/data/region_map")).unwrap();
        let places = "{ \"map_sections\": [{ \"id\": \"MAPSEC_LITTLEROOT_TOWN\", \"name\": \"Villa Raíz\" }] }";
        fs::write(tmp.join("src/data/region_map/region_map_sections.json"), places).unwrap();
        assert_eq!(open(&host, &root).unwrap().base, Base::Castellano);
        fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn a_download_is_whole_or_is_not_there() {
        let tmp = std::env::temp_dir().join(format!("forge-descarga-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let (from, to) = (tmp.join("motor"), tmp.join("proyectos"));
        fs::create_dir_all(from.join("data/maps")).unwrap();
        fs::write(from.join("Makefile"), "").unwrap();
        fs::write(from.join("data/maps/map_groups.json"), "{}").unwrap();
        for args in [
            &["init", "-q"][..],
            &["add", "Makefile", "data"],
            &["-c", "user.name=x", "-c", "user.email=x@example.org", "commit", "-q", "-m", "x"],
            &["tag", "v1"],
        ] {
            assert!(Host::Native.command("git", args, from.to_str()).status().unwrap().success());
        }
        let parent = to.to_string_lossy().into_owned();
        let make = |repo: &Path, tag: &str| {
            let engine = Engine { repo: format!("file://{}", repo.display()), tag: tag.into() };
            let manifest = Manifest { format: MANIFEST_FORMAT, name: "Mi Juego".into(), game: Game::Firered, engine };
            download(&Host::Native, &parent, manifest, |_| {})
        };
        let inside = || {
            let mut names: Vec<_> =
                std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        // There is no such version: nothing is left of it, and what git said is told.
        let none = make(&from, "v2").unwrap_err();
        assert_eq!(none.code, "clone_failed");
        assert!(none.detail.starts_with("fatal: Remote branch v2 not found"), "{}", none.detail);
        assert!(inside().is_empty(), "{:?}", inside());
        // Forge closed in the middle of a download: the next one starts anew.
        let half = to.join(format!("mi-juego{DOWNLOADING}"));
        fs::create_dir_all(half.join(".git")).unwrap();
        fs::write(half.join(".git/HEAD"), "ref").unwrap();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let to_seen = seen.clone();
        let p = progress::watch(move |p| to_seen.borrow_mut().push((p.stage, p.part)), || make(&from, "v1")).unwrap();
        assert_eq!(seen.borrow()[0], (Stage::Ask, None));
        assert!(seen.borrow().iter().any(|(stage, _)| *stage == Stage::Fetch), "{:?}", seen.borrow());
        assert_eq!(inside(), ["mi-juego"]);
        assert_eq!(p.root, format!("{parent}/mi-juego"));
        let again = open(&Host::Native, &p.root).unwrap();
        assert_eq!((again.manifest.name.as_str(), again.manifest.game), ("Mi Juego", Game::Firered));
        // The name is taken, by a project or by something that is not one; nobody touches it.
        assert_eq!(make(&from, "v1").unwrap_err().code, "project_exists");
        std::fs::remove_file(to.join("mi-juego").join(MANIFEST)).unwrap();
        std::fs::remove_file(to.join("mi-juego/Makefile")).unwrap();
        assert_eq!(make(&from, "v1").unwrap_err().code, "folder_taken");
        assert_eq!(inside(), ["mi-juego"]);
        assert!(to.join("mi-juego/data/maps/map_groups.json").exists());
        // Where projects go there is no room for a folder: it is not the connection.
        let nowhere = to.join("mi-juego/data/maps/map_groups.json/juegos");
        let engine = Engine { repo: format!("file://{}", from.display()), tag: "v1".into() };
        let manifest = Manifest { format: MANIFEST_FORMAT, name: "Otro".into(), game: Game::Emerald, engine };
        let refused = download(&Host::Native, nowhere.to_str().unwrap(), manifest, |_| {}).unwrap_err();
        assert_eq!(refused.code, "projects_folder");
        assert!(refused.detail.contains("Not a directory"), "{}", refused.detail);
        fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn bases() {
        // New projects: the translated game unless the person asks for the original.
        assert_eq!(Base::default(), Base::Castellano);
        let (es, en) = (Base::Castellano.engine(), Base::Ingles.engine());
        assert_eq!((es.repo.as_str(), es.tag.as_str()), (SPANISH_REPO, SPANISH_TAG));
        assert_eq!((en.repo.as_str(), en.tag.as_str()), (ENGINE_REPO, ENGINE_TAG));
        assert_eq!((es.base(), en.base()), (Base::Castellano, Base::Ingles));
        assert_eq!(serde_json::to_string(&Base::Ingles).unwrap(), "\"ingles\"");
        // However the translation was downloaded, and whatever version of it.
        let from = |repo: &str| Engine { repo: repo.into(), tag: "v9".into() }.base();
        assert_eq!(from("git@github.com:SeCaVa/pokeemerald-expansion-castellano.git"), Base::Castellano);
        assert_eq!(from("https://github.com/secava/pokeemerald-expansion-castellano/"), Base::Castellano);
        // Projects made before there was a choice, other people's engines and no engine named at all.
        assert_eq!(from(ENGINE_REPO), Base::Ingles);
        assert_eq!(from("https://example.org/otro/pokeemerald-expansion"), Base::Ingles);
        assert_eq!(from(""), Base::Ingles);
    }

    #[test]
    fn old_and_new_manifests_open() {
        let tmp = std::env::temp_dir().join(format!("forge-bases-{}", std::process::id()));
        let host = Host::Native;
        for (repo, tag, base) in [
            (ENGINE_REPO, "expansion/1.17.1", Base::Ingles),
            (ENGINE_REPO, ENGINE_TAG, Base::Ingles),
            (SPANISH_REPO, SPANISH_TAG, Base::Castellano),
        ] {
            fs::create_dir_all(tmp.join("forge")).unwrap();
            let manifest =
                format!("{{\"format\":1,\"name\":\"Prueba\",\"game\":\"firered\",\"engine\":{{\"repo\":\"{repo}\",\"tag\":\"{tag}\"}}}}");
            fs::write(tmp.join(MANIFEST), &manifest).unwrap();
            let p = open(&host, &tmp.to_string_lossy()).unwrap();
            assert_eq!((p.base, p.manifest.engine.tag.as_str(), p.manifest.game), (base, tag, Game::Firered));
            assert_eq!(base_of(&host, &tmp.to_string_lossy()), base);
            // Opening changes nothing in the file, and the interface is told the base.
            assert_eq!(fs::read_to_string(tmp.join(MANIFEST)).unwrap(), manifest);
            assert_eq!(serde_json::to_value(&p).unwrap()["base"], serde_json::to_value(base).unwrap());
        }
        fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(base_of(&host, &tmp.to_string_lossy()), Base::Ingles);
    }

    #[test]
    fn rejects_random_folder() {
        let tmp = std::env::temp_dir().join(format!("forge-empty-{}", std::process::id()));
        fs::create_dir_all(&tmp).unwrap();
        let err = open(&Host::Native, &tmp.to_string_lossy()).unwrap_err();
        assert_eq!(err.code, "not_a_project");
        fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(open(&Host::Native, &tmp.to_string_lossy()).unwrap_err().code, "project_gone");
    }
}
