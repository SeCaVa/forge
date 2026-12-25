//! Everything Forge writes, compiled and started for real. It is the check GitHub runs with every upload.
//!
//!     cargo run --release -p forge-core --example prueba_completa -- <engine checkout> <emerald|firered> [options]
//!
//! The checkout becomes a Forge project and goes through what a person does in the app, with the very
//! functions the app calls: the title screen, the menus, the new game, Pokémon of one's own, maps, doors,
//! people, trainers, scenes that start by themselves.
//! After each part the game is compiled with the engine's own `make` and started without a window.
//! Names, texts and pictures are made up here: nothing of the games is copied.
//!
//! Options:
//!
//!     --repo <url> --tag <tag>   where the checkout came from, for the project's file
//!     --escenarios a,b,c         only these parts (see `PARTS`)
//!     --solo-preparar            everything but `make` and the emulator
//!     --rom-original <sha256>    the ROM the engine builds by itself: an untouched project must give the same
//!     --trabajos <n>             jobs for `make`
//!     --paquetes                 prints the packages the build needs, and nothing else

use forge_core::build::{self, Kind};
use forge_core::drawings::{self, Colours, New, Opened, Sheet, Subject};
use forge_core::hooks::{self, Spot};
use forge_core::host::Host;
use forge_core::mapedit::{self, Cell, DoorEnd, NewMap, Resize};
use forge_core::menus::{self, Menus, Speed, When};
use forge_core::newgame::{self, FirstMon, Hero, NewGame, Start};
use forge_core::place::{self, Change, NewName};
use forge_core::pokemon::{self, Dex, Evolution, How, Learned, Look, Monster, Which};
use forge_core::project::{self, Engine, Game, Manifest, Project};
use forge_core::wild::{self, Kind as Way, Row, Zone};
use forge_core::{boot, cover, env, gamedata, map, owntiles, scene, story, trainers};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

#[path = "prueba/cosas.rs"]
mod cosas;

#[path = "prueba/datos.rs"]
mod datos;

#[path = "prueba/base.rs"]
mod base;
#[path = "prueba/copias.rs"]
mod copias;

#[path = "prueba/intro.rs"]
mod intro;

#[path = "prueba/piezas.rs"]
mod piezas;

#[path = "prueba/mundo.rs"]
mod mundo;

#[path = "prueba/letreros.rs"]
mod letreros;

#[path = "prueba/ajustes.rs"]
mod ajustes;

#[path = "prueba/orden.rs"]
mod orden;

#[path = "prueba/movimiento.rs"]
mod movimiento;

type Check = Result<(), String>;

#[path = "prueba/sonido.rs"]
mod sonido;

/// The parts, in the order they run. Each one leaves the project as the next expects it.
const PARTS: &[(&str, fn(&mut Run) -> Check)] = &[
    ("original", original),
    ("etapas", stages),
    ("sin_profesor", no_professor),
    ("nombre_propio", typed_name),
    ("vuelta", back),
    ("cosas", shops_and_signs),
    ("datos", made_of),
    ("lo_que_trae", what_it_brings),
    ("sonido", own_sounds),
    ("intro_propia", own_movies),
    ("piezas", own_pieces),
    ("mundo", own_world),
    ("ajustes", own_screens),
    ("a_la_vez", at_the_same_time),
    ("copias", copies_and_moments),
    ("dibujos", own_drawings),
    ("movimiento", movimiento::parte),
    // Its Pokémon stay for the next ones: from here on the game is no longer the original one.
    ("pokemon", own_pokemon),
    ("mapas_historia", maps_and_story),
    ("escenas_solas", own_scenes),
    ("todo_junto", all_together),
    ("probar_aqui", test_here),
];

const TOWN: &str = "PuebloPrueba";
const HOUSE: &str = "CasaPrueba";
/// A map that is made and taken away.
const SPARE: &str = "MapaDeMas";
const ROUTE: &str = "RutaPrueba";

struct Run {
    host: Host,
    project: Project,
    jobs: usize,
    only_prepare: bool,
    /// SHA-256 of the ROM of the game as it came.
    original: Option<String>,
    /// That ROM, once a project nobody has touched has given it: to tell where another one is different.
    as_it_came: Vec<u8>,
}

/// A game that compiled.
struct Built {
    rom: String,
    sha: String,
    /// Files of C and of data that had to be compiled again.
    c: usize,
    data: usize,
}

trait Named<T> {
    /// The error, with what was being done.
    fn named(self, what: &str) -> Result<T, String>;
}

impl<T, E: std::fmt::Display> Named<T> for Result<T, E> {
    fn named(self, what: &str) -> Result<T, String> {
        self.map_err(|e| format!("{what}: {e}"))
    }
}

fn say(text: &str) {
    println!("  · {text}");
}

fn secs(since: Instant) -> f32 {
    since.elapsed().as_secs_f32()
}

