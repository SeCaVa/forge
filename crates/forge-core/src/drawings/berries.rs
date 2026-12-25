//! What grows from a berry, from the day it is planted: the soil and the sprout, that are the same whatever was
//! planted, and the tree of each one, small, in flower and with its berries.
//!
//! The game paints each of them with one of the four lists of colours of its people, by its place in the table of
//! lists. The ones that change get a list of their own, and the engine asks Forge which (see [`super::made`]).

use super::art::{places, Art, Cell, Ink};
use super::made::tree_pal;
use super::people::{People, GROWS};
use super::tables::{given, inside};
use super::{Body, Move, Pose, Step};
use crate::cover::read_indexed;
use crate::cpre::{args, Defs};
use crate::error::Result;
use crate::fsx as fs;
use crate::kept::Files;

const TABLES: &str = "src/data/object_events/berry_tree_graphics_tables.h";
const BERRIES: &str = "src/berry.c";
const PICTURES: &str = "gPicTable_";
const COLOURS: &str = "gBerryTreePaletteSlotTable_";
/// What everything that is planted looks like at first.
pub(super) const SOIL: &str = "soil";
pub(super) const SPROUT: &str = "sprout";
/// The numbers of the days, as the tables of the engine count them.
const DAYS: [(&str, usize); 3] = [(SOIL, 0), (SPROUT, 1), ("", 2)];
/// The colours of the first of the people are number 2 in those tables.
const FIRST: usize = 2;

/// One of the trees.
struct Tree {
    /// `gPicTable_*`, without that.
    name: String,
    /// What it grows from: `ITEM_*`.
    items: Vec<String>,
    /// The frames: which picture, their size and which of its pieces.
    frames: Vec<(String, (usize, usize), usize)>,
    /// Which list of colours it has each day.
    lists: Vec<usize>,
}

/// All there are, in the order of the berries.
pub(crate) struct Trees(Vec<Tree>);

/// One of the drawings: where it is, the name its colours have if they are its own, and the list of the game.
pub(super) struct Grown {
    pub body: Body,
    pub same: Vec<String>,
    pub key: String,
    pub engine: String,
}

impl Trees {
    pub(super) fn read(f: &Files) -> Result<Trees> {
        let _kept = fs::warm(f.host, f.root, &[TABLES, BERRIES]);
        Ok(Trees::of(&f.text(TABLES)?, &f.text(BERRIES)?))
    }

