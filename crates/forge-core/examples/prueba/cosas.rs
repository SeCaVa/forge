//! Shops, badges, people who do not let anybody through, signs, things on the ground and hidden, a PC and the place
//! where whoever loses wakes up: all of them in a town and a house of the game's own.

use forge_core::host::Host;
use forge_core::project::{Game, Project};
use forge_core::scene::{self, MapScenes};
use forge_core::things::{self, Drawing};
use forge_core::{gamedata, map, story, trainers};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;

/// With nothing but plain letters: they are looked for in the game letter by letter.
const SIGN: &str = "Cartel forjado aparte.";
const LOOKED: &str = "Estante forjado aparte.";
const GOT: &str = "Medalla forjada aparte.";
const FAINT: &str = "Despiertas donde te curen.";

/// What the shop sells: from the beginning, with one badge and with three.
const GOODS: [(&str, u32); 5] =
    [("ITEM_POKE_BALL", 0), ("ITEM_SUPER_POTION", 1), ("ITEM_POTION", 0), ("ITEM_ULTRA_BALL", 3), ("ITEM_ANTIDOTE", 0)];
/// How many of the hidden thing there are.
const HIDDEN: u32 = 3;

struct Places {
    town: &'static str,
    house: &'static str,
}

fn places(game: Game) -> Places {
    match game {
        Game::Emerald => Places { town: "LittlerootTown", house: "LittlerootTown_BrendansHouse_1F" },
        Game::Firered => Places { town: "PalletTown_Frlg", house: "PalletTown_PlayersHouse_1F_Frlg" },
    }
}

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// Tiles of floor with nothing on them, every other one, so that nobody is in the way of anybody.
fn free(host: &Host, root: &str, name: &str, wanted: usize) -> Res<Vec<(i64, i64)>> {
    let v = named(name, map::render(host, root, name))?;
    let (w, h) = (v.width as i64, v.height as i64);
    let floor = |x: i64, y: i64| {
        let i = (y * w + x) as usize;
        v.walk[i] >> 4 == 0 && v.door.get(i).copied().unwrap_or(0) == 0 && v.events.iter().all(|e| (e.x, e.y) != (x, y))
    };
    let tiles: Vec<(i64, i64)> = (1..h - 1)
        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| (x + y) % 2 == 0 && floor(x, y))
        .take(wanted)
        .collect();
    if tiles.len() < wanted {
        return Err(format!("{name} solo tiene {} casillas libres", tiles.len()));
    }
    Ok(tiles)
}

/// The first of what there is that is one of `wanted`.
fn pick(all: &[gamedata::Choice], wanted: &str) -> Res<String> {
    let there = all.iter().any(|c| c.id == wanted).then(|| wanted.to_string());
    there.ok_or_else(|| format!("el proyecto no tiene {wanted}"))
}

/// A sign, an object… on its tile, with the function the app calls. Gives the name it is left with.
fn put(host: &Host, root: &str, map: &str, (x, y): (i64, i64), rest: Value, drawing: Drawing) -> Res<String> {
    let mut thing = json!({ "id": "", "x": x, "y": y });
    thing.as_object_mut().unwrap().extend(rest.as_object().cloned().unwrap_or_default());
    let thing = named("una cosa del mapa", serde_json::from_value(thing))?;
    Ok(named("poner una cosa", things::put(host, root, map, &thing, drawing))?.id)
}