/// What Forge says about the scenes, the doors, the connections and the Pokémon, own and wild, of the project.
fn told(r: &build::BuildResult) {
    r.issues.iter().for_each(|i| say(&format!("problema en una escena: {i:?}")));
    r.maps.iter().for_each(|i| say(&format!("problema en un mapa: {i:?}")));
    r.pokemon.iter().for_each(|i| say(&format!("problema en un Pokémon: {i:?}")));
    r.wild.iter().for_each(|i| say(&format!("problema con los Pokémon salvajes: {i:?}")));
    r.base.iter().for_each(|i| say(&format!("problema con un entrenador del juego: {i:?}")));
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Run {
    fn root(&self) -> &str {
        &self.project.root
    }

    fn game(&self) -> Game {
        self.project.manifest.game
    }

    /// Turns what was chosen into the engine's files and compiles the game. `None` with `--solo-preparar`.
    fn compile(&self, kind: Kind) -> Result<Option<Built>, String> {
        let t = Instant::now();
        // What the step costs where every file is a trip from Windows into WSL (the programs it runs do not count).
        let (trips, wait) = (forge_core::fsx::trips(), forge_core::fsx::wait());
        let cost = || {
            let (trips, wait) = (forge_core::fsx::trips() - trips, forge_core::fsx::wait() - wait);
            format!("{trips} viajes a los archivos, unos {} ms en Windows", wait.as_millis())
        };
        if self.only_prepare {
            let ready = build::prepare(&self.host, &self.project, kind).named("preparar")?;
            told(&ready);
            if !ready.ok {
                return Err(format!("hay que arreglar algo antes de compilar: {:?}", ready.diagnosis));
            }
            say(&format!("preparar: bien ({:.1} s; {})", secs(t), cost()));
            self.ready_again(kind)?;
            return Ok(None);
        }
        let mut lines = Vec::new();
        let r = build::build(&self.host, &self.project, self.jobs, kind, |l| lines.push(l.to_string()))
            .named("compilar")?;
        let c = lines.iter().filter(|l| l.contains("<flags> -o ")).count();
        let data = lines.iter().filter(|l| l.contains("preproc") && l.contains(".s charmap.txt")).count();
        let Some(rom) = r.rom_path.clone().filter(|_| r.ok) else {
            told(&r);
            let wrong = ["error", "Error ", "undefined reference", "multiple definition", "overflowed"];
            println!("  --- líneas con errores ---");
            for l in lines.iter().filter(|l| wrong.iter().any(|w| l.contains(w))).take(40) {
                println!("  {l}");
            }
            println!("  --- final de la compilación ---");
            for l in lines.iter().rev().take(60).rev() {
                println!("  {l}");
            }
            return Err(format!("no compila ({:.0} s): {:?}", secs(t), r.diagnosis));
        };
        let bytes = std::fs::read(self.host.host_path(&rom)).named(&rom)?;
        say(&format!(
            "compilar: bien ({:.0} s; {c} archivos de C y {data} de datos; {} bytes; {})",
            secs(t),
            bytes.len(),
            cost()
        ));
        self.ready_again(kind)?;
        Ok(Some(Built { rom, sha: sha256(&bytes), c, data }))
    }

    /// Making the game ready once more writes nothing: what every part puts in the engine's files is what it left there
    /// the time before, with the others' around it.
    fn ready_again(&self, kind: Kind) -> Check {
        let before = self.written()?;
        let ready = build::prepare(&self.host, &self.project, kind).named("preparar otra vez")?;
        if !ready.ok {
            return Err(format!("no se deja preparar otra vez: {:?}", ready.diagnosis));
        }
        let now = self.written()?;
        let other = |(file, was): &(&String, &(u64, String))| now.get(*file) != Some(was);
        let changed: Vec<&String> = before.iter().filter(other).map(|f| f.0).collect();
        let more: Vec<&String> = now.keys().filter(|file| !before.contains_key(*file)).collect();
        if !changed.is_empty() || !more.is_empty() {
            return Err(format!("preparar otra vez lo mismo vuelve a escribir {changed:?} y añade {more:?}"));
        }
        Ok(())
    }

    /// Every file of the project that is not as it came or is new, with its date and what it says. Nothing when the
    /// checkout is not git's.
    fn written(&self) -> Result<BTreeMap<String, (u64, String)>, String> {
        if !std::path::Path::new(self.root()).join(".git").exists() {
            return Ok(BTreeMap::new());
        }
        let args = ["-C", self.root(), "ls-files", "-z", "--modified", "--others", "--exclude-standard"];
        let out = self.host.command("git", &args, None).output().named("git ls-files")?;
        let list = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut all = BTreeMap::new();
        for file in list.split('\0').filter(|f| !f.is_empty() && !f.starts_with("forge/copias/")) {
            let path = self.host.file(self.root(), file);
            let Ok(about) = std::fs::metadata(&path) else { continue };
            let when = about.modified().named(file)?.duration_since(std::time::UNIX_EPOCH).named(file)?;
            all.insert(file.to_string(), (when.as_nanos() as u64, sha256(&std::fs::read(&path).named(file)?)));
        }
        Ok(all)
    }

    /// Starts the game without a window, as «Probar» does before opening it.
    fn boots(&self, built: &Option<Built>) -> Check {
        let Some(built) = built else { return Ok(()) };
        let t = Instant::now();
        let r = boot::check(&self.host, &built.rom).named("arrancar")?;
        if r.ok {
            say(&format!("arrancar: bien ({} muestras, {:.0} s)", r.samples.len(), secs(t)));
            return Ok(());
        }
        for s in &r.samples {
            println!("  f={} pc={:08X} imagen={:016X} colores={}", s.frame, s.pc, s.hash, s.colors);
        }
        Err(format!("el juego no arranca bien: {}", r.problem.unwrap_or("?")))
    }

    /// The engine's own files that are not as they came, when the checkout is git's. On GitHub it always is: a
    /// check that could not look must not pass.
    fn changed(&self) -> Result<Option<Vec<String>>, String> {
        if !std::path::Path::new(self.root()).join(".git").exists() {
            return match std::env::var_os("GITHUB_ACTIONS") {
                Some(_) => Err("el motor no es una copia de git: no se puede saber qué archivos cambian".into()),
                None => Ok(None),
            };
        }
        let out = self
            .host
            .command("git", &["-C", self.root(), "status", "--porcelain", "--untracked-files=no"], None)
            .output()
            .named("git status")?;
        if !out.status.success() {
            return Err(format!("git status: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        Ok(Some(text.lines().filter_map(|l| l.get(3..)).map(str::to_string).collect()))
    }

    /// The same game as the engine's own, bit by bit.
    fn same_as_original(&self, built: &Option<Built>, what: &str) -> Check {
        match (built, &self.original) {
            (Some(b), Some(want)) if b.sha != *want => {
                let rom = self.host.host_path(&b.rom);
                if let (false, Ok(now)) = (self.as_it_came.is_empty(), std::fs::read(&rom)) {
                    let map = std::fs::read_to_string(rom.with_extension("map")).unwrap_or_default();
                    where_it_differs(&self.as_it_came, &now, &map).iter().for_each(|line| say(line));
                }
                Err(format!("{what} no da el juego original: sale {} y es {want}", b.sha))
            }
            (Some(_), Some(_)) => {
                say("el juego sale idéntico al original, byte a byte");
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Where one ROM is not like another, by the files of code that are there in the second one: `map` is what the
/// linker says it put where. Only places and counts: nothing of what is in them.
fn where_it_differs(was: &[u8], now: &[u8], map: &str) -> Vec<String> {
    let hex = |s: &str| usize::from_str_radix(s.strip_prefix("0x")?, 16).ok();
    // « .text  0x08000204  0x3c src/crt0.o», where a long name of section takes a line of its own.
    let mut pieces: Vec<(usize, usize, String)> = Vec::new();
    for line in map.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(at) = words.iter().position(|w| w.starts_with("0x")) else { continue };
        let (Some(start), Some(size)) = (hex(words[at]), words.get(at + 1).and_then(|w| hex(w))) else { continue };
        let rom = 0x0800_0000..0x0a00_0000;
        if rom.contains(&start) && size > 0 && words.len() > at + 2 {
            pieces.push((start - rom.start, size, words[at + 2..].join(" ")));
        }
    }
    pieces.sort();
    let mut by_piece: Vec<(usize, usize, &str)> = Vec::new();
    let mut total = 0;
    for (i, _) in was.iter().zip(now).enumerate().filter(|(_, (a, b))| a != b) {
        total += 1;
        let before = pieces.partition_point(|p| p.0 <= i);
        let of = pieces[..before].iter().rev().take(4).find(|p| i < p.0 + p.1).map_or("?", |p| p.2.as_str());
        match by_piece.iter_mut().find(|p| p.2 == of) {
            Some(p) => p.1 += 1,
            None => by_piece.push((i, 1, of)),
        }
    }
    let mut out = vec![format!("no son iguales {total} bytes, en {} archivos del juego", by_piece.len())];
    out.extend(by_piece.iter().take(12).map(|(i, n, of)| format!("  {n} bytes desde 0x{:08X}: {of}", 0x0800_0000 + i)));
    out
}

// ---------------------------------------------------------------- made-up material

/// A picture as a PNG file.
fn png(w: usize, h: usize, px: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let bytes: Vec<u8> = px.iter().flatten().copied().collect();
        enc.write_header().expect("png").write_image_data(&bytes).expect("png");
    }
    out
}

/// A logo: the word «FORJA» in block letters with a shadow, on nothing.
fn logo() -> Vec<u8> {
    const LETTERS: [[&str; 7]; 5] = [
        ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    ];
    let (w, h, scale) = (168usize, 52usize, 6usize);
    let mut px = vec![[0u8; 4]; w * h];
    for (n, letter) in LETTERS.iter().enumerate() {
        for (row, line) in letter.iter().enumerate() {
            for (col, dot) in line.chars().enumerate() {
                if dot != '#' {
                    continue;
                }
                let (x0, y0) = (4 + n * 33 + col * scale, 4 + row * scale);
                for y in 0..scale {
                    for x in 0..scale {
                        // the shadow first, two points down and right
                        px[(y0 + y + 2) * w + x0 + x + 2] = [40, 32, 72, 255];
                    }
                }
                for y in 0..scale {
                    for x in 0..scale {
                        let light = y0 + y < h / 2;
                        px[(y0 + y) * w + x0 + x] = if light { [248, 200, 64, 255] } else { [232, 120, 40, 255] };
                    }
                }
            }
        }
    }
    png(w, h, &px)
}

/// A picture for behind the logo: a sky, hills and a sun, wider than the screen and with a colour of its own in
/// almost every pixel, like a photograph.
fn landscape() -> Vec<u8> {
    let (w, h) = (640usize, 320usize);
    let px: Vec<[u8; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            // The same grain every time.
            let grain = ((x * 7919 + y * 104_729 + x * y * 31) % 23) as i32 - 11;
            let hill = 200 + ((x as f32 / 53.0).sin() * 34.0) as usize;
            let sun = (x as i32 - 470).pow(2) + (y as i32 - 70).pow(2) < 40 * 40;
            let colour = if sun {
                [250, 226, 120]
            } else if y < hill {
                [70 + (y / 3) as i32, 120 + (y / 3) as i32, 214 - (x / 16) as i32]
            } else {
                [44 + (x / 14) as i32, 150 - ((y - hill) / 2) as i32, 60 + (y / 9) as i32]
            };
            let [r, g, b] = colour.map(|c: i32| (c + grain).clamp(0, 255) as u8);
            [r, g, b, 255]
        })
        .collect();
    png(w, h, &px)
}

/// A hut of three squares by three, the top of its roof see-through at the corners.
fn hut() -> Vec<u8> {
    let (w, h) = (48usize, 40usize);
    let mut px = vec![[0u8; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            let roof = y < 16 && x + y >= 8 && (w - 1 - x) + y >= 8;
            let wall = y >= 16 && (2..w - 2).contains(&x);
            let colour = if roof {
                if y == 15 || x + y == 8 || (w - 1 - x) + y == 8 {
                    [40, 72, 96]
                } else if (x + y) % 4 == 0 {
                    [88, 168, 216]
                } else {
                    [56, 128, 184]
                }
            } else if wall {
                if x == 2 || x == w - 3 || y == h - 1 {
                    [72, 56, 40]
                } else if y >= 24 && (20..28).contains(&x) {
                    [136, 88, 48]
                } else if y % 8 == 0 {
                    [208, 192, 152]
                } else {
                    [240, 232, 200]
                }
            } else {
                continue;
            };
            px[y * w + x] = [colour[0], colour[1], colour[2], 255];
        }
    }
    png(w, h, &px)
}

/// A crate of so many squares each way, of one colour.
fn crate_of(squares: usize, colour: [u8; 3]) -> Vec<u8> {
    let side = squares * 16;
    let mut px = vec![[0u8; 4]; side * side];
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = (i % side, i / side);
        let edge = x < 2 || y < 2 || x >= side - 2 || y >= side - 2;
        let plank = (x + y) % 8 == 0;
        let [r, g, b] = if edge { [48, 40, 32] } else { colour };
        let dark = if plank && !edge { 24 } else { 0 };
        *p = [r - dark, g - dark, b - dark, 255];
    }
    png(side, side, &px)
}

/// Words for the menus, none of them the game's.
const WORDS: &[(&str, &str)] = &[
    ("continue", "Seguir"),
    ("new_game", "Empezar"),
    ("option", "Ajustes"),
    ("mystery_gift", "Regalo"),
    ("mystery_events", "Eventos"),
    ("saved_player", "Quién"),
    ("saved_time", "Reloj"),
    ("saved_pokedex", "Vistos"),
    ("saved_badges", "Logros"),
    ("pokedex", "Fichas"),
    ("pokemon", "Equipo"),
    ("bag", "Zurrón"),
    ("pokenav", "Radio"),
    ("save", "Anotar"),
    ("pause_option", "Gustos"),
    ("exit", "Cerrar"),
];

/// A speech for the start of the game: what the professors of both games say, each one with the texts they have.
const SPEECH: &[(&str, &str)] = &[
    ("welcome", "¡Hola! Esto es una prueba de SeCaVa Forge.\n\nMe llaman la Profesora de Pruebas."),
    ("pokemon", "Y esto de aquí es una criatura de prueba."),
    ("world", "En este mundo todo está por hacer.\n\nCada texto lo escribe quien hace el juego."),
    ("this_world", "En este mundo…"),
    ("inhabited", "…todo está por hacer."),
    ("study", "Cada texto lo escribe quien hace el juego.\n\nYo solo hago pruebas."),
    ("yourself", "Pero antes, háblame de ti."),
    ("and_you", "¿Y tú quién eres?"),
    ("boy_or_girl", "¿Eres niño o niña?"),
    ("boy", "Niño"),
    ("girl", "Niña"),
    ("your_name", "¿Cómo te llamas?"),
    ("so_its", "¿Así que te llamas {JUGADOR}?"),
    ("youre", "¡Ah, claro! ¡Eres {JUGADOR}, de la casa de al lado!"),
    ("rival", "Y aquí está quien siempre te lleva la contraria.\n\n¿Cómo se llamaba?"),
    ("rival_again", "¿Cómo se llamaba, entonces?"),
    ("rival_sure", "¿Se llamaba {RIVAL}?"),
    ("rival_right", "¡Eso es! ¡{RIVAL}! Ya me acuerdo."),
    ("ready", "¿Todo listo?\n\n¡Empieza tu aventura de prueba!"),
];

/// The maps of the game new ones start from: the ones the app proposes.
struct Places {
    town: &'static str,
    inside: &'static str,
    route: &'static str,
    cave: &'static str,
}

fn places(game: Game) -> Places {
    match game {
        Game::Emerald => Places {
            town: "LittlerootTown",
            inside: "LittlerootTown_BrendansHouse_1F",
            route: "Route101",
            cave: "GraniteCave_1F",
        },
        Game::Firered => Places {
            town: "PalletTown_Frlg",
            inside: "PalletTown_PlayersHouse_1F_Frlg",
            route: "Route1_Frlg",
            cave: "MtMoon_1F_Frlg",
        },
    }
}

const CAVE: &str = "CuevaPrueba";
const ARENA: &str = "TorneoPrueba";

/// Caves like one of the game's until their group has no room, and one more. A group of maps holds 127 (a door
/// cannot lead to the next one), so that last cave opens a group of its own, which the game has to compile
/// like any other.
fn full_group(run: &Run, cave: &str) -> Check {
    let (host, root) = (&run.host, run.root());
    let group_of = |name: &str| -> Result<(String, usize), String> {
        let maps = map::list(host, root).named("lista de mapas")?;
        let found = maps.iter().find(|m| m.name == name).ok_or_else(|| format!("falta el mapa {name}"))?;
        Ok((found.group.clone(), maps.iter().filter(|m| m.group == found.group).count()))
    };
    let (group, size) = group_of(cave)?;
    let room = 127usize.checked_sub(size).ok_or_else(|| format!("el grupo {group} ya tiene {size} mapas"))?;
    let name = |i: usize| format!("{CAVE}{i}");
    for i in 0..=room {
        let new = NewMap {
            name: name(i),
            title: None,
            width: 8,
            height: 8,
            template: cave.into(),
            group: None,
            copy: false,
            own: false,
            own_group: None,
        };
        mapedit::create(host, root, &new).named(&name(i))?;
    }
    let ((full, size), (next, _)) = (group_of(cave)?, group_of(&name(room))?);
    if full != group || size != 127 || next != format!("{group}_2") {
        return Err(format!("el grupo {full} queda con {size} mapas y la cueva que no cabía está en {next}"));
    }
    let end = |map: String| DoorEnd { map, x: 3, y: 3, elevation: 0 };
    mapedit::link_doors(host, root, &end(name(0)), &end(name(room))).named("puerta")?;
    say(&format!(
        "{room} cuevas nuevas llenan el grupo {group} (127 mapas) y la siguiente abre el grupo {next}, con una puerta entre las dos"
    ));
    Ok(())
}

/// The first of `wanted` the project has, or the `n`th thing it has.
fn pick(all: &[gamedata::Choice], wanted: &[&str], n: usize) -> Result<String, String> {
    let known = wanted.iter().find(|id| all.iter().any(|c| c.id == **id)).map(|id| id.to_string());
    known.or_else(|| all.get(n).map(|c| c.id.clone())).ok_or_else(|| format!("el proyecto no tiene {wanted:?}"))
}

/// Tiles of a map the player can stand on, with nothing of the game's on them: the nearest to its middle first.
fn open_tiles(run: &Run, name: &str) -> Result<Vec<(i64, i64)>, String> {
    let v = map::render(&run.host, run.root(), name).named(name)?;
    let (w, h) = (v.width as i64, v.height as i64);
    let taken: Vec<(i64, i64)> = v.events.iter().map(|e| (e.x, e.y)).collect();
    let free = |x: i64, y: i64| {
        let i = (y * w + x) as usize;
        v.walk.get(i).is_some_and(|b| b >> 4 == 0) && v.door.get(i).copied().unwrap_or(0) == 0
    };
    let mut tiles: Vec<(i64, i64)> = (1..h - 1)
        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| free(x, y) && !taken.contains(&(x, y)))
        .collect();
    tiles.sort_by_key(|&(x, y)| ((x - w / 2).abs() + (y - h / 2).abs(), y, x));
    if tiles.is_empty() {
        return Err(format!("{name} no tiene suelo libre"));
    }
    Ok(tiles)
}

// ---------------------------------------------------------------- the stages of the route

/// What the title screen has behind the logo.
#[derive(Clone, Copy, PartialEq)]
enum Behind {
    /// The game's own drawing in other colours, nothing that says how to start, and no song.
    Tinted,
    /// A picture of the person's, their words and a song of the game.
    Picture,
}

/// Stage 1: the person's logo, over the name of the version or without it, what is behind it and no opening scenes.
fn own_title(run: &Run, behind: Behind) -> Check {
    let v = cover::view(&run.host, &run.project).named("portada")?;
    if !v.available {
        say("portada: la de este motor no se puede cambiar");
        return Ok(());
    }
    let mine = cover::Cover { skip_intro: true, own_logo: true, ..Default::default() };
    let (mine, said) = match behind {
        Behind::Tinted => {
            let music = Some("MUS_DUMMY".to_string());
            let mine = cover::Cover { back: cover::Back::Tint, tint: 210, start: Some(String::new()), music, ..mine };
            (mine, "el fondo del juego en otros colores, con el nombre de la versión, sin letras y sin música")
        }
        Behind::Picture => {
            let data = gamedata::load(&run.host, run.root()).named("datos del juego")?;
            let (music, start) = (Some(pick(&data.music, &["MUS_SURF"], 0)?), Some("Pulsa Start, ¿vale?".to_string()));
            let mine = cover::Cover { back: cover::Back::Mine, hide_version: true, start, music, ..mine };
            (mine, "una imagen de fondo, letras propias, otra música y sin el nombre de la versión")
        }
    };
    let images = cover::Images { logo: Some(&logo()), picture: Some(&landscape()) };
    cover::save(&run.host, &run.project, &mine, images).named("portada")?;
    say(&format!("portada: logo propio, {said}, y sin la intro"));
    Ok(())
}

/// The title screen of the game that has been compiled, against the one Forge shows before compiling.
fn title_as_shown(run: &Run, built: &Option<Built>) -> Check {
    let Some(built) = built else { return Ok(()) };
    let mine = cover::load(&run.host, run.root()).named("portada")?;
    let want = cover::preview(&run.host, &run.project, &mine, cover::Images::default()).named("portada")?.png;
    let want = pixels(&want)?;
    // Which points of the screen are as Forge shows them after so many frames. The emulator's screen and Forge's
    // round a colour of the game in the same way, or almost. A game made to be tested has a sign of the engine's in
    // the corner, «SELECT», that the exported one has not.
    let sign = |i: usize| i / 240 < 16 && i % 240 >= 176;
    let same = |frames: u32| -> Result<Vec<bool>, String> {
        let shot = boot::untouched(&run.host, &built.rom, frames).named("pantalla de título")?;
        let now = pixels(&std::fs::read(run.host.host_path(&shot)).named(&shot)?)?;
        let near = |a: &[u8; 3], b: &[u8; 3]| (0..3).all(|c| a[c].abs_diff(b[c]) <= 8);
        Ok(now.iter().zip(&want).enumerate().map(|(i, (a, b))| sign(i) || near(a, b)).collect())
    };
    // It comes little by little, the words go on and off and things move: the moment that looks the most like it,
    // first by steps and then around the best of them.
    let mut best = (0, 240, Vec::new());
    for closer in [false, true] {
        let (from, to, step) = if closer { (best.1 - 34, best.1 + 34, 2) } else { (240, 1500, 35) };
        for frames in (from..=to).step_by(step) {
            let points = same(frames)?;
            let many = points.iter().filter(|same| **same).count();
            if many > best.0 {
                best = (many, frames, points);
            }
        }
    }
    let (many, frames, points) = best;
    let percent = many as f32 * 100.0 / want.len() as f32;
    say(&format!("portada: a los {frames} fotogramas, el {percent:.1} % de la pantalla es como Forge la enseña"));
    // A picture is still, and there the words have to be seen too: every strip of eight lines counts. The game's own
    // drawing moves and glows; in its own colours, less than half of it would be the same.
    let strips: Vec<usize> = points.chunks(240 * 8).map(|line| line.iter().filter(|same| !**same).count()).collect();
    let right = match mine.back {
        cover::Back::Mine => strips.iter().all(|wrong| *wrong <= 240 * 8 / 10),
        _ => percent >= 60.0,
    };
    if right {
        return Ok(());
    }
    for (n, wrong) in strips.iter().enumerate() {
        println!("  líneas {:3} a {:3}: {wrong:4} puntos distintos", n * 8, n * 8 + 7);
    }
    Err(format!("la pantalla de título del juego no es la que Forge enseña: solo el {percent:.1} %"))
}

/// The pixels of a picture of the screen.
fn pixels(bytes: &[u8]) -> Result<Vec<[u8; 3]>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().named("imagen de la pantalla")?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("imagen de la pantalla")?];
    let info = reader.next_frame(&mut buf).named("imagen de la pantalla")?;
    if (info.width, info.height) != (240, 160) {
        return Err(format!("la imagen de la pantalla es de {}×{}", info.width, info.height));
    }
    Ok(buf[..info.buffer_size()].chunks_exact(info.color_type.samples()).map(|p| [p[0], p[1], p[2]]).collect())
}

/// Stage 2: every word of the menus, the colour behind the first one and the options of a new game.
/// The Pokédex and the PokéNav are there from the first step, or `never`.
fn own_menus(run: &Run, never: bool) -> Check {
    let v = menus::view(&run.host, &run.project).named("menús")?;
    if !v.available {
        say("menús: los de este motor no se pueden cambiar");
        return Ok(());
    }
    let when = if never { When::Never } else { When::Start };
    let mut mine = Menus {
        backdrop: Some("#204868".into()),
        pokedex: when,
        pokenav: if v.pokenav { when } else { When::Story },
        frame: (v.frames >= 2).then_some(2),
        text_speed: v.speeds.contains(&Speed::Fast).then_some(Speed::Fast),
        stereo: true,
        battle_set: true,
        no_battle_scene: true,
        ..Default::default()
    };
    for (id, word) in WORDS.iter().filter(|(id, _)| v.words.iter().any(|w| w.id == *id)) {
        mine.words.insert(id.to_string(), word.to_string());
    }
    let kept = menus::save(&run.host, &run.project, &mine).named("menús")?;
    if kept.words.len() != WORDS.len() {
        return Err(format!("menús: se guardan {} palabras de {}", kept.words.len(), WORDS.len()));
    }
    let entries = if never { "sin Pokédex" } else { "con la Pokédex desde el principio" };
    say(&format!("menús: {} palabras propias, otro color de fondo, otras opciones, {entries}", kept.words.len()));
    Ok(())
}

/// Stages 3 and 4: where the player appears and with what, the speech and who the player is.
fn own_new_game(run: &Run, start: Start, hero: Option<Hero>, speech: bool) -> Check {
    let v = newgame::view(&run.host, &run.project).named("partida nueva")?;
    let data = gamedata::load(&run.host, run.root()).named("datos del juego")?;
    let own = own_species(run)?;
    let species = pick(&data.species, &[own.first().map_or("SPECIES_PIKACHU", String::as_str)], 0)?;
    let mut mine = NewGame {
        start: Some(start.clone()),
        money: Some(12345),
        running_shoes: true,
        first_mon: Some(FirstMon { species, level: 30 }),
        ..Default::default()
    };
    // Only the engine with a speech Forge knows can change it or do without it.
    if !v.speech.is_empty() {
        if speech {
            let said = SPEECH.iter().filter(|(id, _)| v.speech.iter().any(|t| t.id == *id));
            mine.speech = said.map(|(id, text)| (id.to_string(), text.to_string())).collect();
        }
        mine.hero = hero;
    }
    let kept = newgame::save(&run.host, &run.project, &mine).named("partida nueva")?;
    if speech && kept.speech.len() != v.speech.len() {
        return Err(format!("partida nueva: se guardan {} textos de {}", kept.speech.len(), v.speech.len()));
    }
    let who = match &kept.hero {
        Some(Hero { name: Some(name), rival: Some(rival), .. }) => {
            format!("sin profesor, se llama {name} y su rival {rival}")
        }
        Some(Hero { name: Some(name), .. }) => format!("sin profesor, se llama {name}"),
        Some(_) if v.rival => "sin profesor, el nombre y el del rival los escribe quien juega".to_string(),
        Some(_) => "sin profesor, el nombre lo escribe quien juega".to_string(),
        None if kept.speech.is_empty() => "con el discurso del juego".to_string(),
        None => format!("con {} textos propios en el discurso", kept.speech.len()),
    };
    say(&format!(
        "partida nueva: empieza en {} ({}, {}), con dinero, zapatillas y un Pokémon; {who}",
        start.map, start.x, start.y
    ));
    Ok(())
}

/// A tile of the game's first town to start on.
fn game_start(run: &Run) -> Result<Start, String> {
    let town = places(run.game()).town;
    let (x, y) = open_tiles(run, town)?[0];
    Ok(Start { map: town.to_string(), x, y })
}

/// The player of a game without its professor, and the rival in the game whose professor asks for them too.
fn player(run: &Run, girl: bool, name: &str) -> Hero {
    Hero { girl, name: Some(name.into()), rival: (run.game() == Game::Firered).then(|| "Rufo".into()) }
}

/// Whether this game's speech can be changed, and with it left out.
fn has_speech(run: &Run) -> Result<bool, String> {
    Ok(!newgame::view(&run.host, &run.project).named("partida nueva")?.speech.is_empty())
}

// ---------------------------------------------------------------- the parts

/// A project nobody has touched is the game as it came.
fn original(run: &mut Run) -> Check {
    let built = run.compile(Kind::Normal)?;
    if let Some(files) = run.changed()? {
        say(&format!("archivos del motor cambiados: {files:?}"));
        if let Some(other) = files.iter().find(|f| f.as_str() != "data/event_scripts.s") {
            return Err(format!("un proyecto sin tocar cambia {other}"));
        }
    }
    run.same_as_original(&built, "un proyecto sin tocar")?;
    if let Some(b) = &built {
        run.original.get_or_insert_with(|| b.sha.clone());
        run.as_it_came = std::fs::read(run.host.host_path(&b.rom)).named(&b.rom)?;
    }
    run.boots(&built)?;
    // Compiling again with nothing changed has nothing to compile.
    if let (Some(first), Some(again)) = (&built, run.compile(Kind::Normal)?) {
        if again.sha != first.sha {
            return Err("compilar dos veces seguidas da dos juegos distintos".into());
        }
        if again.c + again.data > 0 {
            return Err(format!(
                "compilar otra vez sin cambiar nada vuelve a compilar {} archivos de C y {} de datos",
                again.c, again.data
            ));
        }
    }
    Ok(())
}

/// The first four stages of the route, each «a mi manera».
fn stages(run: &mut Run) -> Check {
    own_title(run, Behind::Picture)?;
    own_menus(run, false)?;
    own_new_game(run, game_start(run)?, None, true)?;
    let built = run.compile(Kind::Normal)?;
    run.boots(&built)?;
    title_as_shown(run, &built)
}

/// The game's own title screen in other colours, menus that never show the Pokédex and, where the game can start
/// without its professor, a player the person names.
fn no_professor(run: &mut Run) -> Check {
    own_title(run, Behind::Tinted)?;
    own_menus(run, true)?;
    let hero = has_speech(run)?.then(|| player(run, true, "Luna"));
    own_new_game(run, game_start(run)?, hero, false)?;
    let built = run.compile(Kind::Normal)?;
    run.boots(&built)?;
    title_as_shown(run, &built)
}

/// No professor, and the player types the name on the game's own screen, and the rival's on the next one.
fn typed_name(run: &mut Run) -> Check {
    if !has_speech(run)? {
        say("este motor no puede empezar sin su profesor");
        return Ok(());
    }
    own_new_game(run, game_start(run)?, Some(Hero { girl: false, name: None, rival: None }), false)?;
    let built = run.compile(Kind::Normal)?;
    run.boots(&built)
}

/// Everything back «como el juego original»: the game is the original again.
fn back(run: &mut Run) -> Check {
    cover::save(&run.host, &run.project, &cover::Cover::default(), Default::default()).named("portada")?;
    menus::save(&run.host, &run.project, &Menus::default()).named("menús")?;
    newgame::save(&run.host, &run.project, &NewGame::default()).named("partida nueva")?;
    say("portada, menús y partida nueva: como el juego original");
    let built = run.compile(Kind::Normal)?;
    if let Some(files) = run.changed()? {
        say(&format!("archivos del motor cambiados: {files:?}"));
        // What Forge added to the engine's code stays, switched off; the rest is as it came.
        let code = hooks::patched_files();
        if let Some(other) = files.iter().find(|f| f.as_str() != "data/event_scripts.s" && !code.contains(&f.as_str()))
        {
            return Err(format!("al volver al juego original, {other} no queda como venía"));
        }
    }
    // Its own files go: the game is not put together the same with one more, even with nothing in it.
    if let Some(left) = [hooks::SCENES_FILE, hooks::PICTURE_FILE].iter().find(|f| run.host.file(run.root(), f).exists())
    {
        return Err(format!("al volver al juego original se queda {left}"));
    }
    run.same_as_original(&built, "volver al juego original")?;
    run.boots(&built)
}

/// Shops, badges, people in the way, signs, things on the ground, a PC and where whoever loses wakes up, in the maps
/// of the game: they are in the game that comes out, and out again leave it as it came.
fn shops_and_signs(run: &mut Run) -> Check {
    let before = run.changed()?;
    cosas::poner(&run.host, &run.project)?;
    say("una tienda que crece, un líder con medalla, dos guardias, quien cura, dos casillas que no dejan pasar, un cartel, dos objetos, un PC y algo que mirar");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        cosas::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego está todo, donde lo busca el motor");
    }
    run.boots(&built)?;
    cosas::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    if let (Some(before), Some(files)) = (before, run.changed()?) {
        let code = hooks::patched_files();
        if let Some(other) = files.iter().find(|f| !before.contains(f) && !code.contains(&f.as_str())) {
            return Err(format!("al quitar tiendas, carteles y objetos, {other} no queda como venía"));
        }
    }
    run.same_as_original(&built, "quitar tiendas, carteles y objetos")
}

