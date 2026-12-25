//! What there is on a map to look at or to pick up: signs, objects on the ground, hidden objects and PCs.
//!
//! An object that is seen stands on the map like a person and goes away when it is taken. The rest is a tile that
//! answers when the player looks at it, which the engine keeps in a list of its own (`bg_events`). Whatever Forge
//! writes there carries [`MARK`], so that it can be told from the game's own and taken away again.

use super::{
    each_step, one, Auto, Cond, Does, Existing, Gen, Happens, MapScenes, Names, Npc, Pool, Step, Tile, BEATEN,
    LOCALID_PREFIX,
};
use crate::error::Result;
use crate::host::Host;
use crate::project::Game;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The key that says which of Forge's things something of a `map.json` is. The engine's tools do not look at it.
pub(super) const MARK: &str = "forge_cosa";
/// Tiles to look at one map can have, the game's own included: it counts them in a byte.
pub(super) const MAX_TILES: usize = 255;
/// How an object lies on the ground when nothing else is chosen.
pub const BALL: &str = "OBJ_EVENT_GFX_ITEM_BALL";

/// Something on a tile of a map.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Thing {
    /// Short name, unique among the things of the map: like a person's. Without one it is given one when it is
    /// put (see [`crate::things::put`]).
    #[serde(default)]
    pub id: String,
    pub x: i64,
    pub y: i64,
    /// What it is. Without this it is a tile that starts `scene` when it is looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Holds>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene: Vec<Step>,
    /// What was painted under it, to put back what there was when it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub painted: Option<Painted>,
}

/// The tile of the map a thing was drawn on, before and after.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Painted {
    pub was: u16,
    pub now: u16,
    /// The drawing the map shared with others of the game before this was painted, to go back to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holds {
    /// Something to read.
    Sign { text: String },
    /// An object, taken once and for all. With `hidden` nothing shows it is there but the game's own finder.
    Item {
        item: String,
        #[serde(default = "one")]
        amount: u32,
        #[serde(default)]
        hidden: bool,
        /// The drawing it is seen with; the game's ball when there is none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sprite: Option<String>,
    },
    /// The game's PC, whatever is drawn there.
    Pc,
}

impl Thing {
    /// It is seen standing on the map, like a person.
    pub(super) fn stands(&self) -> bool {
        matches!(self.does, Some(Holds::Item { hidden: false, .. }))
    }

    fn hides(&self) -> bool {
        matches!(self.does, Some(Holds::Item { hidden: true, .. }))
    }

    /// What the engine reads of it in the map's own file. `mark` is the flag of what is taken once.
    pub(super) fn event(&self, map: &str, mark: Option<&str>) -> Value {
        let script = label(map, &self.id);
        let mark = mark.unwrap_or("0");
        match &self.does {
            Some(Holds::Item { sprite, hidden: false, .. }) => json!({
                // People's names never begin with a digit: this one cannot be anybody's.
                "local_id": format!("{LOCALID_PREFIX}{}_0{}", map.to_uppercase(), self.id.to_uppercase()),
                "graphics_id": sprite.as_deref().unwrap_or(BALL),
                "x": self.x,
                "y": self.y,
                "elevation": 3,
                "movement_type": "MOVEMENT_TYPE_FACE_DOWN",
                "movement_range_x": 0,
                "movement_range_y": 0,
                "trainer_type": "TRAINER_TYPE_NONE",
                "trainer_sight_or_berry_tree_id": "0",
                "script": script,
                "flag": mark,
            }),
            Some(Holds::Item { item, amount, .. }) => json!({
                "type": "hidden_item",
                "x": self.x,
                "y": self.y,
                "elevation": 0,
                "item": item,
                "flag": mark,
                "quantity": (*amount).clamp(1, 99),
                "underfoot": false,
                MARK: self.id,
            }),
            _ => json!({
                "type": "sign",
                "x": self.x,
                "y": self.y,
                // At any height: whoever stands beside it can read it.
                "elevation": 0,
                "player_facing_dir": "BG_EVENT_PLAYER_FACING_ANY",
                "script": script,
                MARK: self.id,
            }),
        }
    }
}

