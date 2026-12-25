//! The people and things that stand on a map, the hero among them: where the game keeps the drawing of each one, and
//! what its poses are.
//!
//! The engine says it in five steps: the list of who there is, what each one is like, the parts of a picture it is
//! made of, how it moves with them, and which list of colours it is painted with. The names of the poses come out of
//! how it moves: nothing here knows what a person looks like.

use super::art::{places, Art, Cell, Ink};
use super::tables::{given, inside, keyed, quotes, source, steps};
use super::{Body, Move, Pose, Step};
use crate::cover::read_indexed;
use crate::cpre::{args, Defs};
use crate::error::Result;
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use crate::project::Game;
use std::collections::{HashMap, HashSet};

const DIR: &str = "src/data/object_events";
pub(super) const POINTERS: &str = "src/data/object_events/object_event_graphics_info_pointers.h";
pub(super) const INFO: &str = "src/data/object_events/object_event_graphics_info.h";
/// The people of the person's own.
pub(super) const OWN: &str = "src/data/object_events/forge_people.h";
pub(super) const MOVEMENT: &str = "src/event_object_movement.c";
pub(super) const PREFIX: &str = "OBJ_EVENT_GFX_";
const PALETTES: &str = "sObjectEventSpritePalettes[]";
/// What moves a tree that grows, whose drawing changes as it does.
pub(super) const GROWS: &str = "sAnimTable_BerryTree";
/// Tiles across the biggest thing the console draws in one go.
const BIGGEST: usize = 8;

/// A picture as the code names it: the files it is made of, one after another, and how many tiles each piece of them
/// has when they are not laid out line by line.
pub(super) struct Picture {
    pub files: Vec<String>,
    piece: Option<(usize, usize)>,
}

/// One of the frames of somebody: which picture, the size in tiles and which piece of it. A frame that says no size
/// is the whole picture.
struct Frame {
    picture: String,
    piece: Option<(usize, usize, usize)>,
}

impl Frame {
    /// Which piece of its picture it is, counting pieces of that many tiles, and how many of them go from one frame to
    /// the next. The tiles are the same ones however they are counted: 4×16 are 8×8 too.
    fn places(&self, (w, h): (usize, usize)) -> Option<(usize, usize)> {
        let Some((pw, ph, at)) = self.piece else { return Some((0, 1)) };
        let (whole, tiles) = (w * h, pw * ph);
        (whole > 0 && tiles > 0 && tiles.is_multiple_of(whole)).then(|| (at * tiles / whole, tiles / whole))
    }
}

/// What somebody is like.
#[derive(Debug, Clone, Default)]
pub(super) struct Info {
    pub size: (usize, usize),
    pub images: String,
    pub anims: String,
    /// The list of colours: `OBJ_EVENT_PAL_TAG_*`.
    pub tag: String,
}

/// Everybody the game has.
pub(crate) struct People {
    /// Who, and the name of what they are like, in the order of the game.
    pub rows: Vec<(String, String)>,
    infos: HashMap<String, Info>,
    frames: HashMap<String, Vec<Frame>>,
    /// Those with a single row that says «this and the ones after it».
    runs: HashMap<String, bool>,
    /// How each table of ways of moving goes: what it is called and the frames, with how long each one is there.
    pub(super) moves: HashMap<String, Vec<(String, Vec<Step>)>>,
    pub(super) pictures: HashMap<String, Picture>,
    /// The list of colours of each `OBJ_EVENT_PAL_TAG_*`: a file.
    pub colours: HashMap<String, String>,
    /// The same files, in the order the engine has them.
    pub(super) lists: Vec<Option<String>>,
}

/// `-mwidth 2 -mheight 4`
fn piece(text: &str) -> Option<(usize, usize)> {
    let mut words = text.split_whitespace();
    let mut after = |what: &str| words.find(|w| *w == what).and_then(|_| words.next()?.parse().ok());
    Some((after("-mwidth")?, after("-mheight")?))
}

