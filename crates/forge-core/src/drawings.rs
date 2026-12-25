//! The drawings of the game, to change them or to make new ones.
//!
//! Whatever there is to draw is a [`Subject`], and it is opened as a [`Sheet`]: its poses and its colours, wherever
//! the game keeps them. A drawing of the game that is changed keeps the game's own aside, so it can always go back to
//! being that one. The people and the trainers the person adds are written to the engine every time the game is made.

pub(crate) mod art;
pub mod backdrops;
mod berries;
pub(crate) mod faces;
mod films;
mod made;
pub(crate) mod mons;
pub mod moving;
pub(crate) mod people;
pub(crate) mod sheet;
mod squares;
pub(crate) mod tables;
pub(crate) mod things;
mod world;

pub use crate::pokemon::Which;
pub use films::{InFilm, Reel};
pub use sheet::{export, Brought, Sheet};

use crate::cover::Indexed;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::Choice;
use crate::host::Host;
use crate::kept::Files;
use crate::names;
use crate::pokeart::{dressed, icon_of, whole, write_sprite, SMALL};
use crate::pokemon::motion::Beat;
use crate::pokemon::{self, Fits};
use crate::project::{kind_of, Game};
use art::{Art, Ink};
use berries::Trees;
use faces::Faces;
use mons::{Coat, Dyed, Mons};
use moving::Moving;
use people::People;
use serde::{Deserialize, Serialize};
use sheet::{alike, digits, Colour, Fit, Paint, COLOURS};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The first one is still written when nothing of the person's moves by itself: an older Forge can open it.
pub const FORMAT: u32 = 2;
pub const FILE: &str = "forge/dibujos.json";
/// Letters of the name of somebody new.
pub const NAME_LENGTH: usize = 30;
/// The sizes a new person can have.
const SIZES: [(usize, usize); 3] = [(16, 16), (16, 32), (32, 32)];
/// The colour behind a drawing in the files of the game.
const BEHIND: Colour = [112, 192, 160];
/// What there is to paint with in a blank sheet: an outline, white and greys, and one of each.
const FIRST: [Colour; COLOURS - 1] = [
    [24, 24, 33],
    [255, 255, 255],
    [189, 189, 198],
    [99, 99, 115],
    [222, 57, 49],
    [140, 24, 41],
    [247, 148, 49],
    [255, 222, 82],
    [132, 206, 90],
    [49, 132, 66],
    [115, 189, 239],
    [41, 90, 181],
    [140, 82, 173],
    [132, 82, 49],
    [255, 206, 165],
];

// ---------------------------------------------------------------- model

/// Something there is a drawing of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subject {
    /// Somebody or something on a map: `OBJ_EVENT_GFX_*`.
    Person { id: String },
    /// A trainer in a battle: `TRAINER_PIC_*`. `behind`: their back, when it has colours of its own.
    Trainer {
        id: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        behind: bool,
    },
    /// A Pokémon, of the game or of the person's own: `SPECIES_*`.
    Pokemon { id: String, which: Which },
    /// What the bag shows of an item: `ITEM_*`.
    Item { id: String },
    /// The head of the hero on the map of the region.
    Head { girl: bool },
    /// The hero while the professor speaks.
    Speech { girl: bool },
    /// What grows from a berry: `ITEM_*`, or what all of them look like at first: `soil` and `sprout`.
    Berry { id: String },
    /// Something of the opening movie or of the credits, by its name in the table of Forge.
    Film { id: String },
    /// One of the person's own that go behind the ones who fight: `FONDO_*`.
    Backdrop { id: String },
}

/// Somebody the person adds to the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum New {
    Person,
    Trainer,
    /// A thing on the maps, that may move by itself. The engine has it among its people.
    Thing,
}

/// What somebody is doing in a drawing. The interface has the words for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pose {
    pub key: String,
    /// `south`, `north` or `west`. To the east they are seen in a mirror.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Which one of several, from 1. 0 if it is the only one.
    pub n: usize,
}

/// A pose for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Step {
    pub pose: usize,
    /// Seen in a mirror.
    pub flip: bool,
    pub ms: u32,
}

/// Poses one after another, over and over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Move {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    pub steps: Vec<Step>,
}

/// Something that can be drawn: where it is, and what its poses are.
#[derive(Debug, Clone)]
pub(crate) struct Body {
    pub art: Art,
    pub poses: Vec<Pose>,
    pub moves: Vec<Move>,
}

/// How the colours of a drawing can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colours {
    /// Any fifteen.
    Free,
    /// The ones of one of a few lists.
    Lists,
    /// Only one.
    Print,
}

/// A drawing, ready to be changed.
#[derive(Debug, Clone, Serialize)]
pub struct Opened {
    pub sheet: Sheet,
    pub poses: Vec<Pose>,
    pub moves: Vec<Move>,
    pub colours: Colours,
    /// The lists it takes its colours from, if they are not its own.
    pub lists: Vec<Vec<Colour>>,
    /// Who else has this same drawing, by their constant.
    pub same: Vec<String>,
    /// Who else changes if its colours do, with another drawing.
    pub tinted: Vec<String>,
    /// It is not how the game came.
    pub changed: bool,
    /// Its colours are not the ones the game came with.
    pub recoloured: bool,
    /// The game has it with more colours than can be drawn with here: they are already the most alike.
    pub reduced: bool,
    /// How many rows below its feet each pose has to have, when the game puts it at the same height as another one: the
    /// two sexes of a Pokémon. Empty if it does not matter.
    pub floors: Vec<usize>,
    /// If it is one of a film.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub film: Option<InFilm>,
}

/// Somebody of the person's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Own {
    /// What the engine knows them by, after `OBJ_EVENT_GFX_FORGE_` or `TRAINER_PIC_FORGE_`. It stays when the name
    /// changes.
    pub id: String,
    /// Their number, so that taking one away does not renumber the rest: it is in the saved games.
    pub slot: usize,
    pub name: String,
    /// It is a thing, and not a person: how it goes through its poses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving: Option<Moving>,
}

impl Own {
    fn kind(&self, face: bool) -> New {
        match &self.moving {
            _ if face => New::Trainer,
            Some(_) => New::Thing,
            None => New::Person,
        }
    }
}

/// The people of the game who have one of the person's lists of colours: what each of them is like, by its name in the
/// engine, and the list the game paints them with (`OBJ_EVENT_PAL_TAG_*`).
type Apart = BTreeMap<String, String>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    people: Vec<Own>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    faces: Vec<Own>,
    /// The lists of colours of the person's own for people of the game, by the name of the first one who got it. The
    /// engine's are never written over: it paints other things with them, from the surf Pokémon to the «!» of the
    /// trainers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    apart: BTreeMap<String, Apart>,
    /// The same for the Pokémon of the game: there the male and the female share one, and some forms too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    dyed: Dyed,
    /// What the engine says of a Pokémon of the game that goes with how it was drawn.
    #[serde(default, skip_serializing_if = "Fits::is_empty")]
    mons: Fits,
    /// The first Pokémon goes behind the hero, or does not, when that is not how the engine came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow: Option<bool>,
    /// What grows from the berries with colours of the person's own. The engine's are the ones of its people.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    trees: BTreeSet<String>,
    /// What of the game's the person has changed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    changed: BTreeSet<Subject>,
}

/// One of the drawings of the hero.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// What they are doing in it: the interface has the words.
    pub key: &'static str,
    pub subject: Subject,
}

/// Somebody new, and where they are in the project.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mine {
    pub kind: New,
    pub id: String,
    pub name: String,
    /// The maps where they come out.
    pub maps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moving: Option<Moving>,
}

/// What there is to draw.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// New people and trainers can be added to this engine.
    pub available: bool,
    /// Who can be drawn of the ones on the maps, in the order of the game.
    pub people: Vec<String>,
    /// The ones of them a new one can start from: they walk like everybody.
    pub walkers: Vec<String>,
    /// The ones a new thing can start from: they are of a size it can have.
    pub seeds: Vec<String>,
    /// The trainers.
    pub trainers: Vec<Subject>,
    /// The hero, him and her.
    pub heroes: [Vec<Part>; 2],
    pub items: Vec<String>,
    /// What can be seen growing from a berry, if this game has where to plant them.
    pub berries: Vec<String>,
    /// What is seen in the opening movie and in the credits, part by part.
    pub films: Vec<Reel>,
    /// The names of the person's own that go behind the battles.
    pub backdrops: Vec<Choice>,
    pub mine: Vec<Mine>,
    pub changed: Vec<Subject>,
    /// Whether the first Pokémon goes behind the hero. `None` if this engine does not know how.
    pub follow: Option<bool>,
    /// How many more fit.
    pub room_people: usize,
    pub room_trainers: usize,
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "drawing_file")
}

/// What the person has done, or `None` if nothing yet.
fn load(f: &Files) -> Result<Option<Saved>> {
    let saved: Option<Saved> = f.own(FILE)?;
    if saved.as_ref().is_some_and(|s| s.format > FORMAT) {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved)
}

fn store(f: &Files, saved: &mut Saved) -> Result<()> {
    saved.format = if saved.people.iter().any(|p| p.moving.is_some()) { FORMAT } else { 1 };
    f.write_json(FILE, saved)?;
    made::write(f, saved)
}

