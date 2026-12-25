//! What the things of the world are called, the name of the game inside its file, what is seen behind the battles, a
//! kind of trainer of one's own, and the drawings of the world: a ball that is thrown, the balloons over the heads,
//! the grass, the medals, the bag, and a trainer card with more squares than the engine has for it. All of it is made
//! up here.

use crate::letreros;
use forge_core::classes::{self, Class};
use forge_core::drawings::backdrops::{self, Backdrop};
use forge_core::drawings::{self, Subject};
use forge_core::host::Host;
use forge_core::project::{Game, Project};
use forge_core::words::{self, Words};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;
type Colour = [u8; 3];

const POKEMON: &str = "Lumen";
const TITLE: &str = "PRUEBA";
const CLASS: &str = "Linternera";
/// The money of the ones that give much, as `gTrainerClasses` says it.
const MUCH: u8 = 25;

const SIDE_OF_CARD: &str = "card_front";
/// How many squares, all of them different, it has: fourteen rows, that need the two places that are empty.
const SQUARES: usize = 14 * 30;

fn card() -> Subject {
    Subject::Film { id: SIDE_OF_CARD.into() }
}

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// A wood of the game.
fn wood(game: Game) -> &'static str {
    match game {
        Game::Emerald => "PetalburgWoods",
        Game::Firered => "ViridianForest_Frlg",
    }
}

// ---------------------------------------------------------------- made-up drawings

/// How each of them is changed: its poses, all of them or some, and its colours too if they are only its own.
struct Drawn {
    id: &'static str,
    salt: usize,
    /// How many points across and down.
    size: (usize, usize),
    poses: &'static [usize],
    dyed: bool,
}

const fn drawn(id: &'static str, salt: usize, size: (usize, usize), poses: &'static [usize], dyed: bool) -> Drawn {
    Drawn { id, salt, size, poses, dyed }
}

const BALL: Drawn = drawn("ball_poke", 1, (16, 16), &[0, 1, 2], true);
const TEAM: Drawn = drawn("team_balls", 2, (8, 8), &[0, 1, 2, 3], true);
const SURPRISE: Drawn = drawn("balloon_surprise", 3, (16, 16), &[0, 1, 2], true);
/// Only its last pose: the others are not seen.
const DOUBT: Drawn = drawn("balloon_doubt", 4, (16, 16), &[2], true);
const GRASS: Drawn = drawn("map_tall_grass", 5, (16, 16), &[0, 1, 2, 3, 4], true);
const DUST: Drawn = drawn("map_dust", 6, (16, 8), &[0, 1, 2], false);
const MEDALS: Drawn = drawn("card_badges", 7, (16, 16), &[0, 1, 2, 3, 4, 5, 6, 7], true);
const BAG: Drawn = drawn("bag_boy", 8, (64, 64), &[0], true);
const ROLLS: Drawn = drawn("battle_ball", 9, (32, 32), &[0], true);
const BIG: Drawn = drawn("battle_big_ball", 10, (240, 160), &[0], true);
const DRAWINGS: [Drawn; 10] = [BALL, TEAM, SURPRISE, DOUBT, GRASS, DUST, MEDALS, BAG, ROLLS, BIG];

impl Drawn {
    fn subject(&self) -> Subject {
        Subject::Film { id: self.id.into() }
    }
    fn dot(&self, pose: usize, x: usize, y: usize) -> u8 {
        1 + ((x * 3 + y * 5 + pose * 7 + self.salt) % 15) as u8
    }
    /// One of its fifteen colours.
    fn colour(&self, n: usize) -> Colour {
        [n * 16, 248 - n * 8, self.salt * 24 + n * 4].map(|c| (c % 256) as u8 & 0xF8)
    }
    /// As the console has a pose: squares of eight by eight, two points in each byte.
    fn squares(&self, pose: usize) -> Vec<u8> {
        let (w, h) = self.size;
        let mut out = Vec::new();
        for (top, left) in (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| (y, x))) {
            for (y, x) in (top..top + 8).flat_map(|y| (left..left + 8).step_by(2).map(move |x| (y, x))) {
                out.push(self.dot(pose, x, y) | self.dot(pose, x + 1, y) << 4);
            }
        }
        out
    }
    /// And its colours, without the first one, that is not seen.
    fn list(&self) -> Vec<u8> {
        (1..16).flat_map(|n| console(self.colour(n))).collect()
    }
}