/// `ANIM_STD_GO_SOUTH` → going, to the south. The ones that only go faster say nothing new.
fn told(table: &str, name: Option<&str>) -> Option<(String, Option<String>)> {
    // The same for all of them: one of the person's own that moves by itself.
    if name.is_some_and(|name| name.starts_with(|c: char| c.is_ascii_digit())) {
        return Some((super::moving::KEY.into(), None));
    }
    let Some(name) = name else {
        let table = table.to_lowercase();
        let what = [("vsseeker", "seeker"), ("fieldmove", "field_move")].iter().find(|(n, _)| table.contains(n));
        return Some((what.map_or("still", |(_, key)| key).to_string(), None));
    };
    let name = name.strip_prefix("ANIM_").unwrap_or(name);
    let name = name.strip_prefix("STD_").unwrap_or(name).to_lowercase();
    if name.contains("fast") || name.starts_with("spin_") {
        return None;
    }
    let side = ["south", "north", "west", "east"].iter().find(|s| name.ends_with(&format!("_{s}")));
    Some(match side {
        Some(side) => (name[..name.len() - side.len() - 1].to_string(), Some(side.to_string())),
        None => (name, None),
    })
}

/// Whom the engine puts in this game: the rest have a number and no drawing. `None` if it does not say it in a way
/// Forge knows.
pub(crate) fn present(host: &Host, root: &str, game: Game) -> Option<HashSet<String>> {
    let text = String::from_utf8(fs::read(host.file(root, POINTERS)).ok()?).ok()?;
    let mut defs = in_game(game);
    let text = defs.read(&text);
    let ids = text.split('[').skip(1).filter_map(|p| p.split_once(']')).map(|(id, _)| id.trim().to_string());
    let ids: HashSet<String> = ids.filter(|id| id.starts_with(PREFIX)).collect();
    (!ids.is_empty()).then_some(ids)
}

/// What the engine is told about which game it is making.
fn in_game(game: Game) -> Defs {
    let mut defs = Defs::default();
    defs.read(&format!("#define IS_FRLG {}\n", (game == Game::Firered) as u8));
    defs
}

impl People {
    /// Everybody the engine puts in this game.
    pub(crate) fn read(f: &Files, game: Game) -> Result<People> {
        let mut defs = in_game(game);
        let rels: Vec<String> = ["graphics", "pic_tables", "anims"]
            .iter()
            .map(|n| format!("{DIR}/object_event_{n}.h"))
            .chain([INFO, POINTERS, MOVEMENT].map(str::to_string))
            .collect();
        let _kept = fs::warm(f.host, f.root, &rels.iter().map(String::as_str).chain([OWN]).collect::<Vec<_>>());
        let mut texts: Vec<String> = Vec::new();
        for rel in &rels[..5] {
            texts.push(defs.read(&f.text(rel)?));
        }
        // Of the one that moves them, only its list of colours.
        let movement = f.text(MOVEMENT)?;
        let at = movement.find(PALETTES).ok_or_else(|| f.bad(format!("{MOVEMENT}: {PALETTES}")))?;
        let list = movement[at..].split_inclusive("};").next().unwrap_or_default();
        let list = defs.read(list);
        if let Some(own) = f.maybe(OWN)? {
            texts.push(defs.read(&String::from_utf8_lossy(&own)));
        }
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        Ok(People::of(&defs, &texts, &list))
    }

    pub(super) fn of(defs: &Defs, texts: &[&str], colours: &str) -> People {
        let mut p = People {
            rows: Vec::new(),
            infos: HashMap::new(),
            frames: HashMap::new(),
            runs: HashMap::new(),
            moves: HashMap::new(),
            pictures: HashMap::new(),
            colours: HashMap::new(),
            lists: Vec::new(),
        };
        let all: Vec<(&str, &str)> = texts.iter().flat_map(|t| given(t)).collect();
        let named: HashMap<&str, &str> = all.iter().copied().collect();
        for (name, value) in &all {
            if let Some(table) = name.strip_prefix("sPicTable_") {
                let rows: Vec<String> =
                    inside(value).iter().flat_map(|row| opened(defs, row)).filter(|r| !r.is_empty()).collect();
                p.runs.insert(name.to_string(), rows.first().is_some_and(|r| r.contains("ascending")));
                let frames: Vec<Frame> = rows.iter().filter_map(|row| frame(defs, row)).collect();
                if frames.len() == rows.len() && !table.is_empty() {
                    p.frames.insert(name.to_string(), frames);
                }
            } else if name.starts_with("gObjectEventGraphicsInfo_") {
                p.infos.extend(info(defs, value).map(|i| (name.to_string(), i)));
            } else if name.starts_with("sAnimTable_") {
                let of = |row: &str| {
                    let (key, anim) = keyed(row).map_or((None, row), |(k, v)| (Some(k), v));
                    let (key, side) = told(name, key)?;
                    let steps = steps(defs, named.get(defs.chosen(anim))?);
                    // To the east nearly everybody is seen as to the west in a mirror.
                    if side.as_deref() == Some("east") && steps.iter().all(|s| s.flip) {
                        return None;
                    }
                    Some((side.map_or(key.clone(), |s| format!("{key}/{s}")), steps))
                };
                p.moves.insert(name.to_string(), inside(value).into_iter().filter_map(of).collect());
            } else if name.starts_with("gObjectEventPic_") || name.starts_with("gObjectEventPal_") {
                let quoted: Vec<&str> = quotes(value).collect();
                let files = quoted.iter().filter(|q| q.contains('/')).map(|q| source(q)).collect();
                p.pictures.insert(name.to_string(), Picture { files, piece: quoted.iter().find_map(|q| piece(q)) });
            } else if *name == "gObjectEventGraphicsInfoPointers" {
                for (who, what) in inside(value).into_iter().filter_map(keyed) {
                    if who.starts_with(PREFIX) {
                        p.rows.push((who.to_string(), what.trim_start_matches('&').trim().to_string()));
                    }
                }
            }
        }
        for (_, rows) in given(colours) {
            for row in inside(rows) {
                let row = inside(row);
                let file = row.first().and_then(|symbol| p.pictures.get(*symbol)?.files.first().cloned());
                p.lists.push(file.clone());
                if let (Some(file), Some(tag)) = (file, row.get(1)) {
                    p.colours.entry(tag.to_string()).or_insert(file);
                }
            }
        }
        p
    }