/// Writes in the engine what is the person's. A project without drawings of its own is left alone. What the entries
/// of the Pokémon have to say again is written with the person's own ones (see [`crate::pokemon::sync`]).
pub fn sync(host: &Host, root: &str) -> Result<()> {
    let f = files(host, root);
    match load(&f)? {
        Some(mut saved) => fs::together(host, root, || {
            // The engine may be another one since they were drawn.
            fit(&f, &mut saved, None)?;
            store(&f, &mut saved)
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
pub(crate) fn view_changed(host: &Host, root: &str) -> BTreeSet<Subject> {
    load(&files(host, root)).unwrap().unwrap_or_default().changed
}

/// What the entries of the game's Pokémon have to say again, since their drawings are the person's.
pub(crate) fn fits(host: &Host, root: &str) -> Result<Fits> {
    Ok(load(&files(host, root))?.unwrap_or_default().mons)
}

/// Works out again what the entries of the Pokémon with drawings of the person's have to say.
fn fit(f: &Files, saved: &mut Saved, mons: Option<&Mons>) -> Result<()> {
    let drawn = || {
        saved.changed.iter().filter_map(|s| match s {
            Subject::Pokemon { id, which } => Some((id.as_str(), *which)),
            _ => None,
        })
    };
    if let Some(mons) = mons {
        mons.even(f)?;
    }
    let mut fits = match mons {
        _ if drawn().next().is_none() => Fits::new(),
        Some(mons) => mons.fits(f, drawn(), &saved.dyed)?,
        None => Mons::read(f)?.fits(f, drawn(), &saved.dyed)?,
    };
    // The list of colours of the small one is not worked out: it was chosen.
    for (id, fields) in std::mem::take(&mut saved.mons) {
        let chosen = fields.into_iter().filter(|(field, _)| mons::chosen(field));
        fits.entry(id).or_default().extend(chosen);
    }
    fits.retain(|_, fields| !fields.is_empty());
    saved.mons = fits;
    Ok(())
}

/// It is one of the person's own Pokémon: they are drawn with the rest of what is theirs.
fn own_mon(subject: &Subject) -> Option<(&str, Which)> {
    match subject {
        Subject::Pokemon { id, which } if id.starts_with(&pokemon::constant("")) => Some((id, *which)),
        _ => None,
    }
}

/// What the engine calls somebody of the person's own.
pub fn constant(kind: New, id: &str) -> String {
    match kind {
        New::Person | New::Thing => format!("{}FORGE_{id}", people::PREFIX),
        New::Trainer => format!("{}FORGE_{id}", faces::PREFIX),
    }
}

/// The people or the trainers of the person's own, to choose them from the lists of the project. `others`: the names
/// there are already.
pub(crate) fn choices(host: &Host, root: &str, kind: New, others: &names::Taken) -> Result<Vec<Choice>> {
    let saved = load(&files(host, root))?.unwrap_or_default();
    let own = if kind == New::Trainer { saved.faces } else { saved.people };
    let one = |o: Own| Choice { id: constant(kind, &o.id), name: o.name, ..Default::default() };
    let mut list: Vec<Choice> = own.into_iter().map(one).collect();
    names::tell_own(list.iter_mut().map(Choice::both), others);
    Ok(list)
}

/// It is one of the person's own.
pub(crate) fn is_own(kind: New, constant: &str) -> bool {
    constant.starts_with(&self::constant(kind, ""))
}

impl Saved {
    fn own(&mut self, kind: New) -> &mut Vec<Own> {
        match kind {
            New::Person | New::Thing => &mut self.people,
            New::Trainer => &mut self.faces,
        }
    }

    /// Somebody of the game no longer has a list of colours of the person's. Returns the one the game gave them.
    fn leave(&mut self, name: &str) -> Option<String> {
        self.apart.values_mut().find_map(|who| who.remove(name))
    }
}

// ---------------------------------------------------------------- one drawing

/// A drawing and who it has to do with.
struct Found<'a> {
    body: Body,
    same: Vec<String>,
    tinted: Vec<String>,
    /// If it is somebody on a map.
    people: Option<Rc<People>>,
    /// If it is a Pokémon.
    mons: Option<Rc<Mons<'a>>>,
    /// If it grows from a berry: the name of its own colours, and the ones the game gives it.
    tree: Option<(String, String)>,
}

/// The big lists of the engine, read only once for all that is done in one go.
#[derive(Default)]
struct Read<'a> {
    /// Nothing of what is drawn changes them.
    mons: Option<Rc<Mons<'a>>>,
    /// These do change once the project is written, with who has colours of their own.
    people: Option<Rc<People>>,
    trees: Option<Rc<Trees>>,
}

impl<'a> Read<'a> {
    fn mons(&mut self, f: &Files<'a>) -> Result<Rc<Mons<'a>>> {
        match &self.mons {
            Some(mons) => Ok(mons.clone()),
            None => Ok(self.mons.insert(Rc::new(Mons::read(f)?)).clone()),
        }
    }

    fn people(&mut self, f: &Files, game: Game) -> Result<Rc<People>> {
        match &self.people {
            Some(people) => Ok(people.clone()),
            None => Ok(self.people.insert(Rc::new(People::read(f, game)?)).clone()),
        }
    }

    fn trees(&mut self, f: &Files) -> Result<Rc<Trees>> {
        match &self.trees {
            Some(trees) => Ok(trees.clone()),
            None => Ok(self.trees.insert(Rc::new(Trees::read(f)?)).clone()),
        }
    }
}

fn find<'a>(f: &Files<'a>, game: Game, saved: &Saved, subject: &Subject, read: &mut Read<'a>) -> Result<Found<'a>> {
    let (mut people, mut mons, mut tree) = (None, None, None);
    let (body, (same, tinted)) = match subject {
        Subject::Person { id } => {
            let all = read.people(f, game)?;
            let tag = all.named(id).and_then(|name| saved.apart.values().find_map(|who| who.get(name)));
            let engine = tag.and_then(|tag| all.colours.get(tag).cloned());
            let found = (all.body(f, id, engine)?, all.alike(id));
            people = Some(all);
            found
        }
        Subject::Trainer { id, behind } => {
            let all = Faces::read(f)?;
            (all.body(f, id, *behind)?, all.alike(id, *behind))
        }
        Subject::Pokemon { id, which } => {
            let all = read.mons(f)?;
            let found = (all.body(f, id, *which, &saved.mons, &saved.dyed)?, all.alike(id, *which, &saved.dyed));
            mons = Some(all);
            found
        }
        Subject::Item { id } => {
            let (body, same, tinted) = things::item(f, id)?;
            (body, (same, tinted))
        }
        Subject::Head { girl } => (things::head(f, game, *girl)?, Default::default()),
        Subject::Speech { girl } => (things::speech(f, *girl)?, Default::default()),
        Subject::Berry { id } => {
            let all = read.people(f, game)?;
            let grown = read.trees(f)?.grown(f, &all, id, |key| saved.trees.contains(key))?;
            tree = Some((grown.key, grown.engine));
            (grown.body, (grown.same, Vec::new()))
        }
        Subject::Film { id } | Subject::Backdrop { id } => return Err(f.bad(id)),
    };
    Ok(Found { body, same, tinted, people, mons, tree })
}

impl Found<'_> {
    fn opened(self, f: &Files, subject: &Subject) -> Result<Opened> {
        let art = &self.body.art;
        let _kept = fs::warm(f.host, f.root, &art.rels());
        let sheet = art.sheet(f, false)?;
        let first = if art.mine { sheet.clone() } else { art.sheet(f, true)? };
        let reduced = matches!(art.ink, Ink::Deep { .. });
        let floors = match (&self.mons, coat_of(subject)) {
            (Some(mons), Some((id, which))) => mons.floors(f, &id, which, &self.body.poses)?,
            _ => Vec::new(),
        };
        Ok(Opened {
            changed: !sheet.same(&first),
            recoloured: !sheet.dyed_like(&first),
            colours: match art.ink {
                Ink::Lists { .. } => Colours::Lists,
                Ink::Print => Colours::Print,
                _ => Colours::Free,
            },
            lists: art.lists(f)?,
            sheet,
            reduced,
            poses: self.body.poses,
            moves: self.body.moves,
            same: self.same,
            tinted: self.tinted,
            floors,
            film: None,
        })
    }
}

/// One of the films, with the colours of the Pokémon that gives it its own.
fn film<'a>(
    f: &Files<'a>,
    game: Game,
    saved: &Saved,
    id: &str,
    read: &mut Read<'a>,
) -> Result<(&'static films::Film, Option<Vec<Colour>>)> {
    let film = films::find(game, id)?;
    let Some(mon) = film.mon() else { return Ok((film, None)) };
    let [normal, _] = read.mons(f)?.lists(&(mon.to_string(), Which::Battle), &saved.dyed);
    let rel = normal.ok_or_else(|| f.bad(mon))?;
    Ok((film, Some(art::colours_of(f, &rel, &f.bytes(&rel)?)?)))
}

/// Opens a drawing.
pub fn open(host: &Host, root: &str, subject: &Subject) -> Result<Opened> {
    if let Some((id, which)) = own_mon(subject) {
        return pokemon::drawing(host, root, id, which);
    }
    let f = files(host, root);
    let saved = load(&f)?.unwrap_or_default();
    let (game, mut read) = (kind_of(host, root).0, Read::default());
    if let Subject::Film { id } = subject {
        let (film, mon) = film(&f, game, &saved, id, &mut read)?;
        return films::open(&f, film, mon.as_deref());
    }
    if let Subject::Backdrop { id } = subject {
        return backdrops::open(&f, id);
    }
    find(&f, game, &saved, subject, &mut read)?.opened(&f, subject)
}

/// The first pose of each of these drawings, or the one it is known by, to tell them apart. `None` for one that cannot be read.
pub fn pictures(host: &Host, root: &str, subjects: &[Subject]) -> Result<Vec<Option<Vec<u8>>>> {
    let f = files(host, root);
    let (saved, game) = (load(&f)?.unwrap_or_default(), kind_of(host, root).0);
    let mut read = Read::default();
    let mut one = |subject: &Subject| {
        let sheet = match (own_mon(subject), subject) {
            (Some((id, which)), _) => pokemon::drawing(host, root, id, which)?.sheet,
            (_, Subject::Film { id }) => {
                let (film, mon) = film(&f, game, &saved, id, &mut read)?;
                films::sheet(&f, film, mon.as_deref())?
            }
            (_, Subject::Backdrop { id }) => backdrops::drawn(&f, id)?,
            _ => find(&f, game, &saved, subject, &mut read)?.body.art.sheet(&f, false)?,
        };
        let mut poses = sheet.points()?;
        // A tree is known by its berries, and they are the last to come. The same with a balloon: before, it is a dot.
        let last = match subject {
            Subject::Berry { .. } => true,
            Subject::Film { id } => films::find(game, id).is_ok_and(films::Film::comes_out),
            _ => false,
        };
        let which = if last { poses.len().saturating_sub(1) } else { 0 };
        let px = poses.swap_remove(which);
        let img = Indexed { w: sheet.width, h: sheet.height, px, colours: Vec::new() };
        whole(&img, &sheet.colours)
    };
    Ok(subjects.iter().map(|s| one(s).ok()).collect())
}

/// Leaves a drawing like that. `apart`: if others have its colours with another drawing, they keep them. Returns
/// whether somebody has another list of colours now.
fn put<'a>(
    f: &Files<'a>,
    game: Game,
    saved: &mut Saved,
    subject: &Subject,
    (sheet, apart): (&Sheet, bool),
    read: &mut Read<'a>,
) -> Result<bool> {
    let found = find(f, game, saved, subject, read)?;
    let mut art = found.body.art;
    let mut who: Vec<&String> = Vec::new();
    if let (Subject::Person { id }, Some(people), false) = (subject, &found.people, art.mine) {
        let before = art.sheet(f, false)?;
        let recoloured = !alike(&before.colours, &sheet.colours);
        let file = |id: &str| people.painted(id).map(|(_, colours)| colours);
        let there = found.same.iter().filter(|other| file(other).is_some());
        let (like, unlike): (Vec<&String>, Vec<&String>) = there.partition(|other| file(other) == file(id));
        if recoloured {
            who.push(id);
            who.extend(like);
            who.extend(found.tinted.iter().filter(|_| !apart));
        }
        if again(&before, sheet) {
            // The others who have this drawing with other colours, like the Regis, cannot keep them for a new one.
            who.extend(unlike);
        }
        if !who.is_empty() {
            let normal = recolour(f, saved, people, id, &who, &sheet.colours)?;
            if recoloured {
                let engine = saved.apart.values().find_map(|list| people.colours.get(list.get(people.named(id)?)?));
                art.ink = Ink::Own { normal, shiny: None, engine: engine.map(|e| (e.clone(), None)) };
            }
        }
    }
    if let Some((key, engine)) = &found.tree {
        art.ink = plant(f, saved, key, engine, &sheet.colours)?;
    }
    let mut moved = !who.is_empty();
    if let (Some(coat), Some(mons)) = (coat_of(subject), &found.mons) {
        let before = art.sheet(f, false)?;
        let recoloured = !before.dyed_like(sheet);
        let (same, tinted) = mons.kin(&coat.0, coat.1, &saved.dyed);
        let now = mons.lists(&coat, &saved.dyed);
        let (like, unlike): (Vec<Coat>, Vec<Coat>) = same.into_iter().partition(|c| mons.lists(c, &saved.dyed) == now);
        // The others who have this drawing with other colours cannot keep them for a new one.
        let joined = again(&before, sheet) && !unlike.is_empty();
        let own = saved.dyed.values().any(|who| who.contains(&coat));
        // The engine's lists that somebody else came with are never written over.
        let shared =
            if own { apart && !tinted.is_empty() } else { !mons.kin(&coat.0, coat.1, &Dyed::new()).1.is_empty() };
        if joined || (recoloured && shared) {
            let mut who = vec![coat.clone()];
            who.extend(like);
            who.extend(unlike.into_iter().filter(|_| joined));
            who.extend(tinted.into_iter().filter(|_| recoloured && !apart));
            let [normal, shiny] = dye(f, saved, mons, who, sheet)?;
            let [first, other] = mons.engine_lists(&coat);
            art.ink = Ink::Own { normal, shiny: Some(shiny), engine: first.map(|first| (first, other)) };
            moved = true;
        }
    }
    art.save(f, sheet)?;
    if let (Subject::Pokemon { id, which }, Some(mons), Some(list)) = (subject, &found.mons, sheet.list) {
        // The list of colours goes with the picture, and others may have the same one.
        for (who, field, engine) in mons.listed(id, *which)? {
            let fields = saved.mons.entry(who).or_default();
            if list == engine {
                fields.remove(field);
            } else {
                fields.insert(field.to_string(), list.to_string());
            }
        }
        if let Ink::Lists { now, .. } = &mut art.ink {
            *now = list;
        }
    }
    if !art.mine {
        // Several berries give the same tree: what is said of one of them is said of all.
        let same = |id: &String| Subject::Berry { id: id.clone() };
        for other in found.same.iter().filter(|_| found.tree.is_some()).map(same) {
            saved.changed.remove(&other);
        }
        if art.sheet(f, false)?.same(&art.sheet(f, true)?) {
            saved.changed.remove(subject);
        } else {
            saved.changed.insert(subject.clone());
        }
    }
    if found.mons.is_some() {
        fit(f, saved, found.mons.as_deref())?;
    }
    Ok(moved)
}