/// A colour as the console has it.
fn console([r, g, b]: Colour) -> [u8; 2] {
    ((r as u16 >> 3) | (g as u16 >> 3) << 5 | (b as u16 >> 3) << 10).to_le_bytes()
}

/// A meadow, or a wood by night: a sky, and a ground with a line every few points.
fn view(night: bool) -> Vec<u8> {
    let at = |x: usize, y: usize| -> Colour {
        let [sky, line, ground] = seen(night);
        match y {
            0..=55 => sky,
            _ if (x + y * 2) % 16 < 3 => line,
            _ => ground,
        }
    };
    let px: Vec<u8> = (0..112).flat_map(|y| (0..240).flat_map(move |x| at(x, y))).collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 240, 112);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let done = enc.write_header().and_then(|mut w| w.write_image_data(&px));
    done.expect("un PNG en memoria");
    out
}

fn seen(night: bool) -> [Colour; 3] {
    if night {
        [[24, 32, 88], [16, 72, 64], [32, 104, 80]]
    } else {
        [[136, 208, 248], [232, 216, 96], [120, 200, 88]]
    }
}

// ---------------------------------------------------------------- done and undone

fn said() -> Res<Words> {
    let all = json!({
        "words": {
            "pokemon": {"one": POKEMON, "many": POKEMON},
            "ball": {"one": "Lucerna"},
            "pokedex": {"one": "Cuaderno"},
            "trainer": {"one": "Farolero"},
            "center": {"one": "Posada"},
            "bag": {"one": "Alforja"},
            "region": {"one": "Valle de Prueba", "article": true}
        },
        "title": TITLE
    });
    named("las palabras", serde_json::from_value(all))
}

/// Some of the pictures of the engine that say these words.
fn signs(game: Game) -> &'static [&'static str] {
    match game {
        Game::Emerald => &[
            "graphics/pokedex/menu.png",
            "graphics/pokemon_storage/menu.png",
            "graphics/pokenav/left_headers/party.png",
            "graphics/trainer_card/tiles.png",
            "data/tilesets/primary/general/tiles.png",
        ],
        Game::Firered => &[
            "graphics/pokedex/menu.png",
            "graphics/pokemon_storage/menu.png",
            "graphics/trainer_card/frlg/tiles.png",
            "data/tilesets/primary/general_frlg/tiles.png",
        ],
    }
}

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    named("las palabras del mundo", words::save(host, project, said()?))?;
    letreros::puestos(host, project, signs(project.manifest.game))?;

    let backdrop = |all: Value| -> Res<Backdrop> { named("un fondo", serde_json::from_value(all)) };
    let meadow = backdrop(json!({"name": "Prado de prueba", "spots": [{"ground": "grass"}]}))?;
    let night = backdrop(json!({"name": "Bosque de prueba", "spots": [{"map": wood(project.manifest.game)}]}))?;
    for (one, dark) in [(meadow, false), (night, true)] {
        let kept = named(&one.name.clone(), backdrops::keep(host, root, one, None, Some(&view(dark))))?;
        if kept.notes.fewer_colours || kept.notes.fewer_squares {
            return Err(format!("{}: tres colores tenían que caber enteros", kept.backdrop.name));
        }
    }

    let class = json!({"name": CLASS, "money": "much", "like": "TRAINER_CLASS_LEADER"});
    let class: Class = named("una clase", serde_json::from_value(class))?;
    named("la clase de entrenador", classes::save(host, root, class))?;

    for one in DRAWINGS {
        let subject = one.subject();
        let was = named(one.id, drawings::open(host, root, &subject))?.sheet;
        if (was.width, was.height) != one.size {
            return Err(format!("{} es de {}×{}", one.id, was.width, was.height));
        }
        let mut sheet = was;
        for &n in one.poses {
            let (w, h) = one.size;
            let dots = (0..w * h).map(|i| char::from_digit(one.dot(n, i % w, i / w) as u32, 16).unwrap());
            sheet.poses[n] = dots.collect();
        }
        if one.dyed {
            (1..16).for_each(|n| sheet.colours[n] = one.colour(n));
        }
        let now = named(one.id, drawings::save(host, root, &subject, &sheet, false))?;
        if now.sheet.poses != sheet.poses || !now.changed {
            return Err(format!("{} no se ha quedado como se dibujó", one.id));
        }
    }

    // The number of each square is written in it, a bit in each point.
    let mut sheet = named(SIDE_OF_CARD, drawings::open(host, root, &card()))?.sheet;
    let bit = |x: usize, y: usize| ((y / 8 * 30 + x / 8 + 1) >> (y % 8 * 8 + x % 8).min(20)) & 1;
    let dots = (0..SQUARES * 64).map(|i| if bit(i % 240, i / 240) == 1 { '2' } else { '1' });
    let rest: String = sheet.poses[0].chars().skip(SQUARES * 64).collect();
    sheet.poses[0] = dots.collect::<String>() + &rest;
    if named(SIDE_OF_CARD, drawings::save(host, root, &card(), &sheet, false))?.sheet.poses != sheet.poses {
        return Err("la ficha no se ha quedado como se dibujó".into());
    }
    Ok(())
}