    fn info(&self, id: &str) -> Option<&Info> {
        self.infos.get(self.named(id)?)
    }

    /// The name of what somebody is like.
    pub(crate) fn named(&self, id: &str) -> Option<&str> {
        Some(self.rows.iter().find(|(who, _)| who == id)?.1.as_str())
    }

    /// The name of the list of colours of the ones who are like that.
    pub(crate) fn tag(&self, name: &str) -> Option<&str> {
        Some(self.infos.get(name)?.tag.as_str())
    }

    /// The list of colours somebody is painted with: its name and its file.
    pub(crate) fn painted(&self, id: &str) -> Option<(&str, &str)> {
        let tag = self.info(id)?.tag.as_str();
        Some((tag, self.colours.get(tag)?))
    }

    /// The pieces somebody is seen in: the files of each picture, and which of its pieces.
    fn pieces(&self, info: &Info) -> HashSet<(&[String], usize)> {
        let frames = self.frames.get(&info.images).map(Vec::as_slice).unwrap_or_default();
        let run = self.runs.get(&info.images).copied().unwrap_or_default();
        let steps = self.moves.get(&info.anims).into_iter().flatten().flat_map(|(_, steps)| steps);
        let piece = |n: usize| {
            let x = if run { frames.first() } else { frames.get(n) }?;
            let (at, step) = x.places((info.size.0 / 8, info.size.1 / 8))?;
            let at = at + if run { n * step } else { 0 };
            Some((self.pictures.get(&x.picture)?.files.as_slice(), at))
        };
        steps.filter_map(|s| piece(s.pose)).collect()
    }

    /// Somebody can be drawn, as far as can be known without looking at the pictures.
    pub(crate) fn drawable(&self, id: &str) -> bool {
        self.info(id).is_some_and(|i| i.anims != GROWS && self.whole(i) && self.colours.contains_key(&i.tag))
    }

    /// There is everything the drawing of one like that needs, but for its colours.
    fn whole(&self, i: &Info) -> bool {
        let frames = self.frames.get(&i.images).map(Vec::as_slice).unwrap_or_default();
        let (w, h) = (i.size.0 / 8, i.size.1 / 8);
        let fits = |x: &Frame| {
            let Some(p) = self.pictures.get(&x.picture) else { return false };
            !p.files.is_empty() && x.places((w, h)).is_some() && p.piece.is_none_or(|p| laid(p, (w, h)))
        };
        let moves = || self.moves.get(&i.anims).is_some_and(|m| m.iter().any(|(_, s)| !s.is_empty()));
        w * h > 0 && !frames.is_empty() && frames.iter().all(fits) && moves()
    }