/// Gives what grows there these colours: a list of its own, unless they are the ones of the game.
fn plant(f: &Files, saved: &mut Saved, key: &str, engine: &str, colours: &[Colour]) -> Result<Ink> {
    let rel = made::tree_pal(key);
    if alike(&art::colours_of(f, engine, &f.original(engine)?)?, colours) {
        if saved.trees.remove(key) {
            f.retire(&rel)?;
        }
        return Ok(Ink::Own { normal: engine.to_string(), shiny: None, engine: None });
    }
    f.write(&rel, &crate::cover::write_colours(colours))?;
    saved.trees.insert(key.to_string());
    Ok(Ink::Own { normal: rel, shiny: None, engine: Some((engine.to_string(), None)) })
}

/// How a Pokémon of the game looks in a battle or on the maps, if that is what the drawing is.
fn coat_of(subject: &Subject) -> Option<Coat> {
    match subject {
        Subject::Pokemon { id, which } if which.coated() => Some((id.clone(), *which)),
        _ => None,
    }
}

/// More than half of a drawing is another one.
fn again(before: &Sheet, now: &Sheet) -> bool {
    let (mut drawn, mut other) = (0, 0);
    for (a, b) in before.poses.iter().zip(&now.poses).flat_map(|(a, b)| a.bytes().zip(b.bytes())) {
        drawn += (a != b'0' || b != b'0') as usize;
        other += (a != b) as usize;
    }
    other * 2 > drawn
}

/// These people leave the list of colours they have for a new one, that is named after `id`. Returns its file.
fn recolour(
    f: &Files,
    saved: &mut Saved,
    people: &People,
    id: &str,
    who: &[&String],
    colours: &[Colour],
) -> Result<String> {
    let mut list = Apart::new();
    // Some people of the engine are the same one under two names.
    for name in who.iter().filter_map(|id| people.named(id)).collect::<BTreeSet<_>>() {
        let tag = saved.leave(name).or_else(|| people.tag(name).map(str::to_string));
        list.insert(name.to_string(), tag.ok_or_else(|| f.bad(name))?);
    }
    drop_lists(f, saved, |who| who.is_empty())?;
    let id = id.strip_prefix(people::PREFIX).unwrap_or(id);
    let names = std::iter::once(id.to_string()).chain((2..).map(|n| format!("{id}_{n}")));
    let key = names.into_iter().find(|key| !saved.apart.contains_key(key)).unwrap_or_default();
    let rel = made::colours_pal(&key);
    f.write(&rel, &crate::cover::write_colours(colours))?;
    saved.apart.insert(key, list);
    Ok(rel)
}

/// The same for the Pokémon: the first of them gives its name to the lists. Returns their files.
fn dye(f: &Files, saved: &mut Saved, mons: &Mons, who: Vec<Coat>, sheet: &Sheet) -> Result<[String; 2]> {
    let id = who.first().map_or("", |(id, _)| id.trim_start_matches("SPECIES_")).to_string();
    for coat in &who {
        saved.dyed.values_mut().for_each(|list| _ = list.remove(coat));
        // Whoever had the engine's list for them alone may have changed it.
        mons.engine_lists(coat).iter().flatten().try_for_each(|rel| f.put(rel, None))?;
    }
    drop_dyes(f, saved, |who| who.is_empty())?;
    let names = std::iter::once(id.clone()).chain((2..).map(|n| format!("{id}_{n}")));
    let key = names.into_iter().find(|key| !saved.dyed.contains_key(key)).unwrap_or_default();
    let files = mons::dyes(&key);
    f.write(&files[0], &crate::cover::write_colours(&sheet.colours))?;
    f.write(&files[1], &crate::cover::write_colours(sheet.shiny.as_ref().unwrap_or(&sheet.colours)))?;
    saved.dyed.insert(key, who.into_iter().collect());
    Ok(files)
}

fn drop_dyes(f: &Files, saved: &mut Saved, gone: impl Fn(&BTreeSet<Coat>) -> bool) -> Result<()> {
    let keys: Vec<String> = saved.dyed.iter().filter(|(_, who)| gone(who)).map(|(key, _)| key.clone()).collect();
    for key in keys {
        saved.dyed.remove(&key);
        mons::dyes(&key).iter().try_for_each(|rel| f.retire(rel))?;
    }
    Ok(())
}

/// Takes away the lists of colours that are no longer needed, with their files.
fn drop_lists(f: &Files, saved: &mut Saved, gone: impl Fn(&Apart) -> bool) -> Result<()> {
    let keys: Vec<String> = saved.apart.iter().filter(|(_, who)| gone(who)).map(|(key, _)| key.clone()).collect();
    for key in keys {
        saved.apart.remove(&key);
        f.retire(&made::colours_pal(&key))?;
    }
    Ok(())
}

/// Whoever has colours of the person's that are the ones the game paints them with goes back to the game's list.
fn tidy(f: &Files, saved: &mut Saved, people: &People) -> Result<()> {
    let colours = |rel: &str| art::colours_of(f, rel, &f.bytes(rel)?);
    let mut engine: BTreeMap<String, Vec<Colour>> = BTreeMap::new();
    for (key, who) in &mut saved.apart {
        let own = colours(&made::colours_pal(key))?;
        for tag in who.values() {
            if !engine.contains_key(tag) {
                let rel = people.colours.get(tag).ok_or_else(|| f.bad(tag.as_str()))?;
                engine.insert(tag.clone(), colours(rel)?);
            }
        }
        who.retain(|_, tag| !alike(&own, &engine[tag]));
    }
    drop_lists(f, saved, |who| who.is_empty())
}

/// The same for the Pokémon.
fn tidy_dyes(f: &Files, saved: &mut Saved, mons: &Mons) -> Result<()> {
    for (key, who) in &mut saved.dyed {
        let read = |rel: &String, engine: bool| {
            art::colours_of(f, rel, &if engine { f.original(rel)? } else { f.bytes(rel)? })
        };
        let own = mons::dyes(key).iter().map(|rel| read(rel, false)).collect::<Result<Vec<_>>>()?;
        for coat in who.clone() {
            let engine =
                mons.engine_lists(&coat).iter().flatten().map(|rel| read(rel, true)).collect::<Result<Vec<_>>>()?;
            if engine.len() != own.len() || own.iter().zip(&engine).all(|(a, b)| alike(a, b)) {
                who.remove(&coat);
            }
        }
    }
    drop_dyes(f, saved, |who| who.is_empty())
}

/// Leaves everything in order after who has which colours has changed, with the engine's files already so. `given`: a
/// drawing was given back, and not another one saved.
fn settle<'a>(f: &Files<'a>, game: Game, saved: &mut Saved, read: &mut Read<'a>, given: bool) -> Result<()> {
    if !saved.apart.is_empty() {
        tidy(f, saved, &*read.people(f, game)?)?;
    }
    if !saved.dyed.is_empty() {
        tidy_dyes(f, saved, &*read.mons(f)?)?;
    }
    made::write(f, saved)?;
    read.people = None;
    // What was changed may be the game's again without having touched it.
    for other in saved.changed.clone().into_iter().filter(|s| !matches!(s, Subject::Film { .. })) {
        let art = find(f, game, saved, &other, read)?.body.art;
        if art.sheet(f, false)?.same(&art.sheet(f, true)?) {
            saved.changed.remove(&other);
        }
    }
    // A list was made for one of the drawings that have changed. Without it, it goes if that one was given back; if
    // that one just has other colours now, another who has it answers for it.
    if !saved.dyed.is_empty() {
        let mons = read.mons(f)?;
        let mut known: BTreeSet<Coat> = saved.changed.iter().filter_map(coat_of).collect();
        for (id, which) in known.clone() {
            known.extend(mons.kin(&id, which, &saved.dyed).0);
        }
        let lost = |who: &BTreeSet<Coat>| who.is_disjoint(&known);
        if given {
            drop_dyes(f, saved, lost)?;
        } else {
            let first = saved.dyed.values().filter(|who| lost(who)).filter_map(|who| who.first().cloned());
            saved.changed.extend(first.map(|(id, which)| Subject::Pokemon { id, which }));
        }
    }
    if saved.apart.is_empty() {
        return Ok(());
    }
    let people = read.people(f, game)?;
    let mut known: BTreeSet<String> = BTreeSet::new();
    for id in saved.changed.iter().filter_map(|s| if let Subject::Person { id } = s { Some(id) } else { None }) {
        let ids = std::iter::once(id.clone()).chain(people.alike(id).0);
        known.extend(ids.filter_map(|id| people.named(&id).map(str::to_string)));
    }
    let lost = |who: &Apart| !who.keys().any(|name| known.contains(name));
    if given {
        return drop_lists(f, saved, lost);
    }
    for who in saved.apart.values().filter(|who| lost(who)) {
        let mut ids = people.rows.iter().filter(|(id, name)| who.contains_key(name) && people.drawable(id));
        saved.changed.extend(ids.next().map(|(id, _)| Subject::Person { id: id.clone() }));
    }
    Ok(())
}

