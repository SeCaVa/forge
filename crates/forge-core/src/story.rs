//! The story of the hackrom, told in chapters.
//!
//! A chapter is a stretch of the story: a name, a note of what happens and the places where it happens. The people
//! of a chapter are the ones standing in its places (see [`crate::scene`]). Chapters change nothing in the game:
//! they are the order in which the author goes on making it.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::scene::{Auto, Npc, Thing};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/historia.json";
/// Letters of the name of a chapter.
pub const NAME_MAX: usize = 40;
/// Letters of the note of a chapter.
pub const NOTE_MAX: usize = 400;
const MAX_CHAPTERS: usize = 99;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Story {
    #[serde(default)]
    pub format: u32,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Chapter {
    /// Stays the same when the chapter is renamed or moved. Empty in a chapter that is being added.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// What happens in it, in the author's words.
    #[serde(default)]
    pub note: String,
    /// Folder names of the maps where it happens. A place belongs to one chapter.
    #[serde(default)]
    pub places: Vec<String>,
}

/// What the screen of the story shows.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub story: Story,
    /// The people Forge has put on each map.
    pub people: BTreeMap<String, Vec<Npc>>,
    /// What happens by itself on each map, where something does.
    pub autos: BTreeMap<String, Vec<Auto>>,
    /// What there is to look at or to pick up on each map, where there is something.
    pub things: BTreeMap<String, Vec<Thing>>,
    /// How many marks are left for what is still to be put in the game: the game remembers with one of them each
    /// object that was taken, each present that was given…
    pub room: crate::scene::Room,
    /// How many trainers of the author's fit in the game.
    pub trainer_room: usize,
}

fn path(host: &Host, root: &str, rel: &str) -> std::path::PathBuf {
    host.file(root, rel)
}

fn place_exists(host: &Host, root: &str, map: &str) -> bool {
    !map.is_empty()
        && map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && fs::exists(path(host, root, &format!("data/maps/{map}/map.json")))
}

/// The story as it was saved; a project that has none yet has no chapters. A file that is there and cannot
/// be read is a failure, not a story without chapters: whoever saved from that would write the story away.
pub fn load(host: &Host, root: &str) -> Result<Story> {
    match fs::read(path(host, root, FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| ForgeError::new("story_file", e.to_string())),
        Err(e) if fs::absent(&e) => Ok(Story { format: FORMAT, chapters: Vec::new() }),
        Err(e) => Err(e.into()),
    }
}

/// The story with what there is in its places. A place whose map is gone is left out.
pub fn view(host: &Host, root: &str) -> Result<View> {
    let mut story = load(host, root)?;
    for c in &mut story.chapters {
        c.places.retain(|p| place_exists(host, root, p));
    }
    let (mut people, mut autos, mut things) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let all = crate::scene::people(host, root)?;
    let game = crate::project::open(host, root).map_or(crate::project::Game::Emerald, |p| p.manifest.game);
    let kit_room = crate::trainers::kit(host, root, game)?.room;
    let past = crate::trainers::past(host, root, &all, kit_room);
    let room = crate::scene::room(host, root, game, &all, &past)?;
    for (map, scenes) in all {
        if !scenes.things.is_empty() {
            things.insert(map.clone(), scenes.things);
        }
        if !scenes.autos.is_empty() {
            autos.insert(map.clone(), scenes.autos);
        }
        people.insert(map, scenes.npcs);
    }
    let trainer_room = match kit_room {
        0 => 0,
        // The ones without a mark of the game's take a free one each, and some of them already have.
        marks => marks + room.marks + past.len(),
    };
    Ok(View { story, people, autos, things, room, trainer_room })
}

/// The story as it will be kept: names tidied, new chapters with their id. `exists` says whether a map is there.
pub fn checked(story: &Story, exists: impl Fn(&str) -> bool) -> Result<Story> {
    if story.chapters.len() > MAX_CHAPTERS {
        return Err(ForgeError::new("story_bad", format!("{}/{MAX_CHAPTERS}", story.chapters.len())));
    }
    let mut ids: HashSet<String> = story.chapters.iter().map(|c| c.id.clone()).filter(|id| !id.is_empty()).collect();
    if ids.len() != story.chapters.iter().filter(|c| !c.id.is_empty()).count() {
        return Err(ForgeError::new("story_bad", "id"));
    }
    let mut placed: HashSet<&str> = HashSet::new();
    let mut out = Story { format: FORMAT, chapters: Vec::new() };
    for c in &story.chapters {
        let name = c.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(ForgeError::new("story_name", name));
        }
        let note = c.note.trim().to_string();
        if note.chars().count() > NOTE_MAX {
            return Err(ForgeError::new("story_note", format!("{}/{NOTE_MAX}", note.chars().count())));
        }
        for p in &c.places {
            if !exists(p) {
                return Err(ForgeError::new("story_place_unknown", p.clone()));
            }
            if !placed.insert(p.as_str()) {
                return Err(ForgeError::new("story_place_twice", p.clone()));
            }
        }
        let id = if c.id.is_empty() {
            let free = (1..).map(|n| format!("c{n}")).find(|id| !ids.contains(id)).unwrap_or_default();
            ids.insert(free.clone());
            free
        } else {
            c.id.clone()
        };
        out.chapters.push(Chapter { id, name, note, places: c.places.clone() });
    }
    Ok(out)
}

