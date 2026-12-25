//! The signs that the engine has drawn with the words of the world, inside the compiled game: each picture that Forge
//! has drawn again is there point by point, and each screen that puts its squares in their places.

use forge_core::host::Host;
use forge_core::project::Project;
use serde_json::Value;
use std::collections::BTreeSet;

type Res<T> = Result<T, String>;

/// What Forge says that it has drawn.
const DRAWN: &str = "forge/letreros.json";
/// Where the pictures get their names in the game.
const NAMED: [&str; 3] =
    ["src/graphics.c", "src/data/tilesets/graphics.h", "src/data/object_events/object_event_graphics.h"];
/// The buttons of the PokéNav are one behind the other in one picture.
const BUTTONS: (&str, &str) = ("graphics/pokenav/options/", "gPokenavOptions_Gfx");

fn read(host: &Host, project: &Project, rel: &str) -> Res<Vec<u8>> {
    std::fs::read(host.file(&project.root, rel)).map_err(|e| format!("{rel}: {e}"))
}

/// The files with signs of Forge's: the pictures, and the screens that say where their squares go.
fn drawn(host: &Host, project: &Project) -> Res<BTreeSet<String>> {
    let all: Value = serde_json::from_slice(&read(host, project, DRAWN)?).map_err(|e| format!("{DRAWN}: {e}"))?;
    let pictures = all["pictures"].as_object().ok_or("no se sabe qué letreros se han dibujado")?;
    let files = pictures.values().filter_map(|p| p["files"].as_object()).flat_map(|files| files.keys().cloned());
    Ok(files.collect())
}

/// Once the words have been given: these pictures have been drawn again, and are no longer the ones of the game.
pub fn puestos(host: &Host, project: &Project, pictures: &[&str]) -> Res<()> {
    let drawn = drawn(host, project)?;
    match pictures.iter().find(|p| !drawn.contains(**p)) {
        Some(p) => Err(format!("el letrero de {p} sigue diciendo la palabra de antes")),
        None => Ok(()),
    }
}

/// Looks inside the game for what each picture is now. `at`: where something is, by its name.
pub fn comprobar(host: &Host, project: &Project, rom: &[u8], at: &dyn Fn(&str) -> Res<usize>) -> Res<usize> {
    let code = NAMED.iter().map(|rel| read(host, project, rel)).collect::<Res<Vec<_>>>()?.concat();
    let code = String::from_utf8_lossy(&code);
    let drawn = drawn(host, project)?;
    // Two summaries have the same name, and only one of them goes in the game.
    let mut seen: Vec<(String, bool)> = Vec::new();
    for rel in &drawn {
        let of = format!("(\"{rel}\"");
        let line = code.lines().find(|l| l.contains(&of) && l.contains("const u") && !l.contains("pal\""));
        let name = match line.and_then(|l| l.split_once("const u")?.1.split_once(' ')?.1.split('[').next()) {
            Some(name) => name,
            None if rel.starts_with(BUTTONS.0) => BUTTONS.1,
            None => return Err(format!("no se sabe cómo se llama en el juego {rel}")),
        };
        let bytes = read(host, project, rel)?;
        let points = if rel.ends_with(".png") {
            squares(&bytes, line.is_some_and(|l| l.contains(".8bpp"))).ok_or_else(|| format!("{rel} no se lee"))?
        } else {
            bytes
        };
        let there = rom.get(at(name)?..).unwrap_or_default();
        let there = match line {
            // The things of the maps are not packed.
            Some(line) if !line.contains("smol") => there.get(..points.len()).map(<[u8]>::to_vec),
            _ => unpacked(there),
        };
        let there = there.ok_or_else(|| format!("{name} no se abre"))?;
        // Of some pictures the game only takes the first squares.
        let same = match rel.starts_with(BUTTONS.0) {
            true => there.chunks(32).enumerate().any(|(n, _)| there[n * 32..].starts_with(&points)),
            false => there.len() >= 32 && points.starts_with(&there),
        };
        match seen.iter_mut().find(|(n, _)| rel.contains("summary_screen") && n == name) {
            Some((_, before)) => *before |= same,
            None => seen.push((if rel.contains("summary_screen") { name.into() } else { rel.clone() }, same)),
        }
    }
    match seen.iter().find(|(_, same)| !same) {
        Some((name, _)) => Err(format!("el letrero de {name} no está en el juego como se dibujó")),
        None => Ok(seen.len()),
    }
}

/// The points of a picture as the console has them: square by square, two of them in each byte or one.
fn squares(png: &[u8], whole: bool) -> Option<Vec<u8>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().ok()?;
    let mut raw = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut raw).ok()?;
    let (w, h, depth) = (info.width as usize, info.height as usize, info.bit_depth as usize);
    let most = (0xFF >> (8 - depth)) as u8;
    let point = |x: usize, y: usize| {
        let bit = x * depth;
        let v = raw[y * info.line_size + bit / 8] >> (8 - depth - bit % 8) & most;
        // The ones without colours are kept the other way round.
        if info.color_type == png::ColorType::Grayscale {
            most - v
        } else {
            v
        }
    };
    let mut out = Vec::new();
    for n in 0..w / 8 * (h / 8) {
        let (x0, y0) = (n % (w / 8) * 8, n / (w / 8) * 8);
        for (y, x) in (0..8).flat_map(|y| (0..8).map(move |x| (y0 + y, x0 + x))) {
            match whole {
                true => out.push(point(x, y)),
                false if x % 2 == 0 => out.push(point(x, y) & 15 | (point(x + 1, y) & 15) << 4),
                false => {}
            }
        }
    }
    Some(out)
}