    /// Who else changes when somebody's drawing does, and who when their colours do. The first ones are left out of
    /// the second, that are only the ones with another drawing.
    pub(crate) fn alike(&self, id: &str) -> (Vec<String>, Vec<String>) {
        let Some(info) = self.info(id) else { return Default::default() };
        let mine = self.pieces(info);
        // Two can be in the same file and have nothing to do with each other: the hero who surfs and the one who runs.
        // Only pieces of one size are counted the same way.
        let shared = |other: &Info| {
            let one = |theirs: &(&[String], usize)| {
                if other.size == info.size && mine.iter().any(|(files, _)| *files == theirs.0) {
                    mine.contains(theirs)
                } else {
                    mine.iter().any(|(files, _)| files.iter().any(|f| theirs.0.contains(f)))
                }
            };
            self.pieces(other).iter().any(one)
        };
        let colours = self.colours.get(&info.tag);
        let (mut same, mut tinted) = (Vec::new(), Vec::new());
        for (who, _) in self.rows.iter().filter(|(who, _)| who != id) {
            let Some(other) = self.info(who) else { continue };
            if shared(other) {
                same.push(who.clone());
            } else if self.colours.get(&other.tag) == colours {
                tinted.push(who.clone());
            }
        }
        (same, tinted)
    }

    /// Somebody can be drawn, and is of one of these sizes.
    pub(crate) fn sized(&self, id: &str, sizes: &[(usize, usize)]) -> bool {
        self.info(id).is_some_and(|i| sizes.contains(&i.size)) && self.drawable(id)
    }

    /// Somebody new can start from this one: they stand and walk like everybody.
    pub(crate) fn walks(&self, id: &str) -> bool {
        let info = self.info(id).filter(|_| self.sized(id, &super::SIZES));
        let ways = info.and_then(|i| self.moves.get(&i.anims));
        // The poses are the ones everybody has, whatever else they do.
        ways.is_some_and(|ways| WALKS.iter().all(|(name, at)| ways.iter().any(|(n, s)| n == name && uses(s, at))))
    }

    /// The nine poses of somebody who walks. One who only stands is seen standing in all of them.
    pub(crate) fn walking(&self, f: &Files, id: &str) -> Result<Body> {
        let info = self.info(id).filter(|_| self.walks(id)).ok_or_else(|| f.bad(id))?;
        let (files, cell) = self.cells(f, info)?;
        let cells = (0..9).map(cell).collect::<Option<Vec<Cell>>>().ok_or_else(|| f.bad(id))?;
        let (_, colours) = self.painted(id).ok_or_else(|| f.bad(id))?;
        let ink = Ink::Own { normal: colours.to_string(), shiny: None, engine: None };
        let (poses, moves) = standard();
        Ok(Body { art: Art { size: info.size, files, cells, ink, mine: false, grows: false }, poses, moves })
    }

    /// The files somebody is drawn in, and where each of their frames is.
    fn cells(&self, f: &Files, info: &Info) -> Result<(Vec<String>, impl Fn(usize) -> Option<Cell>)> {
        let (w, h) = info.size;
        // Every piece of every picture, one after another.
        let mut files: Vec<String> = Vec::new();
        let mut cells: HashMap<String, Vec<Cell>> = HashMap::new();
        let frames = &self.frames[&info.images];
        for x in frames {
            if cells.contains_key(x.picture.as_str()) {
                continue;
            }
            let picture = &self.pictures[&x.picture];
            let mut all = Vec::new();
            for rel in &picture.files {
                let img = read_indexed(&f.bytes(rel)?, rel).map_err(|e| f.bad(e.detail))?;
                let file = files.iter().position(|o| o == rel).unwrap_or_else(|| {
                    files.push(rel.clone());
                    files.len() - 1
                });
                // Laid out line by line, the pieces are one under another.
                let here = if picture.piece.is_none() && picture.files.len() == 1 && img.w != w {
                    Vec::new()
                } else {
                    places(&img, (w, h))
                };
                all.extend(here.into_iter().map(|at| Cell { file, at }));
            }
            cells.insert(x.picture.clone(), all);
        }
        let run = self.runs.get(&info.images).copied().unwrap_or_default();
        let frames: Vec<(String, (usize, usize))> =
            frames.iter().map(|x| (x.picture.clone(), x.places((w / 8, h / 8)).unwrap_or_default())).collect();
        let cell = move |n: usize| {
            let (picture, (at, step)) = if run { frames.first() } else { frames.get(n) }?;
            cells[picture].get(at + if run { n * step } else { 0 }).copied()
        };
        Ok((files, cell))
    }

