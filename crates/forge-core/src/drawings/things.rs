//! The drawings of a single pose: the items in the bag, the head of the hero on the map of the region, and how the
//! hero is seen while the professor of FireRed speaks.

use super::art::{Art, Cell, Ink};
use super::{Body, Pose};
use crate::error::Result;
use crate::fsx as fs;
use crate::kept::Files;
use crate::project::Game;
use crate::trainers::symbols;

const ITEMS: &str = "src/data/items.h";
const PICTURES: &str = "src/data/graphics/items.h";
const HEADS: &str = "src/region_map.c";
const SPEECH: &str = "src/oak_speech.c";
/// The first number of the colours of the hero in the picture of the professor's speech.
const SPEECH_FROM: u8 = 64;

/// Each item that has a picture of its own, with its file and the one of its colours. The machines are a disc that
/// takes the colour of their type.
pub(crate) fn items(f: &Files) -> Result<Vec<(String, String, String)>> {
    let _kept = fs::warm(f.host, f.root, &[ITEMS, PICTURES]);
    let (items, pictures) = (f.text(ITEMS)?, f.text(PICTURES)?);
    let mut all = crate::items::icons(f)?;
    all.extend(items_of(&items, &pictures));
    Ok(all)
}

fn items_of(items: &str, pictures: &str) -> Vec<(String, String, String)> {
    let (pics, colours) = (symbols(pictures, "gItemIcon_"), symbols(pictures, "gItemIconPalette_"));
    let mut out: Vec<(String, String, String)> = Vec::new();
    let (mut id, mut pic) = (None, None);
    for line in items.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("[ITEM_") {
            id = rest.split_once(']').map(|(name, _)| format!("ITEM_{name}")).filter(|id| id != "ITEM_NONE");
            pic = None;
            continue;
        }
        let Some((field, value)) = t.split_once('=') else { continue };
        let value = value.trim().trim_end_matches(',');
        match field.trim() {
            ".iconPic" => pic = pics.get(value).cloned(),
            ".iconPalette" => {
                if let (Some(id), Some(pic), Some(colours)) = (id.take(), pic.take(), colours.get(value)) {
                    out.push((id, pic, colours.clone()));
                }
            }
            _ => {}
        }
    }
    out
}

fn single(key: &str, size: (usize, usize), picture: String, ink: Ink) -> Body {
    let cells = vec![Cell { file: 0, at: (0, 0) }];
    let art = Art { size, files: vec![picture], cells, ink, mine: false, grows: false };
    Body { art, poses: vec![Pose { key: key.into(), ..Pose::default() }], moves: Vec::new() }
}

/// An item, with the others that have the same picture and the ones that only have its colours.
pub(crate) fn item(f: &Files, id: &str) -> Result<(Body, Vec<String>, Vec<String>)> {
    let all = items(f)?;
    let (_, pic, colours) = all.iter().find(|(who, ..)| who == id).ok_or_else(|| f.bad(id))?;
    let others = |like: &dyn Fn(&str, &str) -> bool| {
        all.iter().filter(|(who, p, c)| who != id && like(p, c)).map(|(who, ..)| who.clone()).collect()
    };
    let ink = Ink::Own { normal: colours.clone(), shiny: None, engine: None };
    let (same, tinted) = (others(&|p, _| p == pic), others(&|p, c| p != pic && c == colours));
    Ok((single("item", (24, 24), pic.clone(), ink), same, tinted))
}

/// The names the engine gives the heroes of a game: him and her.
pub(crate) fn hero(game: Game, girl: bool) -> &'static str {
    match (game, girl) {
        (Game::Emerald, false) => "Brendan",
        (Game::Emerald, true) => "May",
        (Game::Firered, false) => "Red",
        (Game::Firered, true) => "Leaf",
    }
}

/// The two files a hero has with this name in one of the engine's.
fn named(f: &Files, rel: &str, prefix: &str, [picture, colours]: [String; 2]) -> Result<(String, String)> {
    let all = symbols(&f.text(rel)?, prefix);
    match (all.get(&picture), all.get(&colours)) {
        (Some(picture), Some(colours)) => Ok((picture.clone(), colours.clone())),
        _ => Err(f.bad(format!("{rel}: {picture}"))),
    }
}

/// The head of the hero on the map of the region.
pub(crate) fn head(f: &Files, game: Game, girl: bool) -> Result<Body> {
    let prefix = "sRegionMapPlayerIcon_";
    let symbols = ["Gfx", "Pal"].map(|end| format!("{prefix}{}{end}", hero(game, girl)));
    let (picture, colours) = named(f, HEADS, prefix, symbols)?;
    Ok(single("head", (16, 16), picture, Ink::Own { normal: colours, shiny: None, engine: None }))
}

/// How the hero is seen while the professor speaks. Only in FireRed.
pub(crate) fn speech(f: &Files, girl: bool) -> Result<Body> {
    let prefix = "sOakSpeech_";
    let symbols = ["Tiles", "Pal"].map(|end| format!("{prefix}{}_{end}", hero(Game::Firered, girl)));
    let (picture, colours) = named(f, SPEECH, prefix, symbols)?;
    Ok(single("speech", (64, 96), picture, Ink::Deep { colours, from: SPEECH_FROM }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;

    #[test]
    fn every_thing_of_the_real_games() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let all = items(&f).unwrap();
        assert!(all.len() > 700, "{}", all.len());
        let mut wrong = Vec::new();
        for (id, ..) in all.iter().step_by(8) {
            if let Err(e) = item(&f, id).and_then(|(body, ..)| body.art.sheet(&f, false)) {
                wrong.push(format!("{id}: {}", e.detail));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        let (_, same, tinted) = item(&f, "ITEM_FLAME_PLATE").unwrap();
        assert!(same.contains(&"ITEM_SPLASH_PLATE".to_string()) && tinted.is_empty(), "{same:?} {tinted:?}");
        for girl in [false, true] {
            for game in [Game::Emerald, Game::Firered] {
                let sheet = head(&f, game, girl).unwrap().art.sheet(&f, false).unwrap();
                assert!(sheet.poses[0].contains(|c| c != '0'), "{game:?} {girl}");
            }
            let sheet = speech(&f, girl).unwrap().art.sheet(&f, false).unwrap();
            assert!(sheet.poses[0].starts_with("0000") && sheet.poses[0].contains('f'), "{girl}");
        }
    }
}