fn blocks(host: &Host, root: &str, map: &str) -> Res<Vec<u16>> {
    Ok(named(map, map::render(host, root, map))?.blocks)
}

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);
    let data = named("datos del juego", gamedata::load(host, root))?;
    let kit = named("entrenadores", trainers::kit(host, root, project.manifest.game))?;
    let pic = kit.pics.iter().find(|p| !p.other_game && p.class.is_some()).ok_or("sin imágenes de entrenador")?;
    let (sprite, species) = (pick(&data.sprites, "OBJ_EVENT_GFX_BOY_1")?, pick(&data.species, "SPECIES_RATTATA")?);
    let machine = data.items.iter().find(|c| c.id.starts_with("ITEM_TM")).ok_or("sin MT")?.id.clone();
    let badges = named("medallas", things::badges(host, root))?;
    if badges.len() != 8 || badges.iter().any(|b| !b.picture.starts_with("data:image/png")) {
        return Err(format!("las medallas del juego no son ocho con su dibujo: {}", badges.len()));
    }
    let prices = named("precios", things::prices(host, root))?;
    if GOODS.iter().any(|(id, _)| prices.get(*id).copied().unwrap_or(0) == 0) {
        return Err("algo de lo que se vende no tiene precio".into());
    }

    // The people: a shop that grows, the one who gives the first badge, two who are in the way and one who heals.
    let at = free(host, root, pl.town, 9)?;
    let goods: Vec<Value> = GOODS.iter().map(|(item, from)| json!({ "item": item, "from": from })).collect();
    let person = |n: usize, id: &str, does: Value| json!({ "id": id, "name": id, "sprite": sprite, "x": at[n].0, "y": at[n].1, "does": does });
    let people = json!([
        person(
            0,
            "tendera",
            json!({ "kind": "shop", "goods": goods, "before": "¿Qué te pongo?", "after": "¡Vuelve pronto!" })
        ),
        person(
            1,
            "lider",
            json!({ "kind": "battle", "sight": 0,
            "fighter": { "name": "Forjada", "pic": pic.id, "class": pic.class, "team": [ { "species": species, "level": 9 } ] },
            "intro": "Aquí mando yo.", "defeat": "¡Vaya!", "after": "Sigue así.",
            "prize": { "badge": 1, "got": GOT, "item": machine, "words": "Te lo has ganado." } })
        ),
        person(
            2,
            "guardia",
            json!({ "kind": "guard", "needs": { "type": "badge", "badge": 1 },
            "before": "Sin la medalla no se pasa.", "after": "Pasa, pasa." })
        ),
        person(
            3,
            "sediento",
            json!({ "kind": "guard", "needs": { "type": "has_item", "item": "ITEM_POTION", "amount": 2 },
            "take": true, "before": "Tengo sed.", "after": "¡Gracias!" })
        ),
        person(4, "enfermera", json!({ "kind": "heal", "home": true, "before": FAINT, "after": "Listo." })),
    ]);
    // And two tiles that do not let anybody through: one asks for badges, the other for money.
    let stop = |n: usize, id: &str, needs: Value| {
        json!({ "id": id, "name": id, "once": false, "when": { "kind": "tiles", "tiles": [ { "x": at[n].0, "y": at[n].1 } ] },
            "does": { "kind": "stop", "needs": needs, "text": "Mejor no pasar todavía." } })
    };
    let autos = json!([
        stop(5, "peaje", json!({ "type": "money", "amount": 500 })),
        stop(6, "ocho", json!({ "type": "badges", "count": 8 })),
    ]);
    let mut scenes = named("escenas", scene::load_map(host, root, pl.town))?;
    scenes.npcs = named("la gente", serde_json::from_value(people))?;
    scenes.autos = named("las casillas", serde_json::from_value(autos))?;
    named("guardar la gente", scene::save_map(host, root, pl.town, &scenes))?;

    // A sign with the drawing of the map, that is painted, moved and changed: the map keeps only the last one.
    let came = blocks(host, root, pl.town)?;
    let looks = named("dibujos de cartel", things::looks(host, root, pl.town))?;
    let block = looks.signs.first().ok_or_else(|| format!("{} no tiene cartel que copiar", pl.town))?.block;
    let says = |text: &str| json!({ "does": { "kind": "sign", "text": text } });
    let sign = put(host, root, pl.town, at[7], says("Antes."), Drawing::Paint { block })?;
    let mut moved = says(SIGN);
    moved["id"] = json!(sign);
    if put(host, root, pl.town, at[8], moved, Drawing::Keep)? != sign {
        return Err("mover un cartel hace otro".into());
    }
    let changed = came.iter().zip(&blocks(host, root, pl.town)?).filter(|(a, b)| a != b).count();
    if changed != 1 {
        return Err(format!("un cartel movido cambia {changed} casillas del mapa, y tenía que ser 1"));
    }
    let item = |item: &str, amount: u32, hidden: bool| json!({ "does": { "kind": "item", "item": item, "amount": amount, "hidden": hidden } });
    put(host, root, pl.town, at[7], item(&machine, 1, false), Drawing::Keep)?;

    // In the house: something hidden, a PC and something to look at made with every block of these.
    let at = free(host, root, pl.house, 3)?;
    put(host, root, pl.house, at[0], item("ITEM_POTION", HIDDEN, true), Drawing::Keep)?;
    put(host, root, pl.house, at[1], json!({ "does": { "kind": "pc" } }), Drawing::Bare)?;
    let steps = json!({ "scene": [
        { "type": "say", "text": LOOKED },
        { "type": "if", "cond": { "type": "badge", "badge": 1 }, "then": [ { "type": "give_badge", "badge": 2, "text": GOT } ] },
        { "type": "if", "cond": { "type": "badges", "count": 2 }, "then": [ { "type": "money", "op": "give", "amount": 777 } ] },
        { "type": "if", "cond": { "type": "has_item", "item": "ITEM_POTION", "amount": 1 },
          "then": [ { "type": "take_item", "item": "ITEM_POTION", "amount": 1 } ] },
        { "type": "if", "cond": { "type": "money", "amount": 333 }, "then": [ { "type": "money", "op": "take", "amount": 333 } ] },
        { "type": "set_home" },
        { "type": "shop", "goods": [ { "item": "ITEM_POTION" } ] }
    ] });
    put(host, root, pl.house, at[2], steps, Drawing::Bare)?;

    // The story tells them all in their places, and nothing is wrong with them.
    let view = named("historia", story::view(host, root))?;
    let told = |map: &str| {
        let count = |n: Option<usize>| n.unwrap_or(0);
        [
            count(view.people.get(map).map(Vec::len)),
            count(view.autos.get(map).map(Vec::len)),
            count(view.things.get(map).map(Vec::len)),
        ]
    };
    if (told(pl.town), told(pl.house)) != ([5, 2, 2], [0, 0, 3]) {
        return Err(format!("la historia cuenta {:?} y {:?}", told(pl.town), told(pl.house)));
    }
    let issues = named("comprobar escenas", scene::check(host, root, &data))?;
    if !issues.is_empty() {
        return Err(format!("hay algo mal en lo que se ha puesto: {issues:?}"));
    }
    Ok(())
}

