//! Copies of the project as it was, to go back to.
//!
//! A copy has everything the project is made of: Forge's own files and the engine's, changed, added or gone, and nothing
//! of what the compiler makes. The person makes one whenever they like and gives it a name; Forge makes others by
//! itself before what may take away a lot in one go, when the project is opened and when the game has been made. Going
//! back to one keeps first how the project is now, so that it can be undone too, and is one change like any other: it
//! is written whole or not at all (see [`crate::fsx::together`]).
//!
//! Where they are and how is in [`store`]; what has changed since one, in words, in [`words`].

pub mod pack;
mod store;
#[cfg(test)]
mod tests;
mod words;
mod zip;

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use store::{Diff, Kept, Ref, Store, Unless};
pub use words::{Thing, Touched};

/// How many of the copies that nobody has given a name to are kept.
pub const LAST: usize = 30;
/// Letters of the name of a copy.
pub const NAME_MAX: usize = 60;
const FORMAT: u32 = 1;
/// The version of Forge, written down with each copy.
pub const FORGE: &str = env!("CARGO_PKG_VERSION");

/// Why a copy was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The person asked for it.
    Asked,
    /// The first one of the project.
    First,
    /// The project was opened and had changed since the last one.
    Opened,
    /// It was opened with another version of Forge than the last one.
    Version,
    /// Something big was going to be done.
    Before,
    /// The person was going back to another copy.
    Back,
    /// The game had just been made from it.
    Built,
    /// By a newer Forge, for something this one does not know of.
    #[serde(other)]
    Other,
}

/// What is written down with a copy.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Note {
    format: u32,
    /// When, in milliseconds since 1970.
    at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    why: Why,
    /// What was going to be done, by the name of its order; or the name of the copy they were going back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    about: Option<String>,
    /// When the copy they were going back to was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<u64>,
    forge: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Copy {
    pub id: String,
    pub at: u64,
    pub name: Option<String>,
    pub why: Why,
    pub about: Option<String>,
    pub to: Option<u64>,
    pub forge: String,
    /// The project is right now as it was then.
    pub same: bool,
    /// What is different now, by kinds. Only the list says it ([`view`]).
    pub touched: Vec<Touched>,
}

/// The copies of a project, the newest first.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub copies: Vec<Copy>,
    /// How many of those without a name are kept.
    pub last: usize,
    /// Why the last one that Forge wanted to make by itself could not be made, if it could not.
    pub problem: Option<ForgeError>,
}

/// What came of going back to a copy.
#[derive(Debug, Clone, Serialize)]
pub struct Back {
    /// How many files of the project have changed.
    pub files: usize,
    /// The copy of how it was before, to undo it. None if the project was already as in the copy.
    pub saved: Option<Copy>,
}

/// What may take hours of work away in one click, by the names of the orders that do it. A copy is made before each
/// (see [`before`]).
pub const BIG: [&str; 22] = [
    "base_lugar_original",
    "base_lugar_vaciar",
    "base_persona_devolver",
    "clase_quitar",
    "cosa_quitar",
    "dibujo_devolver",
    "dibujo_quitar",
    "fondo_quitar",
    "graficos_cambiar",
    "graficos_grupo_quitar",
    "graficos_quitar",
    "graficos_usar",
    "graficos_volver",
    "lugar_original",
    "mapa_quitar",
    "mapa_tamano_cambiar",
    "movimiento_quitar",
    "objeto_quitar",
    "pelicula_quitar",
    "pokemon_quitar",
    "sonido_cancion_quitar",
    "sonido_grito_quitar",
];

/// The one that is no order by itself: the rules are kept, and there is none of the person's left. The one that keeps
/// them says so.
pub(crate) const RULES: &str = "reglas_original";
/// The same when somebody of the person's goes with everything they do and say, or something that happens by itself in a
/// place: they go when the place is saved without them, and nothing else tells it.
pub(crate) const SOMEBODY: &str = "persona_quitar";
pub(crate) const SCENE: &str = "escena_quitar";

fn store<'a>(host: &'a Host, root: &'a str) -> Store<'a> {
    Store { host, root: root.trim_end_matches('/') }
}