/// Takes it all back.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    named("las palabras del juego", words::save(host, project, Words::default()))?;
    for one in named("los fondos", backdrops::view(host, root))?.backdrops {
        named(&one.name, backdrops::remove(host, root, &one.id))?;
    }
    for one in named("las clases", classes::view(host, root))?.classes {
        named(&one.class.name, classes::remove(host, root, &one.class.id))?;
    }
    for one in DRAWINGS {
        if named(one.id, drawings::give_back(host, root, &one.subject()))?.changed {
            return Err(format!("{} no vuelve a ser el del juego", one.id));
        }
    }
    if named(SIDE_OF_CARD, drawings::give_back(host, root, &card()))?.changed {
        return Err("la ficha no vuelve a ser la del juego".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- the game that came out

struct Compiled<'a> {
    rom: &'a [u8],
    symbols: &'a str,
}

impl<'a> Compiled<'a> {
    /// Where something is in the ROM. The linker says it as `0x08123456  name`.
    fn at(&self, name: &str) -> Res<usize> {
        let place = |line: &str| {
            let mut words = line.split_whitespace();
            let first = words.next()?;
            let at = usize::from_str_radix(first.trim_start_matches("0x"), 16).ok()?;
            (words.last()? == name).then_some(at & 0x1FF_FFFF)
        };
        self.symbols.lines().find_map(place).ok_or_else(|| format!("no está en el juego: {name}"))
    }
    /// What a file of the engine left in it: its code (`.text`) or its data (`.rodata`), and where it begins.
    fn part(&self, kind: &str, file: &str) -> Res<(usize, &'a [u8])> {
        let number = |word: &str| usize::from_str_radix(word.trim_start_matches("0x"), 16).ok();
        let place = |line: &str| match line.split_whitespace().collect::<Vec<_>>()[..] {
            [k, at, size, f] if k == kind && f.ends_with(&format!("/{file}.o")) => {
                Some((number(at)? & 0x1FF_FFFF, number(size)?))
            }
            _ => None,
        };
        let rom = self.rom;
        let found = self.symbols.lines().filter_map(place).find(|p| p.1 > 0);
        let bytes = found.and_then(|(at, size)| Some((at, rom.get(at..at + size)?)));
        bytes.ok_or_else(|| format!("no está en el juego: {file}"))
    }
    fn half(&self, at: usize) -> usize {
        self.rom.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }
    /// What a word points to, as a place in the ROM.
    fn to(&self, at: usize) -> usize {
        (self.half(at) | self.half(at + 2) << 16) & 0x1FF_FFFF
    }
    /// How many times the code of that file calls that function (`bl`, in two halves).
    fn calls(&self, file: &str, function: &str) -> Res<usize> {
        let (start, code) = self.part(".text", file)?;
        let goes = |at: usize| {
            let (high, low) = (self.half(at), self.half(at + 2));
            let far = ((high & 0x7FF) << 12 | (low & 0x7FF) << 1) as i64;
            let far = if far >= 1 << 22 { far - (1 << 23) } else { far };
            (high & 0xF800 == 0xF000 && low & 0xF800 == 0xF800).then_some((at as i64 + 4 + far) as usize)
        };
        let wanted = self.at(function)? & !1;
        Ok((start..start + code.len()).step_by(2).filter(|&at| goes(at) == Some(wanted)).count())
    }
    /// That file has all of these in its data, one after another or not.
    fn has(&self, file: &str, what: &str, pieces: &[Vec<u8>]) -> Res<()> {
        let (_, data) = self.part(".rodata", file)?;
        match pieces.iter().position(|p| !within(data, p)) {
            Some(n) => Err(format!("{what} no está en el juego como se dibujó (parte {} de {})", n + 1, pieces.len())),
            None => Ok(()),
        }
    }
}

fn within(data: &[u8], piece: &[u8]) -> bool {
    data.windows(piece.len()).any(|w| w == piece)
}

/// A text as the game keeps it.
fn text(words: &str) -> Vec<u8> {
    let one = |c: char| match c {
        'A'..='Z' => 0xBB + (c as u8 - b'A'),
        'a'..='z' => 0xD5 + (c as u8 - b'a'),
        'é' => 0x1B,
        _ => 0,
    };
    words.chars().map(one).collect()
}

fn times(rom: &[u8], what: &str) -> usize {
    let what = text(what);
    rom.windows(what.len()).filter(|w| *w == what).count()
}

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` next to the ROM says it.
pub fn comprobar(host: &Host, project: &Project, rom: &[u8], simbolos: &str) -> Res<()> {
    let red = rom.get(0xAC..0xAF) == Some(b"BPR");
    let game = Compiled { rom, symbols: simbolos };

    // The words: nowhere is there one of before. One is left in a program for another console, that is not text.
    let (now, before) = (times(rom, POKEMON), times(rom, "Pokémon") + times(rom, "POKéMON"));
    if now < 500 || before > 2 {
        return Err(format!("«{POKEMON}» sale {now} veces, y la palabra de antes {before}"));
    }
    // The bag of the START menu, that nobody has called another way there.
    let bag = &rom[game.at("gText_MenuBag")?..];
    // The English engine has its menu all in capitals.
    let said = ["Alforja", "ALFORJA"].iter().any(|word| bag.starts_with(&[text(word), vec![0xFF]].concat()));
    if !said || times(rom, "Alforja") + times(rom, "ALFORJA") < 5 {
        return Err("la mochila no se llama como se dijo".into());
    }
    if !rom[0xA0..0xAC].starts_with(TITLE.as_bytes()) {
        return Err(format!("el nombre del juego por dentro es {:?}", String::from_utf8_lossy(&rom[0xA0..0xAC])));
    }

    // The signs that are drawn, as Forge has left them. The card has been drawn all over, and it may have none.
    let signs = letreros::comprobar(host, project, rom, &|name| game.at(name))?;
    if signs < 4 {
        return Err(format!("solo hay {signs} dibujos con letreros nuevos"));
    }

    // What is behind the battles: the battle asks for it, and each one goes where it was said.
    if game.calls("battle_bg", "ForgeFondo")? == 0 {
        return Err("los combates no preguntan por los fondos propios".into());
    }
    let (_, data) = game.part(".rodata", "forge_fondos")?;
    for c in [false, true].into_iter().flat_map(seen) {
        if !within(data, &console(c)) {
            return Err(format!("falta un color de un fondo de combate: {c:?}"));
        }
    }
    let map = {
        let name = wood(if red { Game::Firered } else { Game::Emerald });
        let wanted = game.at(&format!("{}_Layout", name.trim_end_matches("_Frlg")))?;
        let rows = |n: usize| data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).skip(n);
        // A map, any ground and which backdrop.
        let row = rows(0).zip(rows(1)).zip(rows(2));
        let mut maps = row.filter(|((map, ground), n)| *map < 0x4000 && *ground == 0xFFFF && *n < 2).map(|r| r.0 .0);
        let groups = game.at("gMapGroups")?;
        maps.any(|m| game.to(game.to(game.to(groups + (m >> 8) * 4) + (m & 0xFF) * 4)) == wanted)
    };
    // Any place, on the grass, that is the first of the grounds.
    let grass = [0, 1u8].iter().any(|&n| within(data, &[0xFF, 0xFF, 0, 0, n, 0]));
    if !map || !grass {
        return Err(format!("los fondos de combate no van donde se dijo: el del lugar {map}, el del terreno {grass}"));
    }

    // The kind of trainer, with its money, and the ones that ask whose music it has.
    let classes = game.at("gTrainerClasses")?;
    let name = [text(CLASS), vec![0xFF]].concat();
    let is = |at: usize| rom[at..].starts_with(&name) && rom[at + 13] == MUCH;
    if !(0..256).map(|n| classes + n * 16).any(is) {
        return Err(format!("no está la clase de entrenador «{CLASS}», o no da el dinero que se dijo"));
    }
    if game.calls("pokemon", "ForgeClaseComo")? == 0 || game.calls("battle_main", "ForgeClaseComo")? == 0 {
        return Err("la clase propia no pide la música de la que se le parece".into());
    }

    // The drawings. The ball is in the list of all of them, with its colours.
    let balls = game.at("gPokeBalls")?;
    // Each one begins with its picture, its size and its number.
    let ball = (balls..balls + 512).step_by(4).find(|&at| game.half(at + 4) == 384 && game.half(at + 6) == BALL_TAG);
    let ball = ball.ok_or("no se encuentra la bola en su lista")?;
    if !rom[game.to(ball + 8) + 2..].starts_with(&BALL.list()) {
        return Err("la bola que se lanza no tiene los colores con los que se dibujó".into());
    }
    let all = |one: &Drawn| -> Vec<Vec<u8>> {
        one.poses.iter().map(|&n| one.squares(n)).chain(std::iter::once(one.list())).collect()
    };
    game.has("battle_interface", "las bolitas del equipo", &all(&TEAM))?;
    game.has("trainer_see", "el globo de sorpresa", &all(&SURPRISE))?;
    game.has("trainer_see", "el globo de duda", &all(&DOUBT))?;
    game.has("field_effect_helpers", "la hierba alta", &all(&GRASS))?;
    game.has("trainer_card", "las medallas", &[MEDALS.list()])?;
    game.has("battle_transition", "la bola que rueda antes del combate", &all(&ROLLS))?;
    // The big one has each of its squares once: the first of them, as it is.
    game.has("battle_transition", "la bola gigante", &[BIG.squares(0)[..32].to_vec(), BIG.list()])?;
    if !rom[game.at("gBagPalette")? + 2..].starts_with(&BAG.list()) {
        return Err("la mochila no tiene los colores con los que se dibujó".into());
    }
    let dust: Vec<u8> = DUST.poses.iter().flat_map(|&n| DUST.squares(n)).collect();
    if !rom[game.at("gFieldEffectObjectPic_GroundImpactDust")?..].starts_with(&dust) {
        return Err("el polvo no está en el juego como se dibujó".into());
    }
    // The card is compressed, but it says how big it is: that, and that the code takes it whole to the screen, in the
    // two places that are empty after the first one, besides the medals and the stickers. The oldest engine takes there
    // the small Pokémon of the card of the other game with the same call.
    let card = game.at(if red { "gKantoTrainerCard_Gfx" } else { "gHoennTrainerCard_Gfx" })?;
    let size = ((game.half(card) | game.half(card + 2) << 16) >> 4 & 0x3FFF) * 4;
    let carried = game.calls("trainer_card", "LoadBgTiles")?;
    let source = named("la ficha", std::fs::read_to_string(host.file(&project.root, "src/trainer_card.c")))?;
    let icons = source.contains("LoadBgTiles(3, GetMonIconTiles(");
    if size <= SQUARES * 32 || carried != 5 + usize::from(icons) {
        return Err(format!("la ficha no cabe entera: ocupa {size} y se lleva a la pantalla en {carried} veces"));
    }
    Ok(())
}

/// `GFX_TAG_POKE_BALL`.
const BALL_TAG: usize = 55001;