/// The game's Pokémon, moves and items, new ones, and the rules, changed: they are in the game that comes out, and
/// given back leave it as it came.
fn made_of(run: &mut Run) -> Check {
    let before = run.changed()?;
    datos::poner(&run.host, &run.project)?;
    say("dos Pokémon, un movimiento y un objeto del juego cambiados; dos movimientos, dos objetos y un Pokémon nuevos; las reglas");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        datos::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego está todo lo que se ha cambiado, donde lo busca el motor");
    }
    run.boots(&built)?;
    datos::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    if let (Some(before), Some(files)) = (before, run.changed()?) {
        let code = hooks::patched_files();
        if let Some(other) = files.iter().find(|f| !before.contains(f) && !code.contains(&f.as_str())) {
            return Err(format!("al devolver los datos del juego, {other} no queda como venía"));
        }
    }
    if run.host.file(run.root(), hooks::RULES_FILE).exists() {
        return Err(format!("al devolver las reglas se queda {}", hooks::RULES_FILE));
    }
    run.same_as_original(&built, "devolver los datos del juego")
}

/// What the game brings, changed and emptied: it is in the game that comes out, and given back leaves it as it came.
fn what_it_brings(run: &mut Run) -> Check {
    let before = run.changed()?;
    base::poner(&run.host, &run.project)?;
    say("gente, carteles y entrenadores del juego cambiados, y un lugar vacío");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        base::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego está todo lo que se ha cambiado, y no está lo que se ha quitado");
    }
    run.boots(&built)?;
    base::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    if let (Some(before), Some(files)) = (before, run.changed()?) {
        let code = hooks::patched_files();
        if let Some(other) = files.iter().find(|f| !before.contains(f) && !code.contains(&f.as_str())) {
            return Err(format!("al devolver lo que trae el juego, {other} no queda como venía"));
        }
    }
    run.same_as_original(&built, "devolver lo que trae el juego")
}

/// A copy of the project, a test that starts after a chapter with a team and things in the bag, and back to the copy:
/// what the test puts is in its game and in no other.
fn copies_and_moments(run: &mut Run) -> Check {
    let before = run.changed()?;
    let (spot, moment) = copias::poner(&run.host, &run.project)?;
    say(&format!(
        "una copia, un capítulo y una situación con nombre; se prueba en {} ({}, {})",
        spot.map, spot.x, spot.y
    ));
    let built = run.compile(Kind::TestAs(&spot, &moment))?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        copias::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("la prueba empieza con su equipo, sus medallas, su bolsa y el capítulo hecho");
    }
    run.boots(&built)?;
    copias::quitar(&run.host, &run.project)?;
    say("el proyecto en un archivo, y vuelta a la copia de antes");
    if moved(&before, &run.changed()?) {
        return Err("al volver a la copia, los archivos del motor no quedan como estaban".into());
    }
    let built = run.compile(Kind::Normal)?;
    run.same_as_original(&built, "volver a una copia")
}

/// Songs, cries and the music of the battles: in, found inside the game, and out again without leaving anything.
fn own_sounds(run: &mut Run) -> Check {
    // Forge's own code goes in the engine the first time that a game is prepared with a title screen of one's own, and
    // it stays, switched off: it is not of this part.
    let title = cover::view(&run.host, &run.project).named("portada")?.settings;
    for one in [cover::Cover { music: Some("MUS_SURF".into()), ..title.clone() }, title] {
        cover::save(&run.host, &run.project, &one, Default::default()).named("portada")?;
        build::prepare(&run.host, &run.project, Kind::Normal).named("preparar")?;
    }
    let before = sonido::estado(&run.host, &run.project)?;
    sonido::poner(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    if let Some(built) = &built {
        let rom = run.host.host_path(&built.rom);
        let map = std::fs::read(rom.with_extension("map")).named("el mapa del juego")?;
        sonido::comprobar(&std::fs::read(&rom).named(&built.rom)?, &String::from_utf8_lossy(&map))?;
    }
    run.boots(&built)?;
    sonido::quitar(&run.host, &run.project)?;
    build::prepare(&run.host, &run.project, Kind::Normal).named("preparar")?;
    let after = sonido::estado(&run.host, &run.project)?;
    let other = |(file, was): &(&String, &u64)| after.get(*file) != Some(was);
    let left: Vec<&String> = before.iter().filter(other).map(|f| f.0).collect();
    let more: Vec<&String> = after.keys().filter(|file| !before.contains_key(*file)).collect();
    if !left.is_empty() || !more.is_empty() {
        return Err(format!("al quitar la música no quedan como estaban {left:?} y sobran {more:?}"));
    }
    say("sin música, gritos ni combates propios, los archivos quedan como estaban");
    Ok(())
}

/// An opening of the person's and an ending that a scene plays: they are in the game and look the way Forge shows
/// them, and without them the game is the original one.
fn own_movies(run: &mut Run) -> Check {
    let before = run.changed()?;
    intro::poner(&run.host, &run.project)?;
    say("una intro propia, y dos películas seguidas en una escena: una a mitad y otra al final");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        intro::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say(&format!("intro: {}", intro::se_ve(&run.host, &run.project, &b.rom, forge_core::movie::INTRO)?));
    }
    run.boots(&built)?;
    // From the place where the scene starts: the second one only comes if the first one gives the game back.
    let spot = intro::sitio(&run.host, &run.project)?;
    let built = run.compile(Kind::Test(&spot))?;
    if let Some(b) = &built {
        for id in [intro::BETWEEN, intro::LAST] {
            say(&format!("{id}: {}", intro::se_ve(&run.host, &run.project, &b.rom, id)?));
        }
    }
    run.boots(&built)?;
    intro::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    if let (Some(before), Some(files)) = (before, run.changed()?) {
        // The line that brings in the scenes stays, and there is nothing in them.
        let code = [hooks::patched_files(), vec!["data/event_scripts.s"]].concat();
        if let Some(other) = files.iter().find(|f| !before.contains(f) && !code.contains(&f.as_str())) {
            return Err(format!("sin películas, {other} no queda como venía"));
        }
    }
    if run.host.file(run.root(), "src/forge_pelicula.c").exists() {
        return Err("sin películas se queda el código que las pone".into());
    }
    run.same_as_original(&built, "quitar las películas")
}

/// A drawing with stripes across every pose and colours no other one has: what is looked for in the game later.
/// `n`: another number, another drawing.
fn striped(opened: &Opened, n: usize) -> Sheet {
    let mut sheet = opened.sheet.clone();
    let most = if opened.colours == Colours::Print { 1 } else { 15 };
    for (p, pose) in sheet.poses.iter_mut().enumerate() {
        let w = sheet.width;
        let point = |(i, c): (usize, char)| match (i % w + (i / w) * (1 + n % 3) + p) % 7 {
            0 => char::from_digit((1 + (i / w + n) % most) as u32, 16).unwrap_or('1'),
            _ => c,
        };
        *pose = pose.char_indices().map(point).collect();
    }
    match opened.colours {
        Colours::Free => {
            let made = |by: usize| {
                let one = |i: usize| [i * 16, (i * 5 + n * 3 + by) % 32 * 8, (i * 11 + n * 7) % 32 * 8];
                (0..16).map(|i| one(i).map(|v| v as u8)).collect::<Vec<_>>()
            };
            sheet.colours = made(0);
            sheet.shiny = sheet.shiny.map(|_| made(13));
        }
        Colours::Lists => {
            let list = (sheet.list.unwrap_or(0) + 1) % opened.lists.len();
            sheet.colours = opened.lists[list].clone();
            sheet.list = Some(list);
        }
        Colours::Print => {}
    }
    sheet
}

/// The same for something of the films. The big ones are made of squares of 8×8 points, and only so many different
/// ones fit: a cross in each of them, the same seen in a mirror, does not make them more. The ones that move are
/// striped.
fn crossed(opened: &Opened, n: usize) -> Result<Sheet, String> {
    let film = opened.film.as_ref().ok_or("no es de una película")?;
    let mut sheet = opened.sheet.clone();
    let mut poses = sheet.points().named("los puntos")?;
    let w = sheet.width;
    for pose in &mut poses {
        for corner in (0..pose.len()).filter(|i| (i % w).is_multiple_of(8) && (i / w).is_multiple_of(8)) {
            let square = || (0..64).map(|k| corner + k / 8 * w + k % 8);
            // Each square has the colours of one list.
            let list = square().map(|i| pose[i] / 16).max().unwrap_or(0);
            for i in square().filter(|i| [3, 4].contains(&(i % w % 8)) || [3, 4].contains(&(i / w % 8))) {
                pose[i] = list * 16 + 1 + (n % 11) as u8;
            }
        }
    }
    sheet.put(&poses);
    if opened.colours == Colours::Free {
        let dye = |list: &mut Vec<[u8; 3]>, by: usize| {
            for (i, c) in list.iter_mut().enumerate().filter(|(i, _)| i % 16 != 0 && !film.fixed.contains(i)) {
                let k = i % 16;
                let by = by + i / 16 * 5;
                *c = [k * 16, (k * 5 + n * 3 + by) % 32 * 8, (k * 11 + n * 7) % 32 * 8].map(|v| v as u8);
            }
        };
        dye(&mut sheet.colours, 1);
        sheet.looks.iter_mut().enumerate().for_each(|(k, look)| dye(look, 14 + k));
    }
    Ok(sheet)
}

/// Draws over something of the game, or of a Pokémon of the person's own, and looks at it as it was left.
/// `apart`: with colours of its own from now on, where they were everybody's.
fn redraw(run: &Run, subject: &Subject, n: usize, apart: bool) -> Check {
    let (host, root) = (&run.host, run.root());
    let what = format!("dibujar {subject:?}");
    let was = drawings::open(host, root, subject).named(&what)?;
    let sheet = if was.film.is_some() { crossed(&was, n)? } else { striped(&was, n) };
    drawings::save(host, root, subject, &sheet, apart).named(&what)?;
    let now = drawings::open(host, root, subject).named(&what)?;
    // The game sets some of the colours of the films by itself, and they are not anybody's to draw.
    let its = |i: usize| i.is_multiple_of(16) || now.film.as_ref().is_some_and(|f| f.fixed.contains(&i));
    let five = |list: &[[u8; 3]]| -> Vec<_> {
        list.iter().enumerate().filter(|(i, _)| !its(*i)).map(|(_, c)| c.map(|v| v >> 3)).collect()
    };
    // Two squares that are the same one in the game are drawn once, and the last one stays.
    let twins = now.film.as_ref().is_some_and(|f| !f.twins.is_empty());
    let looks = now.sheet.looks.iter().zip(&sheet.looks).all(|(a, b)| five(a) == five(b));
    let points = twins || now.sheet.poses == sheet.poses;
    let colours = five(&now.sheet.colours) == five(&sheet.colours);
    if !points || !looks || !colours || !now.changed {
        return Err(format!(
            "{what}: no queda como se dibujó (posturas: {points}, colores: {colours}, los de otros momentos: {looks}, cambiado: {})",
            now.changed
        ));
    }
    Ok(())
}