fn millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn gone(id: &str) -> ForgeError {
    ForgeError::new("copies_gone", id)
}

fn copy_of(r: &Ref) -> Option<Copy> {
    // What cannot be understood is still a copy: it only has nothing to say of itself.
    let note: Note = serde_json::from_str(&r.note).ok().or_else(|| {
        let at = r.id.parse().ok()?;
        let forge = String::new();
        Some(Note { format: FORMAT, at, name: None, why: Why::Other, about: None, to: None, forge })
    })?;
    let Note { at, name, why, about, to, forge, .. } = note;
    Some(Copy { id: r.id.clone(), at, name, why, about, to, forge, same: false, touched: Vec::new() })
}

fn named(name: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err(ForgeError::new("copies_name", name));
    }
    Ok(name)
}

/// Keeps the project as it is now. The project has to be still: see [`fs::still`].
fn take(s: &Store, unless: Unless, note: Note) -> Result<Kept> {
    s.keep(note.at, &serde_json::to_string(&note)?, unless)
}

fn note(why: Why) -> Note {
    Note { format: FORMAT, at: millis(), name: None, why, about: None, to: None, forge: FORGE.into() }
}

/// The copy that was made just now, or the one that was already the same. The ones without a name that are too many
/// go, and never the one just made.
fn settled(s: &Store, kept: &Kept) -> Option<Copy> {
    let copies: Vec<Copy> = kept.all.iter().filter_map(copy_of).collect();
    if kept.new {
        let loose: Vec<&str> = copies.iter().filter(|c| c.name.is_none()).map(|c| c.id.as_str()).collect();
        let extra: Vec<&str> =
            loose[..loose.len().saturating_sub(LAST)].iter().copied().filter(|id| *id != kept.id).collect();
        if !extra.is_empty() {
            // They will go with the next one.
            let _ = s.drop(&extra);
        }
    }
    copies.into_iter().find(|c| c.id == kept.id).map(|c| Copy { same: true, ..c })
}

/// What went wrong the last time Forge wanted to make a copy by itself, in each project.
static PROBLEMS: Mutex<Vec<(PathBuf, ForgeError)>> = Mutex::new(Vec::new());

fn problem(host: &Host, root: &str, now: Option<Option<ForgeError>>) -> Option<ForgeError> {
    let place = host.host_path(root.trim_end_matches('/'));
    let mut all = PROBLEMS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(now) = now {
        all.retain(|(p, _)| *p != place);
        all.extend(now.map(|e| (place.clone(), e)));
    }
    all.iter().find(|(p, _)| *p == place).map(|(_, e)| e.clone())
}

/// «Guardar una copia»: with a name, and it stays until the person takes it away.
pub fn save(host: &Host, root: &str, name: &str) -> Result<Copy> {
    let name = named(name)?;
    let s = store(host, root);
    s.prime()?;
    let kept = fs::still(host, root, || take(&s, Unless::Never, Note { name: Some(name), ..note(Why::Asked) }))?;
    problem(host, root, Some(None));
    settled(&s, &kept).ok_or_else(|| ForgeError::new("copies_failed", "save"))
}

/// One that Forge makes by itself. None if there is one already with the project as it is.
fn by_itself(host: &Host, root: &str, wanted: impl FnOnce(&Store) -> Result<Note>) -> Result<Option<Copy>> {
    let s = store(host, root);
    let made =
        s.prime().and_then(|()| wanted(&s)).and_then(|note| fs::still(host, root, || take(&s, Unless::Any, note)));
    problem(host, root, Some(made.as_ref().err().cloned()));
    let kept = made?;
    let copy = settled(&s, &kept);
    Ok(copy.filter(|_| kept.new))
}

/// The project has just been opened: what has changed since the last copy, with Forge or with any other program, is
/// kept; and before a new version of Forge touches anything, how the one before left it.
pub fn opened(host: &Host, root: &str) -> Result<Option<Copy>> {
    by_itself(host, root, |s| {
        let last = s.refs()?.last().and_then(copy_of);
        Ok(note(match last {
            None => Why::First,
            Some(last) if last.forge != FORGE => Why::Version,
            Some(_) => Why::Opened,
        }))
    })
}