// ---------------------------------------------------------------- how the engine packs its pictures

fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn half(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

/// What the engine does with a picture or a screen before showing it (`src/decompress.c`), step by step.
fn unpacked(data: &[u8]) -> Option<Vec<u8>> {
    let (first, second) = (word(data, 0)?, word(data, 4)?);
    let (mode, pairs) = (first & 15, (first >> 18) as usize);
    let data = &data[8..];
    let all: Vec<u16> = if mode == 8 {
        // A screen: each place says how much it is from the one before.
        let from = (pairs + pairs % 2) * 2;
        let steps = laid(data.get(from..from + second as usize)?, &halves(data, 0, pairs)?)?;
        let mut place = 0u16;
        let add = |step: u16| {
            place = place.wrapping_add(step);
            place
        };
        steps.into_iter().map(add).collect()
    } else {
        let (steps, packed) = ((second >> 19) as usize, (second >> 6 & 0x1FFF) as usize * 4);
        let (packs_steps, packs_pairs, adds) = match mode {
            1 => (false, false, false),
            2 | 3 => (false, true, mode == 3),
            4 => (true, false, false),
            5 | 6 => (true, true, mode == 6),
            _ => return None,
        };
        let mut at = 0;
        let mut table = |there: bool| -> Option<Vec<Turn>> {
            let from = at;
            at += if there { 12 } else { 0 };
            if there {
                turns(data.get(from..)?)
            } else {
                Some(Vec::new())
            }
        };
        let (of_steps, of_pairs) = (table(packs_steps)?, table(packs_pairs)?);
        let mut stream = Stream { data: data.get(at..)?, bit: 0, state: (second & 63) as usize };
        let mut rest = at + if packs_steps || packs_pairs { packed } else { 0 };
        let mut taken = Vec::with_capacity(steps);
        for _ in 0..if packs_steps { steps } else { 0 } {
            taken.push(stream.next(&of_steps)? | stream.next(&of_steps)? << 4);
        }
        let mut found = Vec::with_capacity(pairs);
        let mut last = 0;
        for _ in 0..if packs_pairs { pairs } else { 0 } {
            let mut value = 0;
            for n in 0..4 {
                let now = stream.next(&of_pairs)?;
                last = if adds { last + now & 15 } else { now };
                value |= u16::from(last) << (n * 4);
            }
            found.push(value);
        }
        if !packs_pairs {
            found = halves(data, rest, pairs)?;
            rest += pairs * 2;
        }
        if !packs_steps {
            taken = data.get(rest..rest + steps)?.to_vec();
        }
        laid(&taken, &found)?
    };
    Some(all.into_iter().flat_map(u16::to_le_bytes).collect())
}

fn halves(data: &[u8], from: usize, many: usize) -> Option<Vec<u16>> {
    (0..many).map(|n| half(data, from + n * 2)).collect()
}

/// A place of the table: what it says, how many bits come next, and from where the next place is counted.
type Turn = (u8, u32, usize);

/// The table of sixty-four places, from how many times each of the sixteen values comes.
fn turns(data: &[u8]) -> Option<Vec<Turn>> {
    let mut times = [0; 16];
    for n in 0..3 {
        let all = word(data, n * 4)?;
        (0..5).for_each(|m| times[n * 5 + m] = (all >> (m * 6) & 63) as usize);
        times[15] |= ((all >> 30) as usize) << (n * 2);
    }
    let mut out = Vec::with_capacity(64);
    for (value, times) in times.into_iter().enumerate() {
        for n in times..times * 2 {
            let bits = (0..=6).find(|bits| n << bits >= 64)?;
            out.push((value as u8, bits, (n << bits) - 64));
        }
    }
    (out.len() == 64).then_some(out)
}

struct Stream<'a> {
    data: &'a [u8],
    bit: usize,
    state: usize,
}

impl Stream<'_> {
    fn next(&mut self, turns: &[Turn]) -> Option<u8> {
        let (value, bits, from) = *turns.get(self.state)?;
        let mut more = 0;
        for n in 0..bits as usize {
            let byte = *self.data.get(self.bit / 8)?;
            more |= usize::from(byte >> (self.bit % 8) & 1) << n;
            self.bit += 1;
        }
        self.state = from + more;
        Some(value)
    }
}

/// The steps say how much of the pairs goes as it is, and how much is a copy of what has already gone out.
fn laid(steps: &[u8], pairs: &[u16]) -> Option<Vec<u16>> {
    let (mut out, mut at, mut taken) = (Vec::<u16>::new(), 0, 0);
    let number = |at: &mut usize| -> Option<usize> {
        let low = usize::from(*steps.get(*at)?);
        *at += 1;
        if low & 0x80 == 0 {
            return Some(low);
        }
        *at += 1;
        Some(low & 0x7F | usize::from(*steps.get(*at - 1)?) << 7)
    };
    while at < steps.len() {
        let (long, back) = (number(&mut at)?, number(&mut at)?);
        if long == 0 {
            out.extend_from_slice(pairs.get(taken..taken + back)?);
            taken += back;
            continue;
        }
        out.push(*pairs.get(taken)?);
        taken += 1;
        for _ in 0..long {
            out.push(*out.get(out.len().checked_sub(back)?)?);
        }
    }
    Some(out)
}
