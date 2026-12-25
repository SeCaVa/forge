//! What has changed between two moments of a project, said with the things the person knows (places, people, Pokémon,
//! drawings…) and not with files.

use super::store::{Diff, Store};
use crate::error::Result;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A kind of thing that is different, and how many of them; 0 when it is not something that is counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Touched {
    /// A key under `copias.cosas.*`.
    pub kind: &'static str,
    pub count: usize,
}

/// The things of a kind that are different now, by name. For the kind `maps` the names are the folders of the maps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Thing {
    pub kind: &'static str,
    /// The folder of the map where they are.
    pub place: Option<String>,
    /// There are now and there were not then.
    pub new: Vec<String>,
    pub changed: Vec<String>,
    /// There were then and there are not now.
    pub gone: Vec<String>,
}

/// What each of Forge's own files is about, by its name without the ending. The ones it only keeps for itself are not
/// here: they change with some other.
const OWN: [(&str, &str); 30] = [
    ("base", "base"),
    ("clases", "classes"),
    ("dibujos", "drawings"),
    ("fondos", "drawings"),
    ("graficos", "tiles"),
    ("historia", "story"),
    ("juego", "start"),
    ("lugares_original", "places"),
    ("mapas", "people"),
    ("menus", "menus"),
    ("movimientos", "moves"),
    ("objetos", "items"),
    ("palabras", "words"),
    ("pelicula", "intro"),
    ("peliculas", "intro"),
    ("intro", "intro"),
    ("creditos", "intro"),
    ("pokemon", "mons"),
    ("pokemon_del_juego", "mons"),
    ("portada", "cover"),
    ("proyecto", "name"),
    ("reglas", "rules"),
    ("salvajes", "wild"),
    ("salvajes_original", "wild"),
    ("situaciones", "moments"),
    ("sonido", "sound"),
    ("sonidos", "sound"),
    ("musica", "sound"),
    ("orden_pokedex", "mons"),
    ("tiendas", "items"),
];

