//! What happens on each square of an image: tall grass, water, a ledge, a shelf one looks at…
//!
//! The engine knows a square by its behaviour (`MB_*`), and each one only works as its own maps have it: water stops
//! nobody and is one level down, a ledge is a wall one jumps. Here is that, under names of Forge's.

use crate::map;
use crate::project::Game;
use serde::Serialize;
use std::collections::HashMap;

/// How a square is painted (`block >> 10`): it stops the player, as the games write a wall.
pub(super) const STOPS: u16 = map::WALL;
/// The level of the water: the player goes down to it to surf.
pub(super) const WET: u16 = 1 << 2;

/// The game draws what is seen in the water right over the lowest of its three layers. So the lowest is only for water
/// and ice, and a square of land has its ground in the one in the middle, under the player and over the reflections.
///
/// `METATILE_LAYER_TYPE_NORMAL`: the first half of a square in the middle, the second one over the player.
pub(super) const NORMAL: u8 = 0;
/// `METATILE_LAYER_TYPE_COVERED`: the first half at the bottom, the second one in the middle.
pub(super) const COVERED: u8 = 1;
/// `METATILE_LAYER_TYPE_SPLIT`: the first half at the bottom, the second one over the player.
pub(super) const SPLIT: u8 = 2;

/// Whether the player can be on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// It is ground.
    Step,
    /// It is water: the player surfs there, or not at all.
    Wet,
    /// One is in front of it.
    Stop,
}

struct Known {
    id: &'static str,
    /// The heading it goes under when it is offered.
    group: &'static str,
    behaviour: &'static str,
    way: Way,
    /// The only game that does something with it.
    only: Option<Game>,
}

const fn known(id: &'static str, group: &'static str, behaviour: &'static str, way: Way) -> Known {
    Known { id, group, behaviour, way, only: None }
}

const fn of(game: Game, k: Known) -> Known {
    Known { only: Some(game), ..k }
}

/// In the order they are offered.
const ALL: [Known; 31] = [
    known("hierba_alta", "suelo", "MB_TALL_GRASS", Way::Step),
    of(Game::Emerald, known("hierba_muy_alta", "suelo", "MB_LONG_GRASS", Way::Step)),
    known("cueva", "suelo", "MB_CAVE", Way::Step),
    known("arena", "suelo", "MB_SAND", Way::Step),
    of(Game::Emerald, known("arena_honda", "suelo", "MB_DEEP_SAND", Way::Step)),
    known("charco", "suelo", "MB_PUDDLE", Way::Step),
    known("hielo", "suelo", "MB_ICE", Way::Step),
    known("agua", "agua", "MB_POND_WATER", Way::Wet),
    known("mar", "agua", "MB_OCEAN_WATER", Way::Wet),
    known("agua_baja", "agua", "MB_SHALLOW_WATER", Way::Step),
    known("cascada", "agua", "MB_WATERFALL", Way::Wet),
    known("aguas_termales", "agua", "MB_HOT_SPRINGS", Way::Step),
    known("salta_abajo", "salto", "MB_JUMP_SOUTH", Way::Stop),
    known("salta_izquierda", "salto", "MB_JUMP_WEST", Way::Stop),
    known("salta_derecha", "salto", "MB_JUMP_EAST", Way::Stop),
    known("escalera", "salida", "MB_NON_ANIMATED_DOOR", Way::Step),
    known("salida_abajo", "salida", "MB_SOUTH_ARROW_WARP", Way::Step),
    known("salida_arriba", "salida", "MB_NORTH_ARROW_WARP", Way::Step),
    known("salida_izquierda", "salida", "MB_WEST_ARROW_WARP", Way::Step),
    known("salida_derecha", "salida", "MB_EAST_ARROW_WARP", Way::Step),
    known("mostrador", "mirar", "MB_COUNTER", Way::Stop),
    known("pc", "mirar", "MB_PC", Way::Stop),
    known("tele", "mirar", "MB_TELEVISION", Way::Stop),
    known("estanteria", "mirar", "MB_BOOKSHELF", Way::Stop),
    known("mapa", "mirar", "MB_REGION_MAP", Way::Stop),
    known("papelera", "mirar", "MB_TRASH_CAN", Way::Stop),
    of(Game::Emerald, known("jarron", "mirar", "MB_VASE", Way::Stop)),
    of(Game::Emerald, known("estante_tienda", "mirar", "MB_SHOP_SHELF", Way::Stop)),
    of(Game::Firered, known("cocina", "mirar", "MB_KITCHEN", Way::Stop)),
    of(Game::Firered, known("comoda", "mirar", "MB_DRESSER", Way::Stop)),
    of(Game::Firered, known("cuadro", "mirar", "MB_PAINTING", Way::Stop)),
];