/// Saves a drawing, and opens it again as the game has it now.
pub fn save(host: &Host, root: &str, subject: &Subject, sheet: &Sheet, apart: bool) -> Result<Opened> {
    fs::together(host, root, || {
        if let Some((id, which)) = own_mon(subject) {
            pokemon::draw(host, root, id, which, Some(sheet))?;
            return pokemon::drawing(host, root, id, which);
        }
        if let Subject::Film { id } = subject {
            return in_film(host, root, id, Some(sheet));
        }
        let f = files(host, root);
        if let Subject::Backdrop { id } = subject {
            backdrops::draw(&f, id, sheet)?;
            return backdrops::open(&f, id);
        }
        let game = kind_of(host, root).0;
        let mut saved = load(&f)?.unwrap_or_default();
        let mut read = Read::default();
        if put(&f, game, &mut saved, subject, (sheet, apart), &mut read)? {
            settle(&f, game, &mut saved, &mut read, false)?;
        }
        store(&f, &mut saved)?;
        read.people = None;
        find(&f, game, &saved, subject, &mut read)?.opened(&f, subject)
    })
}

/// Leaves one of the films like that, or as the game came with it.
fn in_film(host: &Host, root: &str, id: &str, sheet: Option<&Sheet>) -> Result<Opened> {
    let (f, game) = (files(host, root), kind_of(host, root).0);
    let mut saved = load(&f)?.unwrap_or_default();
    let (film, mon) = film(&f, game, &saved, id, &mut Read::default())?;
    match sheet {
        Some(sheet) => films::save(&f, film, sheet)?,
        None => films::give_back(&f, film)?,
    }
    saved.changed.insert(Subject::Film { id: id.into() });
    // Others have its colours, or its picture: what was changed may be the game's again, all of it.
    for other in saved.changed.clone() {
        match &other {
            Subject::Film { id } if films::goes_with(film, id) && films::untouched(&f, films::find(game, id)?)? => {
                saved.changed.remove(&other);
            }
            _ => {}
        }
    }
    store(&f, &mut saved)?;
    films::open(&f, film, mon.as_deref())
}

/// Whether the first Pokémon goes behind the hero in the project, and whether it does in the engine as it came.
/// `None` if the engine does not know how.
pub(crate) fn following(host: &Host, root: &str) -> Result<Option<(bool, bool)>> {
    let f = files(host, root);
    let Some(engine) = made::follows(&f)? else { return Ok(None) };
    Ok(Some((load(&f)?.and_then(|saved| saved.follow).unwrap_or(engine), engine)))
}

/// Has the first Pokémon of the team go behind the hero on the maps, or not.
pub fn follow(host: &Host, root: &str, on: bool) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let engine = made::follows(&f)?.ok_or_else(|| ForgeError::new("drawing_engine", "OW_FOLLOWERS_ENABLED"))?;
        let mut saved = load(&f)?.unwrap_or_default();
        saved.follow = (on != engine).then_some(on);
        store(&f, &mut saved)
    })
}

/// How many different squares of 8×8 points one of the films, or of the backdrops of the battles, takes like that, and
/// how many fit.
pub fn squares(host: &Host, root: &str, id: &str, sheet: &Sheet) -> Result<(usize, usize)> {
    if backdrops::is(id) {
        return backdrops::measure(sheet);
    }
    films::measure(&files(host, root), films::find(kind_of(host, root).0, id)?, sheet)
}

/// Makes the ones that look alike the same, until they fit.
pub fn simplify(host: &Host, root: &str, id: &str, sheet: &Sheet) -> Result<Sheet> {
    if backdrops::is(id) {
        return backdrops::simplify(sheet);
    }
    films::simplify(&files(host, root), films::find(kind_of(host, root).0, id)?, sheet)
}

/// The image of the person's as a pose of one of the films, or as all of them.
pub fn bring_film(host: &Host, root: &str, id: &str, sheet: &Sheet, pose: usize, image: &[u8]) -> Result<Brought> {
    if backdrops::is(id) {
        return backdrops::bring(image);
    }
    let f = files(host, root);
    let saved = load(&f)?.unwrap_or_default();
    let (film, mon) = film(&f, kind_of(host, root).0, &saved, id, &mut Read::default())?;
    films::bring(&f, film, mon.as_deref(), (sheet, pose), image)
}

/// What was drawn is no longer there: somebody else takes it away.
pub(crate) fn forget(host: &Host, root: &str, subject: &Subject) -> Result<()> {
    let f = files(host, root);
    let mut saved = load(&f)?.unwrap_or_default();
    if saved.changed.remove(subject) {
        store(&f, &mut saved)?;
    }
    Ok(())
}

/// Leaves a drawing as the game came with it.
pub fn give_back(host: &Host, root: &str, subject: &Subject) -> Result<Opened> {
    fs::together(host, root, || {
        if let Some((id, which)) = own_mon(subject) {
            pokemon::draw(host, root, id, which, None)?;
            return pokemon::drawing(host, root, id, which);
        }
        if let Subject::Film { id } = subject {
            return in_film(host, root, id, None);
        }
        let f = files(host, root);
        let game = kind_of(host, root).0;
        let mut saved = load(&f)?.unwrap_or_default();
        let mut read = Read::default();
        let found = find(&f, game, &saved, subject, &mut read)?;
        let mut art = found.body.art;
        if art.mine {
            return Err(f.bad(format!("{subject:?}")));
        }
        let first = art.sheet(&f, true)?;
        if let (Subject::Person { id }, Some(people)) = (subject, &found.people) {
            // The ones who have the same drawing with the same colours have the game's again too. The rest of the ones
            // who share its colours keep them.
            let colours = |id: &str| -> Result<Option<Vec<Colour>>> {
                people.painted(id).map(|(_, rel)| art::colours_of(&f, rel, &f.bytes(rel)?)).transpose()
            };
            let now = colours(id)?.unwrap_or_default();
            for other in std::iter::once(id).chain(&found.same) {
                if let (Some(theirs), Some(name)) = (colours(other)?, people.named(other)) {
                    if alike(&theirs, &now) {
                        saved.leave(name);
                    }
                }
            }
            if let Ink::Own { normal, engine, .. } = &mut art.ink {
                *normal = engine.take().map_or(std::mem::take(normal), |(engine, _)| engine);
            }
            art.save(&f, &first)?;
        } else if let (Some(coat), Some(mons)) = (coat_of(subject), &found.mons) {
            let (now, dyed) = (mons.lists(&coat, &saved.dyed), saved.dyed.clone());
            for other in std::iter::once(&coat).chain(&mons.kin(&coat.0, coat.1, &dyed).0) {
                if mons.lists(other, &dyed) == now {
                    saved.dyed.values_mut().for_each(|who| _ = who.remove(other));
                }
            }
            if let Ink::Own { normal, shiny, engine } = &mut art.ink {
                if let Some(first) = engine.take() {
                    (*normal, *shiny) = first;
                }
            }
            art.save(&f, &first)?;
        } else {
            put(&f, game, &mut saved, subject, (&first, false), &mut read)?;
        }
        settle(&f, game, &mut saved, &mut read, true)?;
        if let Some(mons) = read.mons.as_deref() {
            fit(&f, &mut saved, Some(mons))?;
        }
        store(&f, &mut saved)?;
        read.people = None;
        find(&f, game, &saved, subject, &mut read)?.opened(&f, subject)
    })
}

/// Which drawings there are of a Pokémon.
pub fn parts(host: &Host, root: &str, species: &str) -> Result<Vec<Which>> {
    if species.starts_with(&pokemon::constant("")) {
        return pokemon::parts_of(host, root, species);
    }
    Mons::read(&files(host, root))?.parts(species)
}

/// The small drawing of a Pokémon made from the one it has in a battle, to start from it. `which`: the one of whom.
pub fn small(host: &Host, root: &str, species: &str, which: Which) -> Result<Sheet> {
    if species.starts_with(&pokemon::constant("")) {
        return pokemon::icon_of(host, root, species);
    }
    let (front, colours) = {
        let of = |which| open(host, root, &Subject::Pokemon { id: species.into(), which });
        // Of some females there is no drawing of their own from the front.
        let hers = if which == Which::IconFemale { of(Which::Female).ok() } else { None };
        let hers = hers.filter(|o| o.poses.first().is_some_and(|p| p.key == "front"));
        let sheet = hers.map_or_else(|| of(Which::Battle), Ok)?.sheet;
        let px = sheet.points()?.swap_remove(0);
        (Indexed { w: sheet.width, h: sheet.height, px, colours: sheet.colours.clone() }, sheet.colours)
    };
    let lists = pokemon::icon_lists(host, root)?;
    let icon = dressed(&icon_of(&front, &colours)?, &lists);
    let poses: Vec<Vec<u8>> = icon.picture.px.chunks(SMALL * SMALL).map(<[u8]>::to_vec).collect();
    Ok(Sheet { list: Some(icon.list), ..Sheet::of(SMALL, SMALL, &poses, &lists[icon.list]) })
}

/// The image of the person's as a pose of a drawing, or as all of them. `floor`: it goes on the floor, with this many
/// rows below, and not in the middle.
pub fn bring(
    sheet: &Sheet,
    pose: usize,
    image: &[u8],
    colours: Colours,
    lists: &[Vec<Colour>],
    floor: Option<usize>,
) -> Result<Brought> {
    let paint = painted(colours, lists, &[]);
    sheet::bring(sheet, pose, image, paint, floor.map_or(Fit::Middle, Fit::Floor))
}

