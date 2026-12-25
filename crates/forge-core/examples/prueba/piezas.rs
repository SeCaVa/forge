//! Whole maps with the person's own images: two groups with nothing of the game's that share a part, so that one walks
//! from a map to the next, and one that goes with the game's basics. On them, all that can be said of an image: what
//! happens on its squares, that it moves, that it is a ground with edges, that it has a door; and the border of a map.
//!
//! It is done on maps of the game, that go back to what they were: Forge takes no map away.

use forge_core::host::Host;
use forge_core::owntiles::{self, New, Plan, Stroke, WholeMap};
use forge_core::project::{Game, Project};
use forge_core::{map, mapedit};
use serde_json::{json, Value};
use std::collections::BTreeSet;

type Res<T> = Result<T, String>;
type Colour = [u8; 3];

/// The maps it is done on: two that are next to nothing, and a road.
struct Places {
    town: &'static str,
    wood: &'static str,
    road: &'static str,
}

fn places(game: Game) -> Places {
    match game {
        Game::Emerald => Places { town: "PetalburgWoods", wood: "RusturfTunnel", road: "Route102" },
        Game::Firered => {
            Places { town: "MtEmber_SummitPath_2F_Frlg", wood: "DiglettsCave_B1F_Frlg", road: "Route1_Frlg" }
        }
    }
}

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// A square of the town map and what is there: `MB_*` of both games, and how the player is on it (`block >> 10`).
/// They are far enough from the ways out of the maps it is done on.
const THERE: [(&str, usize, usize, u16, u16); 10] = [
    ("la hierba alta", 8, 14, 0x02, 3 << 2),
    ("el agua", 12, 14, 0x10, 1 << 2),
    ("el bordillo", 16, 14, 0x3B, 1),
    ("el mostrador", 18, 14, 0x80, 1),
    ("la tele", 20, 14, 0x86, 1),
    ("el PC", 22, 14, 0x83, 1),
    ("la puerta de la casa", 11, 27, 0x69, 1),
    ("el tejado de la casa", 10, 23, 0, 1),
    ("la copa del árbol", 20, 20, 0, 3 << 2),
    ("el camino", 26, 22, 0, 3 << 2),
];

// ---------------------------------------------------------------- made-up images

/// A picture point by point, as the data URL the app sends.
fn image(w: usize, h: usize, at: impl Fn(usize, usize) -> Option<Colour>) -> String {
    let px: Vec<u8> = (0..w * h).flat_map(|i| at(i % w, i / w).map_or([0; 4], |[r, g, b]| [r, g, b, 255])).collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let done = enc.write_header().and_then(|mut w| w.write_image_data(&px));
    done.expect("un PNG en memoria");
    format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &out))
}

fn meadow(x: usize, y: usize) -> Option<Colour> {
    Some(if (x * 7 + y * 13) % 11 > 1 { [120, 200, 96] } else { [96, 176, 80] })
}

fn grass(x: usize, y: usize) -> Option<Colour> {
    Some(if (x + y / 4 * 3) % 5 == 0 { [40, 128, 64] } else { [88, 184, 88] })
}

/// Three poses side by side: the shine goes on.
fn water(x: usize, y: usize) -> Option<Colour> {
    let shine = y % 8 == 2 && (x % 16 + x / 16 * 5) % 16 < 6;
    Some(if shine { [176, 224, 248] } else { [72, 144, 232] })
}

fn tree(x: usize, y: usize) -> Option<Colour> {
    let far = (x as i32 - 16).pow(2) + (y as i32 - 16).pow(2);
    match (x, y) {
        _ if far < 200 => Some([56, 144, 72]),
        _ if far < 250 => Some([32, 96, 56]),
        (12..=19, 32..=46) => Some([120, 80, 48]),
        _ => None,
    }
}

/// Nine squares of sand with a dark line around, see-through out of it.
fn path(x: usize, y: usize) -> Option<Colour> {
    match x.min(y).min(47 - x).min(47 - y) {
        0 | 1 => None,
        2 => Some([136, 104, 64]),
        _ => Some(if (x * 5 + y * 3) % 7 == 0 { [184, 152, 96] } else { [200, 168, 112] }),
    }
}

