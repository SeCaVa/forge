//! A project in one file, to take it somewhere else: a ZIP with what is different from the engine it started from and
//! what engine that is. Whoever opens it downloads the engine again and has everything put on top.
//!
//! Without a way to know what the engine was (it is none of the two that Forge starts projects with, which are there
//! for anybody to download, or there is no internet to ask), the file has the whole project: it is big, and nothing of
//! it is missing.
//!
//! It is an ordinary ZIP file: with a Forge that cannot open it, or with none at all, the files are there to be taken
//! out with any program.

use super::store::{ran, Diff, Store};
use super::zip::{Archive, Entry, Writer};
use super::{millis, store, theirs, FORGE};
use crate::error::{cause, ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::project::{self, Base, Engine, Game, Manifest, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;
/// What the file is, for whoever opens it with Forge.
const HEAD: &str = "forge-proyecto.json";
/// And for whoever opens it with something else.
const README: &str = "LEEME.txt";
/// The folder of the files of the project inside it.
const FILES: &str = "proyecto/";
/// Files read, or written, in one go.
const BATCH: usize = 400;
/// What goes to the project at a time, more or less.
const BATCH_BYTES: usize = 32 << 20;
/// With more files than these that are the same but for who may run them, it is the disk that says so of all of them.
const RUNS_MAX: usize = 500;

/// The engine of a project, down to the last file.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Origin {
    repo: String,
    tag: String,
    commit: String,
    tree: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Head {
    format: u32,
    forge: String,
    /// When it was made, in milliseconds since 1970.
    at: u64,
    name: String,
    game: Game,
    /// None if every file of the project is here.
    engine: Option<Origin>,
    /// The engine it says it is, for whoever has to be told.
    from: Engine,
    /// How many files there are: with one less, somebody has taken it out.
    files: usize,
    /// What the engine has and the project does not.
    removed: Vec<String>,
    /// The files that can be run, and the ones of the engine that cannot any more.
    runs: Vec<String>,
    still: Vec<String>,
}

/// What would go into the file.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    /// Files of the game that are the person's or have changed.
    pub files: usize,
    /// What there is in the folder of the project that is not of the game: whole folders, and files on their own.
    pub loose: Vec<String>,
    /// All the engine goes with it, because there is no telling it apart from what is the person's.
    pub whole: bool,
}

/// The file that has been made.
#[derive(Debug, Clone, Serialize)]
pub struct Packed {
    pub path: String,
    pub bytes: u64,
    pub files: usize,
    pub whole: bool,
}

/// What a file has inside, before opening it.
#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub name: String,
    /// What it would be called here: another name if there is a project called so already.
    pub suggested: String,
    pub game: Game,
    pub base: Base,
    pub at: u64,
    pub files: usize,
    /// The engine is in it: nothing has to be downloaded.
    pub whole: bool,
    /// Where the engine is downloaded from, when it is none of the two that Forge starts projects with.
    pub elsewhere: Option<String>,
}

/// Whether anybody can download from there, and only download: nothing but a plain address of the web, with no name
/// or password of anyone in it.
fn public(url: &str) -> bool {
    let plain = |rest: &str| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || "/.-_~".contains(c));
    url.strip_prefix("https://").is_some_and(plain) || cfg!(test) && url.strip_prefix("file://").is_some_and(plain)
}

/// An address without what changes nothing of where it goes.
fn place(url: &str) -> String {
    url.trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase()
}

/// Whether it is one of the two engines that Forge starts projects with. Of any other place nobody knows if others can
/// download from it, nor for how long.
fn known(url: &str) -> bool {
    [Base::Castellano, Base::Ingles].iter().any(|b| place(&b.engine().repo) == place(url))
}

/// A name that git takes for a name, and never for an option or for something else.
fn tag_ok(tag: &str) -> bool {
    !tag.starts_with(['-', '/', '.'])
        && !tag.is_empty()
        && !tag.contains("..")
        && tag.chars().all(|c| c.is_ascii_alphanumeric() || "/.-_+".contains(c))
}