/// Keeps the story and gives it back as it was kept.
pub fn save(host: &Host, root: &str, story: &Story) -> Result<Story> {
    fs::together(host, root, || {
        let story = checked(story, |map| place_exists(host, root, map))?;
        let file = path(host, root, FILE);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&file, serde_json::to_string_pretty(&story)? + "\n")
            .map_err(|e| ForgeError::new("story_file", format!("{FILE}: {e}")))?;
        Ok(story)
    })
}

/// A map that has been taken away is in no chapter.
pub(crate) fn forget_place(host: &Host, root: &str, map: &str) -> Result<()> {
    let mut story = load(host, root)?;
    if !story.chapters.iter().any(|c| c.places.iter().any(|p| p == map)) {
        return Ok(());
    }
    for c in &mut story.chapters {
        c.places.retain(|p| p != map && place_exists(host, root, p));
    }
    save(host, root, &story).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapter(id: &str, name: &str, places: &[&str]) -> Chapter {
        Chapter {
            id: id.into(),
            name: name.into(),
            note: String::new(),
            places: places.iter().map(|p| p.to_string()).collect(),
        }
    }

    fn story(chapters: Vec<Chapter>) -> Story {
        Story { format: 0, chapters }
    }

    #[test]
    fn tidies_what_it_keeps() {
        let known = |map: &str| ["Town", "Road"].contains(&map);
        let s = story(vec![
            chapter("c2", "  El   comienzo ", &["Town"]),
            chapter("", "La ruta", &["Road"]),
            chapter("", "Fin", &[]),
        ]);
        let kept = checked(&s, known).unwrap();
        assert_eq!(kept.format, FORMAT);
        assert_eq!(
            kept.chapters.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect::<Vec<_>>(),
            [("c2", "El comienzo"), ("c1", "La ruta"), ("c3", "Fin")]
        );
        // Keeping it again changes nothing.
        assert_eq!(checked(&kept, known).unwrap(), kept);
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        let known = |map: &str| map == "Town";
        let code = |s: Story| checked(&s, known).unwrap_err().code;
        assert_eq!(code(story(vec![chapter("", "  ", &[])])), "story_name");
        assert_eq!(code(story(vec![chapter("", &"a".repeat(NAME_MAX + 1), &[])])), "story_name");
        assert_eq!(code(story(vec![chapter("", "Uno", &["Nope"])])), "story_place_unknown");
        assert_eq!(
            code(story(vec![chapter("", "Uno", &["Town"]), chapter("", "Dos", &["Town"])])),
            "story_place_twice"
        );
        assert_eq!(code(story(vec![chapter("c1", "Uno", &[]), chapter("c1", "Dos", &[])])), "story_bad");
        let mut long = chapter("", "Uno", &[]);
        long.note = "a".repeat(NOTE_MAX + 1);
        assert_eq!(code(story(vec![long])), "story_note");
        assert_eq!(code(story((0..100).map(|n| chapter("", &format!("C{n}"), &[])).collect())), "story_bad");
    }

    #[test]
    fn keeps_the_story_in_the_project() {
        let dir = std::env::temp_dir().join(format!("forge-story-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for map in ["Town", "Road"] {
            std::fs::create_dir_all(dir.join("data/maps").join(map)).unwrap();
            std::fs::write(dir.join("data/maps").join(map).join("map.json"), "{}").unwrap();
        }
        let (h, root) = (Host::Native, dir.to_string_lossy().to_string());
        assert!(load(&h, &root).unwrap().chapters.is_empty());
        let kept = save(&h, &root, &story(vec![chapter("", "El comienzo", &["Town", "Road"])])).unwrap();
        assert_eq!(load(&h, &root).unwrap(), kept);
        assert_eq!(kept.chapters[0].id, "c1");
        // A place that is not a map of the project, or that tries to leave its folder, is refused.
        assert_eq!(
            save(&h, &root, &story(vec![chapter("", "Uno", &["../Town"])])).unwrap_err().code,
            "story_place_unknown"
        );
        assert_eq!(load(&h, &root).unwrap(), kept);
        // A story that cannot be read is not a story without chapters: saving from that would write it away.
        fs::silence();
        let lost = load(&h, &root).unwrap_err();
        // Nor is a place that cannot be asked about one whose map is gone, for whoever is asked to show it.
        let gone = fs::whole(|| Ok(place_exists(&h, &root, "Town"))).unwrap_err();
        fs::cut_after(None);
        assert!(lost.code == "io" && lost.detail.contains("(os error 121)"), "{lost:?}");
        assert!(gone.code == "io" && gone.detail.contains("(os error 121)"), "{gone:?}");
        assert!(fs::whole(|| Ok(place_exists(&h, &root, "Town"))).unwrap());
        assert_eq!(load(&h, &root).unwrap(), kept);
        let _ = std::fs::remove_dir_all(dir);
    }
}