/// Six squares by six and forty colours.
fn house(x: usize, y: usize) -> Option<Colour> {
    let of = |from: Colour, n: usize| Some(from.map(|c| c.saturating_sub(n as u8 * 8)));
    match (x, y) {
        (_, 0..=39) if x + y / 2 < 20 || 95 - x + y / 2 < 20 => None,
        (_, 0..=39) => of([232, 112, 104], (x / 3 + y) % 14),
        (13..=26 | 69..=82, 50..=63) => of([224, 248, 248], (x + y) % 8),
        (43..=54, 70..) => of([160, 104, 64], (x / 2 + y / 3) % 8),
        _ => of([248, 232, 200], (y - 40) / 8 + (x + y) % 4),
    }
}

fn plain(line: Colour, middle: Colour) -> impl Fn(usize, usize) -> Option<Colour> {
    move |x, y| Some(if x == 0 || y == 0 || x == 15 || y == 15 { line } else { middle })
}

fn news(all: Vec<Value>) -> Res<Vec<New>> {
    all.into_iter().map(|v| named("una imagen", serde_json::from_value(v))).collect()
}

/// What the groups share: the grounds and the ways out, which are seen from one map in the other.
fn shared() -> Res<Vec<New>> {
    news(vec![
        json!({"clave": "salida", "nombre": "Salida", "imagen": image(16, 16, plain([64, 56, 48], [32, 32, 40])),
               "hace": ["escalera"], "comun": true}),
        json!({"clave": "prado", "nombre": "Prado", "imagen": image(16, 16, meadow), "paso": [1], "comun": true}),
        json!({"clave": "agua", "nombre": "Agua", "imagen": image(48, 16, water), "hace": ["agua"],
               "posturas": 3, "fotogramas": 16, "comun": true}),
        json!({"clave": "camino", "nombre": "Camino", "imagen": image(48, 48, path), "paso": [1, 1, 1, 1, 1, 1, 1, 1, 1],
               "comun": true, "terreno": {"no": [0, 0], "n": [1, 0], "ne": [2, 0], "o": [0, 1], "c": [1, 1],
               "e": [2, 1], "so": [0, 2], "s": [1, 2], "se": [2, 2]}}),
    ])
}

/// What only one of them has.
fn of_the_town() -> Res<Vec<New>> {
    let one = |key: &str, does: &str, line: Colour, middle: Colour| json!({"clave": key, "nombre": key, "imagen": image(16, 16, plain(line, middle)), "hace": [does]});
    news(vec![
        json!({"clave": "hierba", "nombre": "Hierba alta", "imagen": image(16, 16, grass), "hace": ["hierba_alta"]}),
        one("bordillo", "salta_abajo", [96, 72, 48], [160, 128, 88]),
        one("mostrador", "mostrador", [80, 48, 40], [200, 144, 104]),
        one("tele", "tele", [48, 48, 64], [104, 184, 208]),
        one("pc", "pc", [64, 64, 80], [160, 208, 176]),
        json!({"clave": "arbol", "nombre": "Árbol", "imagen": image(32, 48, tree), "paso": [2, 2, 2, 2, 0, 0]}),
        json!({"clave": "casa", "nombre": "Casa", "imagen": image(96, 96, house), "puerta": 33}),
    ])
}

fn rock() -> Res<Vec<New>> {
    news(vec![
        json!({"clave": "roca", "nombre": "Roca", "imagen": image(16, 16, plain([72, 72, 88], [144, 144, 160]))}),
    ])
}