/// The points of a pose as the game keeps them: in squares of eight by eight, `bits` for each point.
fn squares(sheet: &Sheet, pose: usize, bits: usize) -> Vec<u8> {
    let points: Vec<u8> = sheet.poses[pose].chars().map(|c| c.to_digit(16).unwrap_or(0) as u8).collect();
    let mut out = Vec::new();
    for y in (0..sheet.height).step_by(8) {
        for x in (0..sheet.width).step_by(8) {
            for row in 0..8 {
                let line = &points[(y + row) * sheet.width + x..][..8];
                out.extend(line.chunks(8 / bits).map(|c| c.iter().rev().fold(0u8, |byte, p| byte << (bits % 8) | p)));
            }
        }
    }
    out
}

/// Which of these pieces are nowhere in `rom`. Of each one, any of its forms will do.
fn missing_in(rom: &[u8], pieces: &[(String, Vec<Vec<u8>>)]) -> Vec<String> {
    // All of them are looked for in one go over the game, by the four bytes of each with most in them: many start
    // with nothing, and nothing is what there is most of in a game.
    let four = |at: &[u8]| u32::from_le_bytes([at[0], at[1], at[2], at[3]]);
    let rich = |at: &[u8]| at[..4].iter().collect::<std::collections::BTreeSet<_>>().len();
    let mut wanted: HashMap<u32, Vec<(usize, usize, &[u8])>> = HashMap::new();
    let mut may_be = vec![false; 1 << 16];
    for (n, form) in pieces.iter().enumerate().flat_map(|(n, (_, forms))| forms.iter().map(move |f| (n, f))) {
        let at = (0..form.len() - 3).max_by_key(|&i| rich(&form[i..])).unwrap_or(0);
        let key = four(&form[at..]);
        may_be[key as usize & 0xFFFF] = true;
        wanted.entry(key).or_default().push((n, at, form));
    }
    let mut found = vec![false; pieces.len()];
    for i in 0..rom.len().saturating_sub(3) {
        if !may_be[u16::from_le_bytes([rom[i], rom[i + 1]]) as usize] {
            continue;
        }
        for &(n, at, form) in wanted.get(&four(&rom[i..])).map_or(&[][..], Vec::as_slice) {
            found[n] = found[n] || (i >= at && rom[i - at..].starts_with(form));
        }
    }
    pieces.iter().zip(found).filter(|(_, found)| !found).map(|((what, _), _)| what.clone()).collect()
}

/// The colours of the small picture that goes into the game for one of the person's own Pokémon.
fn painted_with(run: &Run, id: &str) -> Result<Vec<[u8; 3]>, String> {
    let name = id.trim_start_matches("SPECIES_FORGE_").to_lowercase();
    let rel = format!("{}/graphics/pokemon/forge/{name}/icon.png", run.root());
    let png = std::fs::read(run.host.host_path(&rel)).named(&rel)?;
    let at = png.windows(4).position(|w| w == b"PLTE").ok_or(format!("{rel}: no tiene lista de colores"))?;
    Ok(png[at + 4..].chunks_exact(3).take(16).map(|c| [c[0], c[1], c[2]]).collect())
}

/// What was drawn is in the game that came out, point by point and colour by colour. The drawings of battles, of
/// items, of the menus, of the films and of the Pokémon that go behind go squeezed: of those, only the colours can be
/// looked for.
fn drawn_in(run: &Run, built: &Option<Built>, subjects: &[Subject]) -> Check {
    let mut pieces: Vec<(String, Vec<Vec<u8>>)> = Vec::new();
    for s in subjects {
        let now = drawings::open(&run.host, run.root(), s).named(&format!("{s:?}"))?;
        let colours = |list: &[[u8; 3]]| -> Vec<u8> {
            let one = |c: &[u8; 3]| c.iter().rev().fold(0u16, |v, &c| v << 5 | (c >> 3) as u16).to_le_bytes();
            list.iter().skip(1).flat_map(one).collect()
        };
        if now.film.is_some() {
            if now.colours == Colours::Free {
                // Each list on its own. The game has the last ones of some in other places, or sets them by itself.
                let lists = std::iter::once(&now.sheet.colours).chain(&now.sheet.looks).flat_map(|l| l.chunks(16));
                for (n, list) in lists.enumerate() {
                    pieces.push((format!("la lista de colores {n} de {s:?}"), vec![colours(&list[..12])]));
                }
            }
            continue;
        }
        let own_icon = match s {
            Subject::Pokemon { id, which: Which::Icon } if id.starts_with("SPECIES_FORGE_") => Some(id),
            _ => None,
        };
        if let Some(id) = own_icon {
            // The small ones share the lists of the menus: what is in the game is the list it was painted with.
            let list = painted_with(run, id)?;
            let near = |a: &[u8; 3], b: &[u8; 3]| (0..3).map(|k| (a[k].abs_diff(b[k]) as u32).pow(2)).sum::<u32>();
            let far = |c: &&[u8; 3]| list[1..].iter().all(|l| near(c, l) > 96 * 96);
            if let Some(c) = now.sheet.colours.iter().skip(1).find(far) {
                return Err(format!("el color {c:?} de {s:?} no se parece a ninguno de los del juego: {list:?}"));
            }
            pieces.push((format!("la lista de colores de {s:?}"), vec![colours(&list)]));
        } else if now.colours == Colours::Free {
            pieces.push((format!("los colores de {s:?}"), vec![colours(&now.sheet.colours)]));
        }
        if let Some(shiny) = &now.sheet.shiny {
            pieces.push((format!("los colores del variocolor de {s:?}"), vec![colours(shiny)]));
        }
        let bits = match s {
            Subject::Pokemon { which: Which::Footprint, .. } => 1,
            Subject::Person { .. } | Subject::Head { .. } | Subject::Berry { .. } => 4,
            _ => continue,
        };
        for pose in 0..now.sheet.poses.len() {
            let points = squares(&now.sheet, pose, bits);
            // A footprint can be kept as what is seen or as what is not.
            let other = (bits == 1).then(|| points.iter().map(|b| !b).collect());
            pieces.push((format!("la postura {pose} de {s:?}"), [Some(points), other].into_iter().flatten().collect()));
        }
    }
    let Some(built) = built else {
        say(&format!("{} trozos dibujados para buscar en el juego compilado", pieces.len()));
        return Ok(());
    };
    let rom = std::fs::read(run.host.host_path(&built.rom)).named(&built.rom)?;
    let missing = missing_in(&rom, &pieces);
    if !missing.is_empty() {
        let some = missing.iter().take(12).cloned().collect::<Vec<_>>().join("; ");
        return Err(format!("no están en el juego {} de los {} trozos dibujados: {some}", missing.len(), pieces.len()));
    }
    say(&format!("dentro del juego están los {} trozos dibujados: posturas y colores", pieces.len()));
    Ok(())
}

/// Draws something of every kind: people of the maps with colours of their own and with everybody's, trainers from
/// the front and from behind, the whole hero, an item, a Pokémon, what grows from two berries, everything of the
/// films, and two people and two trainers who are new.
fn draw_everything(run: &Run) -> Result<Vec<Subject>, String> {
    let (host, root) = (&run.host, run.root());
    let view = drawings::view(host, root).named("dibujos")?;
    if !view.available {
        return Err("en este motor no se puede dibujar a nadie nuevo".into());
    }
    let person = |id: &str| view.people.iter().find(|p| *p == id).map(|id| Subject::Person { id: id.clone() });
    let some = |what: Option<Subject>, name: &str| what.ok_or_else(|| format!("no se puede dibujar {name}"));
    let mut all: Vec<(Subject, bool)> = vec![
        (some(person("OBJ_EVENT_GFX_BOY_1"), "a un chico")?, true),
        (some(person("OBJ_EVENT_GFX_WOMAN_1"), "a una mujer")?, false),
        (
            some(
                view.items.iter().find(|i| *i == "ITEM_POTION").map(|id| Subject::Item { id: id.clone() }),
                "un objeto",
            )?,
            true,
        ),
    ];
    let heroes: Vec<Subject> = view.heroes.iter().flatten().map(|p| p.subject.clone()).collect();
    for behind in [false, true] {
        let is = |s: &&Subject| matches!(s, Subject::Trainer { behind: b, .. } if *b == behind) && !heroes.contains(s);
        if let Some(s) = view.trainers.iter().find(is) {
            all.push((s.clone(), true));
        }
    }
    let species = "SPECIES_BULBASAUR";
    for which in drawings::parts(host, root, species).named(species)? {
        all.push((Subject::Pokemon { id: species.into(), which }, true));
    }
    // The male and the female of the game have the same colours: here, each has its own.
    let both = [Which::Battle, Which::Female];
    all.extend(both.map(|which| (Subject::Pokemon { id: "SPECIES_VENUSAUR".into(), which }, true)));
    all.extend(heroes.iter().map(|s| (s.clone(), true)));
    // The soil, the sprout and two trees.
    let berries = view.berries.iter().step_by((view.berries.len() / 2).max(1)).chain(view.berries.get(1));
    let berries: Vec<Subject> = berries.map(|id| Subject::Berry { id: id.clone() }).collect();
    all.extend(berries.iter().map(|s| (s.clone(), true)));
    let mut films: Vec<Subject> = Vec::new();
    for s in view.films.iter().flat_map(|reel| &reel.pictures) {
        // Some are seen in both films.
        if !films.contains(s) {
            films.push(s.clone());
        }
    }
    all.extend(films.iter().map(|s| (s.clone(), true)));
    for (n, (subject, apart)) in all.iter().enumerate() {
        redraw(run, subject, n + 1, *apart)?;
    }
    let mut out: Vec<Subject> = all.into_iter().map(|(s, _)| s).collect();

    // Somebody new: from one of the game and from nothing.
    let walker = view.walkers.first().ok_or("no hay nadie de quien partir")?;
    let face = view.trainers.iter().find_map(|s| match s {
        Subject::Trainer { id, behind: false } => Some(id.as_str()),
        _ => None,
    });
    let new = [
        (New::Person, Some(walker.as_str()), None, "Forjadora «de prueba»"),
        (New::Person, None, Some((32, 32)), "Gigante */ número 2"),
        (New::Trainer, face, None, "Forjadora en combate"),
        (New::Trainer, None, None, "Sombra"),
    ];
    for (n, (kind, from, size, name)) in new.into_iter().enumerate() {
        let opened = drawings::start(host, root, kind, from, size).named(name)?;
        out.push(drawings::create(host, root, kind, name, &striped(&opened, 60 + n)).named(name)?);
    }
    say(&format!(
        "dibujados {} dibujos: {} del protagonista, {} de bayas, {} de la intro y los créditos y 4 de gente nueva",
        out.len(),
        heroes.len(),
        berries.len(),
        films.len()
    ));
    Ok(out)
}

/// The opening movie of the game that came out shows what was drawn: one of its first big pictures is on the screen at
/// some moment, wherever the camera is over it.
fn film_as_drawn(run: &Run, built: &Option<Built>) -> Check {
    let Some(built) = built else { return Ok(()) };
    let ids: &[&str] = match run.game() {
        Game::Emerald => &["s1_plants", "s1_bushes", "s1_mountains", "s1_leaves"],
        Game::Firered => &["gf_background", "s1_forest", "s1_grass"],
    };
    let mut pictures = Vec::new();
    for id in ids {
        let sheet = drawings::open(&run.host, run.root(), &Subject::Film { id: id.to_string() }).named(id)?.sheet;
        for pose in sheet.points().named(id)? {
            let seen = |&p: &u8| (p % 16 != 0).then(|| sheet.colours[p as usize].map(|v| v >> 3));
            pictures.push((id, sheet.width, pose.iter().map(seen).collect::<Vec<_>>()));
        }
    }
    let (w, h) = (240i64, 160i64);
    let mut best = (0.0f32, "", 0, 0);
    for frames in (200..=1400).step_by(60) {
        let shot = boot::untouched(&run.host, &built.rom, frames).named("intro")?;
        let screen = pixels(&std::fs::read(run.host.host_path(&shot)).named(&shot)?)?;
        let screen: Vec<[u8; 3]> = screen.iter().map(|c| c.map(|v| v >> 3)).collect();
        for (id, width, picture) in &pictures {
            let tall = (picture.len() / width) as i64;
            // How far down the screen its first line is.
            for down in -tall..h {
                let (mut all, mut same) = (0, 0);
                for y in down.max(0)..(down + tall).min(h) {
                    for x in 0..w.min(*width as i64) {
                        if let Some(c) = picture[((y - down) * *width as i64 + x) as usize] {
                            all += 1;
                            same += (screen[(y * w + x) as usize] == c) as u32;
                        }
                    }
                }
                // A third of the screen, at least.
                let part = same as f32 * 100.0 / all.max(1) as f32;
                if all as i64 >= w * h / 3 && part > best.0 {
                    best = (part, id, frames, down);
                }
            }
        }
    }
    let (part, id, frames, down) = best;
    say(&format!(
        "intro: a los {frames} fotogramas se ve «{id}» como se dibujó, desde la línea {down}: el {part:.1} %"
    ));
    // The colours are made up: nothing the game came with is like this, not even a tenth of it.
    if part < 30.0 {
        return Err("la intro del juego no enseña lo que se ha dibujado".into());
    }
    Ok(())
}

/// Whether some file of the engine is not as it was. What Forge added to the engine's code for something the person had
/// stays, switched off: that it does nothing is seen in the game that comes out.
fn moved(before: &Option<Vec<String>>, after: &Option<Vec<String>>) -> bool {
    let code = hooks::patched_files();
    let rest = |files: &Option<Vec<String>>| -> Option<Vec<String>> {
        files.as_ref().map(|files| files.iter().filter(|f| !code.contains(&f.as_str())).cloned().collect())
    };
    rest(before) != rest(after)
}

/// Whole maps with the person's own images: they are in the game that comes out, and given back leave it as it came.
fn own_pieces(run: &mut Run) -> Check {
    // As it is with the project ready to be compiled: what Forge adds by itself is not of these images.
    let ready = build::prepare(&run.host, &run.project, Kind::Normal).named("antes de las piezas")?;
    if !ready.ok {
        return Err(format!("antes de las piezas: {:?}", ready.diagnosis));
    }
    let before = run.changed()?;
    piezas::poner(&run.host, &run.project)?;
    say("tres grupos de imágenes propias; dos mapas enteros unidos, con hierba, agua que se mueve, un camino con orillas, una casa y su borde");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        piezas::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego está cada casilla con lo que tiene que pasar en ella, y el agua se mueve");
    }
    run.boots(&built)?;
    piezas::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!(
            "al quitar las piezas propias, el motor no queda como estaba: {before:?} y ahora {after:?}"
        ));
    }
    run.same_as_original(&built, "quitar las piezas propias")
}

/// What the things of the world are called and how they are seen: all of it is in the game that comes out, and given
/// back leaves it as it came.
fn own_world(run: &mut Run) -> Check {
    // As it is with the project ready to be compiled: what Forge adds by itself is not of this.
    let ready = build::prepare(&run.host, &run.project, Kind::Normal).named("antes del mundo")?;
    if !ready.ok {
        return Err(format!("antes del mundo: {:?}", ready.diagnosis));
    }
    let before = run.changed()?;
    mundo::poner(&run.host, &run.project)?;
    say("las palabras del mundo y el nombre del juego, dos fondos de combate, una clase de entrenador con música y diez dibujos del mundo");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        mundo::comprobar(&run.host, &run.project, &std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego está todo: ninguna palabra de antes, los letreros dibujados con las nuevas, los fondos donde se dijo, la clase con su dinero y su música, y los dibujos punto por punto");
    }
    run.boots(&built)?;
    mundo::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al quitar lo del mundo, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    run.same_as_original(&built, "quitar lo del mundo")
}