/// The label of what happens when a thing is looked at. People and things are named apart.
pub fn label(map: &str, id: &str) -> String {
    format!("ForgeCosa_{map}_{id}")
}

/// Remembers that an object was taken.
pub(crate) fn taken_flag_name(map: &str, id: &str) -> String {
    format!("@cogido:{map}/{id}")
}

/// What a map's file has besides what Forge wrote in it.
pub(super) fn existing(map: &Value) -> Existing {
    let theirs = |key: &str| map[key].as_array().into_iter().flatten().filter(|o| !super::is_forge(o));
    Existing {
        objects: theirs("object_events").count(),
        tiles: theirs("bg_events").filter_map(|e| Some(Tile { x: e["x"].as_i64()?, y: e["y"].as_i64()? })).collect(),
    }
}

impl Gen<'_> {
    /// Checks where a thing is: on the map and with the tile for itself. `at` is its place in the map's list.
    pub(super) fn place(&mut self, at: usize, thing: &Thing, (w, h): (i64, i64), theirs: &[Tile]) {
        if !super::valid_id(&thing.id) {
            self.issue("", "thing_bad_id", thing.id.clone());
        }
        let (x, y) = (thing.x, thing.y);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            self.issue("", "thing_outside", format!("{x},{y}"));
        }
        let person = self.scenes.npcs.iter().find(|n| (n.x, n.y) == (x, y));
        let person = person.map(|n| n.name.clone().unwrap_or_else(|| n.id.clone()));
        if let Some(who) = person {
            self.issue("", "thing_on_person", who);
        }
        if self.scenes.things[..at].iter().any(|t| (t.x, t.y) == (x, y)) {
            self.issue("", "thing_same_tile", format!("{x},{y}"));
        }
        // The engine takes the first one of its list: the game's own would hide this one.
        if !thing.stands() && theirs.contains(&Tile { x, y }) {
            self.issue("", "thing_taken", format!("{x},{y}"));
        }
    }

    pub(super) fn run_thing(&mut self, thing: &Thing) {
        let head = format!("{}::\n", label(self.map, &thing.id));
        match &thing.does {
            Some(Holds::Sign { text }) => {
                self.code.push_str(&head);
                let t = self.text("text", text, None);
                self.line(format!("msgbox {t}, MSGBOX_SIGN"));
                self.line("end");
            }
            Some(Holds::Item { item, amount, hidden, sprite }) => {
                self.known("item", |d| &d.items, item, "item_unknown");
                if !(1..=99).contains(amount) {
                    self.issue("item", "amount_range", amount.to_string());
                }
                let name = taken_flag_name(self.map, &thing.id);
                let (pool, full) = match hidden {
                    true => (&self.cx.pool.hidden, "hidden_full"),
                    false => (&self.cx.pool.flags, "flags_full"),
                };
                self.seen = Names::assign(&mut self.names.flags, pool, &name);
                if self.seen.is_none() {
                    self.issue("", full, "");
                }
                // The game has its own way to find what is hidden: there is no scene to write.
                if *hidden {
                    return;
                }
                if let Some(sprite) = sprite {
                    self.known("sprite", |d| &d.sprites, sprite, "sprite_unknown");
                }
                self.code.push_str(&head);
                // The engine's own way for what lies on the ground: it says what it is, puts it in the bag and
                // takes it off the map for good, or says that it does not fit and leaves it there.
                self.line(format!("finditem {item}, {}", amount.clamp(&1, &99)));
                self.line("end");
            }
            Some(Holds::Pc) => {
                self.code.push_str(&head);
                self.line("goto EventScript_PC");
            }
            None => {
                if thing.scene.is_empty() {
                    self.issue("", "scene_empty", "");
                }
                self.code.push_str(&head);
                self.line("lockall");
                self.steps(&thing.scene, "");
                self.end_cleanup();
                self.line("releaseall");
                self.line("end");
            }
        }
        self.code.push('\n');
    }
}