fn hash_ok(hash: &str) -> bool {
    hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The name of what an empty project would be: git knows it without anybody having written it.
const EMPTY: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The engine of the project, once the store has it. What the project's own git knows comes first: a project that
/// Forge downloaded has the tag it was downloaded with, and in one that was brought from elsewhere the engine is the
/// last thing in its history that is also where it came from, if that is still the same place.
const FROM_GIT: &str = r#"[ -e .git ] || exit 0;
own() { git -c core.hooksPath=/dev/null -c core.fsmonitor=false "$@"; };
C=$(own rev-parse -q --verify "refs/tags/$3^{commit}" 2> /dev/null) || {
  if [ -n "$4" ] && [ -n "$(own for-each-ref --count=1 refs/remotes/origin 2> /dev/null)" ]; then
    C=$(own rev-list --boundary HEAD --not --remotes=origin 2> /dev/null | sed -n 's/^-//p' | head -n 1);
    [ -n "$C" ] || C=$(own rev-parse -q --verify 'HEAD^{commit}' 2> /dev/null);
  fi;
};
[ -n "$C" ] || exit 0;
T=$(own rev-parse -q --verify "$C^{tree}") || exit 0;
if ! g rev-list --objects --quiet "$T" 2> /dev/null; then
  own update-ref refs/forge/motor "$C" && g fetch -q --no-tags --depth 1 "file://$PWD" +refs/forge/motor:refs/motor/base 2> /dev/null;
  own update-ref -d refs/forge/motor;
  g rev-list --objects --quiet "$T" 2> /dev/null || exit 0;
fi;
echo "$C $T""#;

fn origin(s: &Store, engine: &Engine, on_line: &mut impl FnMut(&str)) -> Result<Option<Origin>> {
    let there = known(&engine.repo) || cfg!(test) && engine.repo.starts_with("file://");
    if !there || !public(&engine.repo) || !tag_ok(&engine.tag) {
        return Ok(None);
    }
    let of = |out: Vec<u8>| {
        let said = String::from_utf8_lossy(&out).into_owned();
        let (commit, tree) = said.trim().split_once(' ')?;
        let Engine { repo, tag } = engine.clone();
        (hash_ok(commit) && hash_ok(tree)).then(|| Origin { repo, tag, commit: commit.into(), tree: tree.into() })
    };
    let same = project::origin(s.host, s.root).is_some_and(|url| place(&url) == place(&engine.repo));
    if let Some(found) = of(s.run(FROM_GIT, &["", "", &engine.tag, if same { "same" } else { "" }], Vec::new())?) {
        return Ok(Some(found));
    }
    // Its git is gone. The engine is asked for again, to compare: without it, everything is the person's.
    let dir = format!("--git-dir={}/{}", s.root, super::store::DIR);
    let from = format!("+refs/tags/{}:refs/motor/base", engine.tag);
    let args = [&dir, "fetch", "--progress", "--depth", "1", "--no-tags", &engine.repo, &from];
    if engine.tag == project::UNKNOWN_TAG || project::run_git(s.host, &args, engine, on_line).is_err() {
        return Ok(None);
    }
    let out = s.run(r#"echo $(g rev-parse 'refs/motor/base^{commit}' 'refs/motor/base^{tree}')"#, &[], Vec::new())?;
    Ok(of(out))
}

/// The endings of the files that the engine wants with the line ends of Windows, by its own list.
fn windows_ends(attributes: &str) -> Vec<String> {
    let crlf = attributes.lines().filter(|l| l.split_whitespace().any(|word| word == "eol=crlf"));
    crlf.filter_map(|l| Some(l.split_whitespace().next()?.strip_prefix('*')?.to_string())).collect()
}

/// What the project has different from its engine, which git keeps with other line ends than it leaves on the disk.
fn mine(s: &Store, engine: Option<&Origin>, now: &str) -> Result<Vec<Diff>> {
    let base = engine.map_or(EMPTY, |e| &e.tree);
    let mut all = s.diffs(&[(base, now)])?.remove(0);
    all.retain(|d| !d.odd());
    if engine.is_none() {
        return Ok(all);
    }
    let attributes = s.contents(&[&format!("{base}:.gitattributes")]).unwrap_or_default();
    let ends = windows_ends(&String::from_utf8_lossy(attributes.first().map_or(&[], Vec::as_slice)));
    let (doubtful, mut sure): (Vec<Diff>, Vec<Diff>) = all.into_iter().partition(|d| {
        d.from.is_some() && d.to.is_some() && !d.same_contents() && ends.iter().any(|end| d.path.ends_with(end))
    });
    for some in doubtful.chunks(BATCH * 10) {
        let side = |pick: fn(&Diff) -> &Option<(u32, String)>| {
            s.contents(&some.iter().filter_map(|d| Some(pick(d).as_ref()?.1.as_str())).collect::<Vec<_>>())
        };
        let (before, after) = (side(|d| &d.from)?, side(|d| &d.to)?);
        for ((d, before), after) in some.iter().zip(before).zip(after) {
            let mut out = Vec::with_capacity(after.len());
            before.iter().for_each(|b| if *b == b'\n' { out.extend(b"\r\n") } else { out.push(*b) });
            if out != after {
                sure.push(d.clone());
            }
        }
    }
    sure.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(sure)
}

/// All that is needed to make the file, or to say what it would have.
struct Work<'a> {
    s: Store<'a>,
    manifest: Manifest,
    engine: Option<Origin>,
    game: Vec<Diff>,
    loose: Vec<Diff>,
}

fn work<'a>(host: &'a Host, root: &'a str, on_line: &mut impl FnMut(&str)) -> Result<Work<'a>> {
    let s = store(host, root);
    s.prime()?;
    let manifest = project::read_manifest(host, s.root)?.ok_or_else(|| ForgeError::new("not_a_project", root))?;
    let engine = origin(&s, &manifest.engine, on_line)?;
    let now = fs::still(host, root, || s.now())?;
    let all = mine(&s, engine.as_ref(), &now)?;
    let top = s.top();
    let (loose, game) = all.into_iter().partition(|d| theirs(&d.path, &top));
    Ok(Work { s, manifest, engine, game, loose })
}

/// What the file of a project would have.
pub fn plan(host: &Host, root: &str, mut on_line: impl FnMut(&str)) -> Result<Plan> {
    let w = work(host, root, &mut on_line)?;
    let there = |d: &&Diff| d.to.is_some() && !d.same_contents();
    let loose: BTreeSet<&str> =
        w.loose.iter().filter(there).map(|d| d.path.split('/').next().unwrap_or(&d.path)).collect();
    Ok(Plan {
        files: w.game.iter().filter(there).count(),
        loose: loose.into_iter().map(str::to_string).collect(),
        whole: w.engine.is_none(),
    })
}

/// In the two languages of Forge: whoever gets the file may have it in the other one.
fn readme(head: &Head) -> String {
    let (engine, engine_en) = match &head.engine {
        Some(e) => {
            let from = format!("{} ({}, {})", e.repo, e.tag, e.commit);
            let es = format!(
                "Aquí solo está lo que el proyecto tiene de distinto del motor con el que se hizo, que es este:\r\n\r\n  \
                 {from}\r\n\r\nSin Forge: descarga ese motor, copia encima lo que hay en la carpeta «proyecto» y quita \
                 lo que\r\n«{HEAD}» tiene en «removed»."
            );
            let en = format!(
                "This only has what is different in the project from the engine it was made with, which is this one:\
                 \r\n\r\n  {from}\r\n\r\nWithout Forge: download that engine, copy what is in the “proyecto” folder \
                 over it, and delete what\r\n“{HEAD}” has in “removed”."
            );
            (es, en)
        }
        None => (
            "La carpeta «proyecto» tiene el proyecto entero, con su motor.".into(),
            "The “proyecto” folder has the whole project, with its engine.".into(),
        ),
    };
    format!(
        "{name}\r\n\r\nEs un proyecto de SeCaVa Forge. Para seguir con él: abre Forge y elige «Abrir un proyecto guardado \
         en un archivo».\r\n\r\n{engine}\r\n\r\nNO ES PARA PUBLICARLO. Lleva el juego por dentro, y puede llevar cosas \
         que no son tuyas. Lo que se publica es el parche\r\nque hace el botón «Compartir».\r\n\r\n\
         ----------------------------------------\r\n\r\nThis is a SeCaVa Forge project. To go on with it: open Forge and \
         choose “Open a project saved in a file”.\r\n\r\n{engine_en}\r\n\r\nDO NOT PUBLISH IT. It has the game inside, and it may have \
         things that are not yours. What you publish is the patch\r\nthat the “Share” button makes.\r\n",
        name = head.name
    )
}

/// Where the file goes, which is outside of the project: inside, every copy of it would have the file in it.
fn target(host: &Host, root: &str, to: &str) -> Result<PathBuf> {
    let mut path = PathBuf::from(to);
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        path.as_mut_os_string().push(".zip");
    }
    let folder = path.parent().filter(|p| path.is_absolute() && !p.as_os_str().is_empty());
    let folder = folder.ok_or_else(|| ForgeError::new("pack_folder", to))?;
    let real = |p: &Path| std::fs::canonicalize(p).map_err(|e| ForgeError::new("pack_folder", e.to_string()));
    if real(folder)?.starts_with(real(&host.host_path(root.trim_end_matches('/')))?) || path.is_dir() {
        return Err(ForgeError::new("pack_folder", to));
    }
    Ok(path)
}