// ---------------------------------------------------------------- done and undone

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);
    let town = named("un grupo", owntiles::create_group(host, root, None, "Villa de prueba", true, None))?;
    let wood = named("otro grupo", owntiles::create_group(host, root, None, "Bosque de prueba", true, Some(&town)))?;
    for (group, all) in [(&town, shared()?), (&town, of_the_town()?), (&wood, rock()?)] {
        named("añadir imágenes", owntiles::add_all(host, root, &format!("@{group}"), &all))?;
    }

    // Each whole map in one order. What leads somewhere is where the ways out of the map are.
    let whole = |map: &str, group: &str, rest: Value| -> Res<()> {
        let was = named(map, map::render(host, root, map))?;
        let ways: Vec<Value> =
            named(map, mapedit::warps(host, root, map))?.iter().map(|w| json!(["salida", w.x, w.y])).collect();
        let mut plan = json!({"nombre": map, "ancho": was.width, "alto": was.height, "grupo": group, "como": map,
            "relleno": "prado"});
        for (key, value) in rest.as_object().into_iter().flatten() {
            plan[key] = value.clone();
        }
        let more = plan["piezas"].as_array().cloned().unwrap_or_default();
        plan["piezas"] = more.into_iter().chain(ways).collect();
        let plan: WholeMap = named("el mapa", serde_json::from_value(plan))?;
        let done = named(map, owntiles::place_map(host, root, &plan))?;
        if done.made || done.cells == 0 {
            return Err(format!("{map} no se ha pintado: {done:?}"));
        }
        Ok(())
    };
    let row = |key: &str, x: usize, n: usize| (x..x + n).map(|x| json!([key, x, 14])).collect::<Vec<_>>();
    let things: Vec<Value> = [row("hierba", 7, 4), row("agua", 11, 4), row("bordillo", 15, 3), row("mostrador", 18, 1)]
        .into_iter()
        .flatten()
        .chain([json!(["tele", 20, 14]), json!(["pc", 22, 14]), json!(["arbol", 20, 20]), json!(["casa", 8, 22])])
        .collect();
    let path = json!([{"terreno": "camino", "rects": [[24, 20, 6, 5], [28, 22, 6, 4]]}]);
    whole(pl.town, &town, json!({"terrenos": path, "piezas": things, "borde": {"pieza": "agua"}}))?;
    let path = json!([{"terreno": "camino", "rects": [[6, 6, 5, 3]]}]);
    whole(pl.wood, &wood, json!({"terrenos": path, "piezas": [["roca", 12, 12]]}))?;

    // One walks from one to the other: what is seen of it from here is in the part they share.
    named("unir", mapedit::connect(host, root, pl.town, "right", pl.wood, 0))?;
    let issues = named("comprobar los mapas", mapedit::check(host, root))?;
    if let Some(i) = issues.iter().find(|i| [pl.town, pl.wood].contains(&i.map.as_str())) {
        return Err(format!("un problema en los mapas propios: {i:?}"));
    }

    // And a road with the game's basics and one image over them.
    let group =
        named("un tercero", owntiles::create_group(host, root, Some(pl.road), "Camino de prueba", false, None))?;
    named(pl.road, owntiles::adopt(host, root, pl.road, Some(&group)))?;
    let tree: Vec<New> = of_the_town()?.into_iter().filter(|n| n.look.key.as_deref() == Some("arbol")).collect();
    let made = named("un árbol", owntiles::add_all(host, root, pl.road, &tree))?;
    let blocks = &made[0].piece.blocks;
    let strokes: Vec<Stroke> = blocks
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| Some(Stroke { x: 9 + i % 2, y: 8 + i / 2, block: u16::try_from(b).ok()?, under: None }))
        .collect();
    named("pintarlo", owntiles::paint(host, root, pl.road, &strokes))?;
    let plan: Plan = named("un plan", serde_json::from_value(json!({"piezas": [["arbol", 14, 8]]})))?;
    named("pintarlo de una vez", owntiles::paint_map(host, root, pl.road, &plan))?;
    Ok(())
}