/// Everything out, one thing at a time: the maps are left with the drawing they had.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);
    for map in [pl.town, pl.house] {
        for thing in named("cosas del mapa", scene::load_map(host, root, map))?.things {
            named("quitar una cosa", things::remove(host, root, map, &thing.id))?;
        }
        named("quitar a la gente", scene::save_map(host, root, map, &MapScenes::default()))?;
    }
    let view = named("historia", story::view(host, root))?;
    // Only what is in these two maps: other parts have their people in other ones.
    let told = |map: &str| {
        view.people.get(map).is_some_and(|all| !all.is_empty())
            || view.autos.contains_key(map)
            || view.things.contains_key(map)
    };
    if told(pl.town) || told(pl.house) {
        return Err("la historia sigue contando lo que se ha quitado".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- inside the game

/// A text of plain letters as the game keeps it, without the space where a line may be cut.
fn letters(text: &str) -> Vec<Vec<u8>> {
    let one = |c: char| match c {
        'A'..='Z' => 0xBB + (c as u8 - b'A'),
        'a'..='z' => 0xD5 + (c as u8 - b'a'),
        _ => 0xAD,
    };
    text.split(' ').map(|word| word.chars().map(one).collect()).collect()
}

/// The orders of the engine's scenes that are looked for (`include/constants/script_commands.h`).
const CALL_STD: u8 = 0x09;
const LOAD_WORD: u8 = 0x0F;
const CALL_NATIVE: u8 = 0x23;
const SET_FLAG: u8 = 0x29;
const CHECK_FLAG: u8 = 0x2B;
const FANFARE: u8 = 0x31;
const CHECK_ITEM: u8 = 0x47;
const REMOVE_ITEM: u8 = 0x45;
const ADD_MONEY: u8 = 0x90;
const REMOVE_MONEY: u8 = 0x91;
const CHECK_MONEY: u8 = 0x92;
const MART: u8 = 0x86;
/// What `include/constants/event_bg.h` calls something hidden, and the engine's own way of finding (`Std_FindItem`).
const BG_HIDDEN: u8 = 7;
const FIND_ITEM: u8 = 1;

/// The compiled game with the names of what is in it.
struct Built<'a> {
    rom: &'a [u8],
    /// Where each thing Forge names is, in order.
    names: Vec<(usize, &'a str)>,
    symbols: &'a str,
}

impl<'a> Built<'a> {
    fn new(rom: &'a [u8], symbols: &'a str) -> Self {
        let mut names: Vec<(usize, &str)> =
            symbols.lines().filter_map(line_of).filter(|(_, name)| name.starts_with("Forge")).collect();
        names.sort();
        Built { rom, names, symbols }
    }

    fn address(&self, name: &str) -> Res<usize> {
        let found = self.symbols.lines().filter_map(line_of).find(|(_, n)| *n == name);
        found.map(|f| f.0).ok_or_else(|| format!("no está en el juego: {name}"))
    }

    fn half(&self, at: usize) -> usize {
        self.rom.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }

    fn word(&self, at: usize) -> usize {
        self.half(at) | self.half(at + 2) << 16
    }

    /// The bytes of a scene: from its name to the next one of Forge's.
    fn scene(&self, name: &str) -> Res<&'a [u8]> {
        let at = self.address(name)?;
        let next = self.names.iter().map(|n| n.0).find(|&n| n > at).unwrap_or(at + 0x400);
        self.rom.get(at..next.min(at + 0x800)).ok_or_else(|| format!("{name} está fuera del juego"))
    }

    /// Whether the text that starts at `at` is `text`, wherever its lines are cut.
    fn says(&self, at: usize, text: &str) -> bool {
        let mut at = at.wrapping_sub(ROM);
        letters(text).iter().all(|word| {
            let there = self.rom.get(at..at + word.len()) == Some(word);
            at += word.len() + 1;
            there
        })
    }
}

const ROM: usize = 0x0800_0000;

/// A line of the linker's list (`.map`), or of `nm` or `objdump -t`: where something is and its name.
fn line_of(line: &str) -> Option<(usize, &str)> {
    let mut words = line.split_whitespace();
    let at = usize::from_str_radix(words.next()?.trim_start_matches("0x"), 16).ok()?;
    let name = words.last()?;
    (ROM..ROM + 0x0200_0000).contains(&at).then(|| (at - ROM, name))
}

fn has(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

/// An order followed by a number of four bytes.
fn order(code: u8, n: usize) -> Vec<u8> {
    let mut out = vec![code];
    out.extend((n as u32).to_le_bytes());
    out
}

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` or the `.sym` next to the ROM says it.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let pl = places(if rom.get(0xAC..0xAF) == Some(b"BPR") { Game::Firered } else { Game::Emerald });
    let g = Built::new(rom, simbolos);
    let check = |ok: bool, what: &str| if ok { Ok(()) } else { Err(format!("no está en el juego: {what}")) };
    let person = |id: &str| g.scene(&scene::script_label(pl.town, id));

    // The shop: a list for each time it grows, one after another, and each one of the ones before has fewer things.
    let shop = person("tendera")?;
    let lists: Vec<Vec<usize>> = (0..shop.len().saturating_sub(4))
        .filter(|&i| shop[i] == MART)
        .map(|i| u32::from_le_bytes([shop[i + 1], shop[i + 2], shop[i + 3], shop[i + 4]]) as usize)
        .filter(|at| (ROM..ROM + rom.len()).contains(at) && at % 2 == 0)
        .map(|at| (0..).map(|n| g.half(at - ROM + n * 2)).take_while(|&id| id != 0).take(50).collect())
        .collect();
    let mut sizes: Vec<usize> = lists.iter().map(Vec::len).collect();
    sizes.sort();
    check(sizes == [3, 4, 5], &format!("las tres listas de la tienda (hay de {sizes:?})"))?;
    let all = lists.iter().find(|l| l.len() == GOODS.len()).ok_or("sin la lista entera")?;
    for list in &lists {
        let theirs: Vec<usize> = all.iter().filter(|id| list.contains(id)).copied().collect();
        check(theirs == *list, "la tienda en su orden")?;
    }

    // The badge: whoever gives it puts the very mark the other one looks at, with the game's music for it.
    let (leader, guard) = (person("lider")?, person("guardia")?);
    let marks = |code: u8, bytes: &[u8]| -> Vec<[u8; 2]> {
        bytes.windows(3).filter(|w| w[0] == code).map(|w| [w[1], w[2]]).collect()
    };
    let given = marks(SET_FLAG, leader);
    let badge = marks(CHECK_FLAG, guard).into_iter().find(|m| given.contains(m));
    let badge = badge.ok_or("no está en el juego: la medalla que pide el guardia no es la que da el líder")?;
    check(leader.contains(&FANFARE), "la música de la medalla")?;
    let second = [SET_FLAG, badge[0] + 1, badge[1]];

    // The one who drinks takes two, and the tile that costs money asks for it.
    let thirsty = person("sediento")?;
    let potion = all[2] as u16;
    let two = |code: u8| [&[code][..], &potion.to_le_bytes(), &2u16.to_le_bytes()].concat();
    check(has(thirsty, &two(CHECK_ITEM)) && has(thirsty, &two(REMOVE_ITEM)), "quien pide dos pociones")?;
    let toll = g.scene(&scene::auto_label(pl.town, "peaje"))?;
    check(has(toll, &order(CHECK_MONEY, 500)), "la casilla que pide dinero")?;
    check(has(g.scene(&scene::auto_label(pl.town, "ocho"))?, &[8, 0]), "la casilla que pide ocho medallas")?;

    // Where whoever loses wakes up: Forge's own piece of code, called by the one who heals.
    let native = g.address("ForgeAquiVuelves")? | 1;
    let calls = |bytes: &[u8]| {
        bytes.windows(5).any(|w| {
            w[0] == CALL_NATIVE && u32::from_le_bytes([w[1], w[2], w[3], w[4]]) as usize & 0x1FF_FFFF == native
        })
    };
    check(calls(person("enfermera")?), "quien cura hace que se vuelva allí")?;

    // What the maps have on their tiles. An event of these takes 12 bytes, and a person 24.
    let events = |map: &str| -> Res<Vec<(u8, usize)>> {
        let at = g.address(&format!("{map}_MapEvents"))?;
        let (n, list) = (rom[at + 3] as usize, g.word(at + 16) & 0x1FF_FFFF);
        Ok((0..n).map(|i| (rom[list + i * 12 + 5], g.word(list + i * 12 + 8))).collect())
    };
    let points_to = |list: &[(u8, usize)], label: &str| -> Res<bool> {
        let at = g.address(label)? + ROM;
        Ok(list.iter().any(|e| e.1 == at))
    };
    let (town, house) = (events(pl.town)?, events(pl.house)?);
    let sign = scene::thing_label(pl.town, "cartel_1");
    check(points_to(&town, &sign)?, "el cartel en su casilla")?;
    let script = g.scene(&sign)?;
    let text = u32::from_le_bytes([script[2], script[3], script[4], script[5]]) as usize;
    check(script[0] == LOAD_WORD && g.says(text, SIGN), "lo que pone el cartel")?;
    for id in ["pc_1", "cosa_1"] {
        check(points_to(&house, &scene::thing_label(pl.house, id))?, "lo que se mira en la casa")?;
    }
    let hidden = |e: &(u8, usize)| e.0 == BG_HIDDEN && e.1 & 0x7FF == potion as usize && e.1 >> 24 == HIDDEN as usize;
    check(house.iter().any(hidden), "el objeto escondido")?;
    let ball = scene::thing_label(pl.town, "objeto_1");
    let at = g.address(&format!("{}_MapEvents", pl.town))?;
    let (n, list) = (rom[at] as usize, g.word(at + 4) & 0x1FF_FFFF);
    let lying = (0..n).map(|i| list + i * 24).find(|&p| g.word(p + 16) == g.address(&ball).unwrap_or(0) + ROM);
    let mark = lying.map(|p| g.half(p + 20)).unwrap_or(0);
    check(mark != 0 && has(g.scene(&ball)?, &[CALL_STD, FIND_ITEM]), "el objeto del suelo, que se coge una vez")?;

    // And what was made block by block.
    let blocks = g.scene(&scene::thing_label(pl.house, "cosa_1"))?;
    let wanted = [
        (has(blocks, &second), "los bloques: dar la segunda medalla"),
        (has(blocks, &order(ADD_MONEY, 777)), "los bloques: dar dinero"),
        (has(blocks, &order(CHECK_MONEY, 333)), "los bloques: si tiene dinero"),
        (has(blocks, &order(REMOVE_MONEY, 333)), "los bloques: quitar dinero"),
        (has(blocks, &[REMOVE_ITEM, potion as u8, (potion >> 8) as u8, 1, 0]), "los bloques: quitar un objeto"),
        (calls(blocks), "los bloques: aquí se vuelve"),
        (blocks.contains(&MART), "los bloques: abrir una tienda"),
    ];
    wanted.iter().try_for_each(|(ok, what)| check(*ok, what))
}