/// The pictures of something of the person's that moves, one under another in a single image, as the poses of `sheet`:
/// the ones of the drawing that go one after another. `busy`: the colours the rest of its poses are painted with.
pub fn bring_moving(
    sheet: &Sheet,
    image: &[u8],
    colours: Colours,
    lists: &[Vec<Colour>],
    floor: Option<usize>,
    busy: &[usize],
) -> Result<Brought> {
    if busy.iter().any(|&n| n >= COLOURS) {
        return Err(ForgeError::new("drawing_bad", format!("{busy:?}")));
    }
    sheet::bring_moving(sheet, image, painted(colours, lists, busy), floor.map_or(Fit::Middle, Fit::Floor))
}

fn painted<'a>(colours: Colours, lists: &'a [Vec<Colour>], busy: &'a [usize]) -> Paint<'a> {
    match colours {
        Colours::Free => Paint::Free { busy, shut: &[] },
        Colours::Lists => Paint::Lists(lists),
        Colours::Print => Paint::Print,
    }
}

// ---------------------------------------------------------------- somebody new

/// What somebody new starts from: the drawing of somebody of the game, or nothing, of that size.
pub fn start(host: &Host, root: &str, kind: New, from: Option<&str>, size: Option<(usize, usize)>) -> Result<Opened> {
    let f = files(host, root);
    let (mut sheet, body) = match (kind, from) {
        (New::Person, Some(id)) => {
            let people = People::read(&f, kind_of(host, root).0)?;
            let body = people.walking(&f, id)?;
            (body.art.sheet(&f, false)?, Some(body))
        }
        (New::Trainer, Some(id)) => {
            let mut body = Faces::read(&f)?.body(&f, id, false)?;
            body.art.cells.truncate(1);
            (body.art.sheet(&f, false)?, Some(body))
        }
        _ => (Sheet::of(0, 0, &[], &[BEHIND]), None),
    };
    let (w, h) = match (kind, &body) {
        (_, Some(body)) => body.art.size,
        (New::Trainer, None) => (faces::SIDE, faces::SIDE),
        _ => size.unwrap_or(SIZES[1]),
    };
    let (poses, moves) = match kind {
        New::Trainer => (vec![Pose { key: "front".into(), ..Pose::default() }], Vec::new()),
        _ => people::standard(),
    };
    if body.is_none() {
        sheet = blank((w, h), poses.len());
    }
    check(kind, &sheet)?;
    Ok(fresh(sheet, poses, moves))
}

fn blank((w, h): (usize, usize), poses: usize) -> Sheet {
    let colours: Vec<Colour> = std::iter::once(BEHIND).chain(FIRST).collect();
    Sheet { width: w, height: h, poses: vec![digits(&vec![0; w * h]); poses], ..Sheet::of(0, 0, &[], &colours) }
}

/// What a thing starts from: another one of the game, as it is seen first, or nothing, of that size. It has only a
/// pose: the rest are made in it.
pub fn start_thing(host: &Host, root: &str, from: Option<&str>, size: (usize, usize)) -> Result<Opened> {
    let f = files(host, root);
    let sheet = match from {
        Some(id) => {
            let there = People::read(&f, kind_of(host, root).0)?.body(&f, id, None)?.art.sheet(&f, false)?;
            Sheet { poses: there.poses.into_iter().take(1).collect(), ..there }
        }
        None => blank(size, 1),
    };
    check(New::Thing, &sheet)?;
    Ok(fresh(sheet, moving::poses(1), Vec::new()))
}

/// Something that is not in the game yet.
fn fresh(sheet: Sheet, poses: Vec<Pose>, moves: Vec<Move>) -> Opened {
    Opened {
        sheet,
        poses,
        moves,
        colours: Colours::Free,
        lists: Vec::new(),
        same: Vec::new(),
        tinted: Vec::new(),
        changed: false,
        recoloured: false,
        reduced: false,
        floors: Vec::new(),
        film: None,
    }
}

/// The drawing is one of somebody new.
fn check(kind: New, sheet: &Sheet) -> Result<()> {
    let size = (sheet.width, sheet.height);
    let fits = match kind {
        New::Person => SIZES.contains(&size) && sheet.poses.len() == made::POSES,
        New::Trainer => size == (faces::SIDE, faces::SIDE) && sheet.poses.len() == 1,
        New::Thing => moving::SIZES.contains(&size) && (1..=moving::POSES).contains(&sheet.poses.len()),
    };
    let bad = || ForgeError::new("drawing_bad", format!("{}×{}×{}", size.0, size.1, sheet.poses.len()));
    fits.then_some(()).ok_or_else(bad)
}

fn named(name: &str) -> Result<String> {
    // It goes in a comment of the code too.
    let name: String = name.chars().filter(|c| !c.is_control() && *c != '\\').collect();
    let name = name.trim().to_string();
    match name.chars().count() {
        0 => Err(ForgeError::new("drawing_name_empty", "")),
        n if n > NAME_LENGTH => Err(ForgeError::new("drawing_name_long", NAME_LENGTH.to_string())),
        _ => Ok(name),
    }
}

/// Adds somebody to the game. Returns who it is, to go on with.
pub fn create(host: &Host, root: &str, kind: New, name: &str, sheet: &Sheet) -> Result<Subject> {
    if kind == New::Thing {
        return Err(ForgeError::new("drawing_bad", name));
    }
    add(host, root, (kind, None), name, sheet)
}

/// The same with a thing, that goes through its poses like that.
pub fn create_thing(host: &Host, root: &str, name: &str, sheet: &Sheet, beats: Vec<Beat>) -> Result<Subject> {
    let moving = Moving { poses: sheet.poses.len(), beats };
    moving.check()?;
    add(host, root, (New::Thing, Some(moving)), name, sheet)
}

/// Leaves a thing with that drawing and that pace: it may have more poses than before, or another size.
pub fn set_thing(host: &Host, root: &str, id: &str, sheet: &Sheet, beats: Vec<Beat>) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let moving = Moving { poses: sheet.poses.len(), beats };
        moving.check()?;
        check(New::Thing, sheet)?;
        let mut saved = load(&f)?.unwrap_or_default();
        let one = saved.people.iter_mut().find(|o| constant(New::Thing, &o.id) == id && o.moving.is_some());
        let one = one.ok_or_else(|| f.bad(id))?;
        one.moving = Some(moving);
        f.write(&png_of(New::Thing, &one.id), &side_by_side(sheet)?)?;
        store(&f, &mut saved)
    })
}

/// The poses of a drawing one beside another, with its colours: the file of somebody of the person's own.
fn side_by_side(sheet: &Sheet) -> Result<Vec<u8>> {
    let points = sheet.points()?;
    let mut img = Indexed {
        w: sheet.width * points.len(),
        h: sheet.height,
        px: vec![0; sheet.width * sheet.height * points.len()],
        colours: sheet.colours.clone(),
    };
    for (n, pose) in points.iter().enumerate() {
        sheet::paste(&mut img, (n * sheet.width, 0), sheet.width, pose);
    }
    write_sprite(&img)
}

fn add(host: &Host, root: &str, new: (New, Option<Moving>), name: &str, sheet: &Sheet) -> Result<Subject> {
    fs::together(host, root, || {
        let f = files(host, root);
        let (kind, moving) = new;
        let name = named(name)?;
        check(kind, sheet)?;
        let mut saved = load(&f)?.unwrap_or_default();
        let (nameless, most) = match kind {
            New::Person => ("PERSONA", made::PEOPLE),
            New::Trainer => ("ENTRENADOR", made::FACES),
            New::Thing => ("COSA", made::PEOPLE),
        };
        let own = saved.own(kind);
        let id = names::id_of(&name, nameless, |id| own.iter().any(|o| o.id == id));
        let slot = (0..).find(|n| !own.iter().any(|o| o.slot == *n)).unwrap_or(0);
        if slot >= most {
            return Err(ForgeError::new("drawing_full", most.to_string()));
        }
        own.push(Own { id: id.clone(), slot, name, moving });
        f.write(&png_of(kind, &id), &side_by_side(sheet)?)?;
        store(&f, &mut saved)?;
        let id = constant(kind, &id);
        Ok(match kind {
            New::Trainer => Subject::Trainer { id, behind: false },
            _ => Subject::Person { id },
        })
    })
}

fn png_of(kind: New, id: &str) -> String {
    match kind {
        New::Person | New::Thing => made::person_png(id),
        New::Trainer => made::face_png(id),
    }
}

/// Gives somebody of the person's own another name.
pub fn rename(host: &Host, root: &str, kind: New, id: &str, name: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let name = named(name)?;
        let mut saved = load(&f)?.unwrap_or_default();
        let one = saved.own(kind).iter_mut().find(|o| constant(kind, &o.id) == id).ok_or_else(|| f.bad(id))?;
        one.name = name;
        store(&f, &mut saved)
    })
}

/// Takes away somebody of the person's own, if they are nowhere in the project.
pub fn remove(host: &Host, root: &str, kind: New, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?.unwrap_or_default();
        if let Some(maps) = uses(host, root, &[id.to_string()])?.remove(id) {
            return Err(ForgeError::new("drawing_used", maps.join(", ")));
        }
        let own = saved.own(kind);
        let at = own.iter().position(|o| constant(kind, &o.id) == id).ok_or_else(|| f.bad(id))?;
        let gone = own.remove(at);
        store(&f, &mut saved)?;
        f.retire(&png_of(kind, &gone.id))
    })
}

