//! Where the person's songs are heard in the project, and what those places have when a song is taken away.

use super::files;
use super::own::{Own, PREFIX};
use crate::error::Result;
use crate::fsx as fs;
use crate::host::Host;
use crate::scene::MapScenes;
use serde::Serialize;
use std::collections::BTreeMap;

/// A place a song is heard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Use {
    /// `place`, `cover`, `intro`, `movie`, `battle`, `trainer`, `scene` or `other`.
    pub kind: &'static str,
    /// The folder of the map, or what the person calls the trainer or the movie.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// Every place each song is asked for from, by its constant.
pub(super) fn uses(
    host: &Host,
    root: &str,
    own: &Own,
    people: &BTreeMap<String, MapScenes>,
) -> Result<BTreeMap<String, Vec<Use>>> {
    let mut out: BTreeMap<String, Vec<Use>> = BTreeMap::new();
    let mut put = |song: &str, kind: &'static str, name: &str| {
        let new = Use { kind, name: name.to_string() };
        let all = out.entry(song.to_string()).or_default();
        if song.starts_with(PREFIX) && !all.contains(&new) {
            all.push(new);
        }
    };
    if let Some(song) = &crate::cover::load(host, root)?.music {
        put(song, "cover", "");
    }
    for movie in crate::movie::load(host, root)? {
        if let Some(song) = &movie.music {
            put(song, if movie.id == crate::movie::INTRO { "intro" } else { "movie" }, &movie.name);
        }
    }
    for (song, only) in own.battle.each() {
        match only {
            // One that is no longer there has no battle for it to be heard in.
            Some(who) => called(people, who).into_iter().for_each(|name| put(song, "trainer", &name)),
            None => put(song, "battle", ""),
        }
    }
    for (map, m) in crate::mapedit::every_map(host, root)? {
        if let Some(song) = m["music"].as_str() {
            put(song, "place", &map);
        }
    }
    for (map, scenes) in people {
        for song in asked(&serde_json::to_string(scenes)?) {
            put(&song, "scene", map);
        }
    }
    for song in elsewhere(host, root)? {
        put(&song, "other", "");
    }
    Ok(out)
}

/// The name a trainer has in battle, if there is such a trainer.
fn called(people: &BTreeMap<String, MapScenes>, who: &str) -> Option<String> {
    crate::trainers::own(people).into_iter().find(|t| t.key == who).map(|t| t.fighter.name.clone())
}

/// The songs of the person's a text names.
fn asked(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .match_indices(&format!("\"{PREFIX}"))
        .filter_map(|(at, _)| Some(text[at + 1..].split_once('"')?.0.to_string()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The ones that what the other parts of Forge keep names. The cover's, the movies' and the ones here are told apart.
fn elsewhere(host: &Host, root: &str) -> Result<Vec<String>> {
    let f = files(host, root);
    let names = match fs::names(f.path("forge")) {
        Ok(names) => names,
        Err(e) if fs::absent(&e) => Vec::new(),
        Err(e) => return Err(f.bad(format!("forge: {e}"))),
    };
    let known = [super::own::DATA, crate::cover::FILE, crate::movie::FILE];
    let rels: Vec<String> = names
        .iter()
        .filter(|n| n.ends_with(".json"))
        .map(|n| format!("forge/{n}"))
        .filter(|rel| !known.contains(&rel.as_str()))
        .collect();
    let _kept = fs::warm(host, root, &rels);
    let mut out = Vec::new();
    for rel in &rels {
        out.extend(asked(&String::from_utf8_lossy(&f.maybe(rel)?.unwrap_or_default())));
    }
    Ok(out)
}

/// Whether anything at all still asks for one of the person's songs, though there are none.
pub(super) fn any(host: &Host, root: &str, own: &Own, people: &BTreeMap<String, MapScenes>) -> Result<bool> {
    // Looking for them in every map only makes sense where there has been one.
    Ok(uses(host, root, own, people)?.keys().any(|song| song.starts_with(PREFIX)))
}

/// Leaves what asked for a song as the game has it: the title, the battles and the places. A movie has none. A scene is the person's
/// own, and there it is left for them to choose another: it is told as any other thing of a scene that is missing.
pub(super) fn forget(host: &Host, root: &str, own: &mut Own, song: &str) -> Result<()> {
    own.battle.only(|s| s != song);
    crate::cover::forget_song(host, root, song)?;
    crate::movie::forget_song(host, root, song)?;
    crate::place::forget_song(host, root, song)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn finds_what_is_named_once() {
        let text = r#"{"a":"MUS_FORGE_1","b":["MUS_FORGE_12","MUS_FORGE_1","MUS_ROUTE101"],"c":"no MUS_FORGE_3"}"#;
        assert_eq!(asked(text), ["MUS_FORGE_1", "MUS_FORGE_12"]);
        assert!(asked(&Value::Null.to_string()).is_empty());
    }
}
