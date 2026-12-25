//! The pictures of the trainers in a battle: from the front, and from behind the ones who fight on the player's side.

use super::art::{Art, Cell, Ink};
use super::tables::{given, inside, keyed, quotes, source, steps};
use super::{Body, Move, Pose, Step};
use crate::cover::read_indexed;
use crate::cpre::{args, Defs};
use crate::error::Result;
use crate::kept::Files;
use crate::trainers::PICS;
use std::collections::HashMap;

pub(super) const PREFIX: &str = "TRAINER_PIC_";
/// Points a side.
pub(super) const SIDE: usize = 64;

/// How a trainer is seen from one side.
#[derive(Debug, Clone, PartialEq)]
struct Side {
    picture: String,
    /// The file its colours are in.
    colours: String,
    /// How it moves, from behind.
    anims: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Face {
    front: Option<Side>,
    back: Option<Side>,
}

pub(crate) struct Faces {
    rows: Vec<(String, Face)>,
    anims: HashMap<String, Vec<Vec<Step>>>,
}

impl Faces {
    pub(crate) fn read(f: &Files) -> Result<Faces> {
        Ok(Faces::of(&f.text(PICS)?))
    }

    fn of(text: &str) -> Faces {
        let mut defs = Defs::default();
        let text = defs.read(text);
        let all = given(&text);
        let named: HashMap<&str, &str> = all.iter().copied().collect();
        let file = |symbol: &str| named.get(symbol).and_then(|v| quotes(v).next()).map(source);
        let mut out = Faces { rows: Vec::new(), anims: HashMap::new() };
        for (name, value) in &all {
            if name.starts_with("sBackAnims_") {
                // The ones of a single frame are in another file, and their name says which one.
                let one = |anim: &&str| match named.get(*anim) {
                    Some(value) => steps(&defs, value),
                    None => {
                        let n = anim.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0);
                        vec![Step { pose: n, flip: false, ms: 0 }]
                    }
                };
                out.anims.insert(name.to_string(), inside(value).iter().map(one).collect());
            } else if *name == "gTrainerPicInfo" {
                for (id, value) in inside(value).into_iter().filter_map(keyed) {
                    let mut face = Face::default();
                    for (field, made) in inside(value).into_iter().filter_map(keyed) {
                        let given = made.split_once('(').and_then(|(_, rest)| rest.strip_suffix(')'));
                        let given = given.map(args).unwrap_or_default();
                        let word = |n: usize| given.get(n).copied().unwrap_or_default();
                        let side = |at: usize| {
                            let anims = word(at + 2).to_string();
                            Some(Side { picture: file(word(at))?, colours: file(word(at + 1))?, anims })
                        };
                        match field {
                            "frontPic" => face.front = side(0),
                            "backPic" => face.back = side(1),
                            _ => {}
                        }
                    }
                    if id.starts_with(PREFIX) && id != "TRAINER_PIC_NONE" {
                        out.rows.push((id.to_string(), face));
                    }
                }
            }
        }
        out
    }

    /// What there is to draw: who, and whether it is their back, for the ones whose back has its own colours.
    pub(crate) fn drawable(&self) -> impl Iterator<Item = (&str, bool)> {
        self.rows.iter().flat_map(|(id, face)| {
            let sides = [(face.front.is_some(), false), (face.back.is_some() && !face.together(), true)];
            sides.into_iter().filter_map(move |(there, behind)| there.then_some((id.as_str(), behind)))
        })
    }