/// The words of the options screen and of the battles, and the colours of the game's screens: all of it is in the game
/// that comes out, and given back leaves it as it came.
fn own_screens(run: &mut Run) -> Check {
    let ready = build::prepare(&run.host, &run.project, Kind::Normal).named("antes de los ajustes")?;
    if !ready.ok {
        return Err(format!("antes de los ajustes: {:?}", ready.diagnosis));
    }
    let before = run.changed()?;
    ajustes::poner(&run.host, &run.project)?;
    say("la pantalla de opciones, el menú de los combates y el del Safari con palabras propias, y ocho pantallas del juego de otro color");
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        ajustes::comprobar(&std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("dentro del juego están las palabras, cada una en su menú, y los colores en las listas de cada pantalla");
    }
    run.boots(&built)?;
    ajustes::quitar(&run.host, &run.project)?;
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al quitar los ajustes, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    run.same_as_original(&built, "quitar los ajustes")
}

/// What each of the parts before puts, all of it in the same game: several of them write in the same files of the
/// engine. Then out it goes, in another order, and the game is the original one.
fn at_the_same_time(run: &mut Run) -> Check {
    let (host, project) = (&run.host, &run.project);
    let ready = build::prepare(host, project, Kind::Normal).named("antes de todo a la vez")?;
    if !ready.ok {
        return Err(format!("antes de todo a la vez: {:?}", ready.diagnosis));
    }
    let before = run.changed()?;
    type Part = (&'static str, fn(&Host, &Project) -> Check, fn(&Host, &Project) -> Check);
    let parts: [Part; 9] = [
        ("cosas", cosas::poner, cosas::quitar),
        ("datos", datos::poner, datos::quitar),
        ("lo que trae", base::poner, base::quitar),
        ("sonido", sonido::poner, sonido::quitar),
        ("intro propia", intro::poner, intro::quitar),
        ("piezas", piezas::poner, piezas::quitar),
        ("mundo", mundo::poner, mundo::quitar),
        ("ajustes", ajustes::poner, ajustes::quitar),
        ("orden", orden::poner, orden::quitar),
    ];
    for (name, put, _) in &parts {
        put(host, project).map_err(|e| format!("poner {name} con lo demás: {e}"))?;
        // One at a time too: what the last one leaves is what the next one finds.
        let ready = build::prepare(host, project, Kind::Normal).named(name)?;
        if !ready.ok {
            return Err(format!("con {name} y lo de antes: {:?}", ready.diagnosis));
        }
    }
    say(&format!("a la vez: {}", parts.map(|p| p.0).join(", ")));
    let built = run.compile(Kind::Normal)?;
    if let Some(b) = &built {
        let rom = run.host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        let rom = std::fs::read(&rom).named(&b.rom)?;
        // The ones that look for texts are not asked: the words of the world are other ones now.
        for (name, look) in [
            ("sonido", sonido::comprobar as fn(&[u8], &str) -> Check),
            ("intro propia", intro::comprobar),
            ("piezas", piezas::comprobar),
            ("ajustes", ajustes::comprobar),
            ("orden", orden::comprobar),
        ] {
            look(&rom, &symbols).map_err(|e| format!("{name}, con todo lo demás: {e}"))?;
        }
        mundo::comprobar(host, project, &rom, &symbols).map_err(|e| format!("mundo, con todo lo demás: {e}"))?;
        say(
            "dentro del juego siguen estando la música, las películas, los mapas, lo del mundo, los ajustes y el orden",
        );
    }
    run.boots(&built)?;
    for name in ["sonido", "cosas", "mundo", "intro propia", "ajustes", "datos", "orden", "piezas", "lo que trae"] {
        let (_, _, take) = parts.iter().find(|p| p.0 == name).expect("la parte");
        take(host, project).map_err(|e| format!("quitar {name} con lo demás: {e}"))?;
        let ready = build::prepare(host, project, Kind::Normal).named(name)?;
        if !ready.ok {
            return Err(format!("sin {name}: {:?}", ready.diagnosis));
        }
    }
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al quitarlo todo, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    run.same_as_original(&built, "quitarlo todo")
}

/// Drawings made point by point go into the game as they were drawn, and given back leave it as it came.
fn own_drawings(run: &mut Run) -> Check {
    let (host, root) = (run.host.clone(), run.root().to_string());
    // As it is with the project ready to be compiled: what Forge adds by itself is no drawing.
    let ready = build::prepare(&host, &run.project, Kind::Normal).named("antes de dibujar")?;
    if !ready.ok {
        return Err(format!("antes de dibujar: {:?}", ready.diagnosis));
    }
    let before = run.changed()?;
    let drawn = draw_everything(run)?;
    let built = run.compile(Kind::Normal)?;
    drawn_in(run, &built, &drawn)?;
    run.boots(&built)?;
    film_as_drawn(run, &built)?;

    let view = drawings::view(&host, &root).named("dibujos")?;
    for subject in &view.changed {
        drawings::give_back(&host, &root, subject).named(&format!("devolver {subject:?}"))?;
    }
    for m in &view.mine {
        drawings::remove(&host, &root, m.kind, &m.id).named(&format!("quitar a {}", m.name))?;
    }
    let left = drawings::view(&host, &root).named("dibujos")?;
    if !left.changed.is_empty() || !left.mine.is_empty() {
        return Err(format!("quedan dibujos sin devolver: {:?} {:?}", left.changed, left.mine));
    }
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al devolver los dibujos, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    say(&format!(
        "devueltos {} dibujos y quitadas {} personas: el motor queda como estaba",
        view.changed.len(),
        view.mine.len()
    ));
    run.same_as_original(&built, "devolver los dibujos")?;
    // And once more, for the parts that come next to be played with them.
    draw_everything(run).map(|_| ())
}

/// A made-up creature on nothing: a round body with ears, eyes and paws, in `hue`.
fn creature(hue: [u8; 3], behind: bool) -> Vec<u8> {
    let (w, h) = (64i64, 64i64);
    let mut px = vec![[0u8; 4]; (w * h) as usize];
    let inside = |x: i64, y: i64, cx: i64, cy: i64, rx: i64, ry: i64| {
        (x - cx).pow(2) * ry * ry + (y - cy).pow(2) * rx * rx <= rx * rx * ry * ry
    };
    let shade = |by: i32| hue.map(|c| (c as i32 + by).clamp(8, 248) as u8);
    for y in 0..h {
        for x in 0..w {
            let ear = [(20, 14), (44, 14)].iter().any(|&(cx, cy)| inside(x, y, cx, cy, 5, 10));
            let paw = [(22, 58), (42, 58)].iter().any(|&(cx, cy)| inside(x, y, cx, cy, 6, 4));
            let body = inside(x, y, 32, 38, 21, 20);
            let edge = !inside(x, y, 32, 38, 19, 18);
            let eye = !behind && [(24, 32), (40, 32)].iter().any(|&(cx, cy)| inside(x, y, cx, cy, 2, 4));
            let colour = match () {
                _ if body && eye => [24, 24, 40],
                _ if body && edge => shade(-88),
                _ if body && !behind && inside(x, y, 32, 46, 10, 8) => [248, 232, 200],
                _ if body && x + y > 84 => shade(-40),
                _ if body && x + y < 54 => shade(40),
                _ if body => hue,
                _ if ear || paw => shade(-56),
                _ => continue,
            };
            px[(y * w + x) as usize] = [colour[0], colour[1], colour[2], 255];
        }
    }
    png(w as usize, h as usize, &px)
}

/// What the project knows the person's own Pokémon by.
fn own_species(run: &Run) -> Result<Vec<String>, String> {
    let all = pokemon::load(&run.host, run.root()).named("Pokémon propios")?;
    Ok(all.iter().map(|m| pokemon::constant(&m.id)).collect())
}

/// Eight Pokémon of the person's own: two more than the saved game has room for, so it has to grow. Among them,
/// every way of being drawn and of evolving, and one with everything of its own.
///
/// Returns what of them is drawn by hand.
fn make_pokemon(run: &Run) -> Result<Vec<Subject>, String> {
    let (host, root) = (&run.host, run.root());
    let kit = pokemon::kit(host, root).named("Pokémon propios")?;
    if !kit.available {
        return Err("en este motor no se pueden crear Pokémon".into());
    }
    let base = |id: &str| match kit.bases.iter().any(|b| b == id) {
        true => Ok(id.to_string()),
        false => Err(format!("{id} no puede servir de base")),
    };
    let like = |name: &str, of: &str, look: Look| -> Result<Monster, String> {
        Ok(Monster {
            id: String::new(),
            slot: 0,
            name: name.into(),
            base: base(of)?,
            look,
            hand: Default::default(),
            types: None,
            stats: None,
            abilities: None,
            moves: None,
            dex: None,
            evolves: Vec::new(),
            from: None,
            motion: Default::default(),
        })
    };
    let into = |species: &str, how: How| Evolution { species: species.into(), how };
    let save = |m: Monster, front: Option<&[u8]>, back: Option<&[u8]>| -> Result<Monster, String> {
        let name = m.name.clone();
        pokemon::save(host, root, m, front, back).named(&name)
    };

    // Four with nothing of their own but the look, and the ones that turn into them.
    let dyed = |turn| Look::Dyed { turn, shiny: (turn + 120) % 360 };
    let last = save(like("Brasalón", "SPECIES_CHARIZARD", dyed(200))?, None, None)?;
    let friend = save(like("Mimosín", "SPECIES_CLEFABLE", dyed(90))?, None, None)?;
    let traded = save(like("Trocamón", "SPECIES_MACHAMP", Look::Same)?, None, None)?;
    let green = creature([88, 168, 72], false);
    let mut second = like("Hojarbre", "SPECIES_IVYSAUR", Look::Own { shiny: 180, back: false })?;
    let stone = kit.stones.first().ok_or("el motor no tiene piedras de evolución")?;
    second.evolves = vec![into(&pokemon::constant(&last.id), How::Item { item: stone.clone() })];
    let second = save(second, Some(&green), None)?;

    // One with everything of its own, that one of the game turns into.
    let types: Vec<String> = kit
        .types
        .iter()
        .filter(|t| ["TYPE_FIRE", "TYPE_GRASS"].contains(&t.id.as_str()))
        .map(|t| t.id.clone())
        .collect();
    let learned: Vec<Learned> = (kit.moves.iter().step_by(kit.moves.len() / 12).take(12).enumerate())
        .map(|(n, m)| Learned { level: 1 + n as u32 * 4, id: m.id.clone() })
        .collect();
    let abilities = [0, 1, 2].map(|n| kit.abilities[n * 40 % kit.abilities.len()].id.clone());
    let mut first = like("Ígneo Ñu", "SPECIES_EEVEE", Look::Own { shiny: 60, back: false })?;
    first.types = Some(types);
    first.stats = Some([70, 65, 60, 80, 75, 90]);
    first.abilities = Some(abilities);
    first.moves = Some(learned);
    first.dex = Some(Dex {
        category: "Prueba".into(),
        height: 7,
        weight: 125,
        text: "Lo ha hecho SeCaVa Forge para esta prueba. Si lo ves en la Pokédex, el juego se ha compilado bien."
            .into(),
    });
    first.evolves = vec![
        into(&pokemon::constant(&second.id), How::Level { level: 16 }),
        into(&pokemon::constant(&friend.id), How::Friendship),
        into(&pokemon::constant(&traded.id), How::Trade),
    ];
    first.from = Some(into("SPECIES_DITTO", How::Level { level: 30 }));
    save(first, Some(&creature([224, 112, 56], false)), Some(&creature([224, 112, 56], true)))?;
    // Two are drawn by hand: one is like one of the game but for that, and the other came from an image.
    let clone = save(like("Clon", "SPECIES_PIKACHU", Look::Same)?, None, None)?;
    let mut by_hand = Vec::new();
    for (n, (own, which)) in [
        (&clone, Which::Battle),
        (&clone, Which::Icon),
        (&clone, Which::Footprint),
        (&clone, Which::Follow),
        (&second, Which::Battle),
        (&second, Which::Follow),
    ]
    .into_iter()
    .enumerate()
    {
        let subject = Subject::Pokemon { id: pokemon::constant(&own.id), which };
        redraw(run, &subject, 40 + n, true)?;
        by_hand.push(subject);
    }
    save(like("Fantasmal", "SPECIES_GENGAR", dyed(300))?, None, None)?;
    save(like("Marejada", "SPECIES_GYARADOS", dyed(40))?, None, None)?;

    let v = pokemon::view(host, root).named("Pokémon propios")?;
    if !v.issues.is_empty() || v.pokemon.len() != 8 || v.faces.len() != 8 {
        return Err(format!("salen {} Pokémon, {} caras y problemas: {:?}", v.pokemon.len(), v.faces.len(), v.issues));
    }
    let names: Vec<&str> = v.pokemon.iter().map(|m| m.name.as_str()).collect();
    say(&format!("Pokémon propios: {}; dos, dibujados a mano", names.join(", ")));
    Ok(by_hand)
}

/// Pokémon of the person's own. They go into the engine's own files, so taking them all away has to leave every
/// one of those as it was; and then they are made again for the parts that come next to use them.
fn own_pokemon(run: &mut Run) -> Check {
    let (host, root) = (run.host.clone(), run.root().to_string());
    let ready = |what: &str| -> Check {
        let r = build::prepare(&host, &run.project, Kind::Normal).named(what)?;
        told(&r);
        if r.ok {
            Ok(())
        } else {
            Err(format!("{what}: {:?}", r.diagnosis))
        }
    };
    ready("antes de los Pokémon")?;
    let before = run.changed()?;
    make_pokemon(run)?;
    orden::con_los_propios(&host, &run.project)?;
    ready("con los Pokémon")?;
    let with = run.changed()?;
    for m in pokemon::load(&host, &root).named("Pokémon propios")? {
        pokemon::remove(&host, &root, &m.id).named("quitar un Pokémon")?;
    }
    orden::sin_los_propios(&host, &run.project)?;
    ready("sin los Pokémon")?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al quitar los Pokémon, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    if let (Some(before), Some(with)) = (before, with) {
        if with.len() <= before.len() {
            return Err("los Pokémon propios no han llegado a los archivos del motor".into());
        }
        say(&format!(
            "al quitarlos, los {} archivos del motor que tocaban quedan como estaban",
            with.len() - before.len()
        ));
    }
    let by_hand = make_pokemon(run)?;
    orden::con_los_propios(&host, &run.project)?;
    own_new_game(run, game_start(run)?, None, false)?;
    let built = run.compile(Kind::Normal)?;
    drawn_in(run, &built, &by_hand)?;
    if let Some(b) = &built {
        let rom = host.host_path(&b.rom);
        let symbols = std::fs::read_to_string(rom.with_extension("map")).named("los nombres del juego")?;
        orden::comprobar_propios(&host, &run.project, &std::fs::read(&rom).named(&b.rom)?, &symbols)?;
        say("la Pokédex empieza por los Pokémon propios, en el orden elegido");
    }
    run.boots(&built)
}

/// The tile of the new house a test starts on, and the one in front of it for somebody to stand on.
fn house_spots(run: &Run) -> Result<((i64, i64), (i64, i64)), String> {
    let v = map::render(&run.host, run.root(), HOUSE).named(HOUSE)?;
    let (w, h) = (v.width as i64, v.height as i64);
    let free = |x: i64, y: i64| {
        (0..w).contains(&x)
            && (0..h).contains(&y)
            && v.walk[(y * w + x) as usize] >> 4 == 0
            && v.door.get((y * w + x) as usize).copied().unwrap_or(0) == 0
    };
    // Two tiles of floor one above the other; the nearest to the way out, if there is one.
    let exit = house_exit(&v);
    let mut pairs: Vec<(i64, i64)> =
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| free(x, y) && free(x, y + 1)).collect();
    pairs.sort_by_key(|&(x, y)| exit.map_or(0, |(ex, ey)| (x - ex).abs() + (y + 1 - ey).abs()));
    let (x, y) = *pairs.first().ok_or_else(|| format!("{HOUSE} no tiene suelo libre"))?;
    Ok(((x, y), (x, y + 1)))
}