    fn of(tables: &str, berries: &str) -> Trees {
        let mut defs = Defs::default();
        let tables = defs.read(tables);
        let all = given(&tables);
        let find = |name: &str| all.iter().find(|(n, _)| *n == name).map(|(_, value)| inside(value));
        let number = |text: &str| -> Option<usize> { defs.number(text)?.try_into().ok() };
        let frame = |row: &&str| {
            let of = args(row.strip_prefix("overworld_frame")?.trim().strip_prefix('(')?.strip_suffix(')')?);
            let n = |i: usize| number(of.get(i)?);
            Some((of.first()?.to_string(), (n(1)? * 8, n(2)? * 8), n(3)?))
        };
        let mut out: Vec<Tree> = Vec::new();
        let (mut id, mut pics) = (None, None);
        for line in berries.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("[BERRY_ID_") {
                // The one there is none, and the one of a device nobody has any more, that is seen as another.
                let real = |name: &&str| *name != "NONE" && !name.ends_with("E_READER");
                id = rest.split_once(']').map(|(name, _)| name).filter(real).map(|name| format!("ITEM_{name}_BERRY"));
                pics = None;
                continue;
            }
            let Some((field, value)) = line.split_once('=') else { continue };
            let value = value.trim().trim_end_matches(',');
            match field.trim() {
                ".berryTreePicTable" => pics = value.strip_prefix(PICTURES),
                ".berryTreePaletteSlotTable" => {
                    let (Some(id), Some(name)) = (id.take(), pics.take()) else { continue };
                    if let Some(tree) = out.iter_mut().find(|t| t.name == name) {
                        tree.items.push(id);
                        continue;
                    }
                    let frames = find(&format!("{PICTURES}{name}")).unwrap_or_default();
                    let lists = value.strip_prefix(COLOURS).and_then(|_| find(value)).unwrap_or_default();
                    let known: Vec<_> = frames.iter().filter_map(frame).collect();
                    let lists: Vec<usize> = lists.iter().filter_map(|n| number(n)?.checked_sub(FIRST)).collect();
                    if !known.is_empty() && known.len() == frames.len() && lists.len() > 2 {
                        out.push(Tree { name: name.into(), items: vec![id], frames: known, lists });
                    }
                }
                _ => {}
            }
        }
        Trees(out)
    }

    /// What there is to draw: the soil, the sprout and what each berry gives.
    pub(super) fn ids(&self) -> Vec<String> {
        let shared = [SOIL, SPROUT].into_iter().filter(|_| !self.0.is_empty()).map(str::to_string);
        shared.chain(self.0.iter().flat_map(|t| t.items.iter().cloned())).collect()
    }

    /// `own`: the names of the ones that have colours of their own.
    pub(super) fn grown(&self, f: &Files, people: &People, id: &str, own: impl Fn(&str) -> bool) -> Result<Grown> {
        let day = DAYS.iter().find(|(name, _)| *name == id || name.is_empty()).map_or(0, |(_, day)| *day);
        let shared = id == SOIL || id == SPROUT;
        let mut trees = self.0.iter().filter(|t| shared || t.items.iter().any(|i| i == id));
        let tree = trees.next().ok_or_else(|| f.bad(id))?;
        let bad = || f.bad(format!("{TABLES}: {}", tree.name));
        let ways = people.moves.get(GROWS).ok_or_else(bad)?;
        // `BERRY_STAGE_PLANTED - 1`, that is the first of them.
        let first = ways.get(day).and_then(|(_, steps)| tree.frames.get(steps.first()?.pose)).ok_or_else(bad)?;
        let (picture, size, _) = first;
        let mine: Vec<usize> = (0..tree.frames.len()).filter(|&n| tree.frames[n].0 == *picture).collect();
        let rel = people.pictures.get(picture).and_then(|p| p.files.first()).ok_or_else(bad)?;
        let img = read_indexed(&f.bytes(rel)?, rel).map_err(|e| f.bad(e.detail))?;
        let places = places(&img, *size);
        let mut poses = vec![Pose::default(); mine.len()];
        let mut cells = Vec::new();
        for &n in &mine {
            let (_, other, at) = &tree.frames[n];
            let at = places.get(*at).filter(|_| other == size).ok_or_else(bad)?;
            cells.push(Cell { file: 0, at: *at });
        }
        let mut moves: Vec<Move> = Vec::new();
        for (name, steps) in ways {
            let steps: Option<Vec<Step>> =
                steps.iter().map(|s| Some(Step { pose: mine.iter().position(|&n| n == s.pose)?, ..*s })).collect();
            let Some(steps) = steps else { continue };
            let mut new: Vec<usize> = steps.iter().map(|s| s.pose).filter(|&p| poses[p].key.is_empty()).collect();
            new.sort_unstable();
            new.dedup();
            if new.is_empty() {
                continue;
            }
            // `berry_stage_taller - 1`
            let key = name.split(' ').next().unwrap_or_default().replacen("_stage", "", 1);
            for (n, &pose) in new.iter().enumerate() {
                poses[pose] = Pose { key: key.clone(), side: None, n: if new.len() > 1 { n + 1 } else { 0 } };
            }
            if new.len() > 1 {
                moves.push(Move { key, side: None, steps });
            }
        }
        if cells.is_empty() || poses.iter().any(|p| p.key.is_empty()) {
            return Err(bad());
        }
        let engine = tree.lists.get(day).and_then(|&n| people.lists.get(n)?.clone()).ok_or_else(bad)?;
        let key = if shared { id.to_string() } else { tree.name.clone() };
        let ink = if own(&key) {
            Ink::Own { normal: tree_pal(&key), shiny: None, engine: Some((engine.clone(), None)) }
        } else {
            Ink::Own { normal: engine.clone(), shiny: None, engine: None }
        };
        let art = Art { size: *size, files: vec![rel.clone()], cells, ink, mine: false, grows: false };
        let same = tree.items.iter().filter(|i| !shared && *i != id).cloned().collect();
        Ok(Grown { body: Body { art, poses, moves }, same, key, engine })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{engine, everything, same_as};
    use super::super::*;
    use super::{SOIL, SPROUT};

    const MOVEMENT: &str = "src/event_object_movement.c";

    fn berry(id: &str) -> Subject {
        Subject::Berry { id: id.into() }
    }

    #[test]
    fn everything_that_grows_in_the_real_engine() {
        let host = Host::Native;
        let Some((root, dir)) = engine("berries", Game::Emerald) else { return };
        let first = everything(&dir);
        let seen = view(&host, &root).unwrap();
        assert!(seen.berries.len() > 60 && seen.berries.iter().skip(2).all(|id| seen.items.contains(id)), "{seen:?}");
        let mut looks = BTreeSet::new();
        for id in &seen.berries {
            let o = open(&host, &root, &berry(id)).unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let (size, poses, moves) = match id.as_str() {
                SOIL => ((16, 16), 1, 0),
                SPROUT => ((16, 16), 2, 1),
                _ => ((16, 32), 6, 3),
            };
            assert_eq!(((o.sheet.width, o.sheet.height), o.poses.len(), o.moves.len()), (size, poses, moves), "{id}");
            assert!(
                !o.changed && o.tinted.is_empty() && o.sheet.poses.iter().all(|p| p.contains(|c| c != '0')),
                "{id}"
            );
            assert!(o.same.iter().all(|other| seen.berries.contains(other)), "{id}: {:?}", o.same);
            looks.insert(o.sheet.poses.clone());
            assert!(!save(&host, &root, &berry(id), &o.sheet, true).unwrap().changed, "{id}");
        }
        assert!(looks.len() > 40, "{}", looks.len());
        same_as(&dir, &first);
        let o = open(&host, &root, &berry("ITEM_CHERI_BERRY")).unwrap();
        let keys: Vec<(&str, usize)> = o.poses.iter().map(|p| (p.key.as_str(), p.n)).collect();
        let named = ["berry_taller", "berry_flowering", "berry_berries"];
        assert_eq!(keys, named.iter().flat_map(|key| [(*key, 1), (*key, 2)]).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_grows_with_colours_of_its_own() {
        let host = Host::Native;
        let Some((root, dir)) = engine("berries-own", Game::Emerald) else { return };
        let first = everything(&dir);
        let read = |rel: &str| String::from_utf8(std::fs::read(dir.join(rel)).unwrap()).unwrap();
        // Three berries give this tree.
        let (razz, soil) = (berry("ITEM_RAZZ_BERRY"), berry(SOIL));
        let was = open(&host, &root, &razz).unwrap();
        assert_eq!(was.same.len(), 2, "{:?}", was.same);
        let other = berry(&was.same[0]);
        let mut now = was.sheet.clone();
        now.poses[5].replace_range(..4, "1111");
        assert!(save(&host, &root, &razz, &now, true).unwrap().changed);
        assert_eq!(read(MOVEMENT).as_bytes(), first[std::path::Path::new(MOVEMENT)]);
        now.colours[3] = [248, 0, 0];
        let o = save(&host, &root, &razz, &now, true).unwrap();
        assert!(o.changed && o.recoloured && o.sheet.same(&now));
        assert!(open(&host, &root, &other).unwrap().sheet.same(&now));
        let mut ground = open(&host, &root, &soil).unwrap().sheet;
        ground.colours[2] = [0, 0, 248];
        save(&host, &root, &soil, &ground, false).unwrap();
        // Nobody else has other colours: not the people, and not what grows with the same ones.
        assert!(everything(&dir)
            .iter()
            .filter(|(rel, _)| rel.ends_with(".pal"))
            .all(|(rel, b)| first.get(rel) == Some(b)));
        assert!(!open(&host, &root, &berry("ITEM_CHERI_BERRY")).unwrap().changed);
        assert!(!open(&host, &root, &berry(SPROUT)).unwrap().changed);
        let text = read(MOVEMENT);
        for part in [
            "UpdateSpritePalette(Forge_BerryColours(berryId, berryStage, &sObjectEventSpritePalettes[",
            "{gPicTable_RazzBerryTree, {sForgeBerryPal_RazzBerryTree, OBJ_EVENT_PAL_TAG_FORGE___RAZZBERRYTREE}},",
            "    if (stage == 0)\n        return &sForgeBerry_soil;\n",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert_eq!(text.matches("OBJ_EVENT_PAL_TAG_FORGE").count(), 2);
        assert_eq!(read("include/constants/event_objects.h").matches("#define OBJ_EVENT_PAL_TAG_FORGE").count(), 2);
        let done = everything(&dir);
        sync(&host, &root).unwrap();
        assert!(everything(&dir) == done, "twice the same");
        // Another berry of the same tree says the same: it is changed only once, and it goes back from any of them.
        let mut more = now.clone();
        more.colours[4] = [0, 248, 0];
        save(&host, &root, &other, &more, true).unwrap();
        assert_eq!(view(&host, &root).unwrap().changed, [other.clone(), soil.clone()]);
        assert!(!give_back(&host, &root, &razz).unwrap().changed);
        assert_eq!(view(&host, &root).unwrap().changed, [soil.clone()]);
        assert!(!read(MOVEMENT).contains("Razz"));
        give_back(&host, &root, &soil).unwrap();
        same_as(&dir, &first);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