/// The marks that remember what already happened, by their names: the ones of hidden objects, which need a flag of
/// their own kind, and the rest.
#[derive(Default)]
struct Marks {
    hidden: BTreeSet<String>,
    rest: BTreeSet<String>,
}

impl Marks {
    /// The ones everything Forge has put in the game needs.
    fn of(all: &BTreeMap<String, MapScenes>) -> Marks {
        let mut out = Marks::default();
        for (map, scenes) in all {
            for steps in scenes.scenes() {
                each_step(steps, &mut |step| {
                    if let Step::Show { npc } | Step::Hide { npc } = step {
                        out.rest.insert(super::hide_flag_name(map, npc));
                    }
                });
            }
            let marks = scenes.npcs.iter().filter_map(|n| person_mark(map, n));
            out.rest.extend(marks.chain(scenes.autos.iter().filter_map(|a| auto_mark(map, a))));
            for thing in &scenes.things {
                if thing.hides() || thing.stands() {
                    let list = if thing.hides() { &mut out.hidden } else { &mut out.rest };
                    list.insert(taken_flag_name(map, &thing.id));
                }
            }
        }
        out
    }

    /// Whether `name` is one of the kinds of mark this knows about.
    fn knows(name: &str) -> bool {
        ["@visto:", "@oculto:", "@dado:", "@cogido:"].iter().any(|kind| name.starts_with(kind))
    }
}

fn person_mark(map: &str, npc: &Npc) -> Option<String> {
    match npc.does.as_ref()? {
        Does::Item { .. } | Does::Pokemon { .. } => Some(super::given_flag_name(map, &npc.id)),
        Does::Battle { prize: Some(prize), .. } if prize.item.is_some() => Some(super::given_flag_name(map, &npc.id)),
        Does::Guard { .. } => Some(super::hide_flag_name(map, &npc.id)),
        _ => None,
    }
}

fn auto_mark(map: &str, auto: &Auto) -> Option<String> {
    auto.happens_once().then(|| super::seen_flag_name(map, &auto.id))
}

impl Names {
    /// Gives up the marks of whoever or whatever is not there any more. `past` are the trainers that have one.
    pub(super) fn forget(&mut self, all: &BTreeMap<String, MapScenes>, past: &BTreeSet<String>) {
        let marks = Marks::of(all);
        self.flags.retain(|name, _| match name.strip_prefix(BEATEN) {
            Some(key) => past.contains(key),
            None => !Marks::knows(name) || marks.rest.contains(name) || marks.hidden.contains(name),
        });
    }
}

/// How many marks are left for what is still to be put in the game: any of them, and the ones among them that can
/// remember a hidden object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Room {
    pub marks: usize,
    pub hidden: usize,
}

/// The [`Room`] there is once everything in `all` and the trainers of `past` have the marks they need.
pub fn room(
    host: &Host,
    root: &str,
    game: Game,
    all: &BTreeMap<String, MapScenes>,
    past: &BTreeSet<String>,
) -> Result<Room> {
    Ok(left(super::load_names(host, root)?, &Pool::load(host, root, game)?, all, past))
}