/// The one of a door, which is asked for apart.
pub(super) const DOOR: &str = "puerta";
const DOOR_BEHAVIOUR: &str = "MB_ANIMATED_DOOR";

/// What can be said of a square that nothing happens on: the engine has nothing for a bed, and a sign is what the map
/// says it is, not its drawing.
const NOTHING: [&str; 3] = ["", "cama", "cartel"];
const TALL_GRASS: [&str; 2] = ["hierba_alta", "hierba_muy_alta"];

/// The numbers the game knows its own cut grass, computers and sets of TV by (`src/fldeff_cut.c`, `src/field_specials.c`, `src/tv.c`):
/// a square of the person's with one of them would change into the game's.
pub(super) const TAKEN: [u16; 34] = [
    0x001, 0x002, 0x003, 0x004, 0x005, 0x00D, 0x00E, 0x015, 0x025, 0x062, 0x063, 0x1C6, 0x1C7, 0x1CE, 0x1CF, 0x206,
    0x207, 0x208, 0x20A, 0x212, 0x218, 0x259, 0x25A, 0x271, 0x279, 0x27A, 0x27B, 0x27E, 0x27F, 0x281, 0x282, 0x283,
    0x28A, 0x28F,
];

/// Whether a square that does this cannot have one of the numbers in [`TAKEN`].
pub(super) fn is_known_by_number(id: &str) -> bool {
    TALL_GRASS.contains(&id) || id == "pc" || id == "tele"
}

/// One of the things that can happen on a square, to offer it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Happens {
    pub id: &'static str,
    #[serde(rename = "grupo")]
    pub group: &'static str,
    /// How the player is on it unless they say otherwise: 0 it stops them, 1 they step on it.
    #[serde(rename = "paso")]
    pub walk: u8,
    /// There is no other way: a ledge that does not stop the player is no ledge.
    #[serde(rename = "fijo")]
    pub only: bool,
}

/// What can happen on a square in a game.
pub fn all(game: Game) -> Vec<Happens> {
    ALL.iter()
        .filter(|k| k.only.is_none_or(|g| g == game))
        .map(|k| Happens { id: k.id, group: k.group, walk: u8::from(k.way != Way::Stop), only: k.way == Way::Stop })
        .collect()
}

fn find(id: &str) -> Option<&'static Known> {
    ALL.iter().find(|k| k.id == id)
}

/// The name a thing is kept by, or nothing if Forge does not know it.
pub(super) fn named(id: &str) -> Option<&'static str> {
    if NOTHING.contains(&id) {
        return Some("");
    }
    match id {
        "huellas" => Some("arena"),
        // The game has one kind for all the stairs that lead somewhere: the drawing says which way they go.
        "escalera_arriba" | "escalera_abajo" => Some("escalera"),
        id => find(id).map(|k| k.id),
    }
}

/// Whether the player can be on it, for a square nothing was said of.
pub(super) fn walk(id: &str) -> Option<u8> {
    find(id).map(|k| u8::from(k.way != Way::Stop))
}

/// Whether the person's answer about stepping on it counts.
pub(super) fn stops(id: &str) -> bool {
    find(id).is_some_and(|k| k.way == Way::Stop)
}

pub(super) fn is_water(id: &str) -> bool {
    find(id).is_some_and(|k| k.way == Way::Wet)
}

/// The game draws whoever is by it upside down in it.
const SHINES: [&str; 3] = ["agua", "charco", "hielo"];
/// The same, by the names of the engine.
const SHINING: [&str; 6] =
    ["MB_POND_WATER", "MB_PUDDLE", "MB_UNUSED_SOOTOPOLIS_DEEP_WATER_2", "MB_ICE", "MB_SOOTOPOLIS_DEEP_WATER", UNDER];