    pub(crate) fn body(&self, f: &Files, id: &str, behind: bool) -> Result<Body> {
        let face = self.rows.iter().find(|(who, _)| who == id).map(|(_, face)| face).ok_or_else(|| f.bad(id))?;
        let front = face.front.as_ref().filter(|_| !behind);
        let back = face.back.as_ref().filter(|_| behind || face.together());
        let main = front.or(back).ok_or_else(|| f.bad(id))?;
        let (mut files, mut cells, mut poses, mut moves) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        if let Some(side) = front {
            files.push(side.picture.clone());
            cells.push(Cell { file: 0, at: (0, 0) });
            poses.push(Pose { key: "front".into(), ..Pose::default() });
        }
        if let Some(side) = back {
            let img = read_indexed(&f.bytes(&side.picture)?, &side.picture).map_err(|e| f.bad(e.detail))?;
            let (file, first, count) = (files.len(), cells.len(), img.h / SIDE);
            files.push(side.picture.clone());
            cells.extend((0..count).map(|n| Cell { file, at: (0, n * SIDE) }));
            let anims = self.anims.get(&side.anims).map(Vec::as_slice).unwrap_or_default();
            let still = anims.first().and_then(|a| a.first()).map_or(0, |s| s.pose);
            let thrown = (0..count).filter(|&n| n != still);
            let number = |n: usize| thrown.clone().position(|o| o == n).map_or(0, |at| at + 1);
            let key = |n: usize| if n == still { "back" } else { "throw" }.to_string();
            poses.extend((0..count).map(|n| Pose { key: key(n), side: None, n: number(n) }));
            if let Some(steps) = anims.get(1).filter(|a| a.len() > 1 && a.iter().all(|s| s.pose < count)) {
                let steps = steps.iter().map(|s| Step { pose: first + s.pose, ..*s }).collect();
                moves.push(Move { key: "throw".into(), side: None, steps });
            }
        }
        let ink = Ink::Own { normal: main.colours.clone(), shiny: None, engine: None };
        let mine = id.starts_with("TRAINER_PIC_FORGE_");
        Ok(Body { art: Art { size: (SIDE, SIDE), files, cells, ink, mine, grows: false }, poses, moves })
    }

    /// Who else changes with a picture, and who with its colours.
    pub(crate) fn alike(&self, id: &str, behind: bool) -> (Vec<String>, Vec<String>) {
        let side = |face: &Face, behind: bool| (if behind { &face.back } else { &face.front }).clone();
        let Some(mine) = self.rows.iter().find(|(who, _)| who == id).and_then(|(_, face)| side(face, behind)) else {
            return Default::default();
        };
        let (mut same, mut tinted) = (Vec::new(), Vec::new());
        for (who, face) in self.rows.iter().filter(|(who, _)| who != id) {
            let sides = [side(face, false), side(face, true)];
            if sides.iter().flatten().any(|s| s.picture == mine.picture) {
                same.push(who.clone());
            } else if sides.iter().flatten().any(|s| s.colours == mine.colours) {
                tinted.push(who.clone());
            }
        }
        (same, tinted)
    }
}

impl Face {
    /// Both sides have the same colours.
    fn together(&self) -> bool {
        self.front.as_ref().map(|s| &s.colours) == self.back.as_ref().map(|s| &s.colours)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;

    #[test]
    fn every_trainer_of_the_real_games() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let faces = Faces::read(&f).unwrap();
        let all: Vec<_> = faces.drawable().collect();
        assert!(all.len() > 150, "{}", all.len());
        for (id, behind) in &all {
            let body = faces.body(&f, id, *behind).unwrap();
            let sheet = body.art.sheet(&f, false).unwrap();
            assert_eq!((sheet.width, sheet.poses.len()), (SIDE, body.poses.len()), "{id}");
            assert_eq!(faces.alike(id, *behind), Default::default(), "{id}");
        }
        let keys = |id: &str, behind| {
            let body = faces.body(&f, id, behind).unwrap();
            let steps = body.moves.iter().flat_map(|m| m.steps.iter().map(|s| s.pose)).collect::<Vec<_>>();
            (body.poses.iter().map(|p| format!("{}{}", p.key, p.n)).collect::<Vec<_>>().join(" "), steps)
        };
        assert_eq!(
            keys("TRAINER_PIC_BRENDAN", false),
            ("front0 throw1 throw2 throw3 back0".into(), vec![1, 2, 3, 1, 4])
        );
        assert_eq!(keys("TRAINER_PIC_RED", false), ("front0".into(), vec![]));
        assert_eq!(keys("TRAINER_PIC_RED", true).0, "back0 throw1 throw2 throw3 throw4");
        assert!(all.contains(&("TRAINER_PIC_LEAF", true)) && !all.contains(&("TRAINER_PIC_MAY", true)));
    }
}