/// Where a file of the project belongs.
#[derive(Debug, PartialEq, Eq)]
enum About<'a> {
    /// One of Forge's own, about that kind of thing.
    Own(&'static str),
    /// Who is in a place, and what happens there.
    People(&'a str),
    /// The drawing of a map, or what it is like.
    Map(&'a str),
    /// A file of the engine, and what it could be about if nothing else says it.
    Engine(&'static str),
    /// Something Forge keeps for itself.
    Kept,
}

fn about(path: &str) -> About<'_> {
    if let Some(rest) = path.strip_prefix("forge/") {
        let stem = rest.split(['/', '.']).next().unwrap_or(rest);
        if let Some(map) = rest.strip_prefix("mapas/").and_then(|file| file.strip_suffix(".json")) {
            return About::People(map);
        }
        return OWN.iter().find(|(name, _)| *name == stem).map_or(About::Kept, |(_, kind)| About::Own(kind));
    }
    for maps in ["data/maps/", "data/layouts/"] {
        if let Some((map, _)) = path.strip_prefix(maps).and_then(|rest| rest.split_once('/')) {
            return About::Map(map);
        }
    }
    About::Engine(if path.starts_with("data/tilesets/") {
        "tiles"
    } else if path.starts_with("graphics/") {
        "drawings"
    } else if path.starts_with("sound/") {
        "sound"
    } else {
        "game"
    })
}

/// What has to be looked at inside to know what it is about: the file of a map also has the people that Forge puts in
/// it when the game is made, and with nothing else in it different the map is the same.
pub(super) struct Looks(HashMap<(String, String), bool>);

impl Looks {
    pub(super) fn of(s: &Store, diffs: &[Vec<Diff>]) -> Result<Looks> {
        /// With more than this it is no longer worth it: that many maps have changed.
        const MANY: usize = 300;
        let pairs: BTreeSet<(&str, &str)> = diffs.iter().flatten().filter_map(map_file).collect();
        if pairs.len() > MANY {
            return Ok(Looks(HashMap::new()));
        }
        let ids: Vec<&str> = pairs.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let contents = s.contents(&ids)?;
        let same = |i: usize| {
            let clean = |bytes: &[u8]| {
                let mut v: Value = serde_json::from_slice(bytes).ok()?;
                v["object_events"].as_array()?;
                // Forge puts people in the first list and, in the others, what is looked at or stepped on.
                for list in ["object_events", "coord_events", "bg_events"] {
                    if let Some(list) = v.get_mut(list).and_then(Value::as_array_mut) {
                        list.retain(|o| !crate::scene::is_forge(o));
                    }
                }
                Some(v)
            };
            let (a, b) = (clean(&contents[i * 2]), clean(&contents[i * 2 + 1]));
            a.is_some() && a == b
        };
        Ok(Looks(pairs.iter().enumerate().map(|(i, (a, b))| ((a.to_string(), b.to_string()), same(i))).collect()))
    }

    /// Whether a file of the engine only has different what Forge puts in it from its own.
    fn only_ours(&self, d: &Diff) -> bool {
        map_file(d).is_some_and(|(a, b)| self.0.get(&(a.to_string(), b.to_string())).copied().unwrap_or(false))
    }
}

/// What the file of a map held in each of the two, if it is one and is in both.
fn map_file(d: &Diff) -> Option<(&str, &str)> {
    (d.path.starts_with("data/maps/") && d.path.ends_with("/map.json")).then_some(())?;
    Some((d.from.as_ref()?.1.as_str(), d.to.as_ref()?.1.as_str()))
}

/// What is different, by kinds, the most telling first.
pub(super) fn touched(diff: &[&Diff], looks: &Looks) -> Vec<Touched> {
    let mut counted: BTreeMap<&'static str, BTreeSet<&str>> = BTreeMap::new();
    let mut guessed: BTreeSet<&'static str> = BTreeSet::new();
    for d in diff {
        match about(&d.path) {
            About::Own(kind) => drop(counted.entry(kind).or_default()),
            About::People(map) => drop(counted.entry("people").or_default().insert(map)),
            About::Map(_) if looks.only_ours(d) => {}
            About::Map(map) => drop(counted.entry("maps").or_default().insert(map)),
            About::Engine(kind) => drop(guessed.insert(kind)),
            About::Kept => {}
        }
    }
    // What the engine's files say is only heard when nothing of Forge's own does: it writes in them for everything.
    if counted.is_empty() {
        return guessed.into_iter().map(|kind| Touched { kind, count: 0 }).collect();
    }
    let mut all: Vec<Touched> = counted.into_iter().map(|(kind, names)| Touched { kind, count: names.len() }).collect();
    all.sort_by_key(|t| rank(t.kind));
    all
}

/// The order in which things are told.
fn rank(kind: &str) -> usize {
    const FIRST: [&str; 7] = ["maps", "people", "base", "story", "mons", "wild", "drawings"];
    FIRST.iter().position(|k| *k == kind).unwrap_or(FIRST.len())
}

/// Things with a name of their own inside a file of Forge's: what tells each one apart, with its name and all of it.
fn named(v: &Value, out: &mut BTreeMap<String, (String, Value)>) {
    match v {
        Value::Array(list) => list.iter().for_each(|one| match one.get("id").and_then(Value::as_str) {
            Some(id) if !id.is_empty() => {
                let name = one.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty());
                let name = name.map_or_else(|| said(id), str::to_string);
                out.insert(id.to_string(), (name, one.clone()));
            }
            _ => {}
        }),
        Value::Object(fields) => fields.values().for_each(|one| named(one, out)),
        _ => {}
    }
}

/// `abuela_rosa` → «Abuela rosa».
fn said(id: &str) -> String {
    let words = id.replace('_', " ");
    let mut letters = words.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What is different, thing by thing.
pub(super) fn things(s: &Store, diff: &[Diff]) -> Result<Vec<Thing>> {
    let all: Vec<&Diff> = diff.iter().collect();
    let looks = Looks::of(s, std::slice::from_ref(&diff.to_vec()))?;
    let mut out: Vec<Thing> = Vec::new();
    // The files of Forge's own that hold things with a name, before and now.
    let files: Vec<&Diff> = diff
        .iter()
        .filter(|d| d.path.ends_with(".json") && matches!(about(&d.path), About::Own(_) | About::People(_)))
        .collect();
    let ids: Vec<&str> = files.iter().flat_map(|d| [&d.from, &d.to]).flatten().map(|(_, id)| id.as_str()).collect();
    let mut contents = s.contents(&ids)?.into_iter();
    for d in files {
        let mut side = |there: bool| {
            let mut found = BTreeMap::new();
            let bytes = if there { contents.next().unwrap_or_default() } else { Vec::new() };
            named(&serde_json::from_slice(&bytes).unwrap_or(Value::Null), &mut found);
            found
        };
        let (was, is) = (side(d.from.is_some()), side(d.to.is_some()));
        let (kind, place) = match about(&d.path) {
            About::People(map) => ("people", Some(map.to_string())),
            About::Own(kind) => (kind, None),
            _ => continue,
        };
        let names = |list: Vec<&(String, Value)>| list.into_iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
        out.push(Thing {
            kind,
            place,
            new: names(is.iter().filter(|(id, _)| !was.contains_key(*id)).map(|(_, one)| one).collect()),
            changed: names(
                is.iter().filter(|(id, one)| was.get(*id).is_some_and(|w| w != *one)).map(|(_, one)| one).collect(),
            ),
            gone: names(was.iter().filter(|(id, _)| !is.contains_key(*id)).map(|(_, one)| one).collect()),
        });
    }
    let mut maps = Thing { kind: "maps", ..Default::default() };
    let mut seen = BTreeSet::new();
    for d in diff {
        let About::Map(map) = about(&d.path) else { continue };
        if looks.only_ours(d) || !seen.insert(map) {
            continue;
        }
        // The folder of a map comes and goes with its `map.json`.
        let file = diff.iter().find(|d| d.path == format!("data/maps/{map}/map.json"));
        let list = match file.map(|d| (d.from.is_some(), d.to.is_some())) {
            Some((false, true)) => &mut maps.new,
            Some((true, false)) => &mut maps.gone,
            _ => &mut maps.changed,
        };
        list.push(map.to_string());
    }
    if !seen.is_empty() {
        out.push(maps);
    }
    // And whatever is different and has no names to tell.
    for t in touched(&all, &looks) {
        if !out.iter().any(|thing| thing.kind == t.kind) {
            out.push(Thing { kind: t.kind, ..Default::default() });
        }
    }
    // Two files about the same thing are told once.
    let mut told: Vec<Thing> = Vec::new();
    for thing in out {
        match told.iter_mut().find(|t| t.kind == thing.kind && t.place == thing.place) {
            Some(t) => {
                t.new.extend(thing.new);
                t.changed.extend(thing.changed);
                t.gone.extend(thing.gone);
            }
            None => told.push(thing),
        }
    }
    told.sort_by(|a, b| (rank(a.kind), &a.place).cmp(&(rank(b.kind), &b.place)));
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(path: &str) -> Diff {
        let side = |id: &str| Some((0o100644, id.to_string()));
        Diff { path: path.into(), from: side("a"), to: side("b") }
    }

    fn told(paths: &[&str]) -> Vec<(&'static str, usize)> {
        let all: Vec<Diff> = paths.iter().map(|p| diff(p)).collect();
        let all: Vec<&Diff> = all.iter().collect();
        touched(&all, &Looks(HashMap::new())).into_iter().map(|t| (t.kind, t.count)).collect()
    }

    #[test]
    fn says_what_files_are_about() {
        assert_eq!(
            told(&[
                "src/new_game.c",
                "forge/pokemon.json",
                "forge/pokemon/1/front.png",
                "forge/mapas/Pueblo.json",
                "forge/mapas/Ruta.json",
                "forge/nombres.json",
                "data/layouts/Pueblo/map.bin",
                "data/maps/Pueblo/map.json",
                "graphics/pokemon/abra/front.png",
            ]),
            [("maps", 1), ("people", 2), ("mons", 0)]
        );
        // The engine's own files have a say only when nobody else has.
        assert_eq!(told(&["src/new_game.c", "graphics/x.png"]), [("drawings", 0), ("game", 0)]);
        assert_eq!(told(&["forge/nombres.json"]), []);
        assert_eq!(told(&["data/maps/map_groups.json"]), [("game", 0)]);
    }

    /// Whatever Forge writes in its folder is about something, or is only for itself.
    #[test]
    fn every_file_of_forge_has_its_words() {
        const KEPT: [&str; 10] = [
            "copias",
            "entrenadores",
            "espacio",
            "letreros",
            "mapas_pintados",
            "nombres",
            "original",
            "partidas_vigiladas",
            "pendiente",
            "pendiente_descartado",
        ];
        let mut left = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        let mut seen = BTreeSet::new();
        while let Some(at) = left.pop() {
            if at.is_dir() {
                left.extend(std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            let name = at.file_name().unwrap().to_str().unwrap();
            if !name.ends_with(".rs") || ["tests.rs", "proofs.rs"].contains(&name) {
                continue;
            }
            let text = std::fs::read_to_string(&at).unwrap();
            let text = text.split("#[cfg(test)]\nmod ").next().unwrap().split("#[cfg(test)]\npub").next().unwrap();
            for rest in text.split("\"forge/").skip(1) {
                let stem = rest.split(|c: char| !c.is_ascii_lowercase() && c != '_').next().unwrap();
                // The short name that Windows gives to a file is not another file.
                if !rest[stem.len()..].starts_with('~') {
                    seen.insert(stem.to_string());
                }
            }
        }
        seen.retain(|stem| !stem.is_empty() && stem != "fuera");
        assert!(seen.len() > 25, "{seen:?}");
        let untold = |stem: &&String| !KEPT.contains(&stem.as_str()) && !OWN.iter().any(|(name, _)| name == stem);
        assert_eq!(seen.iter().filter(untold).collect::<Vec<_>>(), Vec::<&String>::new());
    }

    #[test]
    fn finds_what_has_a_name() {
        let v = serde_json::json!({
            "npcs": [{ "id": "abuela_rosa", "x": 1 }, { "id": "b", "name": "Bruno" }],
            "autos": [{ "id": "c", "name": " " }],
            "more": { "list": [{ "id": "d", "name": "Dado" }, { "name": "nobody" }, 3] },
        });
        let mut found = BTreeMap::new();
        named(&v, &mut found);
        let names: Vec<&str> = found.values().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Abuela rosa", "Bruno", "C", "Dado"]);
    }
}