/// The way out of the copied house: its lowest tile that can take the player to another map.
fn house_exit(v: &map::MapView) -> Option<(i64, i64)> {
    let i = (0..v.door.len()).rev().find(|&i| v.door[i] == 1)?;
    Some(((i % v.width) as i64, (i / v.width) as i64))
}

/// Stage 5 and the workshop of maps: new maps, the brush, a door, connections, own graphics, another size,
/// chapters and people of every kind with a trainer of the person's.
fn maps_and_story(run: &mut Run) -> Check {
    let (host, root) = (run.host.clone(), run.root().to_string());
    let (host, root) = (&host, root.as_str());
    let pl = places(run.game());
    let new = |name: &str, template: &str, size: (usize, usize), copy: bool, own: bool| NewMap {
        name: name.into(),
        title: None,
        width: size.0,
        height: size.1,
        template: template.into(),
        group: None,
        copy,
        own,
        own_group: None,
    };

    // A town on bare ground with the tiles of the game's first one, and something whole painted on it.
    let town_id = mapedit::create(host, root, &new(TOWN, pl.town, (24, 20), false, false)).named(TOWN)?;
    let pal = map::palette(host, root, TOWN).named("pincel")?;
    let entry: HashMap<u16, usize> = pal.ids.iter().enumerate().map(|(e, &id)| (id, e)).collect();
    let is_door = |b: i32| b >= 0 && entry.get(&((b & 0x3FF) as u16)).is_some_and(|&e| pal.door[e] == 1);
    let doors = |p: &forge_core::pieces::Piece| p.blocks.iter().filter(|&&b| is_door(b)).count();
    let (ox, oy) = (3usize, 2usize);
    let house = pal.pieces.iter().find(|p| p.width <= 8 && p.height <= 6 && doors(p) == 1);
    let town_door = match house {
        Some(p) => {
            let cells: Vec<Cell> = (p.blocks.iter().enumerate())
                .filter(|(_, &b)| b >= 0)
                .map(|(i, &b)| Cell { x: ox + i % p.width, y: oy + i / p.width, block: b as u16 })
                .collect();
            mapedit::paint(host, root, TOWN, &cells).named("pintar")?;
            let at = p.blocks.iter().position(|&b| is_door(b)).unwrap_or(0);
            say(&format!("{TOWN}: pintada una pieza entera del juego de {}×{} con su puerta", p.width, p.height));
            (ox + at % p.width, oy + at / p.width)
        }
        None => {
            // No whole house in this kind of place: one loose tile that is a door.
            let e = (0..pal.ids.len()).find(|&e| pal.door[e] == 1).ok_or("el pincel no tiene ninguna puerta")?;
            mapedit::paint(host, root, TOWN, &[Cell { x: ox, y: oy, block: pal.usual[e] }]).named("pintar")?;
            say(&format!("{TOWN}: pintada una puerta suelta"));
            (ox, oy)
        }
    };
    // Loose tiles too: the thing that stops the player the game uses most, along the top edge.
    if let Some(e) = (0..pal.ids.len()).filter(|&e| (pal.usual[e] >> 10) & 3 != 0).max_by_key(|&e| pal.used[e]) {
        let row: Vec<Cell> = (0..24).map(|x| Cell { x, y: 0, block: pal.solid[e] }).collect();
        mapedit::paint(host, root, TOWN, &row).named("pintar")?;
    }

    // The inside of a house, copied from one of the game's, and the door that joins both.
    let house_id = mapedit::create(host, root, &new(HOUSE, pl.inside, (0, 0), true, false)).named(HOUSE)?;
    let inside = map::render(host, root, HOUSE).named(HOUSE)?;
    let (ex, ey) = house_exit(&inside).ok_or_else(|| format!("{HOUSE} no tiene salida"))?;
    mapedit::link_doors(
        host,
        root,
        &DoorEnd { map: TOWN.into(), x: town_door.0 as i64, y: town_door.1 as i64, elevation: 0 },
        &DoorEnd { map: HOUSE.into(), x: ex, y: ey, elevation: 0 },
    )
    .named("puerta")?;
    say(&format!("puerta de {TOWN} ({}, {}) a {HOUSE} ({ex}, {ey}) y vuelta", town_door.0, town_door.1));

    // A route drawn with the person's own graphics, with a picture of theirs as a piece.
    mapedit::create(host, root, &new(ROUTE, pl.route, (20, 16), false, true)).named(ROUTE)?;
    let paint = |piece: &forge_core::pieces::Piece, x: usize, y: usize| {
        let cells: Vec<Cell> = (piece.blocks.iter().enumerate())
            .filter(|(_, &b)| b >= 0)
            .map(|(i, &b)| Cell { x: x + i % piece.width, y: y + i / piece.width, block: b as u16 })
            .collect();
        mapedit::paint(host, root, ROUTE, &cells).named("pintar")
    };
    let solid = |squares: usize| owntiles::Look { walk: vec![0; squares * squares], ..Default::default() };
    let add = |image: &[u8], name: &str, look: &owntiles::Look| {
        owntiles::add(host, root, ROUTE, image, name, false, look).named("gráficos propios")
    };
    let gone = add(&crate_of(2, [120, 88, 160]), "Caja de más", &solid(2))?;
    paint(&gone, 2, 10)?;
    let small = add(&crate_of(1, [200, 96, 64]), "Caja", &solid(1))?;
    paint(&small, 15, 4)?;
    let look = owntiles::Look { walk: vec![2, 2, 2, 0, 0, 0, 0, 0, 0], door: Some(7), ..Default::default() };
    paint(&add(&hut(), "Caseta", &look)?, 8, 5)?;
    // One of them goes and another becomes a bigger one: the set is written again under the one that stays.
    let id = |p: &forge_core::pieces::Piece| p.id.clone().ok_or("una pieza nuestra no dice cuál es");
    let (gone, small) = (id(&gone)?, id(&small)?);
    owntiles::remove(host, root, ROUTE, &gone).named("quitar una pieza")?;
    let big = crate_of(2, [96, 160, 88]);
    let bigger =
        owntiles::change(host, root, ROUTE, &small, &big, "Caja", false, &solid(2)).named("cambiar una pieza")?;
    let now = owntiles::piece(host, root, ROUTE, &id(&bigger)?).named("cambiar una pieza")?;
    let painted: usize = now.maps.iter().map(|m| m.times).sum();
    let left = map::palette(host, root, ROUTE).named("pincel")?.pieces.iter().filter(|p| p.mine.is_some()).count();
    if (now.width, now.height, painted, left) != (2, 2, 1, 2) {
        return Err(format!("cambiar y quitar piezas: {}×{}, {painted} veces, {left} piezas", now.width, now.height));
    }
    let state = owntiles::state(host, root, ROUTE).named("gráficos propios")?;
    say(&format!("{ROUTE}: gráficos propios ({}), con dos piezas nuestras, una cambiada y otra quitada", state.place));

    // The route above the town, and the town beside the game's first one.
    mapedit::connect(host, root, TOWN, "up", ROUTE, 2).named("unir mapas")?;
    let used = mapedit::connections(host, root, pl.town).named("unir mapas")?;
    match ["left", "right"].into_iter().find(|d| used.iter().all(|c| c.direction != *d)) {
        Some(side) => {
            mapedit::connect(host, root, pl.town, side, TOWN, 0).named("unir mapas")?;
            say(&format!("{ROUTE} encima de {TOWN}, y {TOWN} al lado de {} ({side})", pl.town));
        }
        None => say(&format!("{ROUTE} encima de {TOWN}; {} no tiene un lado libre", pl.town)),
    }

    full_group(run, pl.cave)?;

    // People of every kind, one of them a trainer of the person's who challenges on sight.
    let data = gamedata::load(host, root).named("datos del juego")?;
    let kit = trainers::kit(host, root, run.game()).named("entrenadores")?;
    let pic = kit.pics.iter().find(|p| !p.other_game && p.class.is_some()).or(kit.pics.first());
    let pic = pic.ok_or("el proyecto no tiene imágenes de entrenador")?;
    let class = pic.class.clone().or_else(|| kit.classes.first().map(|c| c.id.clone())).ok_or("sin clases")?;
    // Whoever has been drawn before comes out too: the trainer, on the map and in the battle, and the nurse.
    let drawn = drawings::view(host, root).named("dibujos")?.mine;
    let drawn = |kind: New, n: usize| drawn.iter().filter(|m| m.kind == kind).nth(n).map(|m| m.id.clone());
    let pic = drawn(New::Trainer, 0).unwrap_or_else(|| pic.id.clone());
    let sprite = |n: usize| {
        let wanted = ["OBJ_EVENT_GFX_BOY_1", "OBJ_EVENT_GFX_WOMAN_1", "OBJ_EVENT_GFX_NURSE", "OBJ_EVENT_GFX_OLD_MAN"];
        let own = if n % 2 == 0 { drawn(New::Person, n / 2) } else { None };
        own.map_or_else(|| pick(&data.sprites, &wanted[n % 4..n % 4 + 1], n), Ok)
    };
    // The person's own Pokémon fight, are given and appear in the grass like the game's.
    let own = own_species(run)?;
    let mon = |n: usize| {
        let theirs = ["SPECIES_RATTATA", "SPECIES_PIDGEY", "SPECIES_EEVEE", "SPECIES_ZIGZAGOON"][n % 4];
        pick(&data.species, &[own.get(n).map_or(theirs, String::as_str)], n)
    };
    let item = pick(&data.items, &["ITEM_POTION"], 0)?;
    let trainer = data.trainers.first().map(|c| c.id.clone()).ok_or("el proyecto no tiene entrenadores")?;
    let song = pick(&data.music, &["MUS_ENCOUNTER_TWINS"], 0)?;
    let sound = pick(&data.sounds, &["SE_PIN"], 0)?;
    let (tile, front) = house_spots(run)?;
    let town_people = json!({ "npcs": [
        { "id": "leo", "name": "Rival Leo", "sprite": sprite(0)?, "x": 12, "y": 16, "facing": "up",
          "does": { "kind": "battle", "sight": 4,
            "fighter": { "name": "Leo", "pic": pic, "class": class, "skill": "hard",
              "team": [ { "species": mon(0)?, "level": 5 }, { "species": mon(1)?, "level": 6 } ] },
            "intro": "¡Eh, {JUGADOR}! Vamos a probar este combate.",
            "defeat": "¡Vaya! La prueba ha salido bien.",
            "after": "Ya hemos combatido. La prueba sigue." } },
        { "id": "rosa", "name": "Abuela Rosa", "sprite": sprite(1)?, "x": 9, "y": 12, "movement": "look_around",
          "does": { "kind": "say", "texts": [
            "¡Hola, {JUGADOR}! Este pueblo lo ha hecho SeCaVa Forge.",
            "Cada casa y cada persona están aquí de prueba.\n\nSi lees esto, el juego compila." ] } },
        { "id": "cura", "name": "Curandera", "sprite": sprite(2)?, "x": 15, "y": 12, "facing": "left",
          "does": { "kind": "heal", "before": "Deja que cure a tus Pokémon.", "after": "¡Listo! Ya están como nuevos." } },
        { "id": "sabio", "name": "Sabio", "sprite": sprite(3)?, "x": 9, "y": 15, "movement": "wander",
          "does": { "kind": "pokemon", "species": mon(2)?, "level": 10,
            "before": "Toma, cuida de este Pokémon de prueba.", "after": "¿Qué tal os lleváis?" } },
        // A scene made block by block, with every kind of block.
        { "id": "ana", "sprite": sprite(1)?, "x": 15, "y": 15, "scene": [
            { "type": "say", "speaker": "Ana", "text": "¡Hola, {JUGADOR}! Este texto es largo a propósito, para comprobar que se parte bien en líneas.\n\nY esto va en otra caja." },
            { "type": "say", "text": "Sin nombre encima." },
            { "type": "ask", "text": "¿Quieres una cosa de prueba?",
              "yes": [ { "type": "give_item", "item": item, "amount": 2 } ],
              "no": [ { "type": "say", "text": "Vaya." } ] },
            { "type": "choose", "text": "¿Qué prefieres?", "options": [
                { "label": "Compañía", "steps": [ { "type": "give_pokemon", "species": mon(3)?, "level": 5 } ] },
                { "label": "Pelea", "steps": [ { "type": "wild_battle", "species": mon(0)?, "level": 5 } ] },
                { "label": "Nada", "steps": [] } ] },
            { "type": "emote", "who": "self", "emote": "exclamation" },
            { "type": "move", "who": "self", "path": [
                { "kind": "walk", "dir": "left", "times": 2 }, { "kind": "jump", "dir": "up" }, { "kind": "face", "dir": "down" } ] },
            { "type": "move", "who": "player", "path": [ { "kind": "in_place", "dir": "up" } ] },
            { "type": "wait", "seconds": 0.5 },
            { "type": "music", "song": song },
            { "type": "if", "cond": { "type": "defeated", "trainer": trainer },
              "then": [ { "type": "say", "text": "Ya ganaste ese combate." } ],
              "otherwise": [ { "type": "trainer_battle", "trainer": trainer, "defeat_text": "¡Qué fuerte eres!" } ] },
            { "type": "music" },
            { "type": "heal" },
            { "type": "sound", "sound": sound },
            { "type": "shake", "strength": 2 },
            { "type": "set_var", "var": "visitas", "op": "add", "value": 1 },
            { "type": "if", "cond": { "type": "var", "var": "visitas", "cmp": "ge", "value": 3 },
              "then": [ { "type": "say", "text": "¡Vienes mucho!" } ] },
            { "type": "if", "cond": { "type": "flag", "flag": "habló con Ana", "set": true },
              "then": [ { "type": "hide", "npc": "beto" } ], "otherwise": [ { "type": "show", "npc": "beto" } ] },
            { "type": "set_flag", "flag": "habló con Ana", "value": true },
            { "type": "fade", "fade": "to_black" },
            { "type": "fade", "fade": "from_black" }
        ] },
        { "id": "beto", "sprite": sprite(0)?, "x": 17, "y": 15, "movement": "wander", "scene": [
            { "type": "say", "text": "Te llevo dentro de la casa." },
            { "type": "warp", "map": HOUSE, "x": tile.0, "y": tile.1, "transition": "door" }
        ] }
    ]});
    let house_people = json!({ "npcs": [
        { "id": "tendero", "name": "Tendero", "sprite": sprite(3)?, "x": front.0, "y": front.1, "facing": "up",
          "does": { "kind": "item", "item": item, "amount": 3,
            "before": "Toma, un regalo de prueba.", "after": "Ya te lo he dado todo." } }
    ]});
    // And somebody new in a town of the game itself.
    let spare = open_tiles(run, pl.town)?;
    let (nx, ny) = spare[spare.len().min(12) - 1];
    let game_people = json!({ "npcs": [
        { "id": "vecina", "name": "Vecina nueva", "sprite": sprite(1)?, "x": nx, "y": ny, "movement": "look_around",
          "does": { "kind": "say", "texts": ["Antes no vivía aquí. Me ha traído SeCaVa Forge."] } }
    ]});
    for (place, people) in [(TOWN, town_people), (HOUSE, house_people), (pl.town, game_people)] {
        let scenes: scene::MapScenes = serde_json::from_value(people).named("gente")?;
        scene::save_map(host, root, place, &scenes).named("gente")?;
    }
    say(&format!("gente: seis personas en {TOWN} (un entrenador propio), una en {HOUSE} y una en {}", pl.town));

    // The chapters of the story, with their places.
    let chapter = |name: &str, note: &str, places: &[&str]| story::Chapter {
        id: String::new(),
        name: name.into(),
        note: note.into(),
        places: places.iter().map(|p| p.to_string()).collect(),
    };
    let chapters = vec![
        chapter("El pueblo de prueba", "Aquí empieza todo: un combate, una curandera y un regalo.", &[TOWN, HOUSE]),
        chapter("El camino", "", &[ROUTE]),
    ];
    story::save(host, root, &story::Story { format: 0, chapters }).named("historia")?;

    // The game starts in the new town, in front of the trainer.
    let hero = has_speech(run)?.then(|| player(run, false, "Forja"));
    own_new_game(run, Start { map: TOWN.into(), x: 12, y: 12 }, hero, false)?;

    // One map too many, with the person's own graphics and a door to the town, in a chapter: it is taken away, and the
    // game has to compile with the empty tile that is left of it.
    mapedit::create(host, root, &new(SPARE, pl.route, (12, 10), false, true)).named(SPARE)?;
    let doors = || mapedit::warps(host, root, TOWN).named("puerta").map(|d| d.len());
    let had = doors()?;
    let end = |map: &str, x: i64, y: i64| DoorEnd { map: map.into(), x, y, elevation: 0 };
    mapedit::link_doors(host, root, &end(TOWN, 20, 17), &end(SPARE, 5, 5)).named("puerta")?;
    let mut told = story::load(host, root).named("historia")?;
    told.chapters[1].places.push(SPARE.into());
    story::save(host, root, &told).named("historia")?;
    mapedit::remove(host, root, SPARE).named("quitar un mapa")?;
    let there = map::list(host, root).named("mapas")?.iter().any(|m| m.name == SPARE);
    let told = story::load(host, root).named("historia")?.chapters[1].places.contains(&SPARE.to_string());
    if there || told || doors()? != had {
        return Err(format!("{SPARE} no se ha quitado del todo"));
    }
    say(&format!("{SPARE}: creado, unido a {TOWN} con una puerta y quitado"));

    // The town grows on every side, and what stands on it moves with it.
    let plan = mapedit::resize(host, root, TOWN, &Resize { up: 1, down: 1, left: 2, right: 1 }).named("tamaño")?;
    let start = newgame::load(host, root).named("partida nueva")?.start;
    let leo = scene::load_map(host, root, TOWN).named("gente")?.npcs.first().map(|n| (n.x, n.y));
    if (plan.width, plan.height) != (27, 22)
        || start.as_ref().map(|s| (s.x, s.y)) != Some((14, 13))
        || leo != Some((14, 17))
    {
        return Err(format!(
            "al cambiar el tamaño: {}×{}, inicio {start:?}, entrenador {leo:?}",
            plan.width, plan.height
        ));
    }
    say(&format!("{TOWN} crece a {}×{} y el inicio, la gente y la puerta se mueven con él", plan.width, plan.height));

    let issues = mapedit::check(host, root).named("comprobar mapas")?;
    let new = |map: &str| [TOWN, HOUSE, ROUTE].contains(&map) || map.starts_with(CAVE);
    let wrong = |i: &&mapedit::MapIssue| {
        (new(&i.map) && i.code != "connection_other_tiles")
            || i.code == "map_unreadable"
            || i.code.ends_with("_other_game")
    };
    if let Some(bad) = issues.iter().find(wrong) {
        return Err(format!("los mapas tienen un problema: {bad:?}"));
    }
    say(&format!("mapas nuevos: {town_id}, {house_id} y el de {ROUTE}, sin puertas ni uniones rotas"));
    // The town and the route above it are not drawn with the same graphics, and each one shows the edge of the other.
    let odd = issues.iter().filter(|i| i.code == "connection_other_tiles").count();
    say(&format!("{odd} avisos de bordes que se ven con los gráficos del mapa de al lado"));
    broken_way(run, HOUSE)?;

    let labels = wild_pokemon(run)?;
    let names = own_places(run)?;
    let past = tournament(run)?;
    let built = run.compile(Kind::Normal)?;
    if !text_of(run, "include/forge.h")?.contains(&format!("#define FORGE_ENTRENADORES {past}\n")) {
        return Err(format!("el juego no sabe dónde recordar a los {past} entrenadores que no le caben"));
    }
    if built.is_some() {
        let made = text_of(run, PLACES_CODE)?;
        if let Some(gone) = names.iter().find(|n| !made.contains(&format!("\"{n}\""))) {
            return Err(format!("el nombre «{gone}» no ha llegado al juego"));
        }
        say(&format!("los {} nombres de lugar están en el juego compilado", names.len()));
        let made = std::fs::read_to_string(format!("{root}/{WILD_CODE}")).named(WILD_CODE)?;
        if let Some(gone) = labels.iter().find(|l| !made.contains(&format!("{l}[]"))) {
            return Err(format!("los Pokémon salvajes de {gone} no han llegado al juego"));
        }
        say(&format!("las {} listas de Pokémon salvajes están en el juego compilado", labels.len()));
    }
    run.boots(&built)
}