/// Makes the file of a project at `to` (a path of the person's own computer), with what is not of the game too if
/// `loose`. A file that was there stays as it was until the new one is whole.
pub fn save(host: &Host, root: &str, to: &str, loose: bool, mut on_line: impl FnMut(&str)) -> Result<Packed> {
    let path = target(host, root, to)?;
    let mut w = work(host, root, &mut on_line)?;
    if loose {
        w.game.append(&mut w.loose);
        w.game.sort_by(|a, b| a.path.cmp(&b.path));
    }
    let there: Vec<(&str, &str)> = w
        .game
        .iter()
        .filter(|d| !d.same_contents())
        .filter_map(|d| Some((d.path.as_str(), d.to.as_ref()?.1.as_str())))
        .collect();
    if let Some(d) = w.game.iter().find(|d| !inside(&d.path)) {
        return Err(ForgeError::new("pack_name", &d.path));
    }
    let runs = |side: &Option<(u32, String)>| side.as_ref().is_some_and(|(mode, _)| *mode == 0o100755);
    let named = |some: Vec<&Diff>| some.into_iter().map(|d| d.path.clone()).collect::<Vec<_>>();
    // The same file, but for who may run it. All of them at once is a disk that says the same of every file.
    let (same, new): (Vec<&Diff>, Vec<&Diff>) = w.game.iter().partition(|d| d.same_contents());
    let same = if same.len() > RUNS_MAX { Vec::new() } else { same };
    let (now, still): (Vec<&Diff>, Vec<&Diff>) = same.into_iter().partition(|d| runs(&d.to));
    let head = Head {
        format: FORMAT,
        forge: FORGE.into(),
        at: millis(),
        name: w.manifest.name.clone(),
        game: w.manifest.game,
        engine: w.engine.clone(),
        from: w.manifest.engine.clone(),
        files: there.len(),
        removed: named(new.iter().filter(|d| d.to.is_none()).copied().collect()),
        runs: named(new.into_iter().filter(|d| runs(&d.to)).chain(now).collect()),
        still: named(still),
    };
    let half = path.with_file_name(format!(".forge-{}.tmp", std::process::id()));
    let made = (|| {
        let mut zip = Writer::new(std::io::BufWriter::new(std::fs::File::create(&half)?));
        zip.add(README, readme(&head).as_bytes())?;
        zip.add(HEAD, (serde_json::to_string_pretty(&head)? + "\n").as_bytes())?;
        for some in there.chunks(BATCH) {
            let contents = w.s.contents(&some.iter().map(|(_, id)| *id).collect::<Vec<_>>())?;
            for ((path, _), bytes) in some.iter().zip(contents) {
                zip.add(&format!("{FILES}{path}"), &bytes)?;
            }
        }
        let file = zip.finish()?.into_inner().map_err(|e| ForgeError::from(e.into_error()))?;
        file.sync_all()?;
        drop(file);
        // What is on the disk is read back whole before anybody trusts it.
        let mut again = Opened::from(&half)?;
        again.check()?;
        std::fs::rename(&half, &path)?;
        Ok(std::fs::metadata(&path)?.len())
    })();
    let bytes = made.map_err(|e: ForgeError| {
        let _ = std::fs::remove_file(&half);
        match e.code {
            "io" => ForgeError::new(cause(&e.detail).unwrap_or("pack_write"), e.detail),
            _ => e,
        }
    })?;
    Ok(Packed { path: path.to_string_lossy().into_owned(), bytes, files: there.len(), whole: w.engine.is_none() })
}

/// A file that has been opened, with everything it says looked at.
struct Opened {
    zip: Archive<std::io::BufReader<std::fs::File>>,
    head: Head,
    /// The files of the project, by their names in it.
    files: Vec<(String, Entry)>,
}

fn bad(what: impl Into<String>) -> ForgeError {
    ForgeError::new("pack_bad", what)
}

/// A part of a name as the least careful of the disks understands it: capital letters are the same as small ones;
/// Windows takes no notice of the dots and spaces it ends with, nor of what comes after a colon; and a Mac, of the
/// letters that are not seen.
fn plain(part: &str) -> String {
    let unseen = |c: &char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    // To capitals first: there are letters that only turn into plain ones that way.
    let all: String =
        part.chars().filter(|c| !unseen(c)).flat_map(char::to_uppercase).flat_map(char::to_lowercase).collect();
    all.split(':').next().unwrap_or_default().trim_end_matches(['.', ' ']).to_string()
}