/// The game has just been made, and well: this is how the project was.
pub fn built(host: &Host, root: &str) -> Result<Option<Copy>> {
    by_itself(host, root, |_| Ok(note(Why::Built)))
}

/// Before doing what `order` does, if it is one of the big ones ([`BIG`]). When it cannot be made, whoever asked goes
/// on all the same (the person has said that they want it done) and the list of copies says why.
pub fn before(host: &Host, root: &str, order: &str) -> Result<Option<Copy>> {
    if !BIG.contains(&order) && ![RULES, SOMEBODY, SCENE].contains(&order) {
        return Ok(None);
    }
    by_itself(host, root, |_| Ok(Note { about: Some(order.into()), ..note(Why::Before) }))
}

/// Gives a copy a name, or another: from then on it only goes when the person says so.
pub fn rename(host: &Host, root: &str, id: &str, name: &str) -> Result<()> {
    let name = named(name)?;
    let s = store(host, root);
    let old = s.refs()?.into_iter().find(|r| r.id == id).ok_or_else(|| gone(id))?;
    let mut note = serde_json::from_str::<Note>(&old.note).unwrap_or_else(|_| note(Why::Other));
    note.name = Some(name);
    s.rewrite(id, &serde_json::to_string(&note)?)
}

/// Takes a copy away. The project stays as it is.
pub fn forget(host: &Host, root: &str, id: &str) -> Result<()> {
    let s = store(host, root);
    if !s.refs()?.iter().any(|r| r.id == id) {
        return Err(gone(id));
    }
    s.drop(&[id])
}

/// Every copy, the newest first, with what has changed since each.
pub fn view(host: &Host, root: &str) -> Result<View> {
    let s = store(host, root);
    let refs = s.refs()?;
    let mut copies = Vec::new();
    if !refs.is_empty() {
        let now = fs::still(host, root, || s.now())?;
        let pairs: Vec<(&str, &str)> = refs.iter().map(|r| (r.tree.as_str(), now.as_str())).collect();
        let diffs = s.diffs(&pairs)?;
        let top = s.top();
        let looks = words::Looks::of(&s, &diffs)?;
        for (r, diff) in refs.iter().zip(&diffs) {
            let Some(copy) = copy_of(r) else { continue };
            let diff: Vec<&Diff> = diff.iter().filter(|d| moves(d, &top)).collect();
            copies.push(Copy { same: diff.is_empty(), touched: words::touched(&diff, &looks), ..copy });
        }
        copies.reverse();
    }
    Ok(View { copies, last: LAST, problem: problem(host, root, None) })
}

/// What is different now from a copy, thing by thing and by name.
pub fn changes(host: &Host, root: &str, id: &str) -> Result<Vec<Thing>> {
    let s = store(host, root);
    let copy = s.refs()?.into_iter().find(|r| r.id == id).ok_or_else(|| gone(id))?;
    let now = fs::still(host, root, || s.now())?;
    let diff = s.diffs(&[(&copy.tree, &now)])?.remove(0);
    let top = s.top();
    let diff: Vec<Diff> = diff.into_iter().filter(|d| moves(d, &top)).collect();
    words::things(&s, &diff)
}

/// The folders of the engine. What is right in the folder of the project and is none of them, nor one of the files
/// that the engine has there, is something the person has put there by themselves.
const ENGINE: [&str; 16] = [
    "asm",
    "common_syms",
    "constants",
    "data",
    "dev_scripts",
    "docs",
    "forge",
    "graphics",
    "include",
    "libagbsyscall",
    "migration_scripts",
    "sound",
    "src",
    "test",
    "tests",
    "tools",
];

/// Whether a file has nothing to do with the game: notes, drawings half done, whatever the person keeps next to it. It
/// goes into the copies, and going back never takes it away nor writes over it: it only brings it back if it is gone.
fn theirs(path: &str, top: &[String]) -> bool {
    let first = path.split('/').next().unwrap_or(path);
    if top.iter().any(|name| name == first) {
        return false;
    }
    match path.contains('/') {
        true => !ENGINE.contains(&first),
        false => {
            !(first == "Makefile"
                || first == "charmap.txt"
                || first.starts_with("sym_")
                || [".mk", ".ld", ".sha1", ".sh", ".py", ".gitignore", ".gitattributes"]
                    .iter()
                    .any(|end| first.ends_with(end)))
        }
    }
}