/// The maps where each of these comes out, by their constant. The ones that come out nowhere are left out.
pub(crate) fn uses(host: &Host, root: &str, ids: &[String]) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let mut look = |map: &str, text: &str| {
        for id in ids.iter().filter(|id| text.contains(&format!("\"{id}\""))) {
            let maps = out.entry(id.clone()).or_default();
            if !maps.iter().any(|m| m == map) {
                maps.push(map.to_string());
            }
        }
    };
    for (map, scenes) in crate::scene::people(host, root)? {
        look(&map, &serde_json::to_string(&scenes)?);
    }
    // The trainers of the game are in the maps too, and what they look like is said somewhere else.
    for (map, pic) in crate::base::pictured(host, root, ids)? {
        look(&map, &format!("\"{pic}\""));
    }
    let maps: Vec<String> = crate::map::list(host, root)?.into_iter().map(|m| m.name).collect();
    let rels: Vec<String> = maps.iter().map(|m| format!("data/maps/{m}/map.json")).collect();
    let _kept = fs::warm(host, root, &rels);
    let f = files(host, root);
    for (map, rel) in maps.iter().zip(&rels) {
        let Some(bytes) = f.maybe(rel)? else { continue };
        let text = String::from_utf8_lossy(&bytes);
        if !ids.iter().any(|id| text.contains(id.as_str())) {
            continue;
        }
        // Whom Forge put there is the ones of the scenes the last time the game was made: the scenes know better.
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(mut json) => {
                if let Some(list) = json["object_events"].as_array_mut() {
                    list.retain(|o| !crate::scene::is_forge(o));
                }
                look(map, &json.to_string());
            }
            Err(_) => look(map, &text),
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- everything there is

/// The drawings of the hero, in the order they are thought of.
fn hero(people: &People, trainers: &[Subject], game: Game, girl: bool) -> Vec<Part> {
    let name = match (game, girl) {
        // She is Leaf in the pictures of the trainers, and Green on the maps.
        (Game::Firered, true) => "GREEN".to_string(),
        _ => things::hero(game, girl).to_uppercase(),
    };
    let mut out = Vec::new();
    let face = format!("{}{}", faces::PREFIX, things::hero(game, girl).to_uppercase());
    for (key, behind) in [("battle", false), ("behind", true)] {
        let subject = Subject::Trainer { id: face.clone(), behind };
        if trainers.contains(&subject) {
            out.push(Part { key, subject });
        }
    }
    let doing = [
        ("walk", "NORMAL"),
        ("mach_bike", "MACH_BIKE"),
        ("acro_bike", "ACRO_BIKE"),
        ("bike", "BIKE"),
        ("surf", "SURFING"),
        ("surf", "SURF"),
        ("underwater", "UNDERWATER"),
        ("fish", "FISHING"),
        ("fish", "FISH"),
        ("field_move", "FIELD_MOVE"),
        ("water", "WATERING"),
        ("decorate", "DECORATING"),
        ("seeker", "VS_SEEKER"),
        ("seeker_bike", "VS_SEEKER_BIKE"),
    ];
    for (key, what) in doing {
        let id = format!("{}{name}_{what}", people::PREFIX);
        if people.drawable(&id) {
            out.push(Part { key, subject: Subject::Person { id } });
        }
    }
    out.push(Part { key: "head", subject: Subject::Head { girl } });
    if game == Game::Firered {
        out.push(Part { key: "speech", subject: Subject::Speech { girl } });
    }
    out
}

/// What there is to draw in the project.
pub fn view(host: &Host, root: &str) -> Result<View> {
    let f = files(host, root);
    let game = kind_of(host, root).0;
    let saved = load(&f)?.unwrap_or_default();
    let people = People::read(&f, game)?;
    let trainers: Vec<Subject> =
        Faces::read(&f)?.drawable().map(|(id, behind)| Subject::Trainer { id: id.to_string(), behind }).collect();
    let own = saved.people.iter().map(|o| (o.kind(false), o)).chain(saved.faces.iter().map(|o| (o.kind(true), o)));
    let own: Vec<(New, String, &Own)> = own.map(|(kind, o)| (kind, constant(kind, &o.id), o)).collect();
    let mut uses = uses(host, root, &own.iter().map(|(_, id, _)| id.clone()).collect::<Vec<_>>())?;
    let one = |(kind, id, o): (New, String, &Own)| {
        let maps = uses.remove(&id).unwrap_or_default();
        Mine { kind, id, name: o.name.clone(), maps, moving: o.moving.clone() }
    };
    let mine = own.into_iter().map(one).collect();
    let drawable = |id: &&String| people.drawable(id);
    let backdrops = backdrops::choices(host, root)?;
    let mut films = films::reels(game);
    if !backdrops.is_empty() {
        let pictures = backdrops.iter().map(|b| Subject::Backdrop { id: b.id.clone() }).collect();
        films.push(Reel { film: "world", scene: "backdrops", pictures });
    }
    let all: Vec<String> = people.rows.iter().map(|(id, _)| id).filter(drawable).cloned().collect();
    Ok(View {
        available: made::available(&f)?,
        walkers: all.iter().filter(|id| people.walks(id)).cloned().collect(),
        seeds: all.iter().filter(|id| people.sized(id, &moving::SIZES)).cloned().collect(),
        people: all,
        heroes: [false, true].map(|girl| hero(&people, &trainers, game, girl)),
        trainers,
        items: things::items(&f)?.into_iter().map(|(id, ..)| id).collect(),
        berries: if game == Game::Emerald { Trees::read(&f)?.ids() } else { Vec::new() },
        films,
        backdrops,
        mine,
        changed: saved.changed.into_iter().collect(),
        follow: made::follows(&f)?.map(|engine| saved.follow.unwrap_or(engine)),
        room_people: made::PEOPLE - saved.people.len().min(made::PEOPLE),
        room_trainers: made::FACES - saved.faces.len().min(made::FACES),
    })
}

/// How each item looks in the bag, by its constant. One that cannot be read is left out.
pub fn item_pictures(host: &Host, root: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    let f = files(host, root);
    let all = things::items(&f)?;
    let rels: BTreeSet<&str> = all.iter().flat_map(|(_, pic, colours)| [pic.as_str(), colours.as_str()]).collect();
    let _kept = fs::warm(host, root, &rels.into_iter().collect::<Vec<_>>());
    let one = |pic: &str, colours: &str| -> Result<Vec<u8>> {
        let img = crate::cover::read_indexed(&f.bytes(pic)?, pic)?;
        crate::pokeart::show(&img, &art::colours_of(&f, colours, &f.bytes(colours)?)?)
    };
    Ok(all.iter().filter_map(|(id, pic, colours)| Some((id.clone(), one(pic, colours).ok()?))).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Every file under a folder that is not of Forge's own, with what is in it.
    pub(crate) fn everything(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut left = vec![dir.to_path_buf()];
        while let Some(at) = left.pop() {
            for e in std::fs::read_dir(at).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    left.push(path);
                } else {
                    let rel = path.strip_prefix(dir).unwrap().to_path_buf();
                    if !rel.starts_with("forge") {
                        out.insert(rel, std::fs::read(&path).unwrap());
                    }
                }
            }
        }
        out
    }

    pub(super) fn same_as(dir: &Path, first: &BTreeMap<PathBuf, Vec<u8>>) {
        let now = everything(dir);
        let other = |rel: &&PathBuf| first.get(*rel) != now.get(*rel);
        let others: Vec<_> = first.keys().chain(now.keys()).filter(other).collect();
        assert!(others.is_empty(), "{others:?}");
    }

    /// The parts of the real engine the drawings are in, in a folder of their own.
    pub(crate) fn engine(tag: &str, game: Game) -> Option<(String, PathBuf)> {
        let from = PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        let to = crate::cover::tests::temp(&format!("drawings-{tag}-{game:?}"));
        fn copy(from: &Path, to: &Path) {
            if from.is_dir() {
                std::fs::create_dir_all(to).unwrap();
                for e in std::fs::read_dir(from).unwrap() {
                    let e = e.unwrap();
                    copy(&e.path(), &to.join(e.file_name()));
                }
            } else {
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(from, to).unwrap();
            }
        }
        for rel in [
            "include/constants",
            "include/config",
            "src/data/object_events",
            "src/data/graphics",
            "src/data/items.h",
            "src/event_object_movement.c",
            "src/region_map.c",
            "src/oak_speech.c",
            "src/credits.c",
            "src/berry.c",
            "src/pokeball.c",
            "src/battle_interface.c",
            "src/trainer_see.c",
            "src/field_effect_helpers.c",
            "src/trainer_card.c",
            "src/battle_transition.c",
            "graphics/balls",
            "graphics/battle_interface/ball_display.png",
            "graphics/party_menu/pokeball.png",
            "graphics/field_effects",
            "graphics/misc/emotes.png",
            "graphics/misc/emotes.pal",
            "graphics/trainer_card",
            "graphics/battle_transitions/pokeball.png",
            "graphics/battle_transitions/big_pokeball.png",
            "graphics/battle_transitions/big_pokeball_map.bin",
            "graphics/bag",
            "graphics/intro",
            "graphics/intro_frlg",
            "graphics/credits",
            "graphics/credits_frlg",
            "graphics/starter_choose",
            "graphics/battle_anims/sprites/rocks.png",
            "graphics/object_events",
            "graphics/trainers",
            "graphics/oak_speech",
            "graphics/pokenav/region_map",
            "graphics/items",
            "data/maps/map_groups.json",
            "data/maps/PetalburgCity/map.json",
            "data/maps/PalletTown_Frlg/map.json",
            "data/layouts/layouts.json",
        ] {
            copy(&from.join(rel), &to.join(rel));
        }
        if game == Game::Firered {
            let manifest = r#"{"format": 1, "name": "Prueba", "game": "firered", "engine": {"repo": "", "tag": ""}}"#;
            std::fs::create_dir_all(to.join("forge")).unwrap();
            std::fs::write(to.join("forge/proyecto.json"), manifest).unwrap();
        }
        Some((to.to_string_lossy().to_string(), to))
    }

    fn person(id: &str) -> Subject {
        Subject::Person { id: format!("OBJ_EVENT_GFX_{id}") }
    }

    /// A drawing with a mark in each of its poses.
    fn marked(sheet: &Sheet) -> Sheet {
        let mut out = sheet.clone();
        for pose in &mut out.poses {
            let new = if pose.starts_with("111") { "222" } else { "111" };
            pose.replace_range(..3, new);
        }
        out
    }

    #[test]
    fn everything_is_changed_and_given_back() {
        let host = Host::Native;
        for game in [Game::Emerald, Game::Firered] {
            let Some((root, dir)) = engine("back", game) else { return };
            let first = everything(&dir);
            let seen = view(&host, &root).unwrap();
            assert!(seen.available && seen.changed.is_empty() && seen.mine.is_empty());
            let emerald = game == Game::Emerald;
            assert!(seen.people.iter().any(|id| id.ends_with("_FRLG")) != emerald);
            assert_eq!(seen.heroes[1].len(), 11, "{:?}", seen.heroes[1]);
            // To save something as it is changes nothing.
            let mut subjects: Vec<Subject> = seen.heroes.iter().flatten().map(|p| p.subject.clone()).collect();
            subjects.extend([person("TWIN"), person("ITEM_BALL"), person("NURSE")]);
            subjects.extend(seen.trainers.iter().step_by(40).cloned());
            subjects.extend(seen.items.iter().step_by(200).map(|id| Subject::Item { id: id.clone() }));
            subjects.sort();
            subjects.dedup();
            for s in &subjects {
                let o = open(&host, &root, s).unwrap();
                assert!(!o.changed && o.poses.len() == o.sheet.poses.len(), "{s:?}");
                assert!(!save(&host, &root, s, &o.sheet, true).unwrap().changed, "{s:?}");
            }
            assert!(everything(&dir) == first, "{game:?}: saved as it was");
            // Each one changed, and then all of them back.
            let subjects: Vec<Subject> = subjects.into_iter().step_by(2).collect();
            for (n, s) in subjects.iter().enumerate() {
                let mut now = marked(&open(&host, &root, s).unwrap().sheet);
                now.colours[1] = [8, 16, 248];
                let o = save(&host, &root, s, &now, n % 2 == 0).unwrap();
                assert!(o.changed && o.sheet.same(&now), "{s:?}");
            }
            let now = view(&host, &root).unwrap().changed;
            let left: Vec<_> = subjects.iter().filter(|s| !now.contains(s)).collect();
            assert!(left.is_empty() && now.len() == subjects.len(), "{game:?}: {left:?}");
            let changed = everything(&dir);
            sync(&host, &root).unwrap();
            assert!(everything(&dir) == changed, "{game:?}: twice the same");
            for s in &subjects {
                let o = give_back(&host, &root, s).unwrap();
                assert!(!o.changed, "{s:?}");
            }
            assert!(view(&host, &root).unwrap().changed.is_empty());
            for (rel, bytes) in everything(&dir) {
                assert!(first.get(&rel) == Some(&bytes), "{game:?}: {}", rel.display());
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// With `FORGE_TEST_DECOMP`: the post of a gym, with what it says in the words of the world, is still the game's, and
    /// what the person draws on it goes without that sign.
    #[test]
    fn the_sign_of_a_thing_is_not_of_its_drawing() {
        let host = Host::Native;
        let Some((root, dir)) = engine("sign", Game::Firered) else { return };
        let first = everything(&dir);
        let post = || open(&host, &root, &person("GYM_SIGN")).unwrap();
        let was = post().sheet;
        let project = serde_json::json!({
            "root": root,
            "manifest": {"format": 1, "name": "Prueba", "game": "firered", "engine": {"repo": "", "tag": ""}},
        });
        let project: crate::project::Project = serde_json::from_value(project).unwrap();
        let say = |gym: Option<&str>| {
            let said = gym.map_or("{}".into(), |gym| {
                serde_json::json!({"format": 1, "words": {"gym": {"one": gym}}}).to_string()
            });
            std::fs::write(dir.join(crate::words::FILE), said).unwrap();
            crate::words::draw_signs(&host, &project).unwrap();
        };
        let there = || std::fs::read(dir.join("graphics/object_events/pics/misc/gym_sign.png")).unwrap();
        let game = there();
        say(Some("Faro"));
        let sign = there();
        assert!(sign != game && !post().changed && post().sheet.same(&was));
        // To save it as it is does not draw the sign on it.
        assert!(!save(&host, &root, &person("GYM_SIGN"), &was, false).unwrap().changed);
        assert!(there() == game);
        say(Some("Faro"));
        assert!(there() == sign);
        // Drawn somewhere else, the sign goes over it, with these words and with others.
        let mine = marked(&was);
        assert!(save(&host, &root, &person("GYM_SIGN"), &mine, false).unwrap().changed);
        for gym in ["Faro", "Torre"] {
            say(Some(gym));
            assert!(post().changed && post().sheet.same(&mine), "{gym}");
            let mut all = mine.points().unwrap();
            let img = crate::cover::read_indexed(&there(), "gym_sign.png").unwrap();
            assert!(img.px != all[0]);
            // Nothing changes but the three rows where it says what it is.
            let mut now = img.px;
            [&mut now, &mut all[0]].into_iter().for_each(|px| px[21 * 16..24 * 16].fill(0));
            assert!(now == all[0], "{gym}");
        }
        say(None);
        assert!(post().sheet.same(&mine));
        assert!(!give_back(&host, &root, &person("GYM_SIGN")).unwrap().changed);
        same_as(&dir, &first);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn colours_for_one_or_for_all() {
        let host = Host::Native;
        let Some((root, dir)) = engine("colours", Game::Emerald) else { return };
        let info = "src/data/object_events/object_event_graphics_info.h";
        let engine = everything(&dir);
        let first = open(&host, &root, &person("TWIN")).unwrap();
        assert!(first.same.is_empty() && first.tinted.len() > 20);
        let mut red = first.sheet.clone();
        red.colours[5] = [248, 0, 0];
        let now = save(&host, &root, &person("TWIN"), &red, true).unwrap();
        assert!(now.changed && now.tinted.is_empty());
        let text = std::fs::read_to_string(dir.join(info)).unwrap();
        assert!(text.contains("    .paletteTag = OBJ_EVENT_PAL_TAG_FORGE__TWIN,\n// original:     .paletteTag = OBJ_EVENT_PAL_TAG_NPC_2,\n"));
        let other = &Subject::Person { id: first.tinted[0].clone() };
        assert!(!open(&host, &root, other).unwrap().changed);
        // With the colours of the game again, its list is the game's again, whatever is drawn.
        let mut drawn = marked(&first.sheet);
        let now = save(&host, &root, &person("TWIN"), &drawn, false).unwrap();
        assert!(now.changed && now.tinted == first.tinted);
        assert!(!std::fs::read_to_string(dir.join(info)).unwrap().contains("FORGE"));
        assert!(!dir.join("graphics/object_events/palettes/forge/twin.pal").exists());
        // For all of them. The game's own list is still the game's: it is not only for people.
        drawn.colours[5] = [0, 248, 0];
        let now = save(&host, &root, &person("TWIN"), &drawn, false).unwrap();
        assert_eq!(now.tinted, first.tinted);
        let tinted = open(&host, &root, other).unwrap();
        assert!(tinted.changed && tinted.sheet.colours[5] == [0, 248, 0]);
        let list = Path::new("graphics/object_events/palettes/npc_2.pal");
        assert_eq!(everything(&dir)[list], engine[list]);
        // Another of them alone, and that one with the game's colours alone: the rest stay as they were left.
        let third = &Subject::Person { id: first.tinted[1].clone() };
        let mut blue = open(&host, &root, third).unwrap().sheet;
        blue.colours[5] = [0, 0, 248];
        save(&host, &root, third, &blue, true).unwrap();
        save(&host, &root, &person("TWIN"), &first.sheet, true).unwrap();
        assert!(!open(&host, &root, &person("TWIN")).unwrap().changed);
        assert_eq!(open(&host, &root, other).unwrap().sheet.colours[5], [0, 248, 0]);
        assert_eq!(open(&host, &root, third).unwrap().sheet.colours[5], [0, 0, 248]);
        // The ball on the ground has two names in the engine, and one of them is changed after somebody else is.
        for (id, blue) in [("ITEM_BALL", 80), ("ITEM_BALL", 160), ("BOY_1", 240), ("BEAUTY", 40)] {
            let mut sheet = open(&host, &root, &person(id)).unwrap().sheet;
            sheet.colours[3] = [0, 0, blue];
            let now = save(&host, &root, &person(id), &sheet, false).unwrap();
            assert!(now.changed && now.sheet.same(&sheet), "{id} {blue}");
        }
        for id in ["ITEM_BALL", "BOY_1", "BEAUTY"] {
            give_back(&host, &root, &person(id)).unwrap();
        }
        // Somebody who has them is still listed as changed, so that they can go back too.
        let left = view(&host, &root).unwrap().changed;
        assert!(left.len() == 2 && left.contains(third) && !left.contains(&person("TWIN")), "{left:?}");
        for s in &left {
            give_back(&host, &root, s).unwrap();
        }
        assert!(view(&host, &root).unwrap().changed.is_empty());
        same_as(&dir, &engine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_goes_back_takes_nothing_from_the_rest() {
        let host = Host::Native;
        for game in [Game::Emerald, Game::Firered] {
            let Some((root, dir)) = engine("rest", game) else { return };
            let engine = everything(&dir);
            let (walk, surf) = match game {
                Game::Emerald => (person("MAY_NORMAL"), person("MAY_SURFING")),
                Game::Firered => (person("GREEN_NORMAL"), person("GREEN_SURF")),
            };
            // Her clothes, for all of her drawings; and one of them as it was.
            let mut dyed = marked(&open(&host, &root, &walk).unwrap().sheet);
            dyed.colours[5] = [248, 0, 248];
            save(&host, &root, &walk, &dyed, false).unwrap();
            assert!(open(&host, &root, &surf).unwrap().changed);
            assert!(!give_back(&host, &root, &surf).unwrap().changed);
            assert!(open(&host, &root, &walk).unwrap().sheet.same(&dyed), "{game:?}");
            assert_eq!(view(&host, &root).unwrap().changed, [walk.clone()]);
            give_back(&host, &root, &walk).unwrap();
            same_as(&dir, &engine);

            // The same drawing with other colours keeps them, unless it is another drawing.
            let (rock, ice) = (person("REGIROCK"), person("REGICE"));
            let first = open(&host, &root, &rock).unwrap();
            let cold = open(&host, &root, &ice).unwrap().sheet;
            assert!(first.same.len() == 2 && !alike(&first.sheet.colours, &cold.colours));
            let mut now = marked(&first.sheet);
            now.colours[5] = [248, 0, 248];
            save(&host, &root, &rock, &now, true).unwrap();
            assert_eq!(open(&host, &root, &ice).unwrap().sheet.colours, cold.colours);
            now.poses = vec!["7".repeat(now.width * now.height); now.poses.len()];
            save(&host, &root, &rock, &now, true).unwrap();
            assert!(open(&host, &root, &ice).unwrap().sheet.same(&now));
            now.colours[7] = [16, 16, 200];
            now.poses = vec!["8".repeat(now.width * now.height); now.poses.len()];
            save(&host, &root, &rock, &now, true).unwrap();
            assert!(open(&host, &root, &ice).unwrap().sheet.same(&now));
            give_back(&host, &root, &rock).unwrap();
            same_as(&dir, &engine);
            assert!(view(&host, &root).unwrap().changed.is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn somebody_new_comes_and_goes() {
        let host = Host::Native;
        for game in [Game::Emerald, Game::Firered] {
            let Some((root, dir)) = engine("new", game) else { return };
            let first = everything(&dir);
            let seen = view(&host, &root).unwrap();
            for id in seen.walkers.iter().step_by(9) {
                let o = start(&host, &root, New::Person, Some(id), None).unwrap();
                assert_eq!((o.sheet.poses.len(), o.poses.len(), o.moves.len()), (9, 9, 3), "{id}");
            }
            assert!(seen.walkers.len() > 90);
            let blank = start(&host, &root, New::Person, None, Some((32, 32))).unwrap();
            assert_eq!((blank.sheet.width, blank.sheet.poses[8].len()), (32, 1024));
            let twin = start(&host, &root, New::Person, Some("OBJ_EVENT_GFX_TWIN"), None).unwrap();
            let ana = create(&host, &root, New::Person, " Señora Ana ", &twin.sheet).unwrap();
            assert_eq!(ana, person("FORGE_SENORA_ANA"));
            let big = create(&host, &root, New::Person, "Señora Ana", &marked(&blank.sheet)).unwrap();
            assert_eq!(big, person("FORGE_SENORA_ANA_2"));
            let face = start(&host, &root, New::Trainer, Some("TRAINER_PIC_MAY"), None).unwrap();
            assert_eq!(face.sheet.poses.len(), 1);
            let who = create(&host, &root, New::Trainer, "Ana", &face.sheet).unwrap();
            assert_eq!(who, Subject::Trainer { id: "TRAINER_PIC_FORGE_ANA".into(), behind: false });

            let events = std::fs::read_to_string(dir.join("include/constants/event_objects.h")).unwrap();
            for line in [
                "    OBJ_EVENT_GFX_FORGE_SENORA_ANA = 405,",
                "    OBJ_EVENT_GFX_FORGE_SENORA_ANA_2 = 406,",
                "#define OBJ_EVENT_GFX_VARS (389)",
                "#define OBJ_EVENT_PAL_TAG_FORGE_SENORA_ANA 0x1134",
                "#define OBJ_EVENT_PAL_TAG_FORGE_SENORA_ANA_2 0x1135",
            ] {
                assert!(events.lines().any(|l| l == line), "{line}");
            }
            // They are opened, changed and listed like anybody.
            let o = open(&host, &root, &ana).unwrap();
            assert!(o.sheet.same(&twin.sheet) && o.poses == twin.poses && !o.changed && o.tinted.is_empty());
            let mut now = marked(&o.sheet);
            now.colours[7] = [16, 240, 24];
            assert!(save(&host, &root, &ana, &now, true).unwrap().sheet.same(&now));
            assert!(give_back(&host, &root, &ana).is_err());
            let seen = view(&host, &root).unwrap();
            assert!(seen.mine.len() == 3 && seen.changed.is_empty() && seen.walkers.len() > 90);
            assert!(seen.people.iter().any(|id| id == "OBJ_EVENT_GFX_FORGE_SENORA_ANA"));
            assert!(open(&host, &root, &who).unwrap().sheet.same(&face.sheet));

            let id = |s: &Subject| match s {
                Subject::Person { id } | Subject::Trainer { id, .. } => id.clone(),
                _ => String::new(),
            };
            rename(&host, &root, New::Person, &id(&ana), "Ana").unwrap();
            let map = if game == Game::Emerald { "PetalburgCity" } else { "PalletTown_Frlg" };
            let maps = dir.join(format!("data/maps/{map}/map.json"));
            let before = std::fs::read_to_string(&maps).unwrap();
            let at = before.find("OBJ_EVENT_GFX_").unwrap();
            let end = at + before[at..].find('"').unwrap();
            std::fs::write(&maps, format!("{}{}{}", &before[..at], id(&big), &before[end..])).unwrap();
            let e = remove(&host, &root, New::Person, &id(&big)).unwrap_err();
            assert_eq!((e.code, e.detail.as_str()), ("drawing_used", map));
            // What Forge wrote the last time the game was made is not where they are now.
            let mut left: serde_json::Value = serde_json::from_str(&before).unwrap();
            left["object_events"][0]["graphics_id"] = id(&big).into();
            left["object_events"][0]["local_id"] = "LOCALID_FORGE_TOWN_BIG".into();
            std::fs::write(&maps, left.to_string()).unwrap();
            assert!(view(&host, &root).unwrap().mine.iter().all(|m| m.maps.is_empty()));
            std::fs::write(&maps, before).unwrap();
            // The one who stays keeps their number.
            remove(&host, &root, New::Person, &id(&ana)).unwrap();
            let events = std::fs::read_to_string(dir.join("include/constants/event_objects.h")).unwrap();
            assert!(events.contains("_ANA_2 = 406,") && !events.contains("_ANA ="));
            let pointers = std::fs::read_to_string(dir.join(people::POINTERS)).unwrap();
            assert!(pointers.contains("    [388 ... 404] = &gObjectEventGraphicsInfo_NinjaBoy,"));
            assert!(pointers.contains("    [405] = &gObjectEventGraphicsInfo_NinjaBoy,"));
            remove(&host, &root, New::Person, &id(&big)).unwrap();
            remove(&host, &root, New::Trainer, &id(&who)).unwrap();
            for (rel, bytes) in everything(&dir) {
                assert!(first.get(&rel) == Some(&bytes), "{game:?}: {}", rel.display());
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_thing_goes_through_its_poses() {
        let host = Host::Native;
        let beat = |pose: u32, ticks: u32| Beat { pose, ticks };
        for game in [Game::Emerald, Game::Firered] {
            let Some((root, dir)) = engine("things", game) else { return };
            let first = everything(&dir);
            let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
            // Of any size it can have, and from one of the game.
            for size in moving::SIZES {
                let blank = start_thing(&host, &root, None, size).unwrap();
                assert_eq!((blank.sheet.width, blank.sheet.height, blank.sheet.poses.len()), (size.0, size.1, 1));
            }
            assert!(start_thing(&host, &root, None, (24, 24)).is_err());
            let seeds = view(&host, &root).unwrap().seeds;
            assert!(seeds.len() > 150, "{}", seeds.len());
            for id in seeds.iter().step_by(7).map(String::as_str).chain(["OBJ_EVENT_GFX_ITEM_BALL"]) {
                assert_eq!(start_thing(&host, &root, Some(id), (64, 64)).unwrap().sheet.poses.len(), 1, "{id}");
            }

            // A pace that leaves a pose out would lose it, and one with nothing is none.
            let flag = marked(&blank((64, 64), 3));
            for bad in [vec![], vec![beat(0, 8), beat(1, 8)], vec![beat(0, 0), beat(1, 8), beat(2, 8)]] {
                assert_eq!(create_thing(&host, &root, "Bandera", &flag, bad).unwrap_err().code, "drawing_pace");
            }
            assert!(create(&host, &root, New::Thing, "Bandera", &flag).is_err());
            let pace = vec![beat(0, 150), beat(1, 8), beat(2, 8), beat(1, 8)];
            let subject = create_thing(&host, &root, "Bandera", &flag, pace.clone()).unwrap();
            assert_eq!(subject, person("FORGE_BANDERA"));
            let id = "OBJ_EVENT_GFX_FORGE_BANDERA";
            let code = text(people::OWN);
            assert!(code.contains(
                "sAnim_Forge_BANDERA[] = {\n    ANIMCMD_FRAME(0, 60),\n    ANIMCMD_FRAME(0, 60),\n    ANIMCMD_FRAME(0, 30),\n    ANIMCMD_FRAME(1, 8),\n"
            ));
            for said in
                ["    sAnimTable_Forge_BANDERA,\n", ".inanimate = TRUE,", "-mwidth 8 -mheight 8", ".size = 2048,"]
            {
                assert!(code.contains(said), "{said}");
            }
            let engine = text(people::MOVEMENT);
            let at =
                engine.find("static void UpdateObjectEventSpriteAnimPause(struct ObjectEvent *objectEvent").unwrap();
            assert!(
                engine[at..at + 500].contains("    if (Forge_GoesOn(sprite))\n        sprite->animPaused = FALSE;\n")
            );
            assert!(text(FILE).contains("\"format\": 2"));

            // It is opened like anybody, and it can have more poses later.
            let o = open(&host, &root, &subject).unwrap();
            assert!(o.sheet.same(&flag) && !o.changed);
            assert_eq!(o.poses, moving::poses(3));
            assert_eq!((o.moves.len(), o.moves[0].key.as_str(), o.moves[0].steps.len()), (1, "loop", 6));
            let seen = view(&host, &root).unwrap();
            let mine = &seen.mine[0];
            assert_eq!((mine.kind, mine.moving.as_ref().unwrap().beats.as_slice()), (New::Thing, pace.as_slice()));
            assert!(seen.people.iter().any(|p| p == id) && !seen.walkers.iter().any(|p| p == id));
            let mut more = Sheet { width: 16, height: 32, ..flag.clone() };
            more.poses = (0..8).map(|n| digits(&vec![n as u8; 16 * 32])).collect();
            set_thing(&host, &root, id, &more, (0..8).map(|n| beat(n, 6)).collect()).unwrap();
            assert!(open(&host, &root, &subject).unwrap().sheet.same(&more));
            assert!(set_thing(&host, &root, "OBJ_EVENT_GFX_FORGE_NADIE", &more, vec![beat(0, 6)]).is_err());

            // One that is always the same has nothing to ask the engine.
            let rock = blank((32, 32), 1);
            set_thing(&host, &root, id, &rock, vec![beat(0, 60)]).unwrap();
            assert!(!text(people::MOVEMENT).contains("Forge_GoesOn") && !text(people::OWN).contains("Forge_GoesOn"));
            assert!(open(&host, &root, &subject).unwrap().moves.is_empty());

            rename(&host, &root, New::Thing, id, "Roca").unwrap();
            remove(&host, &root, New::Thing, id).unwrap();
            same_as(&dir, &first);
            assert!(text(FILE).contains("\"format\": 1"));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_first_one_goes_behind_if_asked() {
        let host = Host::Native;
        let Some((root, dir)) = engine("follow", Game::Emerald) else { return };
        let first = everything(&dir);
        let on = || view(&host, &root).unwrap().follow;
        assert_eq!(on(), Some(false));
        follow(&host, &root, false).unwrap();
        same_as(&dir, &first);
        follow(&host, &root, true).unwrap();
        sync(&host, &root).unwrap();
        assert_eq!(on(), Some(true));
        let rel = "include/config/overworld.h";
        let text = std::fs::read_to_string(dir.join(rel)).unwrap();
        assert!(text.contains("\n#define OW_FOLLOWERS_ENABLED TRUE\n"), "{text}");
        // Nothing else is touched, and it does not come and go with a drawing.
        let mut item = open(&host, &root, &Subject::Item { id: "ITEM_POTION".into() }).unwrap().sheet;
        item.poses[0].replace_range(..3, "123");
        save(&host, &root, &Subject::Item { id: "ITEM_POTION".into() }, &item, false).unwrap();
        give_back(&host, &root, &Subject::Item { id: "ITEM_POTION".into() }).unwrap();
        assert_eq!(on(), Some(true));
        follow(&host, &root, false).unwrap();
        same_as(&dir, &first);
        // An engine where somebody turned it on by hand, and one that does not have them.
        let was = String::from_utf8(first[Path::new(rel)].clone()).unwrap();
        let turned = |line: &str, to: &str| {
            let one =
                |l: &str| if l.contains(&format!("#define {line} ")) { l.replacen("FALSE", to, 1) } else { l.into() };
            was.lines().map(one).collect::<Vec<String>>().join("\n") + "\n"
        };
        std::fs::write(dir.join(rel), turned("OW_FOLLOWERS_ENABLED", "TRUE")).unwrap();
        assert_eq!(on(), Some(true));
        follow(&host, &root, false).unwrap();
        assert_eq!(on(), Some(false));
        follow(&host, &root, true).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(rel)).unwrap(), turned("OW_FOLLOWERS_ENABLED", "TRUE"));
        std::fs::write(dir.join(rel), "// nada\n").unwrap();
        assert_eq!(on(), None);
        assert_eq!(follow(&host, &root, true).unwrap_err().code, "drawing_engine");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_that_are_no_use() {
        assert_eq!(named("  ").unwrap_err().code, "drawing_name_empty");
        assert_eq!(named(&"a".repeat(31)).unwrap_err().code, "drawing_name_long");
        assert_eq!(named(" Ana\\\n").unwrap(), "Ana");
    }
}