/// Whether a name is one of a file inside a project, and not one that leads out of it, or into what is not for anybody
/// to bring: its git, the copies, a change half written, what the compiler makes.
fn inside(path: &str) -> bool {
    let parts: Vec<String> = path.split('/').map(plain).collect();
    let good = |p: &String| !p.is_empty() && p != ".git" && !p.starts_with("git~");
    let name = parts.join("/");
    let own = [super::store::DIR, "build"]
        .iter()
        .any(|own| name.strip_prefix(own).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')));
    // The second is how Windows calls it when it wants a short name.
    let own = own || name.starts_with(fs::NOTE) || name.starts_with("forge/pendie~");
    let drive = path.as_bytes().get(1) == Some(&b':');
    !own && !drive && !path.contains(['\\', '\0', '\n', '\r']) && parts.iter().all(good)
}

impl Opened {
    fn from(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path).map_err(|e| ForgeError::new("pack_read", e.to_string()))?;
        let mut zip = Archive::open(std::io::BufReader::new(file))?;
        // Compressed again by hand it may be inside of a folder.
        let first = zip.entries.iter().filter(|e| e.name == HEAD || e.name.ends_with(&format!("/{HEAD}")));
        let first = first.min_by_key(|e| e.name.len()).cloned().ok_or_else(|| ForgeError::new("pack_other", ""))?;
        let around = first.name.strip_suffix(HEAD).unwrap_or_default().to_string();
        let text = zip.read(&first)?;
        let format = serde_json::from_slice::<serde_json::Value>(&text).ok().and_then(|v| v["format"].as_u64());
        if format.is_some_and(|f| f > FORMAT.into()) {
            return Err(ForgeError::new("pack_newer", ""));
        }
        let head: Head = serde_json::from_slice(&text).map_err(|e| bad(e.to_string()))?;
        let files: Vec<(String, Entry)> = zip
            .entries
            .iter()
            .filter(|e| !e.name.ends_with('/'))
            .filter_map(|e| Some((e.name.strip_prefix(&around)?.strip_prefix(FILES)?.to_string(), e.clone())))
            .collect();
        let engine = head.engine.as_ref().map_or(Ok(()), |e| {
            let ok = public(&e.repo) && tag_ok(&e.tag) && hash_ok(&e.commit) && hash_ok(&e.tree);
            ok.then_some(()).ok_or_else(|| bad(&e.repo))
        });
        engine?;
        let named = files.iter().map(|(name, _)| name).chain(&head.removed).chain(&head.runs).chain(&head.still);
        if let Some(out) = named.into_iter().find(|name| !inside(name)) {
            return Err(bad(out));
        }
        let names: BTreeSet<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        if names.len() != files.len() || files.len() != head.files {
            return Err(bad(format!("{} / {}", names.len(), head.files)));
        }
        let folders = names.iter().flat_map(|n| n.match_indices('/').map(|(at, _)| &n[..at]));
        if let Some(both) = folders.into_iter().find(|folder| names.contains(folder)) {
            return Err(bad(both));
        }
        Ok(Opened { zip, head, files })
    }

    /// Reads all of it: what is broken is found before anything is done with the rest.
    fn check(&mut self) -> Result<()> {
        self.files.iter().try_for_each(|(_, entry)| self.zip.read(entry).map(drop))
    }

    /// The project it is, by its own file.
    fn manifest(&mut self) -> Result<Manifest> {
        let at = self.files.iter().find(|(name, _)| name == project::MANIFEST);
        let entry = at.ok_or_else(|| bad(project::MANIFEST))?.1.clone();
        let manifest: Manifest = serde_json::from_slice(&self.zip.read(&entry)?).map_err(|e| bad(e.to_string()))?;
        if manifest.format > project::MANIFEST_FORMAT {
            return Err(ForgeError::new("project_too_new", ""));
        }
        Ok(manifest)
    }
}

/// What is in the file of a project, without opening it yet. `parent` is where projects are.
pub fn look(host: &Host, parent: &str, path: &str) -> Result<Found> {
    let mut o = Opened::from(Path::new(path))?;
    let manifest = o.manifest()?;
    let taken = |name: &str| fs::exists(host.host_path(&format!("{parent}/{}", project::slug(name))));
    let name = manifest.name.clone();
    let other = |n: &usize| !taken(&format!("{name} {n}"));
    let suggested = match taken(&name) {
        true => (2..100).find(other).map_or(name.clone(), |n| format!("{name} {n}")),
        false => name.clone(),
    };
    Ok(Found {
        name,
        suggested,
        game: manifest.game,
        base: manifest.engine.base(),
        at: o.head.at,
        files: o.files.len(),
        whole: o.head.engine.is_none(),
        elsewhere: o.head.engine.as_ref().filter(|e| !known(&e.repo)).map(|e| e.repo.clone()),
    })
}