fn left(mut names: Names, pool: &Pool, all: &BTreeMap<String, MapScenes>, past: &BTreeSet<String>) -> Room {
    names.forget(all, past);
    let marks = Marks::of(all);
    for name in &marks.hidden {
        Names::assign(&mut names.flags, &pool.hidden, name);
    }
    // The ones the story sets and asks for by name, which have none until the game is made.
    let mut story = BTreeSet::new();
    for scenes in all.values() {
        for steps in scenes.scenes() {
            each_step(steps, &mut |step| {
                if let Step::SetFlag { flag, .. } | Step::If { cond: Cond::Flag { flag, .. }, .. } = step {
                    story.insert(flag.trim().to_string());
                }
            });
        }
        let people = scenes.npcs.iter().filter_map(|n| match &n.does {
            Some(Does::Guard { needs: Cond::Flag { flag, .. }, .. }) => Some(flag),
            _ => None,
        });
        let ways = scenes.autos.iter().filter_map(|a| match &a.does {
            Some(Happens::Stop { needs: Cond::Flag { flag, .. }, .. }) => Some(flag),
            _ => None,
        });
        story.extend(people.chain(ways).map(|flag| flag.trim().to_string()));
    }
    let beaten = past.iter().map(|key| format!("{BEATEN}{key}"));
    for name in marks.rest.into_iter().chain(story).chain(beaten).filter(|name| !name.is_empty()) {
        Names::assign(&mut names.flags, &pool.flags, &name);
    }
    let used: HashSet<&String> = names.flags.values().collect();
    let free = |list: &[String]| list.iter().filter(|flag| !used.contains(flag)).count();
    Room { marks: free(&pool.flags), hidden: free(&pool.hidden) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::tests::{made, problems};

    fn there(things: Value) -> BTreeMap<String, MapScenes> {
        let scenes = json!({ "things": things, "npcs": [
            { "id": "ana", "name": "Ana B.", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 3, "y": 4,
              "does": { "kind": "say", "texts": ["ab"] } }
        ] });
        BTreeMap::from([("Town".to_string(), serde_json::from_value(scenes).unwrap())])
    }

    #[test]
    fn each_thing_is_what_the_game_has_for_it() {
        let all = there(json!([
            { "id": "cartel", "x": 1, "y": 2, "does": { "kind": "sign", "text": "ab" } },
            { "id": "bola", "x": 5, "y": 6, "does": { "kind": "item", "item": "ITEM_POTION", "amount": 2 } },
            { "id": "tesoro", "x": 7, "y": 8, "does": { "kind": "item", "item": "ITEM_KEY", "hidden": true } },
            { "id": "pc", "x": 9, "y": 9, "does": { "kind": "pc" } },
            { "id": "tele", "x": 2, "y": 2, "scene": [{ "type": "say", "text": "ba" }, { "type": "end" }] },
        ]));
        let (g, names) = made(&all, 2, 1);
        assert_eq!(g.issues, vec![]);
        for script in [
            "ForgeCosa_Town_cartel::\n\tmsgbox ForgeCosa_Town_cartel_T1, MSGBOX_SIGN\n\tend\n",
            "ForgeCosa_Town_bola::\n\tfinditem ITEM_POTION, 2\n\tend\n",
            "ForgeCosa_Town_pc::\n\tgoto EventScript_PC\n",
            "ForgeCosa_Town_tele::\n\tlockall\n\tmsgbox ForgeCosa_Town_tele_T1, MSGBOX_DEFAULT\n\tclosemessage\n\treleaseall\n\tend\n",
        ] {
            assert!(g.script.contains(script), "{script}\n{}", g.script);
        }
        // The game finds what is hidden by itself.
        assert!(!g.script.contains("ForgeCosa_Town_tesoro"), "{}", g.script);

        // On the map: Ana and the ball, which goes away for good with its mark.
        let objects = &g.objects["Town"];
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[1]["local_id"], "LOCALID_FORGE_TOWN_0BOLA");
        assert_eq!((&objects[1]["graphics_id"], &objects[1]["flag"]), (&json!(BALL), &json!("FLAG_UNUSED_0x020")));
        assert_eq!(names.flags["@cogido:Town/bola"], "FLAG_UNUSED_0x020");
        // On its tiles: the rest. The hidden one has a mark of the kind the game can keep for it.
        let tiles = &g.tiles["Town"];
        assert_eq!(
            tiles.iter().map(|t| t["type"].as_str().unwrap()).collect::<Vec<_>>(),
            ["sign", "hidden_item", "sign", "sign"]
        );
        assert_eq!(
            (&tiles[1]["item"], &tiles[1]["flag"], &tiles[1]["quantity"]),
            (&json!("ITEM_KEY"), &json!("FLAG_UNUSED_0x210"), &json!(1))
        );
        assert_eq!(names.flags["@cogido:Town/tesoro"], "FLAG_UNUSED_0x210");
        assert!(objects.iter().chain(tiles).all(crate::scene::is_forge));
    }

    #[test]
    fn problems_of_things_say_which_one() {
        let of = |things: Value| {
            let (g, _) = made(&there(things), 9, 9);
            assert!(g.issues.iter().all(|i| i.npc.is_none() && i.auto.is_none() && i.stops), "{:?}", g.issues);
            g.issues.into_iter().map(|i| (i.code, i.thing.unwrap(), i.detail)).collect::<Vec<_>>()
        };
        let sign =
            |id: &str, x: i64, y: i64| json!({ "id": id, "x": x, "y": y, "does": { "kind": "sign", "text": "ab" } });
        let at = |code: &'static str, id: &str, detail: &str| (code, id.to_string(), detail.to_string());
        assert_eq!(of(json!([sign("a", 20, 0)])), [at("thing_outside", "a", "20,0")]);
        assert_eq!(of(json!([sign("a", 3, 4)])), [at("thing_on_person", "a", "Ana B.")]);
        assert_eq!(of(json!([sign("a", 1, 1), sign("b", 1, 1)])), [at("thing_same_tile", "b", "1,1")]);
        assert_eq!(of(json!([sign("a", 1, 1), sign("a", 2, 1)])), [at("thing_duplicate", "a", "a")]);
        assert_eq!(of(json!([sign("1A", 1, 1)])), [at("thing_bad_id", "1A", "1A")]);
        assert_eq!(of(json!([{ "id": "a", "x": 1, "y": 1 }])), [at("scene_empty", "a", "")]);
        assert_eq!(
            of(json!([{ "id": "a", "x": 1, "y": 1, "does":
                { "kind": "item", "item": "ITEM_NOPE", "amount": 0, "sprite": "OBJ_EVENT_GFX_NOPE" } }])),
            [
                at("item_unknown", "a", "ITEM_NOPE"),
                at("amount_range", "a", "0"),
                at("sprite_unknown", "a", "OBJ_EVENT_GFX_NOPE")
            ]
        );
        // Nobody is being spoken to when a tile is looked at.
        let look =
            json!([{ "id": "a", "x": 1, "y": 1, "scene": [{ "type": "emote", "who": "self", "emote": "heart" }] }]);
        assert_eq!(of(look), [at("auto_no_self", "a", "")]);
    }

    #[test]
    fn the_games_own_sign_on_the_tile_would_be_read_instead() {
        let sign = json!([{ "id": "a", "x": 1, "y": 1, "does": { "kind": "sign", "text": "ab" } }]);
        let map = json!({ "object_events": [{ "x": 1, "y": 1 }, { "local_id": "LOCALID_FORGE_TOWN_ANA", "x": 2, "y": 2 }],
            "bg_events": [{ "type": "sign", "x": 1, "y": 1 }, { "type": "sign", "x": 5, "y": 5, "forge_cosa": "b" }] });
        let theirs = existing(&map);
        assert_eq!((theirs.objects, theirs.tiles.as_slice()), (1, &[Tile { x: 1, y: 1 }][..]));
        let (g, _) = crate::scene::tests::made_on(&there(sign), 0, 0, theirs);
        assert_eq!(problems(&g), [("thing_taken", None)]);
    }

    #[test]
    fn marks_run_out_and_are_free_again_when_nobody_needs_them() {
        let item = |id: &str, x: i64, hidden: bool| json!({ "id": id, "x": x, "y": 1, "does": { "kind": "item", "item": "ITEM_POTION", "hidden": hidden } });
        let all = there(json!([item("a", 1, false), item("b", 2, false), item("c", 3, true), item("d", 4, true)]));
        let codes = |g: &crate::scene::Generated| {
            g.issues.iter().map(|i| (i.code, i.thing.clone().unwrap())).collect::<Vec<_>>()
        };
        // One of each kind. The ones for hidden objects do for anything, so the second ball takes it first.
        let (g, _) = made(&all, 1, 1);
        assert_eq!(codes(&g), [("hidden_full", "c".to_string()), ("hidden_full", "d".to_string())]);
        assert_eq!(made(&all, 2, 2).0.issues, vec![]);

        // What was taken away gives its mark up; what stays keeps the one it had.
        let (_, mut names) = made(&all, 2, 2);
        let of = |names: &Names, id: &str| names.flags.get(&format!("@cogido:Town/{id}")).cloned();
        let (b, d) = (of(&names, "b"), of(&names, "d"));
        names.flags.insert("algo de la historia".into(), "FLAG_X".into());
        names.flags.insert("@dado:Town/leo".into(), "FLAG_Y".into());
        names.forget(&there(json!([item("b", 2, false), item("d", 4, true)])), &BTreeSet::new());
        assert_eq!((of(&names, "b"), of(&names, "d"), of(&names, "a"), of(&names, "c")), (b, d, None, None));
        assert!(names.flags.contains_key("algo de la historia") && !names.flags.contains_key("@dado:Town/leo"));
    }

    #[test]
    fn a_scene_keeps_the_marks_it_had_the_time_before() {
        // Every kind of mark: if one were not known to be needed it would change at every build, and the saved
        // games with it.
        let mut leader = crate::scene::tests::challenger(0);
        leader["prize"] = json!({ "item": "ITEM_POTION", "words": "ab" });
        let person = |id: &str, x: i64, does: Value| json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": x, "y": 9, "does": does });
        let say = json!({ "kind": "say", "texts": ["ab"] });
        let item = json!({ "kind": "item", "item": "ITEM_POTION", "before": "ab", "after": "ab" });
        let mon = json!({ "kind": "pokemon", "species": "SPECIES_TREECKO", "level": 5, "before": "ab", "after": "ab" });
        let guard = json!({ "kind": "guard", "needs": { "type": "flag", "flag": "b", "set": true }, "before": "ab", "after": "ab" });
        let scenes = json!({
            "npcs": [person("lider", 1, leader), person("da", 2, item), person("cria", 3, mon), person("guardia", 4, guard),
                     person("otro", 5, say)],
            "autos": [{ "id": "llega", "when": { "kind": "arrive" }, "scene": [
                { "type": "if", "cond": { "type": "flag", "flag": "a", "set": true }, "then": [{ "type": "hide", "npc": "otro" }] } ] }],
            "things": [{ "id": "bola", "x": 1, "y": 1, "does": { "kind": "item", "item": "ITEM_POTION" } },
                       { "id": "tesoro", "x": 2, "y": 1, "does": { "kind": "item", "item": "ITEM_POTION", "hidden": true } }]
        });
        let all = BTreeMap::from([("Town".to_string(), serde_json::from_value::<MapScenes>(scenes).unwrap())]);
        let (g, names) = made(&all, 20, 3);
        assert_eq!(g.issues, vec![]);
        assert_eq!(names.flags.len(), 10, "{names:?}");
        let mut again = names.clone();
        again.forget(&all, &BTreeSet::new());
        assert_eq!(again, names);

        // What is left counts all of them, whether the game was made already or not.
        let pool = crate::scene::tests::pool(20, 3);
        let room = Room { marks: 13, hidden: 2 };
        assert_eq!(left(names, &pool, &all, &BTreeSet::new()), room);
        assert_eq!(left(Names::default(), &pool, &all, &BTreeSet::new()), room);
        let past = BTreeSet::from(["Town/lider".to_string()]);
        assert_eq!(left(Names::default(), &pool, &all, &past), Room { marks: 12, hidden: 2 });
    }
}