    /// Where the drawing of somebody is. `engine`: the list of colours the game painted them with, if it is another.
    pub(crate) fn body(&self, f: &Files, id: &str, engine: Option<String>) -> Result<Body> {
        let info = self.info(id).ok_or_else(|| f.bad(id))?;
        let (_, colours) = self.painted(id).ok_or_else(|| f.bad(id))?;
        let ink = Ink::Own { normal: colours.to_string(), shiny: None, engine: engine.map(|e| (e, None)) };
        let mut body = self.drawn(f, info, ink).map_err(|e| f.bad(format!("{id}: {}", e.detail)))?;
        body.art.mine = id.starts_with(&format!("{PREFIX}FORGE_"));
        Ok(body)
    }

    /// The same of anybody who is like that.
    pub(super) fn drawn(&self, f: &Files, info: &Info, ink: Ink) -> Result<Body> {
        if !self.whole(info) {
            return Err(f.bad(info.images.as_str()));
        }
        let (files, cell) = self.cells(f, info)?;
        let mut seen: Vec<Cell> = Vec::new();
        let ways = &self.moves[&info.anims];
        for step in ways.iter().flat_map(|(_, steps)| steps) {
            seen.extend(cell(step.pose).filter(|c| !seen.contains(c)));
        }
        if seen.is_empty() {
            return Err(f.bad(info.images.as_str()));
        }
        seen.sort_unstable();
        // Each one is named after the first thing it is seen in.
        let mut poses = vec![Pose::default(); seen.len()];
        let mut moves: Vec<Move> = Vec::new();
        for (name, steps) in ways {
            let (key, side) = name.split_once('/').map_or((name.as_str(), None), |(k, s)| (k, Some(s.to_string())));
            let steps: Vec<Step> = steps
                .iter()
                .filter_map(|s| Some(Step { pose: seen.iter().position(|c| Some(*c) == cell(s.pose))?, ..*s }))
                .collect();
            let mut new: Vec<usize> = Vec::new();
            for s in steps.iter().filter(|s| poses[s.pose].key.is_empty()) {
                if !new.contains(&s.pose) {
                    new.push(s.pose);
                }
            }
            new.sort_unstable();
            for (n, &pose) in new.iter().enumerate() {
                let n = if new.len() > 1 { n + 1 } else { 0 };
                poses[pose] = Pose { key: key.to_string(), side: side.clone(), n };
            }
            if steps.iter().any(|s| s.pose != steps[0].pose) {
                moves.push(Move { key: key.to_string(), side, steps });
            }
        }
        Ok(Body { art: Art { size: info.size, files, cells: seen, ink, mine: false, grows: false }, poses, moves })
    }
}

/// A picture cut in pieces of that many tiles is seen as it is in somebody of this other size: the big ones, like the
/// ships, are made of several.
fn laid((pw, ph): (usize, usize), (w, h): (usize, usize)) -> bool {
    (pw, ph) == (w, h) || (w > BIGGEST && pw > 0 && ph > 0 && w.is_multiple_of(pw) && h.is_multiple_of(ph))
}

/// How everybody stands and walks: which way, and the frames of it.
const WALKS: [(&str, &[usize]); 6] = [
    ("face/south", &[0]),
    ("face/north", &[1]),
    ("face/west", &[2]),
    ("go/south", &[3, 0, 4, 0]),
    ("go/north", &[5, 1, 6, 1]),
    ("go/west", &[7, 2, 8, 2]),
];

fn uses(steps: &[Step], frames: &[usize]) -> bool {
    steps.iter().map(|s| s.pose).eq(frames.iter().copied())
}

/// The poses and the moves of somebody new.
pub(super) fn standard() -> (Vec<Pose>, Vec<Move>) {
    let (mut poses, mut moves) = (vec![Pose::default(); 9], Vec::new());
    for (name, frames) in WALKS {
        let (key, side) = name.split_once('/').unwrap_or((name, ""));
        let (key, side) = (key.to_string(), Some(side.to_string()));
        for (n, &at) in frames.iter().step_by(2).enumerate() {
            let n = if frames.len() > 1 { n + 1 } else { 0 };
            poses[at] = Pose { key: key.clone(), side: side.clone(), n };
        }
        if frames.len() > 1 {
            let steps = frames.iter().map(|&pose| Step { pose, flip: false, ms: 133 }).collect();
            moves.push(Move { key, side, steps });
        }
    }
    (poses, moves)
}