/// Something that is over water where whoever is by it is seen: a boat, a leaf.
const UNDER: &str = "MB_REFLECTION_UNDER_BRIDGE";
/// The rest of the water of the engine.
const WATER: [&str; 15] = [
    "MB_INTERIOR_DEEP_WATER",
    "MB_DEEP_WATER",
    "MB_WATERFALL",
    "MB_OCEAN_WATER",
    "MB_SHALLOW_WATER",
    "MB_UNUSED_SOOTOPOLIS_DEEP_WATER",
    "MB_NO_SURFACING",
    "MB_HOT_SPRINGS",
    "MB_SEAWEED",
    "MB_SEAWEED_NO_SURFACING",
    "MB_FAST_WATER",
    "MB_EASTWARD_CURRENT",
    "MB_WESTWARD_CURRENT",
    "MB_NORTHWARD_CURRENT",
    "MB_SOUTHWARD_CURRENT",
];

pub(super) fn shines(id: &str) -> bool {
    SHINES.contains(&id)
}

/// Whether it is water or ice, whatever the player does there.
pub(super) fn is_low(id: &str) -> bool {
    shines(id) || find(id).is_some_and(|k| k.group == "agua")
}

/// The same of a square of the game's.
pub(super) fn is_low_there(told: &HashMap<String, u16>, does: u16) -> bool {
    low_names().any(|name| told.get(name) == Some(&does))
}

/// What the engine calls all of that.
pub(super) fn low_names() -> impl Iterator<Item = &'static str> {
    SHINING.into_iter().chain(WATER)
}

/// What the game does on a square with something over this other one, where nothing else happens.
pub(super) fn over(told: &HashMap<String, u16>, under: u16) -> u16 {
    let seen = SHINING.iter().any(|name| told.get(*name) == Some(&under));
    told.get(UNDER).copied().filter(|_| seen).unwrap_or(0)
}

/// How a square is painted (`block >> 10`) by how the player is on it and what happens there.
pub(super) fn bits(walk: u8, id: &str) -> u16 {
    match walk {
        0 => STOPS,
        _ if stops(id) => STOPS,
        _ if is_water(id) => WET,
        _ => map::GROUND,
    }
}

/// The number the engine gives to what happens on a square. An engine that does not have it does nothing there.
pub(super) fn behaviour(told: &HashMap<String, u16>, id: &str) -> u16 {
    let name = if id == DOOR { DOOR_BEHAVIOUR } else { find(id).map_or("MB_NORMAL", |k| k.behaviour) };
    // What the engines of the tests leave out is what it is in all of them.
    told.get(name).copied().unwrap_or(if id == DOOR { 0x69 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_is_painted_as_the_game_has_it() {
        assert_eq!((bits(1, "hierba_alta"), bits(1, "agua"), bits(0, "agua")), (3 << 2, 1 << 2, 1));
        // A ledge and a counter stop the player whatever is said.
        assert_eq!((bits(1, "salta_abajo"), bits(2, "mostrador")), (1, 1));
        assert_eq!((bits(0, ""), bits(1, ""), bits(2, "")), (1, 3 << 2, 3 << 2));
        assert_eq!((walk("hielo"), walk("pc"), walk("")), (Some(1), Some(0), None));
        assert_eq!((named("huellas"), named("cama"), named("volcán")), (Some("arena"), Some(""), None));
        assert_eq!(named("escalera_arriba"), Some("escalera"));
    }

    #[test]
    fn a_game_is_not_offered_what_only_the_other_has() {
        let ids = |game| all(game).into_iter().map(|h| h.id).collect::<Vec<_>>();
        let (emerald, red) = (ids(Game::Emerald), ids(Game::Firered));
        assert!(emerald.contains(&"jarron") && !red.contains(&"jarron"));
        assert!(red.contains(&"cocina") && !emerald.contains(&"cocina"));
        assert!([&emerald, &red].iter().all(|all| all.contains(&"hierba_alta") && all.contains(&"salta_abajo")));
    }

    /// With `FORGE_TEST_DECOMP`: every one of them is in the engine.
    #[test]
    fn the_engine_has_them_all() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let text = std::fs::read_to_string(format!("{root}/{}", super::super::BEHAVIOURS)).unwrap();
        let told = map::parse_behaviors(&text);
        for k in &ALL {
            assert!(told.contains_key(k.behaviour), "{}", k.behaviour);
            assert_eq!(is_low(k.id), is_low_there(&told, told[k.behaviour]), "{}", k.id);
        }
        for name in low_names() {
            assert!(told.contains_key(name), "{name}");
        }
        assert_eq!(over(&told, told["MB_POND_WATER"]), told[UNDER]);
        assert_eq!((over(&told, told["MB_OCEAN_WATER"]), over(&told, 0)), (0, 0));
        assert_eq!(behaviour(&told, DOOR), told["MB_ANIMATED_DOOR"]);
    }
}