/// One file as `tar` takes it, which is how many get into WSL in one go.
fn tar(out: &mut Vec<u8>, path: &str, bytes: &[u8]) {
    let mut one = |name: &[u8], kind: u8, bytes: &[u8]| {
        let mut head = [0u8; 512];
        let short = name.len().min(100);
        head[..short].copy_from_slice(&name[..short]);
        head[100..107].copy_from_slice(b"0000644");
        head[108..115].copy_from_slice(b"0000000");
        head[116..123].copy_from_slice(b"0000000");
        head[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
        head[136..147].copy_from_slice(b"00000000000");
        head[156] = kind;
        head[257..265].copy_from_slice(b"ustar  \0");
        head[148..156].copy_from_slice(b"        ");
        let sum: u32 = head.iter().map(|b| u32::from(*b)).sum();
        head[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        out.extend(head);
        out.extend(bytes);
        out.resize(out.len().next_multiple_of(512), 0);
    };
    if path.len() > 100 {
        one(b"././@LongLink", b'L', &[path.as_bytes(), b"\0"].concat());
    }
    one(path.as_bytes(), b'0', bytes);
}

/// Runs something in the folder of a project that is being made.
fn at(host: &Host, dir: &str, script: &str, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>> {
    let all: Vec<&str> = ["-c", script, "forge"].into_iter().chain(args.iter().copied()).collect();
    let (ended, out, said) = ran(host.command("sh", &all, Some(dir)), input)?;
    if ended.success() {
        return Ok(out);
    }
    Err(ForgeError::new(cause(&said).unwrap_or("pack_unpack"), said))
}

/// Leaves in `half` the engine the project started from, the very same.
fn engine(host: &Host, half: &str, engine: &Origin, on_line: &mut impl FnMut(&str)) -> Result<()> {
    let Origin { repo, tag, commit, tree } = engine;
    let engine = Engine { repo: repo.clone(), tag: tag.clone() };
    let same = || -> Result<bool> {
        let out = at(host, half, "git rev-parse -q --verify 'HEAD^{tree}' || true", &[], Vec::new())?;
        Ok(String::from_utf8_lossy(&out).trim() == tree)
    };
    if tag != project::UNKNOWN_TAG {
        project::fetch(host, &engine, half, &mut *on_line)?;
        if same()? {
            return Ok(());
        }
    } else {
        at(host, "/", "git init -q -- \"$1\" && git -C \"$1\" remote add origin \"$2\"", &[half, repo], Vec::new())?;
    }
    // The name is on another version now, or there never was one: that very version is asked for.
    let moved = |e: ForgeError| match e.code {
        "clone_failed" => ForgeError::new("pack_engine", e.detail),
        _ => e,
    };
    project::run_git(host, &["-C", half, "fetch", "--progress", "--depth", "1", "origin", commit], &engine, on_line)
        .map_err(moved)?;
    let checkout =
        "git checkout -q --force --detach \"$1\" && git update-ref refs/remotes/origin/forge-motor \"$1\" && \
                    { git tag -d \"$2\" > /dev/null 2>&1; git clean -q -d -f -x; }";
    at(host, half, checkout, &[commit, tag], Vec::new())?;
    match same()? {
        true => Ok(()),
        false => Err(ForgeError::new("pack_engine", commit)),
    }
}

/// Makes sure that an engine that has just been downloaded is only files, and none where the file of a project cannot
/// have any. Whoever made that file says which engine it is, and it may be one of their own: through a link of it, what
/// the project takes away, brings or changes would be something of the person's anywhere in their computer. The engines
/// there are have no links.
fn only_files(host: &Host, half: &str) -> Result<()> {
    let all = at(host, half, "git ls-tree -r -z HEAD", &[], Vec::new())?;
    for one in all.split(|b| *b == 0).filter(|one| !one.is_empty()) {
        let one = String::from_utf8_lossy(one);
        let (kind, name) = one.split_once('\t').ok_or_else(|| bad(one.as_ref()))?;
        if !kind.starts_with("100") {
            return Err(ForgeError::new("pack_link", name));
        }
        if !inside(name) {
            return Err(bad(name));
        }
    }
    // And what there is on the disk, whatever git says of it.
    let link = at(host, half, "find . -path ./.git -prune -o -type l -print | head -n 1", &[], Vec::new())?;
    match String::from_utf8_lossy(&link).trim() {
        "" => Ok(()),
        link => Err(ForgeError::new("pack_link", link)),
    }
}

/// Makes a project called `name` from its file: downloads the engine it was made with and puts what is the person's on
/// top. It is whole or it is not there, like any new project.
pub fn open(host: &Host, parent: &str, path: &str, name: &str, mut on_line: impl FnMut(&str)) -> Result<Project> {
    let mut o = Opened::from(Path::new(path))?;
    let mut manifest = o.manifest()?;
    // Before downloading anything.
    o.check()?;
    manifest.name = name.trim().to_string();
    let root = project::placed(host, parent, &manifest.name, |half| {
        match &o.head.engine {
            Some(from) => engine(host, half, from, &mut on_line).and_then(|()| only_files(host, half))?,
            None => at(host, "/", "mkdir -p -- \"$1\"", &[half], Vec::new()).map(drop)?,
        }
        let list = |names: &[String]| names.iter().flat_map(|n| format!("./{n}\n").into_bytes()).collect();
        // With the folders that are left with nothing.
        let gone = "while IFS= read -r f; do rm -f -- \"$f\"; rmdir -p -- \"${f%/*}\" 2> /dev/null; done; true";
        at(host, half, gone, &[], list(&o.head.removed))?;
        let mut some = Vec::new();
        for (i, (name, entry)) in o.files.iter().enumerate() {
            tar(&mut some, name, &o.zip.read(entry)?);
            if some.len() >= BATCH_BYTES || i + 1 == o.files.len() {
                some.resize(some.len() + 1024, 0);
                at(host, half, "tar -xmof -", &[], std::mem::take(&mut some))?;
            }
        }
        // Only of files: a folder that cannot be gone into could not even be taken away.
        let runs = "while IFS= read -r f; do [ -d \"$f\" ] || chmod \"$1\" -- \"$f\"; done";
        for (how, which) in [("+x", &o.head.runs), ("-x", &o.head.still)] {
            at(host, half, runs, &[how], list(which))?;
        }
        if !project::is_engine(host, half) {
            return Err(bad("Makefile"));
        }
        project::write_manifest(host, half, &manifest)
    })?;
    Ok(Project::new(root, manifest))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{compile, done, game, git, put, run, state, work as morning, Git, H};
    use super::*;
    use std::collections::BTreeMap;

    type State = BTreeMap<String, (Vec<u8>, bool)>;

    /// A project that says where its engine is from.
    fn from_engine(tag: &str, how: Git) -> (PathBuf, String) {
        let (dir, root) = game(tag, how);
        let base = dir.parent().unwrap();
        let repo = format!("file://{}", base.join("motor").display());
        let manifest = format!(
            "{{\"format\":1,\"name\":\"Mi juego\",\"game\":\"firered\",\"engine\":{{\"repo\":\"{repo}\",\"tag\":\"v1\"}}}}"
        );
        put(&dir, project::MANIFEST, manifest);
        (dir, root)
    }

    #[track_caller]
    fn same(a: &State, b: &State) {
        let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        let other: Vec<_> = names.into_iter().filter(|n| a.get(*n) != b.get(*n)).collect();
        assert_eq!(other, Vec::<&String>::new());
    }

    fn beside(dir: &Path, name: &str) -> String {
        dir.with_file_name(name).to_str().unwrap().to_string()
    }

    /// What has to be in the project that comes out of the file.
    fn expected(dir: &Path) -> State {
        let mut all = state(dir);
        let made = ["build/juego.o", "graphics/uno.4bpp", "juego.gba", "pokeemerald.elf"];
        for rel in made.into_iter().chain(["src/data/trainers.h", "data/maps/Ruta/events.inc"]) {
            assert!(all.remove(rel).is_some(), "{rel}");
        }
        // Only its name is another.
        all.remove(project::MANIFEST).unwrap();
        all
    }

    fn opened(parent: &str, zip: &str, name: &str) -> (Project, State) {
        let p = open(&H, parent, zip, name, |_| ()).unwrap();
        let mut all = state(Path::new(&p.root));
        all.remove(project::MANIFEST).unwrap();
        (p, all)
    }

    #[test]
    fn a_project_goes_in_a_file_and_comes_out_the_same_somewhere_else() {
        for how in [Git::Shallow, Git::Whole, Git::None] {
            let (dir, root) = from_engine("llevar", how);
            morning(&dir);
            compile(&dir, "made");
            let long = format!("graphics/{}/dibujo ñ.png", "carpeta".repeat(20));
            put(&dir, &long, [0, 1, 255]);
            put(&dir, "notas.txt", "mías");
            put(&dir, "mis cosas/a.txt", "a");
            let before = state(&dir);
            // Thirteen changes, one file less, two that are the same but for who can run them, the long one and the name.
            let Plan { files, loose, whole } = plan(&H, &root, |_| ()).unwrap();
            assert_eq!((files, whole), (10 + 1 + 1, false), "{how:?}");
            assert_eq!(loose, ["mis cosas", "notas.txt", "prefabs.json"]);
            let made = save(&H, &root, &beside(&dir, "a"), true, |_| ()).unwrap();
            assert_eq!((made.path.clone(), made.files, made.whole), (beside(&dir, "a.zip"), 15, false));
            assert_eq!(std::fs::metadata(&made.path).unwrap().len(), made.bytes);
            assert_eq!(state(&dir), before, "the project stays as it is");

            let parent = beside(&dir, "otros");
            let found = look(&H, &parent, &made.path).unwrap();
            let Found { name, suggested, game, whole, .. } = &found;
            assert_eq!(
                (name.as_str(), suggested.as_str(), *game, *whole),
                ("Mi juego", "Mi juego", Game::Firered, false)
            );
            assert!(found.elsewhere.unwrap().ends_with("/motor"));
            let (p, now) = opened(&parent, &made.path, "  Otro nombre ");
            assert_eq!((p.manifest.name.as_str(), p.manifest.game), ("Otro nombre", Game::Firered));
            assert_eq!(p.root, format!("{parent}/otro-nombre"));
            assert_eq!(project::open(&H, &p.root).unwrap().manifest.name, "Otro nombre");
            same(&now, &expected(&dir));
            assert_eq!(open(&H, &parent, &made.path, "otro nombre", |_| ()).unwrap_err().code, "project_exists");
            assert_eq!(open(&H, &parent, &made.path, "Mi juego", |_| ()).unwrap().manifest.name, "Mi juego");
            assert_eq!(look(&H, &parent, &made.path).unwrap().suggested, "Mi juego 2");
            // The one that came out goes in a file again, and it has the same.
            let again = save(&H, &p.root, &beside(&dir, "b.zip"), true, |_| ()).unwrap();
            assert_eq!((again.files, again.whole), (made.files, false));

            // For somebody else: without what is not of the game.
            save(&H, &root, &beside(&dir, "c.zip"), false, |_| ()).unwrap();
            let (_, now) = opened(&parent, &beside(&dir, "c.zip"), "Tercero");
            let mut mine = expected(&dir);
            mine.retain(|rel, _| {
                !rel.starts_with("mis cosas") && !["notas.txt", "prefabs.json"].contains(&rel.as_str())
            });
            same(&now, &mine);
            done(&dir, &root);
        }
    }

    #[test]
    fn with_no_engine_to_compare_with_all_of_it_goes() {
        let (dir, root) = from_engine("llevar-todo", Git::None);
        morning(&dir);
        compile(&dir, "made");
        std::fs::rename(dir.with_file_name("motor"), dir.with_file_name("lejos")).unwrap();
        let made = save(&H, &root, &beside(&dir, "a.zip"), true, |_| ()).unwrap();
        assert!(made.whole);
        let parent = beside(&dir, "otros");
        assert!(look(&H, &parent, &made.path).unwrap().whole);
        let (_, now) = opened(&parent, &made.path, "Entero");
        same(&now, &expected(&dir));
        // Nobody's name or password goes in a file, nor an address that only this computer knows.
        let text = std::fs::read_to_string(dir.join(project::MANIFEST)).unwrap();
        for repo in ["https://ana:clave@example.org/x", "git@github.com:a/b", "/home/ana/motor", "ext::sh -c x"] {
            let motor = beside(&dir, "motor");
            put(&dir, project::MANIFEST, text.replace(&format!("file://{motor}"), repo));
            assert!(plan(&H, &root, |_| ()).unwrap().whole, "{repo}");
        }
        done(&dir, &root);
    }

    /// Somebody's own place, that others may not be able to go to: what they had in it goes in the file too.
    #[test]
    fn a_project_from_a_place_of_the_persons_goes_whole() {
        let (dir, root) = from_engine("llevar-privado", Git::Whole);
        put(&dir, "src/suyo.c", "int suyo;\n");
        git(&dir, &["add", "src/suyo.c"]);
        git(&dir, &["commit", "-q", "-m", "suyo"]);
        git(&dir, &["tag", "-d", "v1"]);
        let manifest = std::fs::read_to_string(dir.join(project::MANIFEST)).unwrap();
        let motor = format!("file://{}", beside(&dir, "motor"));
        let parent = beside(&dir, "otros");
        let goes = |name: &str| {
            let made = save(&H, &root, &beside(&dir, name), true, |_| ()).unwrap();
            assert!(made.whole, "{name}");
            let (_, now) = opened(&parent, &made.path, name);
            assert_eq!(now["src/suyo.c"].0, b"int suyo;\n");
            assert!(now.contains_key("README.md"));
        };
        // Said in another way it is the same place: there is nothing to take whole.
        put(&dir, project::MANIFEST, manifest.replace("\"v1\"", &format!("\"{}\"", project::UNKNOWN_TAG)));
        git(&dir, &["remote", "set-url", "origin", &format!("{motor}/")]);
        assert!(!plan(&H, &root, |_| ()).unwrap().whole);
        let private = "https://example.org/privado/juego";
        git(&dir, &["remote", "set-url", "origin", private]);
        git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        put(&dir, project::MANIFEST, manifest.replace(&motor, private));
        goes("a");
        // It began in the engine of everybody, and what its git goes to now is something else.
        put(&dir, project::MANIFEST, manifest.replace("\"v1\"", &format!("\"{}\"", project::UNKNOWN_TAG)));
        goes("b");
        done(&dir, &root);
    }

    #[test]
    fn the_engine_that_comes_back_is_the_very_same() {
        let (dir, root) = from_engine("llevar-motor", Git::Whole);
        // The person has a history of their own, and nobody has said what version of the engine it is.
        git(&dir, &["tag", "-d", "v1"]);
        put(&dir, "src/juego.c", "int suyo;\n");
        git(&dir, &["commit", "-q", "-a", "-m", "suyo"]);
        put(&dir, "src/otro.c", "int otro;\n");
        let made = save(&H, &root, &beside(&dir, "a.zip"), true, |_| ()).unwrap();
        assert_eq!((made.files, made.whole), (3, false));
        // The engine goes on, and what was called so is another thing now.
        let motor = dir.with_file_name("motor");
        put(&motor, "src/viejo.c", "int nuevo;\n");
        git(&motor, &["commit", "-q", "-a", "-m", "tres"]);
        git(&motor, &["tag", "-f", "v1"]);
        let parent = beside(&dir, "otros");
        git(&motor, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        let (p, now) = opened(&parent, &made.path, "Igual");
        let mut mine = state(&dir);
        mine.remove(project::MANIFEST).unwrap();
        same(&now, &mine);
        let again = plan(&H, &p.root, |_| ()).unwrap();
        assert_eq!((again.files, again.whole), (3, false));
        // The version is not there any more: nothing is made of something else.
        git(&motor, &["tag", "-d", "v1"]);
        git(&motor, &["checkout", "-q", "--orphan", "otra"]);
        git(&motor, &["commit", "-q", "-m", "otra"]);
        git(&motor, &["branch", "-q", "-D", "main"]);
        git(&motor, &["tag", "v1"]);
        git(&motor, &["reflog", "expire", "--expire=now", "--all"]);
        git(&motor, &["gc", "-q", "--prune=now"]);
        assert_eq!(open(&H, &parent, &made.path, "Distinto", |_| ()).unwrap_err().code, "pack_engine");
        assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 1);
        done(&dir, &root);
    }

    /// The same file with something changed by hand.
    fn altered(from: &str, to: &str, with: impl Fn(&str, &[u8]) -> Vec<(String, Vec<u8>)>) {
        let mut zip = Archive::open(std::io::BufReader::new(std::fs::File::open(from).unwrap())).unwrap();
        let mut out = Writer::new(std::fs::File::create(to).unwrap());
        for e in zip.entries.clone() {
            let bytes = zip.read(&e).unwrap();
            with(&e.name, &bytes).iter().for_each(|(name, bytes)| out.add(name, bytes).unwrap());
        }
        out.finish().unwrap();
    }

    #[test]
    fn what_is_not_a_project_or_is_broken_opens_nothing() {
        let (dir, root) = from_engine("llevar-roto", Git::Shallow);
        morning(&dir);
        let made = save(&H, &root, &beside(&dir, "a.zip"), true, |_| ()).unwrap();
        let parent = beside(&dir, "otros");
        let fails = |zip: &str| {
            let code = open(&H, &parent, zip, "Nada", |_| ()).unwrap_err().code;
            assert!(!Path::new(&parent).exists(), "{code}: nothing is made");
            code
        };
        let other = beside(&dir, "b.zip");
        let bytes = std::fs::read(&made.path).unwrap();
        // Half a file, and one with a bite.
        std::fs::write(&other, &bytes[..bytes.len() / 2]).unwrap();
        assert_eq!(fails(&other), "pack_bad");
        let mut bitten = bytes.clone();
        let at = bytes.windows(5).position(|w| w == b"int e").unwrap_or(bytes.len() / 2);
        bitten[at..at + 4].fill(7);
        std::fs::write(&other, &bitten).unwrap();
        assert_eq!(fails(&other), "pack_bad");
        assert_eq!(fails(&beside(&dir, "no-hay.zip")), "pack_read");
        altered(&made.path, &other, |name, b| if name == HEAD { vec![] } else { vec![(name.into(), b.to_vec())] });
        assert_eq!(fails(&other), "pack_other");
        // Without one of its files, or with names that lead somewhere else.
        altered(
            &made.path,
            &other,
            |name, b| {
                if name.ends_with("uno.png") {
                    vec![]
                } else {
                    vec![(name.into(), b.to_vec())]
                }
            },
        );
        assert_eq!(fails(&other), "pack_bad");
        for name in [
            "../fuera.txt",
            "/etc/fuera",
            "a/../../b",
            "a//b",
            ".git/hooks/post-checkout",
            "x/.GIT/config",
            "forge/copias/config",
            "forge/pendiente.json",
            "build/x.o",
            "src/juego.c",
            "src/juego.c/x",
            "a\nb",
            "",
        ] {
            altered(&made.path, &other, |old, b| {
                let same = (old.to_string(), b.to_vec());
                if old.ends_with("uno.png") {
                    vec![(format!("{FILES}{name}"), b"x".to_vec())]
                } else {
                    vec![same]
                }
            });
            // A folder is not a file: one less.
            assert_eq!(fails(&other), "pack_bad", "{name:?}");
        }
        for (old, new, code) in [
            ("\"format\": 1", "\"format\": 2, \"otra\": 1", "pack_newer"),
            ("\"removed\": [", "\"removed\": [\"../x\", ", "pack_bad"),
            ("\"runs\": [", "\"runs\": [\"/bin/x\", ", "pack_bad"),
            ("file://", "ext::sh -c ", "pack_bad"),
            ("\"commit\": \"", "\"commit\": \"-", "pack_bad"),
        ] {
            altered(&made.path, &other, |name, b| {
                let text = String::from_utf8_lossy(b).replace(old, new).into_bytes();
                vec![(name.to_string(), if name == HEAD { text } else { b.to_vec() })]
            });
            assert_eq!(fails(&other), code, "{new}");
        }
        for name in [
            "FORGE/Copias/config",
            "forge/copia\u{17f}/config",
            "forge/copias./config",
            "forge /copias/config",
            "Forge/Pendiente.JSON",
            "forge/pendiente.json.1",
            "forge/PENDIE~1.JSO",
            "Build/x.o",
            "x/.g\u{200c}it/config",
            ".git::$INDEX_ALLOCATION/config",
            ".git./config",
            "GIT~1/config",
            "..\\fuera.txt",
            "a\\..\\..\\fuera.txt",
            "\\\\servidor\\fuera",
            "C:/fuera.txt",
            "c:fuera.txt",
            "a/.. /b",
            "a/.../b",
            "./a",
        ] {
            assert!(!inside(name), "{name:?}");
        }
        for name in
            ["src/.gitignore", ".github/x.yml", "mis cosas/a: b.txt", "forge/copias viejas/a", "builds/a", "🌲.txt"]
        {
            assert!(inside(name), "{name:?}");
        }
        // Compressed again by hand, with the folder they were in.
        altered(&made.path, &other, |name, b| vec![(format!("Mi juego/{name}"), b.to_vec())]);
        assert_eq!(opened(&parent, &other, "Bien").1.len(), state(&dir).len() - 1);
        done(&dir, &root);
    }

    /// The engine is whatever the file says, and whoever made it may have put there a way out of the project.
    #[test]
    fn an_engine_with_a_way_out_touches_nothing() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let (dir, root) = from_engine("llevar-enlace", Git::Shallow);
        put(&dir, "docs/nuevo.txt", "de otro");
        let made = save(&H, &root, &beside(&dir, "a.zip"), true, |_| ()).unwrap();
        let (motor, home) = (dir.with_file_name("motor"), dir.with_file_name("casa"));
        put(&home, "fotos.txt", "lo de la persona");
        put(&home, "vacia/algo/x", "");
        std::fs::remove_file(home.join("vacia/algo/x")).unwrap();
        let mode = |rel: &str| std::fs::metadata(home.join(rel)).unwrap().permissions().mode() & 0o777;
        let was = (state(&home), mode("fotos.txt"));
        let parent = beside(&dir, "otros");
        let first = git(&motor, &["rev-parse", "HEAD"]);
        let zip = |head: &dyn Fn(&mut serde_json::Value), files: bool| {
            let (commit, tree) = (git(&motor, &["rev-parse", "HEAD"]), git(&motor, &["rev-parse", "HEAD^{tree}"]));
            git(&motor, &["tag", "-f", "v1"]);
            let to = beside(&dir, "b.zip");
            altered(&made.path, &to, |name, bytes| {
                if name == HEAD {
                    let mut v: serde_json::Value = serde_json::from_slice(bytes).unwrap();
                    (v["engine"]["commit"], v["engine"]["tree"]) = (commit.as_str().into(), tree.as_str().into());
                    if !files {
                        v["files"] = (v["files"].as_u64().unwrap() - 1).into();
                    }
                    head(&mut v);
                    return vec![(name.into(), v.to_string().into_bytes())];
                }
                let goes = files || !name.ends_with("docs/nuevo.txt");
                goes.then(|| (name.to_string(), bytes.to_vec())).into_iter().collect()
            });
            to
        };
        let nothing = |zip: &str, code: &str| {
            let e = open(&H, &parent, zip, "Trampa", |_| ()).unwrap_err();
            assert_eq!(e.code, code, "{e:?}");
            assert_eq!((state(&home), mode("fotos.txt")), was);
            assert!(home.join("vacia/algo").is_dir());
            assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 0);
        };
        type Trick = fn(&mut serde_json::Value);
        let tricks: [Trick; 5] = [
            |v| v["removed"] = serde_json::json!(["docs/fotos.txt"]),
            |v| v["removed"] = serde_json::json!(["DOCS/fotos.txt", "docs/vacia/algo/x"]),
            |v| v["runs"] = serde_json::json!(["docs/fotos.txt"]),
            |v| v["still"] = serde_json::json!(["docs/fotos.txt"]),
            |_| (),
        ];
        for (at, target) in
            [("docs", home.clone()), ("docs", PathBuf::from("../../casa")), ("docs/fotos.txt", home.join("fotos.txt"))]
        {
            git(&motor, &["checkout", "-q", "--force", "--detach", &first]);
            std::fs::create_dir_all(motor.join(at).parent().unwrap()).unwrap();
            symlink(target, motor.join(at)).unwrap();
            git(&motor, &["add", "-A"]);
            git(&motor, &["commit", "-q", "-m", "enlace"]);
            for (n, trick) in tricks.iter().enumerate() {
                nothing(&zip(trick, n == 4), "pack_link");
            }
        }
        // Nor what would tell Forge itself, or its git, to do something else.
        for rel in ["forge/copias/config", "forge/pendiente.json", "Forge/Copias/config", "fuera\\..\\x.txt"] {
            git(&motor, &["checkout", "-q", "--force", "--detach", &first]);
            put(&motor, rel, "{}");
            git(&motor, &["add", "-A", "-f"]);
            git(&motor, &["commit", "-q", "-m", "trampa"]);
            nothing(&zip(&|_| (), true), "pack_bad");
        }
        // With no trick, the same file is a project.
        git(&motor, &["checkout", "-q", "--force", "--detach", &first]);
        assert_eq!(opened(&parent, &zip(&|_| (), true), "Bien").1["docs/nuevo.txt"].0, b"de otro");
        // A folder does not run: one that is said to be still can be gone into all the same.
        let (p, _) = opened(&parent, &zip(&|v| v["still"] = serde_json::json!(["docs"]), true), "Carpeta");
        let docs = std::fs::metadata(Path::new(&p.root).join("docs")).unwrap();
        assert_eq!(docs.permissions().mode() & 0o100, 0o100);
        done(&dir, &root);
    }

    #[test]
    fn the_file_that_was_there_stays_until_the_new_one_is_whole() {
        let (dir, root) = from_engine("llevar-sitio", Git::Shallow);
        let to = beside(&dir, "a.zip");
        std::fs::write(&to, "el de antes").unwrap();
        for inside in ["", "a.zip", "forge/a.zip"] {
            let to = dir.join(inside);
            assert_eq!(save(&H, &root, to.to_str().unwrap(), true, |_| ()).unwrap_err().code, "pack_folder");
        }
        assert_eq!(save(&H, &root, "suelto.zip", true, |_| ()).unwrap_err().code, "pack_folder");
        assert_eq!(save(&H, &root, &beside(&dir, "no/hay.zip"), true, |_| ()).unwrap_err().code, "pack_folder");
        // Somebody has done away with a part of the project's copies in the meantime.
        put(&dir, "nombre\\raro.txt", "x");
        assert_eq!(save(&H, &root, &to, true, |_| ()).unwrap_err().code, "pack_name");
        assert_eq!(std::fs::read(&to).unwrap(), b"el de antes");
        std::fs::remove_file(dir.join("nombre\\raro.txt")).unwrap();
        save(&H, &root, &to, true, |_| ()).unwrap();
        assert!(look(&H, &beside(&dir, "otros"), &to).is_ok());
        let left = std::fs::read_dir(dir.parent().unwrap()).unwrap().flatten().map(|e| e.file_name());
        assert!(!left.into_iter().any(|n| n.to_string_lossy().starts_with(".forge-")));
        run(&dir, "true");
        done(&dir, &root);
    }

    #[test]
    fn addresses() {
        for good in ["https://github.com/rh-hideout/pokeemerald-expansion", "https://example.org/a_b/c.git"] {
            assert!(public(good), "{good}");
        }
        for bad in
            ["http://example.org/x", "https://", "https://a@b/c", "https://a/b c", "https://a:b@c/d", "ssh://x/y"]
        {
            assert!(!public(bad), "{bad}");
        }
        assert!(tag_ok("expansion/1.18.0") && tag_ok("v0.1"));
        assert!(!tag_ok("--upload-pack=x") && !tag_ok("") && !tag_ok("a..b") && !tag_ok("a b"));
        assert_eq!(windows_ends("*.pal text eol=crlf\n*.c text eol=lf\n*.ps1 eol=crlf\n"), [".pal", ".ps1"]);
    }
}