/// A row of a table of frames, or the ones a macro makes.
fn opened(defs: &Defs, row: &str) -> Vec<String> {
    match defs.called(row) {
        Some(made) => args(&made).into_iter().flat_map(|r| opened(defs, r)).collect(),
        None => vec![row.to_string()],
    }
}

fn frame(defs: &Defs, row: &str) -> Option<Frame> {
    let (what, rest) = row.split_once('(')?;
    let of = args(rest.trim_end().strip_suffix(')')?);
    let number = |i: usize| -> Option<usize> { defs.number(of.get(i)?)?.try_into().ok() };
    let piece = match what.trim() {
        "overworld_frame" => Some((number(1)?, number(2)?, number(3)?)),
        "overworld_ascending_frames" => Some((number(1)?, number(2)?, 0)),
        "obj_frame_tiles" => None,
        _ => return None,
    };
    Some(Frame { picture: of.first()?.to_string(), piece })
}

fn info(defs: &Defs, value: &str) -> Option<Info> {
    let fields: HashMap<&str, &str> = inside(value).into_iter().filter_map(keyed).collect();
    let size = |name: &str| -> Option<usize> { defs.number(fields.get(name)?)?.try_into().ok() };
    let word = |name: &str| fields.get(name).map(|v| defs.chosen(v).to_string());
    let (w, h) = (size("width")?, size("height")?);
    // On the map of the region that lies on a table, less than what it says is seen: what these tables have.
    let tables = word("subspriteTables").unwrap_or_default();
    let shown = tables.rsplit('_').next().and_then(|s| s.split_once('x'));
    let shown = shown.and_then(|(sw, sh)| Some((sw.parse::<usize>().ok()?, sh.parse::<usize>().ok()?)));
    let (w, h) = shown.filter(|(sw, sh)| *sw > 0 && *sh > 0 && *sw <= w && *sh <= h).unwrap_or((w, h));
    Some(Info { size: (w, h), images: word("images")?, anims: word("anims")?, tag: word("paletteTag")? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;

    #[test]
    fn everybody_in_the_real_games() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files::new(&Host::Native, &root, "drawing_file");
        for (game, many) in [(Game::Emerald, 200), (Game::Firered, 300)] {
            let p = People::read(&f, game).unwrap();
            assert!(p.rows.len() > many, "{game:?}: {}", p.rows.len());
            let there = present(&Host::Native, &root, game).unwrap();
            assert!(p.rows.iter().all(|(id, _)| there.contains(id)) && there.len() == p.rows.len(), "{game:?}");
            assert_eq!(there.contains("OBJ_EVENT_GFX_RED_NORMAL"), game == Game::Firered);
            // Berries that grow, Pokémon that walk and a light: each of them has a place of its own.
            let mut left: Vec<&str> =
                p.rows.iter().map(|(id, _)| id).filter(|id| !p.drawable(id)).map(|id| &id[PREFIX.len()..]).collect();
            left.sort_unstable();
            let known = ["BERRY_TREE", "BERRY_TREE_EARLY_STAGES", "BERRY_TREE_LATE_STAGES", "LIGHT_SPRITE", "OW_MON"];
            assert_eq!(left, known, "{game:?}");
            if game == Game::Firered {
                for (id, size) in [("SEAGALLOP", (64, 64)), ("SS_ANNE", (128, 64)), ("TOWN_MAP", (16, 16))] {
                    let body = p.body(&f, &format!("{PREFIX}{id}"), None).unwrap();
                    assert_eq!((body.art.size, body.poses.len()), (size, 1), "{id}");
                }
            }
            for (id, _) in p.rows.iter().filter(|(id, _)| p.drawable(id)) {
                let body = p.body(&f, id, None).unwrap_or_else(|e| panic!("{game:?} {id}: {e:?}"));
                let sheet = body.art.sheet(&f, false).unwrap_or_else(|e| panic!("{game:?} {id}: {e:?}"));
                assert_eq!(sheet.poses.len(), body.poses.len(), "{game:?} {id}");
                assert!(body.moves.iter().flat_map(|m| &m.steps).all(|s| s.pose < sheet.poses.len()), "{id}");
            }
            let poses = |id: &str| p.body(&f, &format!("{PREFIX}{id}"), None).unwrap().poses;
            assert_eq!(poses("BOY_1"), standard().0);
            assert_eq!(poses(if game == Game::Emerald { "BRENDAN_NORMAL" } else { "RED_NORMAL" }).len(), 18);
        }
    }
}