/// Takes it all back.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);
    named("separar", mapedit::disconnect(host, root, pl.town, "right", None))?;
    for map in [pl.town, pl.wood, pl.road] {
        named(map, owntiles::give_back(host, root, map))?;
    }
    for group in named("los grupos", owntiles::groups(host, root, None))? {
        if group.title.is_some_and(|t| t.ends_with("de prueba")) {
            named("quitar un grupo", owntiles::remove_group(host, root, &group.id))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the game that came out

struct Compiled<'a> {
    rom: &'a [u8],
    symbols: &'a str,
}

impl Compiled<'_> {
    /// Where something is in the ROM. The linker says it as `0x08123456  name`, and `nm` as `08123456 T name`.
    fn at(&self, name: &str) -> Res<usize> {
        let place = |line: &str| {
            let mut words = line.split_whitespace();
            let first = words.next()?;
            let at = usize::from_str_radix(first.trim_start_matches("0x"), 16).ok()?;
            (words.last()? == name).then_some(at & 0x1FF_FFFF)
        };
        self.symbols.lines().find_map(place).ok_or_else(|| format!("no está en el juego: {name}"))
    }
    /// The set of the person's graphics of this kind that was made in this place, by the number Forge gave to it. The
    /// first one is not always the 1: the pictures of one that was taken away stay in the project, with its number.
    fn own(&self, kind: &str, nth: usize) -> Res<String> {
        let number = |line: &str| line.split_whitespace().last()?.strip_prefix(kind)?.parse::<usize>().ok();
        let all: BTreeSet<usize> = self.symbols.lines().filter_map(number).collect();
        let n = all.iter().nth(nth).ok_or_else(|| format!("no está en el juego: {kind}, el {}.º", nth + 1))?;
        Ok(format!("{kind}{n}"))
    }
    fn half(&self, at: usize) -> usize {
        self.rom.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }
    fn word(&self, at: usize) -> usize {
        self.half(at) | self.half(at + 2) << 16
    }
    /// What a word points to, as a place in the ROM.
    fn to(&self, at: usize) -> usize {
        self.word(at) & 0x1FF_FFFF
    }
}

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` or the `.sym` next to the ROM says it.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let red = rom.get(0xAC..0xAF) == Some(b"BPR");
    let pl = places(if red { Game::Firered } else { Game::Emerald });
    let game = Compiled { rom, symbols: simbolos };
    let basic = if red { 640 } else { 512 };
    let layout = |map: &str| game.at(&format!("{}_Layout", map.trim_end_matches("_Frlg")));

    let (town, wood) = (layout(pl.town)?, layout(pl.wood)?);
    let set = |n: usize, name: &str| Ok::<_, String>(game.to(town + n) == game.at(name)?);
    let common = game.own("gTileset_ForgeBase", 0)?;
    if !set(16, &common)? || !set(20, &game.own("gTileset_ForgeMio", 0)?)? {
        return Err(format!("{} no se pinta con el grupo propio", pl.town));
    }
    if game.to(wood + 16) != game.to(town + 16) || game.to(wood + 20) != game.at(&game.own("gTileset_ForgeMio", 1)?)? {
        return Err("los dos mapas unidos no tienen en común la parte que tenían que tener".into());
    }
    // What happens on each square and how the player is on it.
    let (width, blocks) = (game.word(town), game.to(town + 12));
    let behaviour = |block: usize| {
        let (id, set) = (block & 0x3FF, game.to(town + if block & 0x3FF < basic { 16 } else { 20 }));
        let (n, ways) = (if id < basic { id } else { id - basic }, game.to(set + 16));
        if red {
            game.word(ways + n * 4) & 0x1FF
        } else {
            game.half(ways + n * 2) & 0xFF
        }
    };
    for (what, x, y, does, way) in THERE {
        let block = game.half(blocks + (y * width + x) * 2);
        let found = (behaviour(block) as u16, (block >> 10) as u16);
        if found != (does, way) {
            return Err(format!("{what} ({x}, {y}) es {found:?} y tenía que ser {:?}", (does, way)));
        }
    }
    // The water goes around the map, and it moves: the set has a function of its own to do it.
    let around = game.half(game.to(town + 8));
    if behaviour(around) != 0x10 {
        return Err(format!("el borde no es de agua: {around:#06x}"));
    }
    if game.to(game.at(&common)? + 20) & !1 != game.at(&common.replace("gTileset", "InitTilesetAnim"))? & !1 {
        return Err("el agua no se mueve: el juego no sabe con qué función".into());
    }
    for (what, asks) in [("la tele", "ForgeOwnTv"), ("el PC", "ForgeOwnPc")] {
        game.at(asks).map_err(|e| format!("{what} cambiaría de dibujo: {e}"))?;
    }
    Ok(())
}