/// More trainers of the person's than the game keeps a «beaten» mark for, so that the last ones take one that nothing
/// uses. A map holds 64 people: as many maps of theirs as it takes. Gives how many are past the marks.
fn tournament(run: &Run) -> Result<usize, String> {
    let (host, root) = (&run.host, run.root());
    let kit = trainers::kit(host, root, run.game()).named("entrenadores")?;
    let pic = kit.pics.iter().find(|p| !p.other_game && p.class.is_some()).ok_or("sin imágenes de entrenador")?;
    let data = gamedata::load(host, root).named("datos del juego")?;
    let (sprite, species) =
        (pick(&data.sprites, &["OBJ_EVENT_GFX_BOY_1"], 0)?, pick(&data.species, &["SPECIES_RATTATA"], 0)?);
    // Leo, in the town, has the first of the marks.
    let (mut left, past) = (kit.room + 3, 4);
    for n in 1.. {
        if left == 0 {
            break;
        }
        let new = NewMap {
            name: format!("{ARENA}{n}"),
            title: None,
            width: 22,
            height: 18,
            template: places(run.game()).town.into(),
            group: None,
            copy: false,
            own: false,
            own_group: None,
        };
        mapedit::create(host, root, &new).named(&new.name)?;
        let people: Vec<serde_json::Value> = (0..left.min(50))
            .map(|i| {
                json!({ "id": format!("rival_{i}"), "name": format!("Rival {i} del torneo {n}"), "sprite": sprite,
                    "x": 1 + 2 * (i % 10), "y": 2 + 3 * (i / 10), "facing": "down",
                    "does": { "kind": "battle", "sight": 0,
                        "fighter": { "name": format!("Rival {i}"), "pic": pic.id, "class": pic.class,
                            "team": [ { "species": species, "level": 5 } ] },
                        "intro": "Vengo al torneo de prueba.", "defeat": "¡Me has ganado!", "after": "Ya me ganaste." } })
            })
            .collect();
        left -= people.len();
        let scenes: scene::MapScenes = serde_json::from_value(json!({ "npcs": people })).named("gente del torneo")?;
        scene::save_map(host, root, &new.name, &scenes).named("gente del torneo")?;
    }
    let room = story::view(host, root).named("historia")?.trainer_room;
    if room < kit.room + past {
        return Err(format!("solo caben {room} entrenadores propios"));
    }
    say(&format!(
        "torneo: {} entrenadores propios, {past} más de los que el juego sabe recordar por sí solo; caben {room}",
        kit.room + past
    ));
    Ok(past)
}

/// The engine's list of the wild Pokémon of each place, and what its tool makes of it.
const WILD: &str = "src/data/wild_encounters.json";
const WILD_CODE: &str = "src/data/wild_encounters.h";

/// Who comes out in the wild, in places of the game and in new ones: in the grass, in the water, fishing and from
/// the rocks, with Pokémon of the person's own among them. It also puts them all as the game has them, and then
/// the engine's list has to be the one that came. Returns what the lists are called in the engine's code.
fn wild_pokemon(run: &Run) -> Result<Vec<String>, String> {
    let (host, root) = (&run.host, run.root());
    let pl = places(run.game());
    let data = gamedata::load(host, root).named("listas")?;
    let mut who = own_species(run)?;
    who.extend(data.species.iter().rev().take(12).map(|c| c.id.clone()));
    let row = |i: usize| Row { species: who[i].clone(), min: 3 + i as u8, max: 5 + i as u8, common: 1 + (i % 5) as u8 };
    let rows = |from: usize, n: usize| (from..from + n).map(row).collect::<Vec<_>>();
    let cave = format!("{CAVE}0");
    let some = |rate, lists| Zone { rate, lists };
    let wanted: Vec<(&str, Way, Zone)> = vec![
        // as many as there is room for, a single one, and nobody
        (pl.route, Way::Land, some(20, vec![rows(0, 12)])),
        (ROUTE, Way::Land, some(36, vec![rows(0, 1)])),
        (&cave, Way::Land, some(10, vec![rows(2, 5)])),
        (pl.cave, Way::Land, some(10, vec![vec![]])),
        (pl.town, Way::Water, some(4, vec![rows(1, 5)])),
        (TOWN, Way::Rocks, some(180, vec![rows(3, 2)])),
        // with a rod nobody has been chosen for
        (pl.town, Way::Fishing, some(20, vec![vec![], rows(0, 3), rows(4, 5)])),
    ];
    let put = |chosen: bool| -> Check {
        for (map, way, zone) in &wanted {
            wild::save(host, root, map, *way, chosen.then(|| zone.clone())).named(map)?;
        }
        let r = build::prepare(host, &run.project, Kind::Normal).named("Pokémon salvajes")?;
        told(&r);
        if r.ok {
            Ok(())
        } else {
            Err(format!("Pokémon salvajes: {:?}", r.diagnosis))
        }
    };
    let text = || std::fs::read_to_string(format!("{root}/{WILD}")).named(WILD);
    let first = text()?;
    put(true)?;
    let with = text()?;
    put(false)?;
    if text()? != first {
        return Err("al volver a los Pokémon salvajes del juego, la lista del motor no queda como venía".into());
    }
    put(true)?;
    if with == first || text()? != with {
        return Err("los Pokémon salvajes no han llegado a la lista del motor".into());
    }
    let entry = |map: &str| -> Result<String, String> {
        let id = map::render(host, root, map).named(map)?.id;
        let all: serde_json::Value = serde_json::from_str(&with).named(WILD)?;
        let mine = all["wild_encounter_groups"][0]["encounters"].as_array().ok_or(WILD)?.iter();
        let red = |e: &&serde_json::Value| {
            let label = e["base_label"].as_str().unwrap_or_default();
            e["map"] == id.as_str() && label.contains("FireRed") == (run.game() == Game::Firered)
        };
        let found = mine.filter(red).find(|e| !e["base_label"].as_str().unwrap_or_default().contains("LeafGreen"));
        let label = found.and_then(|e| e["base_label"].as_str()).ok_or_else(|| format!("{map} no está en {WILD}"))?;
        Ok(label.to_string())
    };
    let mut out = Vec::new();
    for (map, way, zone) in &wanted {
        let list = match way {
            Way::Land => "LandMons",
            Way::Water => "WaterMons",
            Way::Fishing => "FishingMons",
            Way::Rocks => "RockSmashMons",
        };
        if zone.lists.iter().any(|l| !l.is_empty()) {
            out.push(format!("{}_{list}", entry(map)?));
        }
    }
    say(&format!(
        "Pokémon salvajes elegidos en {} sitios, y al volver a los del juego la lista del motor queda como venía",
        wanted.len()
    ));
    Ok(out)
}

/// The engine's list of places, what its tool makes of it and the code that draws their signs.
const PLACES: &str = "src/data/region_map/region_map_sections.json";
const PLACES_CODE: &str = "src/data/region_map/region_map_entries.h";
const SIGNS: &str = "src/map_name_popup.c";

/// What the places are like: names of the person's for a whole town and for new maps, with their sign, music, weather
/// and what can be done there. Those of the game go back to what they were, and then are changed again. Returns the
/// names.
fn own_places(run: &Run) -> Result<Vec<String>, String> {
    let (host, root) = (&run.host, run.root());
    let pl = places(run.game());
    let cave = format!("{CAVE}0");
    let red = run.game() == Game::Firered;
    let frame = |f: &str| (!red).then(|| f.to_string());
    let song = |n: usize| -> Result<Option<String>, String> {
        let all = gamedata::load(host, root).named("listas")?.music;
        Ok(all.iter().rev().nth(n).map(|c| c.id.clone()))
    };
    let named = |text: &str, everywhere| Some(NewName::Written { text: text.into(), everywhere });
    let near = place::view(host, root, pl.route).named(pl.route)?.place;
    let of_the_game = [
        (
            pl.town,
            Change {
                name: named("Villa Forja", true),
                frame: frame("stone"),
                music: song(3)?,
                weather: Some("WEATHER_RAIN".into()),
                ..Default::default()
            },
        ),
        (
            pl.cave,
            Change {
                name: named("Cueva Oscurísima", false),
                dark: Some(true),
                bike: Some(false),
                weather: Some("WEATHER_FOG_HORIZONTAL".into()),
                ..Default::default()
            },
        ),
    ];
    let new = [
        (
            TOWN,
            Change {
                name: named("Pueblo Brisañú", false),
                near: Some(near.clone()),
                sign: Some(true),
                frame: frame("brick"),
                music: song(7)?,
                weather: Some("WEATHER_SNOW".into()),
                ..Default::default()
            },
        ),
        (
            ROUTE,
            Change {
                name: named("Mi Ruta", false),
                sign: Some(true),
                weather: Some("WEATHER_SANDSTORM".into()),
                ..Default::default()
            },
        ),
        (HOUSE, Change { name: Some(NewName::Of { place: near }), sign: Some(false), ..Default::default() }),
        (&cave, Change { name: named("Cueva Honda", false), escape: Some(true), ..Default::default() }),
    ];
    let put = |all: &[(&str, Change)]| -> Check {
        for (map, change) in all {
            place::save(host, root, map, change).named(map)?;
        }
        Ok(())
    };
    let files = [PLACES.to_string(), SIGNS.to_string()].into_iter();
    let files: Vec<String> = files.chain(of_the_game.iter().map(|(m, _)| format!("data/maps/{m}/map.json"))).collect();
    let texts = || files.iter().map(|f| text_of(run, f)).collect::<Result<Vec<_>, _>>();
    let first = texts()?;
    put(&of_the_game)?;
    if texts()? == first {
        return Err("lo elegido para los lugares no ha llegado al motor".into());
    }
    for (map, _) in &of_the_game {
        place::reset(host, root, map).named(map)?;
    }
    let now = texts()?;
    if let Some((_, _, file)) = first.iter().zip(&now).zip(&files).map(|((a, b), f)| (a, b, f)).find(|(a, b, _)| a != b)
    {
        return Err(format!("al dejar los lugares como en el juego original, {file} no queda como venía"));
    }
    put(&of_the_game)?;
    put(&new)?;
    let r = build::prepare(host, &run.project, Kind::Normal).named("lugares")?;
    told(&r);
    if !r.ok {
        return Err(format!("lugares: {:?}", r.diagnosis));
    }
    let mut names = Vec::new();
    for (map, change) in of_the_game.iter().chain(&new) {
        let is = place::view(host, root, map).named(map)?;
        let wrong = match &change.name {
            Some(NewName::Written { text, .. }) => {
                names.push(text.clone());
                is.name != *text
            }
            Some(NewName::Of { place }) => is.place != *place,
            None => false,
        };
        if wrong || change.weather.as_ref().is_some_and(|w| *w != is.weather) {
            return Err(format!("{map} no ha quedado como se ha elegido: {} {}", is.name, is.weather));
        }
    }
    say(&format!(
        "{} lugares con otro nombre, música o tiempo; los del juego vuelven a ser los que eran",
        names.len() + 1
    ));
    Ok(names)
}

/// A connection with a map that does not exist: the engine would make the game all the same and it would break
/// while it is played, so Forge stops before compiling and says where it is.
fn broken_way(run: &Run, map: &str) -> Check {
    let file = std::path::Path::new(run.root()).join(format!("data/maps/{map}/map.json"));
    let before = std::fs::read_to_string(&file).named(map)?;
    let mut data: serde_json::Value = serde_json::from_str(&before).named(map)?;
    data["connections"] = json!([{ "map": "MAP_NO_EXISTE", "offset": 0, "direction": "left" }]);
    std::fs::write(&file, data.to_string()).named(map)?;
    let stopped = build::prepare(&run.host, &run.project, Kind::Normal).named("preparar")?;
    std::fs::write(&file, before).named(map)?;
    let code = stopped.diagnosis.as_ref().map(|d| d.code);
    let told: Vec<_> =
        stopped.maps.iter().filter(|i| i.stops).map(|i| (i.map.as_str(), i.code, i.side.as_deref())).collect();
    if stopped.ok || code != Some("maps_invalid") || told != [(map, "connection_unknown_map", Some("left"))] {
        return Err(format!("una unión con un mapa que no existe no se frena: {code:?} {told:?}"));
    }
    say("una unión con un mapa que no existe se frena antes de compilar, y dice cuál es");
    Ok(())
}