/// Whether going back from the second tree to the first does anything about that file.
fn moves(d: &Diff, top: &[String]) -> bool {
    !d.odd() && (!theirs(&d.path, top) || d.to.is_none())
}

/// What is left to do about files once a project has gone back: what no change can carry with it, and nothing is lost
/// if it does not come to be done.
const TIDY: &str = r#"while IFS= read -r l; do
  p="./${l#* }";
  case "${l%% *}" in
    x) chmod +x "$p";;
    n) chmod -x "$p";;
    m) [ -e "$p/map.json" ] || { rm -f "$p/connections.inc" "$p/events.inc" "$p/header.inc"; rmdir "$p"; };;
    e) rm -f ./poke*.elf;;
  esac 2> /dev/null;
done;
true"#;

/// Leaves the project as it was in a copy, all of it or nothing. How it is now is kept first, whatever happens next:
/// without that nothing is done. Only what is different is written, so the game is made again only from there.
pub fn go_back(host: &Host, root: &str, id: &str) -> Result<Back> {
    let s = store(host, root);
    s.prime()?;
    let copy = s.refs()?.into_iter().find(|r| r.id == id).ok_or_else(|| gone(id))?;
    let to = copy_of(&copy);
    let top = s.top();
    let mut tidy: Vec<String> = Vec::new();
    let (kept, files) = fs::together(host, root, || {
        let (about, at) = to.map_or((None, None), |c| (c.name, Some(c.at)));
        // The first of the list, for whoever wants to undo it.
        let kept = take(&s, Unless::Last, Note { about, to: at, ..note(Why::Back) })?;
        // From how it is now to how it was.
        let diff = s.diffs(&[(&copy.tree, &kept.tree)])?.remove(0);
        let diff: Vec<Diff> = diff.into_iter().filter(|d| moves(d, &top)).collect();
        let wanted: Vec<(&str, &str)> = diff
            .iter()
            .filter(|d| !d.same_contents())
            .filter_map(|d| Some((d.path.as_str(), d.from.as_ref()?.1.as_str())))
            .collect();
        let contents = s.contents(&wanted.iter().map(|(_, id)| *id).collect::<Vec<_>>())?;
        for ((path, _), bytes) in wanted.iter().zip(contents) {
            fs::write(host.file(s.root, path), bytes)?;
        }
        for d in &diff {
            let runs = |side: &Option<(u32, String)>| side.as_ref().map(|(mode, _)| *mode == 0o100755);
            match (runs(&d.from), runs(&d.to)) {
                (None, _) => {
                    fs::remove(host.file(s.root, &d.path))?;
                    if let Some(map) = d.path.strip_suffix("/map.json").filter(|p| p.starts_with("data/maps/")) {
                        tidy.push(format!("m {map}"));
                    }
                    // `make` puts the game together again when something in it is new, and not when something is gone.
                    if [".c", ".s", ".mid"].iter().any(|end| d.path.ends_with(end)) {
                        tidy.push("e .".into());
                    }
                }
                (Some(true), was) if was != Some(true) => tidy.push(format!("x {}", d.path)),
                (Some(false), Some(true)) => tidy.push(format!("n {}", d.path)),
                _ => {}
            }
        }
        // With another program writing in it at this very moment, what it wrote would be in no copy.
        if !diff.is_empty() && s.now()? != kept.tree {
            return Err(ForgeError::new("copies_moved", ""));
        }
        Ok((kept, diff.len()))
    })?;
    if !tidy.is_empty() {
        let list = tidy.join("\n") + "\n";
        let _ = s.run(TIDY, &[], list.into_bytes());
    }
    fs::forget_all();
    let saved = settled(&s, &kept);
    problem(host, root, Some(None));
    Ok(Back { files, saved: saved.filter(|_| files > 0).map(|c| Copy { same: false, ..c }) })
}