/// A file of the project, as text.
fn text_of(run: &Run, file: &str) -> Result<String, String> {
    std::fs::read_to_string(std::path::Path::new(run.root()).join(file)).named(file)
}

/// Scenes that start by themselves, with nobody being spoken to: the one the game opens with, where the player
/// says who they are with no professor around; one that is told on a line of tiles; one made block by block,
/// every time its tile is stepped on; one inside the house, and one in a town of the game's own.
fn own_scenes(run: &mut Run) -> Check {
    let (host, root) = (run.host.clone(), run.root().to_string());
    let (host, root) = (&host, root.as_str());
    let pl = places(run.game());
    let start = town_start(run)?;
    let spot = |(x, y): (i64, i64)| json!({ "x": x, "y": y });

    // Three tiles in a row the player can walk across, and another one somewhere else: none is where the game
    // starts, so the scene of arriving is the first thing that happens.
    let open: Vec<(i64, i64)> = open_tiles(run, TOWN)?.into_iter().filter(|&t| t != (start.x, start.y)).collect();
    let (lx, ly) = *(open.iter())
        .find(|&&(x, y)| open.contains(&(x + 1, y)) && open.contains(&(x + 2, y)))
        .ok_or_else(|| format!("{TOWN} no tiene tres casillas libres seguidas"))?;
    let line = [(lx, ly), (lx + 1, ly), (lx + 2, ly)];
    let alone = *open.iter().find(|t| !line.contains(t)).ok_or_else(|| format!("{TOWN} no tiene más suelo libre"))?;
    let town_autos = json!([
        { "id": "llegada", "name": "Llegada al pueblo", "when": { "kind": "arrive" },
          "does": { "kind": "hero",
            "before": ["Bienvenido a esta prueba de SeCaVa Forge.\n\nAquí no hay profesor que pregunte."],
            "ask": "¿Eres un chico o una chica?", "boy": "Un chico", "girl": "Una chica", "name": true,
            "after": ["Encantado de conocerte, {JUGADOR}."] } },
        { "id": "cruce", "name": "El cruce", "when": { "kind": "tiles", "tiles": line.map(spot) },
          "does": { "kind": "tell", "texts": ["Aquí se cruzan dos caminos de prueba.", "Y esto se cuenta una sola vez."] } },
        { "id": "a_medida", "name": "A tu medida", "once": false, "when": { "kind": "tiles", "tiles": [spot(alone)] },
          "scene": [
            { "type": "say", "speaker": "Voz", "text": "Has pisado la casilla de prueba, {JUGADOR}." },
            { "type": "emote", "who": "player", "emote": "question" },
            { "type": "move", "who": "rosa", "path": [ { "kind": "face", "dir": "down" } ] },
            { "type": "if", "cond": { "type": "flag", "flag": "ya dijo quién es", "set": false },
              "then": [
                { "type": "choose_look", "text": "¿Cómo quieres que te vean?", "boy": "Como un chico", "girl": "Como una chica" },
                { "type": "name_hero" },
                { "type": "set_flag", "flag": "ya dijo quién es", "value": true } ],
              "otherwise": [ { "type": "say", "text": "Ya lo dijiste, {JUGADOR}." } ] },
            { "type": "move", "who": "player", "path": [ { "kind": "walk", "dir": "down" } ] }
        ] }
    ]);
    let (inside, _) = house_spots(run)?;
    let house_autos = json!([
        { "id": "dentro", "name": "Dentro de casa", "when": { "kind": "arrive" },
          "does": { "kind": "tell", "texts": ["Huele a casa recién hecha."] } },
        { "id": "alfombra", "name": "La alfombra", "when": { "kind": "tiles", "tiles": [spot(inside)] },
          "does": { "kind": "tell", "texts": ["Esta casilla es de prueba."] } }
    ]);
    // And one in a town of the game itself, which has scenes of its own for the engine to ask about first.
    let theirs = open_tiles(run, pl.town)?;
    let game_tile = theirs[theirs.len().min(6) - 1];
    let game_autos = json!([
        { "id": "vecindario", "name": "El vecindario", "when": { "kind": "tiles", "tiles": [spot(game_tile)] },
          "does": { "kind": "tell", "texts": ["Esto no lo contaba el juego original."] } }
    ]);
    for (place, autos) in [(TOWN, town_autos), (HOUSE, house_autos), (pl.town, game_autos)] {
        let mut scenes = scene::load_map(host, root, place).named("escenas")?;
        scenes.autos = serde_json::from_value(autos).named("escenas")?;
        scene::save_map(host, root, place, &scenes).named("escenas")?;
    }

    // The story tells them with their places, and the check finds nothing wrong in them.
    let view = story::view(host, root).named("historia")?;
    let told: Vec<(&str, usize)> = view.autos.iter().map(|(map, autos)| (map.as_str(), autos.len())).collect();
    let mut wanted = vec![(HOUSE, 2), (pl.town, 1), (TOWN, 3)];
    wanted.sort();
    if told != wanted {
        return Err(format!("la historia cuenta {told:?} y son {wanted:?}"));
    }
    let data = gamedata::load(host, root).named("datos del juego")?;
    let issues = scene::check(host, root, &data).named("comprobar escenas")?;
    if !issues.is_empty() {
        return Err(format!("las escenas tienen problemas: {issues:?}"));
    }
    say(&format!(
        "escenas solas: en {TOWN}, la de llegar (chico o chica y nombre, sin profesor), una en {line:?} y una con bloques en {alone:?}; dos en {HOUSE} y una en {} {game_tile:?}",
        pl.town
    ));

    // The town grows to the left and its tiles move with the drawing, like its people and the start.
    mapedit::resize(host, root, TOWN, &Resize { left: 1, ..Default::default() }).named("tamaño")?;
    let grown = scene::load_map(host, root, TOWN).named("escenas")?;
    let tiles_of = |id: &str| -> Vec<(i64, i64)> {
        match grown.autos.iter().find(|a| a.id == id).map(|a| &a.when) {
            Some(scene::Trigger::Tiles { tiles }) => tiles.iter().map(|t| (t.x, t.y)).collect(),
            _ => Vec::new(),
        }
    };
    let moved = town_start(run)?;
    if tiles_of("cruce") != line.map(|(x, y)| (x + 1, y))
        || tiles_of("a_medida") != [(alone.0 + 1, alone.1)]
        || (moved.x, moved.y) != (start.x + 1, start.y)
    {
        return Err(format!(
            "al crecer {TOWN}: cruce {:?}, a_medida {:?}, inicio ({}, {})",
            tiles_of("cruce"),
            tiles_of("a_medida"),
            moved.x,
            moved.y
        ));
    }
    // And a cut that would leave a scene with no tile to start on is refused, like one that takes a person.
    let cut = Resize { left: -(alone.0 + 2), ..Default::default() };
    let plan = mapedit::resize_plan(host, root, TOWN, &cut).named("tamaño")?;
    if plan.blocked != Some("people") || !plan.people.iter().any(|c| c.kind == "scene" && c.name == "A tu medida") {
        return Err(format!("recortar la casilla de una escena no se frena: {:?} {:?}", plan.blocked, plan.people));
    }
    say(&format!("{TOWN} crece por la izquierda y las casillas de sus escenas se mueven con él"));

    let built = run.compile(Kind::Normal)?;

    // What the game is built with: the list the engine looks the scenes up in, Forge's own piece of code and
    // the two places the engine asks from.
    let script = text_of(run, scene::SCRIPT_FILE)?;
    let header = text_of(run, hooks::HEADER)?;
    let wanted = [
        (&script, "gForgeSolasNumero::\n\t.2byte 2, 6\n"),
        (&script, "ForgeSola_PuebloPrueba_llegada::\n\tlockall\n"),
        (&script, "\tcallnative ForgeElegirAspecto\n"),
        (&script, "\tcallnative ForgePonerNombre\n\twaitstate\n"),
        (&header, "#define FORGE_ESCENAS_SOLAS 1\n#define FORGE_ESCENAS_PROTA 1\n"),
    ];
    for (file, piece) in wanted {
        if !file.contains(piece) {
            return Err(format!("falta en lo que se compila: {piece:?}"));
        }
    }
    let code = text_of(run, hooks::SCENES_FILE)?;
    let asked = [("src/script.c", "FORGE_ESCENA_AL_LLEGAR("), ("src/field_control_avatar.c", "FORGE_ESCENA_AL_PISAR(")];
    for (file, piece) in asked {
        if !text_of(run, file)?.contains(piece) || !code.contains("ForgeEscenaSola(") {
            return Err(format!("{file} no pregunta por las escenas de Forge"));
        }
    }
    say("el motor pregunta por las escenas de Forge al llegar y al pisar, después de las suyas");
    run.boots(&built)
}

/// Where the game starts in the new town.
fn town_start(run: &Run) -> Result<Start, String> {
    let start = newgame::load(&run.host, run.root()).named("partida nueva")?.start;
    start.filter(|s| s.map == TOWN).ok_or_else(|| format!("falta {TOWN}: «mapas_historia» va antes"))
}

/// Everything at once: the four stages «a mi manera» over the new maps and their people.
fn all_together(run: &mut Run) -> Check {
    let start = town_start(run)?;
    own_title(run, Behind::Picture)?;
    own_menus(run, false)?;
    let hero = has_speech(run)?.then(|| player(run, true, "Forja"));
    own_new_game(run, start, hero, true)?;
    // And the first Pokémon, that is one of the person's, goes behind.
    if drawings::view(&run.host, run.root()).named("dibujos")?.follow.is_some() {
        drawings::follow(&run.host, run.root(), true).named("que te sigan")?;
        say("el primer Pokémon del equipo sigue al jugador");
    }
    let built = run.compile(Kind::Normal)?;
    run.boots(&built)
}

/// «Probar aquí»: the game starts by itself on a tile, in front of the trainer and then in front of the
/// person of the house.
fn test_here(run: &mut Run) -> Check {
    let start = town_start(run)?;
    let id = |name: &str| map::render(&run.host, run.root(), name).map(|v| v.id).named(name);
    let town = Spot { map: id(TOWN)?, x: start.x, y: start.y };
    say(&format!("probar aquí: {} ({}, {})", town.map, town.x, town.y));
    let built = run.compile(Kind::Test(&town))?;
    run.boots(&built)?;
    let (tile, _) = house_spots(run)?;
    let house = Spot { map: id(HOUSE)?, x: tile.0, y: tile.1 };
    say(&format!("probar aquí: {} ({}, {})", house.map, house.x, house.y));
    let built = run.compile(Kind::Test(&house))?;
    run.boots(&built)
}

// ---------------------------------------------------------------- the run

fn usage() -> ! {
    eprintln!("uso: prueba_completa <motor> <emerald|firered> [--repo <url>] [--tag <etiqueta>] [--escenarios a,b] [--solo-preparar] [--rom-original <sha256>] [--trabajos <n>]");
    eprintln!("     prueba_completa --paquetes");
    eprintln!("escenarios: {}", PARTS.iter().map(|p| p.0).collect::<Vec<_>>().join(", "));
    std::process::exit(2)
}

/// The project with nothing but the engine as it was downloaded: what a part that failed leaves behind would make the
/// next ones fail too, and nobody would know which of them really do. What was compiled stays.
fn as_downloaded(root: &str, manifest: &std::path::Path) {
    let kept = std::fs::read(manifest).expect("proyecto.json");
    for order in [["checkout", "--quiet", "--", "."].as_slice(), &["clean", "--quiet", "-d", "--force"]] {
        let done = std::process::Command::new("git").arg("-C").arg(root).args(order).status();
        if !done.is_ok_and(|s| s.success()) {
            println!(
                "  · no se ha podido dejar el motor como venía: lo que falle ahora puede ser por la parte de antes"
            );
        }
    }
    std::fs::create_dir_all(manifest.parent().expect("forge/")).expect("forge/");
    std::fs::write(manifest, kept).expect("proyecto.json");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--paquetes") {
        println!("{}", env::UBUNTU_PACKAGES.join(" "));
        return;
    }
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let (Some(root), Some(game)) = (args.first(), args.get(1)) else { usage() };
    let game = match game.as_str() {
        "emerald" => Game::Emerald,
        "firered" => Game::Firered,
        _ => usage(),
    };
    let wanted: Vec<String> = match option("--escenarios") {
        Some(list) => list.split(',').map(str::to_string).collect(),
        None => PARTS.iter().map(|p| p.0.to_string()).collect(),
    };
    if wanted.iter().any(|w| PARTS.iter().all(|p| p.0 != w)) {
        usage();
    }
    let host = Host::detect(None);
    let root = root.trim_end_matches('/');

    // The project's file, as «Nuevo proyecto» leaves it after downloading the engine.
    let file = std::path::Path::new(root).join(project::MANIFEST);
    if !file.exists() {
        let engine = Engine {
            repo: option("--repo").unwrap_or_else(|| project::ENGINE_REPO.into()),
            tag: option("--tag").unwrap_or_else(|| "desconocida".into()),
        };
        let manifest = Manifest { format: project::MANIFEST_FORMAT, name: "Prueba completa".into(), game, engine };
        std::fs::create_dir_all(file.parent().expect("forge/")).expect("forge/");
        std::fs::write(&file, serde_json::to_string_pretty(&manifest).expect("json") + "\n").expect("proyecto.json");
    }
    let project = project::open(&host, root).expect("abrir el proyecto");
    if project.manifest.game != game {
        eprintln!("el proyecto de {root} es de otro juego");
        std::process::exit(2);
    }
    println!("Proyecto de prueba: {root} · {game:?} · motor {} ({:?})", project.manifest.engine.tag, project.base);
    let jobs = option("--trabajos")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
    let mut run = Run {
        host,
        project,
        jobs,
        only_prepare: args.iter().any(|a| a == "--solo-preparar"),
        original: option("--rom-original"),
        as_it_came: Vec::new(),
    };

    let on_github = std::env::var_os("GITHUB_ACTIONS").is_some();
    let mut results = Vec::new();
    for (name, part) in PARTS.iter().filter(|p| wanted.iter().any(|w| w == p.0)) {
        println!("{}{name}", if on_github { "::group::" } else { "== " });
        let t = Instant::now();
        let loose = forge_core::fsx::loose();
        let result = part(&mut run).and_then(|()| {
            // Everything Forge saves is saved whole or not at all: no file of the project is written on its
            // own, and no change is left half written.
            let loose = forge_core::fsx::loose() - loose;
            if loose > 0 {
                return Err(format!("{loose} archivos se han escrito sueltos, fuera de un cambio entero"));
            }
            if std::path::Path::new(run.root()).join(forge_core::fsx::NOTE).exists() {
                return Err(format!("queda un cambio a medio guardar en {}", forge_core::fsx::NOTE));
            }
            Ok(())
        });
        if on_github {
            println!("::endgroup::");
        }
        match &result {
            Ok(()) => println!("✔ {name} ({:.0} s)", secs(t)),
            Err(why) => {
                println!("✘ {name} ({:.0} s): {why}", secs(t));
                if on_github {
                    // GitHub reads `%` and the ends of line of an annotation as its own.
                    let text = why.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
                    println!("::error title=Compila el juego ({name})::{text}");
                }
            }
        }
        if on_github && result.is_err() {
            as_downloaded(run.root(), &file);
        }
        results.push((*name, result));
    }
    let failed: Vec<&str> = results.iter().filter(|r| r.1.is_err()).map(|r| r.0).collect();
    println!();
    if failed.is_empty() {
        println!("Todo bien: {} partes.", results.len());
    } else {
        println!("Han fallado {} de {} partes: {}.", failed.len(), results.len(), failed.join(", "));
        std::process::exit(1);
    }
}
