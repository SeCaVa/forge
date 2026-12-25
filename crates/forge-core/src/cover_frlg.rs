//! FireRed's title screen, for [`crate::cover`].
//!
//! The game's logo and the name of the version share one background: a drawing of 256 tiles at most and a map
//! that says which tile each place of the screen shows, with one list of colours for both. The name goes by
//! its places in the map, so hiding it only empties them; a person's logo needs a drawing of its own, with the
//! tiles of the name next to it.
//!
//! Behind it go the Pokémon, the bands with the lines of text, and more bands. A picture of the person's takes the
//! place of all but the text.

use crate::cover::{
    read_colours, read_indexed, read_tiles, reduce, shown, write_colours, write_indexed, Back, Changed, Cover, Fit,
    Indexed, Layer, Own, SCREEN,
};
use crate::cover_picture::{self as picture, Behind};
use crate::cover_words as words;
use crate::error::{ForgeError, Result};
use crate::kept::Files;
use crate::pokeart::turned_list;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

const LOGO: &str = "graphics/title_screen_frlg/firered/game_title_logo.png";
const LOGO_COLOURS: &str = "graphics/title_screen_frlg/firered/game_title_logo.pal";
const LOGO_MAP: &str = "graphics/title_screen_frlg/firered/game_title_logo.bin";
/// The backgrounds behind the logo, from the back to the front, each with its drawing and its map: the bands, the
/// lines of text over bands of their own, and the Pokémon.
const BANDS: (&str, &str) =
    ("graphics/title_screen_frlg/border_bg.png", "graphics/title_screen_frlg/firered/border_bg.bin");
const TEXT: (&str, &str) =
    ("graphics/title_screen_frlg/copyright_press_start.png", "graphics/title_screen_frlg/copyright_press_start.bin");
const MON: (&str, &str) =
    ("graphics/title_screen_frlg/firered/box_art_mon.png", "graphics/title_screen_frlg/firered/box_art_mon.bin");
const MON_COLOURS: &str = "graphics/title_screen_frlg/firered/box_art_mon.pal";
const BACK_COLOURS: &str = "graphics/title_screen_frlg/firered/background.pal";
/// The sparks that rise in front of the bands, whose picture brings their colours.
const SPARKS: &str = "graphics/title_screen_frlg/firered/flames.png";
/// Everything this title screen is made of.
pub(crate) const NEEDED: [&str; 12] =
    [LOGO, LOGO_COLOURS, LOGO_MAP, BANDS.0, BANDS.1, TEXT.0, TEXT.1, MON.0, MON.1, MON_COLOURS, BACK_COLOURS, SPARKS];

/// Tiles of a drawing with 256 colours.
const TILES: usize = 256;
/// Places of a row of the map.
const MAP_ROW: usize = 32;
/// Colours the game loads for this background. The first one is the see-through one.
const LOGO_COLOURS_N: usize = 208;
/// Where the name of the version is in the map.
const VERSION_ROWS: RangeInclusive<usize> = 7..=11;
const VERSION_COLUMNS: RangeInclusive<usize> = 5..=16;
/// Room for a person's logo: the rows over the name of the version, from the left edge of the screen to where
/// the Pokémon spreads its wings.
const ROOM: (usize, usize) = (176, 56);
/// Largest logo: a little off every edge of its room.
pub(crate) const LOGO_SIZE: (usize, usize) = (172, 54);

/// Columns from the middle of the logo's room to the middle of the screen. The game has everything to the left of
/// its Pokémon; with a picture of the person's instead there is no reason to, once nothing of the game's is left
/// there.
const TO_MIDDLE: usize = (SCREEN.0 - ROOM.0) / 2 / 8;
/// Where the line that says how to start is in the map of the text: all the room there is around it, under the logo.
pub(crate) const START_ROW: usize = 16;
pub(crate) const START_COLUMN: usize = 2;
pub(crate) const START_TILES: usize = 18;
/// The same with the places it takes in the middle of the screen.
pub(crate) const START_WHOLE: usize = START_TILES + TO_MIDDLE;
/// First row of the bands the text is over, in points.
const TEXT_TOP: usize = 14 * 8;
/// Numbers of the colours of the text: the black band, which is also the edge of the letters of the last lines, the
/// words that say how to start, and those last lines.
const BLACK: u8 = 6;
const START_COLOURS: RangeInclusive<u8> = 1..=5;
const LINES_COLOURS: RangeInclusive<u8> = 7..=10;
/// With a picture behind, the tiles of the text go right after it in the memory: the number the game gives to the
/// first of them, and how many there is room for before the maps.
pub(crate) const TEXT_FIRST: usize = 178;
const TEXT_MOST: usize = 78;

/// The logo and the name of the version as the game loads them.
struct Logo {
    layer: Layer,
    /// The whole file of colours.
    colours: Vec<[u8; 3]>,
    fit: Option<Fit>,
}

/// The title screen with what the person chose, as the game will find it.
pub(crate) struct Title {
    logo: Layer,
    /// The whole file of the logo's colours, with the picture's among them.
    colours: Vec<[u8; 3]>,
    pub(crate) fit: Option<Fit>,
    text: Layer,
    bands: Layer,
    mon: Layer,
    mon_colours: Vec<[u8; 3]>,
    back_colours: Vec<[u8; 3]>,
    /// The person's picture, with the place in the logo's list of its first colour.
    pub(crate) behind: Option<(Behind, usize)>,
}

/// The pixels of a tile of a drawing, row by row.
fn tile(img: &Indexed, n: usize) -> Vec<u8> {
    let (left, top) = (n % (img.w / 8) * 8, n / (img.w / 8) * 8);
    (0..64).map(|i| img.px.get((top + i / 8) * img.w + left + i % 8).copied().unwrap_or(0)).collect()
}

fn blank(tile: &[u8]) -> bool {
    tile.iter().all(|&n| n == 0)
}

/// The places of the map that show the name of the version.
fn version_places() -> impl Iterator<Item = usize> {
    VERSION_ROWS.flat_map(|row| VERSION_COLUMNS.map(move |column| row * MAP_ROW + column))
}

/// Empties the tiles no place of the map shows, so that what was hidden takes no colours from what is seen.
fn only_shown(layer: &mut Layer) {
    let used: BTreeSet<usize> = layer.map.iter().map(|&entry| (entry & 0x3FF) as usize).collect();
    let img = &mut layer.tiles;
    for n in (0..img.px.len() / 64).filter(|n| !used.contains(n)) {
        let (left, top) = (n % (img.w / 8) * 8, n / (img.w / 8) * 8);
        for row in 0..8 {
            img.px[(top + row) * img.w + left..][..8].fill(0);
        }
    }
}

/// The game's own, as it came, and without the name of the version if so asked.
fn game(f: &Files, hide_version: bool) -> Result<Logo> {
    let mut img = read_tiles(&f.original(LOGO)?, LOGO)?;
    let colours = read_colours(&f.original(LOGO_COLOURS)?, LOGO_COLOURS)?;
    if img.w < 8 || colours.len() < LOGO_COLOURS_N {
        return Err(ForgeError::new("cover_file", LOGO));
    }
    img.colours = colours.clone();
    let mut layer = Layer::new(img, &f.original(LOGO_MAP)?, LOGO_MAP)?;
    if hide_version {
        let count = layer.tiles.px.len() / 64;
        let empty = (0..count).find(|&n| blank(&tile(&layer.tiles, n)));
        let empty = empty.ok_or_else(|| ForgeError::new("cover_file", format!("{LOGO}: full")))?;
        for place in version_places() {
            layer.map[place] = empty as u16;
        }
    }
    Ok(Logo { layer, colours, fit: None })
}

/// The person's logo over the game's name of the version, or alone, with `room` colours at most between the two and
/// `aside` columns to the right of its place.
fn own(f: &Files, image: &[u8], hide_version: bool, room: usize, aside: usize) -> Result<Logo> {
    let Logo { layer: original, mut colours, .. } = game(f, hide_version)?;
    // The name keeps its colours, and the logo has all the others.
    let mut name = Vec::new();
    let mut taken = BTreeSet::new();
    for place in version_places() {
        let entry = original.map[place];
        let pixels = tile(&original.tiles, (entry & 0x3FF) as usize);
        if !blank(&pixels) {
            taken.extend(pixels.iter().copied());
            name.push((place, entry & 0xFC00, pixels));
        }
    }
    let mut free: Vec<u8> = (1..LOGO_COLOURS_N as u8).filter(|n| !taken.contains(n)).collect();
    free.truncate(room.saturating_sub(taken.len()).max(1));
    let small = reduce(image, LOGO_SIZE, free.len())?;
    for (n, colour) in free.iter().zip(&small.colours) {
        colours[*n as usize] = shown(*colour);
    }

    // The logo in the middle of its room, which is a little to the left of the screen's, like the game's own.
    let (w, h) = (small.fit.width, small.fit.height);
    let (x0, y0) = ((ROOM.0 - w) / 2, (ROOM.1 - h) / 2);
    let mut room = Indexed { w: ROOM.0, h: ROOM.1, px: vec![0; ROOM.0 * ROOM.1], colours: Vec::new() };
    for (y, row) in small.px.chunks_exact(w).enumerate() {
        for (x, &n) in row.iter().enumerate().filter(|(_, &n)| n != 0) {
            room.px[(y0 + y) * ROOM.0 + x0 + x] = free[n as usize - 1];
        }
    }

    // Tile by tile: first an empty one, which is what the rest of the screen shows.
    let mut map = vec![0; original.map.len()];
    let mut tiles = vec![vec![0; 64]];
    let columns = ROOM.0 / 8;
    for n in 0..columns * ROOM.1 / 8 {
        let pixels = tile(&room, n);
        if !blank(&pixels) {
            map[n / columns * MAP_ROW + aside + n % columns] = tiles.len() as u16;
            tiles.push(pixels);
        }
    }
    for (place, turned, pixels) in name {
        map[place] = turned | tiles.len() as u16;
        tiles.push(pixels);
    }
    if tiles.len() > TILES {
        return Err(ForgeError::new("cover_file", format!("{LOGO}: {}", tiles.len())));
    }
    let side = 256;
    let mut art = Indexed { w: side, h: TILES * 64 / side, px: vec![0; TILES * 64], colours: colours.clone() };
    for (n, pixels) in tiles.iter().enumerate() {
        let (left, top) = (n % (side / 8) * 8, n / (side / 8) * 8);
        for (y, row) in pixels.chunks_exact(8).enumerate() {
            art.px[(top + y) * side + left..][..8].copy_from_slice(row);
        }
    }
    Ok(Logo { layer: Layer { tiles: art, map }, colours, fit: Some(small.fit) })
}

fn read(f: &Files, (png, bin): (&str, &str)) -> Result<Layer> {
    Layer::new(read_tiles(&f.original(png)?, png)?, &f.original(bin)?, bin)
}

/// The lines of text with the person's words, if they wrote any, and without the bands they are over when there is
/// a picture behind: only the letters, with their edges, and the line that says how to start `aside` columns to the
/// right of its place.
fn text(f: &Files, start: Option<&str>, picture: bool, aside: usize) -> Result<Layer> {
    let original = read(f, TEXT)?;
    if start.is_none() && !picture {
        return Ok(original);
    }
    // The whole layer, point by point: the screen and what is to its right.
    let (w, h) = (MAP_ROW * 8, SCREEN.1);
    let mut px: Vec<u8> = (0..w * h).map(|i| original.at(i % w, i / w).map_or(0, |(_, n)| n as u8)).collect();
    if let Some(start) = start {
        let made = words::draw(start, START_TILES * 8)?;
        let left = (START_TILES * 8 - made.w) / 2;
        for y in 0..words::HEIGHT {
            let row = &mut px[(START_ROW * 8 + y) * w + START_COLUMN * 8..][..START_TILES * 8];
            row.fill(BLACK);
            for (place, n) in row[left..].iter_mut().zip(made.px.chunks(made.w.max(1)).nth(y).unwrap_or(&[])) {
                if *n != 0 {
                    *place = *n;
                }
            }
        }
    }
    if picture {
        for y in START_ROW * 8..(START_ROW + 1) * 8 {
            let row = &mut px[y * w + START_COLUMN * 8..][..START_WHOLE * 8];
            row.copy_within(..START_TILES * 8, aside * 8);
            row[..aside * 8].fill(0);
        }
        let whole = px.clone();
        let near = |x: usize, y: usize| {
            (y.saturating_sub(1)..(y + 2).min(h)).any(|y| {
                (x.saturating_sub(1)..(x + 2).min(w))
                    .any(|x| y >= TEXT_TOP && LINES_COLOURS.contains(&whole[y * w + x]))
            })
        };
        for (i, n) in px.iter_mut().enumerate() {
            let letter = START_COLOURS.contains(n) || LINES_COLOURS.contains(n);
            if i / w < TEXT_TOP || !(letter || (*n == BLACK && near(i % w, i / w))) {
                *n = 0;
            }
        }
    }
    // Tile by tile: an empty one, the line that says how to start one after the other, so that it can be hidden
    // and shown, and then the rest without repeating any.
    let tile = |place: usize| -> Vec<u8> {
        let (left, top) = (place % MAP_ROW * 8, place / MAP_ROW * 8);
        (0..64).map(|i| px[(top + i / 8) * w + left + i % 8]).collect()
    };
    let line = START_ROW * MAP_ROW + START_COLUMN;
    let mut tiles = vec![vec![0; 64]];
    tiles.extend((line..line + START_WHOLE).map(tile));
    let mut known: BTreeMap<Vec<u8>, usize> = BTreeMap::from([(tiles[0].clone(), 0)]);
    let mut map = original.map.clone();
    for (place, entry) in map.iter_mut().enumerate().take(MAP_ROW * h / 8) {
        let n = match place.checked_sub(line).filter(|n| *n < START_WHOLE) {
            Some(n) => 1 + n,
            None => *known.entry(tile(place)).or_insert_with_key(|pixels| {
                tiles.push(pixels.clone());
                tiles.len() - 1
            }),
        };
        *entry = (*entry & 0xF000) | n as u16;
    }
    if tiles.len() > if picture { TEXT_MOST } else { 512 } {
        return Err(ForgeError::new("cover_file", format!("{}: {}", TEXT.0, tiles.len())));
    }
    let tiles = Indexed { w: 8, h: tiles.len() * 8, px: tiles.concat(), colours: original.tiles.colours };
    Ok(Layer { tiles, map })
}

impl Title {
    pub(crate) fn new(f: &Files, cover: &Cover, images: &Own) -> Result<Title> {
        let room = if images.picture.is_some() { picture::LOGO_ROOM } else { LOGO_COLOURS_N - 1 };
        let alone = images.picture.is_some() && images.logo.is_some() && cover.hide_version;
        let aside = if alone { TO_MIDDLE } else { 0 };
        let mut logo = match &images.logo {
            Some(image) => own(f, image, cover.hide_version, room, aside)?,
            None => game(f, cover.hide_version)?,
        };
        let behind = match &images.picture {
            Some(image) => {
                only_shown(&mut logo.layer);
                let first = picture::squeeze(&mut logo.layer.tiles, room) + 1;
                let made = picture::fill(image, LOGO_COLOURS_N - first)?;
                logo.colours[1..first].copy_from_slice(&logo.layer.tiles.colours[1..first]);
                for (place, c) in logo.colours[first..LOGO_COLOURS_N].iter_mut().zip(&made.colours) {
                    *place = shown(*c);
                }
                logo.layer.tiles.colours = logo.colours.clone();
                Some((made, first))
            }
            None => None,
        };
        let sixteen = |rel: &str| -> Result<Vec<[u8; 3]>> {
            let mut row = read_colours(&f.original(rel)?, rel)?;
            row.resize(row.len().max(16), [0; 3]);
            Ok(row)
        };
        Ok(Title {
            logo: logo.layer,
            colours: logo.colours,
            fit: logo.fit,
            text: text(f, cover.start.as_deref(), behind.is_some(), aside)?,
            bands: read(f, BANDS)?,
            mon: read(f, MON)?,
            mon_colours: sixteen(MON_COLOURS)?,
            back_colours: sixteen(BACK_COLOURS)?,
            behind,
        })
    }

    /// The title screen as the game shows it, from the project's own graphics: red, green, blue and a solid fourth
    /// byte per pixel. The sparks that rise in front of the bands are left out: they never stay still.
    pub(crate) fn draw(&self, turn: u32) -> Vec<u8> {
        // The logo's colours, then the Pokémon's, and then twice the ones of the bands and the text.
        let mut colours: Vec<[u8; 3]> = self.colours[..LOGO_COLOURS_N].to_vec();
        for row in [&self.mon_colours, &self.back_colours, &self.back_colours] {
            colours.extend(&turned_list(row, turn)[..16]);
        }
        let layers = match &self.behind {
            Some(_) => vec![&self.logo, &self.text],
            None => vec![&self.logo, &self.mon, &self.text, &self.bands],
        };
        let mut screen = Vec::with_capacity(SCREEN.0 * SCREEN.1 * 4);
        for y in 0..SCREEN.1 {
            for x in 0..SCREEN.0 {
                let seen = layers.iter().find_map(|layer| layer.at(x, y)).map(|(row, n)| row * 16 + n);
                let mine = || self.behind.as_ref().map(|(made, first)| first + made.px[y * SCREEN.0 + x] as usize);
                let colour = seen.or_else(mine).and_then(|n| colours.get(n)).unwrap_or(&colours[0]);
                screen.extend(shown(colour.map(|v| v >> 3)));
                screen.push(255);
            }
        }
        screen
    }

    /// The files of the engine that the person's choices change.
    pub(crate) fn files(&self, f: &Files, cover: &Cover) -> Result<Vec<Changed>> {
        let mine = cover.back == Back::Mine;
        let bytes = |map: &[u16], first: usize| {
            map.iter().flat_map(|entry| (entry + first as u16).to_le_bytes()).collect::<Vec<u8>>()
        };
        let mut out = Vec::new();
        if cover.own_logo || mine {
            out.push((LOGO_COLOURS, write_colours(&self.colours)));
            out.push((LOGO, write_indexed(&self.logo.tiles)?));
        }
        if cover.own_logo || cover.hide_version {
            out.push((LOGO_MAP, bytes(&self.logo.map, 0)));
        }
        if cover.start.is_some() || mine {
            let mut tiles = self.text.tiles.clone();
            tiles.colours = self.back_colours[..16].to_vec();
            out.push((TEXT.0, write_indexed(&tiles)?));
            out.push((TEXT.1, bytes(&self.text.map, if mine { TEXT_FIRST } else { 0 })));
        }
        if cover.back == Back::Tint {
            let turn = cover.turn();
            out.push((MON_COLOURS, write_colours(&turned_list(&self.mon_colours, turn))));
            out.push((BACK_COLOURS, write_colours(&turned_list(&self.back_colours, turn))));
            let mut sparks = read_indexed(&f.original(SPARKS)?, SPARKS)?;
            sparks.colours = turned_list(&sparks.colours, turn);
            out.push((SPARKS, write_indexed(&sparks)?));
        }
        if let Some((made, first)) = &self.behind {
            out.push((picture::FILE, made.tiles(*first)?));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::tests::{
        colourful, comes_and_goes, image, noisy, point, preview, project, save, says, shows_the_picture, temp, try_on,
        turns_its_colours, LogoFrom, Trial, CLEAR,
    };
    use crate::cover::{hooks, read_picture, sync, view, Images};
    use crate::hooks::Title as Hook;
    use crate::host::Host;
    use crate::kept::KEPT;
    use crate::project::Game;

    fn put(dir: &std::path::Path, rel: &str, bytes: &[u8]) {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::write(dir.join(rel), bytes).unwrap();
    }

    fn map(place: impl Fn(usize, usize) -> u16) -> Vec<u8> {
        (0..MAP_ROW * 20).flat_map(|i| place(i % MAP_ROW, i / MAP_ROW).to_le_bytes()).collect()
    }

    /// A made-up title screen with the shape of the game's files.
    fn made_up(dir: &std::path::Path) {
        let mut list = vec![[0u8; 3]; 256];
        (list[0], list[5], list[9], list[230]) = ([0, 248, 0], [248, 248, 0], [240, 240, 240], [1, 2, 3]);
        put(dir, LOGO_COLOURS, &write_colours(&list));
        // Tile 1 is the logo's and tile 2 the name's, whose left half is see-through.
        let art = |x: usize, y: usize| match (y, x) {
            (0..=7, 8..=15) => 5,
            (0..=7, 20..=23) => 9,
            _ => 0,
        };
        let px = (0..256 * 64).map(|i| art(i % 256, i / 256)).collect();
        put(dir, LOGO, &write_indexed(&Indexed { w: 256, h: 64, px, colours: list }).unwrap());
        // The name once as it is, and once turned round.
        let name = |x: usize, y: usize| match (x, y) {
            (6, 7) => 2,
            (15, 11) => 0x402,
            (_, 1) if x < 20 => 1,
            _ => 0,
        };
        put(dir, LOGO_MAP, &map(name));
        let sixteen = |c: [u8; 3]| (0..16).map(|_| c).collect::<Vec<_>>();
        put(dir, MON_COLOURS, &write_colours(&sixteen([200, 0, 0])));
        put(dir, BACK_COLOURS, &write_colours(&sixteen([0, 0, 160])));
        let sparks = Indexed { w: 16, h: 160, px: vec![1; 16 * 160], colours: sixteen([255, 172, 0]) };
        put(dir, SPARKS, &write_indexed(&sparks).unwrap());
        // The bands are greys, white first: black is the game's last colour, which fills the screen.
        for (n, (png, bin)) in [BANDS, TEXT, MON].into_iter().enumerate() {
            let mut bytes = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut bytes, 16, 8);
                enc.set_depth(png::BitDepth::Four);
                if n > 0 {
                    enc.set_color(png::ColorType::Indexed);
                    enc.set_palette(vec![0; 48]);
                }
                let row = if n > 0 {
                    [0x00, 0x00, 0x00, 0x00, 0x33, 0x33, 0x33, 0x33]
                } else {
                    [0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0]
                };
                enc.write_header().unwrap().write_image_data(&row.repeat(8)).unwrap();
            }
            put(dir, png, &bytes);
            // The text is one place at the bottom, and the Pokémon the right edge.
            let place = move |x: usize, y: usize| match n {
                0 => 14 << 12 | 1,
                1 => 15 << 12 | u16::from((x, y) == (3, 18)),
                _ => 13 << 12 | u16::from(x >= 26),
            };
            put(dir, bin, &map(place));
        }
    }

    #[test]
    fn a_logo_goes_over_the_name_of_the_version() {
        let dir = temp("frlg");
        made_up(&dir);
        let (host, p) = (Host::Native, project(&dir, "firered"));
        let v = view(&host, &p).unwrap();
        assert!(v.available && (v.logo_width, v.logo_height) == (172, 54));
        let seen = |logo: LogoFrom, hide: bool| {
            let made = preview(&host, &p, logo, hide).unwrap();
            let pic = read_picture(&made.png).unwrap();
            (move |x: usize, y: usize| [0, 1, 2].map(|c| pic.px[y * 240 + x][c] >> 3), made.fit)
        };
        let (blue, red, yellow, white) = ([0, 0, 20], [25, 0, 0], [31, 31, 0], [30, 30, 30]);
        let (at, fit) = seen(LogoFrom::Game, false);
        assert!(fit.is_none());
        assert_eq!((at(0, 0), at(0, 8), at(159, 15), at(160, 8), at(239, 80)), (blue, yellow, yellow, blue, red));
        // The name's two tiles: the drawn half on the right, and on the left in the one that is turned.
        assert_eq!((at(51, 56), at(52, 56), at(55, 63), at(56, 56)), (blue, white, white, blue));
        assert_eq!((at(120, 88), at(123, 88), at(124, 88)), (white, white, blue));
        let (at, _) = seen(LogoFrom::Game, true);
        assert_eq!((at(0, 8), at(52, 56), at(120, 88)), (yellow, blue, blue));

        // Hiding the name changes the map alone, and gives it back.
        let first = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let files = NEEDED.map(first);
        let hidden = Cover { hide_version: true, ..Default::default() };
        sync(&host, &p, &save(&host, &p, &hidden, None).unwrap()).unwrap();
        assert_eq!([LOGO, LOGO_COLOURS].map(first)[..], files[..2]);
        assert_eq!(first(LOGO_MAP), map(|x, y| u16::from(y == 1 && x < 20)));
        assert!(dir.join(KEPT).join(LOGO_MAP).exists() && !dir.join(KEPT).join(LOGO).exists());

        // A logo of two colours, each one on its half.
        let picture = image(40, 20, |x, _| if x < 20 { [0, 255, 0, 255] } else { [255, 0, 255, 255] });
        let mine = Cover { own_logo: true, ..Default::default() };
        assert_eq!(save(&host, &p, &mine, None).unwrap_err().code, "logo_missing");
        sync(&host, &p, &save(&host, &p, &mine, Some(&picture)).unwrap()).unwrap();
        let (at, fit) = seen(LogoFrom::Saved, false);
        let fit = fit.unwrap();
        assert_eq!((fit.width, fit.height, fit.solid, fit.under_version), (40, 20, true, false));
        // In the middle of its room: 68 to 107, and 18 to 37.
        let (green, pink) = ([0, 31, 0], [31, 0, 31]);
        assert_eq!(
            (at(67, 18), at(68, 18), at(87, 37), at(88, 18), at(107, 37), at(108, 18)),
            (blue, green, green, pink, pink, blue)
        );
        assert_eq!((at(68, 17), at(68, 38), at(0, 8)), (blue, blue, blue));
        // The name stays, drawn from the new tiles with its own colour.
        assert_eq!((at(51, 56), at(52, 56), at(120, 88), at(124, 88)), (blue, white, white, blue));
        let colours = read_colours(&first(LOGO_COLOURS), LOGO_COLOURS).unwrap();
        assert_eq!((colours.len(), colours[0], colours[9], colours[230]), (256, [0, 248, 0], [240; 3], [1, 2, 3]));
        assert_eq!((colours[1], colours[2]), ([0, 255, 0], [255, 0, 255]));
        let art = read_indexed(&first(LOGO), LOGO).unwrap();
        assert_eq!((art.w, art.h, art.px.iter().max()), (256, 64, Some(&9)));
        assert!(blank(&tile(&art, 0)));
        // What was saved is what the preview of a new image showed.
        let made = preview(&host, &p, LogoFrom::New(&picture), false).unwrap();
        assert_eq!(made.png, preview(&host, &p, LogoFrom::Saved, false).unwrap().png);
        // Without the name too, no trace of it is left.
        let alone = Cover { own_logo: true, hide_version: true, ..Default::default() };
        sync(&host, &p, &save(&host, &p, &alone, None).unwrap()).unwrap();
        assert_eq!(read_indexed(&first(LOGO), LOGO).unwrap().px.iter().max(), Some(&2));
        assert_eq!(seen(LogoFrom::Saved, true).0(52, 56), blue);

        // Everything back: the three files as they came.
        sync(&host, &p, &save(&host, &p, &Cover::default(), None).unwrap()).unwrap();
        assert_eq!(NEEDED.map(first), files);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_big_logo_with_many_colours_fits_too() {
        let dir = temp("frlg-big");
        made_up(&dir);
        let (host, p) = (Host::Native, project(&dir, "firered"));
        let picture = image(344, 112, |x, y| [(x / 2) as u8, (y * 2) as u8, ((x + y) / 4) as u8, 255]);
        let f = preview(&host, &p, LogoFrom::New(&picture), false).unwrap().fit.unwrap();
        assert_eq!((f.width, f.height, f.fewer_colours), (166, 54, true));
        let mine = Cover { own_logo: true, ..Default::default() };
        sync(&host, &p, &save(&host, &p, &mine, Some(&picture)).unwrap()).unwrap();
        // The colour of the name is still its own, and the ones the game does not load are not used.
        let art = read_indexed(&std::fs::read(dir.join(LOGO)).unwrap(), LOGO).unwrap();
        assert!(art.px.iter().all(|&n| (n as usize) < LOGO_COLOURS_N));
        assert_eq!(art.px.iter().filter(|&&n| n == 9).count(), 2 * 32);
        assert_eq!(save(&host, &p, &mine, Some(b"nada")).unwrap_err().code, "logo_bad");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: the real title screen takes a logo, hides the name of the version and comes
    /// back byte for byte.
    #[test]
    fn real_title_screen_of_firered_takes_a_logo_and_comes_back() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = temp("frlg-real");
        let first = |rel: &str| std::fs::read(decomp.join(rel)).unwrap();
        let now = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        for rel in NEEDED {
            put(&dir, rel, &first(rel));
        }
        let (host, p) = (Host::Native, project(&dir, "firered"));

        // What the game's code does with the files.
        let title = std::fs::read_to_string(decomp.join("src/title_screen_frlg.c")).unwrap();
        for needed in [
            "INCGFX_U16(\"graphics/title_screen_frlg/firered/game_title_logo.pal\", \".gbapal\");",
            "INCGFX_U8(\"graphics/title_screen_frlg/firered/game_title_logo.png\", \".8bpp.smol\");",
            "INCBIN_U8(\"graphics/title_screen_frlg/firered/game_title_logo.bin.smolTM\");",
            "LoadPalette(gGraphics_TitleScreen_GameTitleLogoPals, BG_PLTT_ID(0), 13 * PLTT_SIZE_4BPP);",
            "DecompressAndCopyTileDataToVram(0, gGraphics_TitleScreen_GameTitleLogoTiles, 0, 0, 0);",
            "DecompressAndCopyTileDataToVram(0, gGraphics_TitleScreen_GameTitleLogoMap, 0, 0, 1);",
            "LoadPalette(gGraphics_TitleScreen_BoxArtMonPals, BG_PLTT_ID(13), PLTT_SIZE_4BPP);",
            "LoadPalette(gGraphics_TitleScreen_BackgroundPals, BG_PLTT_ID(15), PLTT_SIZE_4BPP);",
            "LoadPalette(gGraphics_TitleScreen_BackgroundPals, BG_PLTT_ID(14), PLTT_SIZE_4BPP);",
        ] {
            assert!(title.contains(needed), "src/title_screen_frlg.c: {needed}");
        }
        assert_eq!(LOGO_COLOURS_N, 13 * 16);

        // The name of the version has its places and its tiles, and the logo has none of them.
        let f = first(LOGO_MAP);
        let places: Vec<usize> = f.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).collect();
        assert_eq!(places.len(), MAP_ROW * 20);
        let art = read_indexed(&first(LOGO), LOGO).unwrap();
        assert_eq!((art.w, art.h), (256, TILES * 64 / 256));
        let name: BTreeSet<usize> = version_places().collect();
        let drawn = |place: &usize| !blank(&tile(&art, places[*place] & 0x3FF));
        let below: Vec<usize> = (VERSION_ROWS.start() * MAP_ROW..places.len()).filter(drawn).collect();
        assert!(below.iter().filter(|place| name.contains(place)).count() > 30);
        assert!(below.iter().filter(|place| !name.contains(place)).all(|place| place / MAP_ROW == 7));
        assert!(art.px.iter().all(|&n| (n as usize) < LOGO_COLOURS_N));

        // The preview is made of the game's own graphics, and the name only changes its own place.
        let v = view(&host, &p).unwrap();
        assert!(v.available && !v.has_logo);
        let seen = |logo: LogoFrom, hide: bool| read_picture(&preview(&host, &p, logo, hide).unwrap().png).unwrap().px;
        let (whole, without) = (seen(LogoFrom::Game, false), seen(LogoFrom::Game, true));
        let differ: Vec<(usize, usize)> =
            (0..240 * 160).filter(|&i| whole[i] != without[i]).map(|i| (i % 240, i / 240)).collect();
        assert!(differ.len() > 1000, "{}", differ.len());
        assert!(differ.iter().all(|(x, y)| (40..136).contains(x) && (56..96).contains(y)));

        // A made-up logo, bigger than the game can show, over the name of the version.
        let picture = image(400, 150, |x, y| match ((x / 40 + y / 30) % 3, x < 20 || y < 20) {
            (_, true) => CLEAR,
            (0, _) => [255, 196, 0, 255],
            (1, _) => [40, 60, 200, 255],
            _ => [250, 250, 250, 255],
        });
        let mine = Cover { skip_intro: true, own_logo: true, ..Default::default() };
        assert_eq!(save(&host, &p, &mine, Some(&picture)).unwrap(), mine);
        sync(&host, &p, &mine).unwrap();
        let own = seen(LogoFrom::Saved, false);
        let yellow = shown([31, 24, 0]);
        assert!((0..240 * 56).filter(|&i| own[i][..3] == yellow).count() > 500);
        // The name is still there, just as it was, and so is everything under it.
        assert_eq!(differ.iter().filter(|(x, y)| own[y * 240 + x] != whole[y * 240 + x]).count(), 0);
        assert_eq!(own[64 * 240..], whole[64 * 240..]);
        let made = read_indexed(&now(LOGO), LOGO).unwrap();
        assert_eq!((made.w, made.h, made.colours.len()), (256, 64, 256));
        assert_eq!(now(LOGO_MAP).len(), first(LOGO_MAP).len());
        for rel in [LOGO, LOGO_COLOURS, LOGO_MAP] {
            assert_eq!(now(&format!("{KEPT}/{rel}")), first(rel), "{rel}");
        }
        // Without the name, the game's own colours come back only where the logo is not.
        let alone = Cover { hide_version: true, ..mine };
        sync(&host, &p, &save(&host, &p, &alone, None).unwrap()).unwrap();
        assert_eq!(seen(LogoFrom::Saved, true)[64 * 240..], without[64 * 240..]);

        // Back to the game's own, byte for byte; and the name alone, which is a change of the map.
        sync(&host, &p, &save(&host, &p, &Cover::default(), None).unwrap()).unwrap();
        for rel in NEEDED {
            assert_eq!(now(rel), first(rel), "{rel}");
        }
        let hidden = Cover { hide_version: true, ..Default::default() };
        sync(&host, &p, &save(&host, &p, &hidden, None).unwrap()).unwrap();
        assert!(now(LOGO) == first(LOGO) && now(LOGO_COLOURS) == first(LOGO_COLOURS));
        assert_ne!(now(LOGO_MAP), first(LOGO_MAP));
        sync(&host, &p, &save(&host, &p, &Cover::default(), None).unwrap()).unwrap();
        assert_eq!(now(LOGO_MAP), first(LOGO_MAP));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A background made of its files alone, whose tiles the engine numbers from `first` on.
    fn layer(png: &[u8], map: &[u8], first: u16) -> Layer {
        let mut made = Layer::new(read_tiles(png, "").unwrap(), map, "").unwrap();
        made.map.iter_mut().for_each(|entry| *entry -= first);
        made
    }

    fn rebuilt(t: &Trial, cover: &Cover) -> Vec<[u8; 3]> {
        let mine = hooks(&t.p, cover).picture.map(|_| read_indexed(&t.now(picture::FILE), "").unwrap());
        let read = |(png, bin): (&str, &str), first| layer(&t.now(png), &t.now(bin), first);
        let rows = [(LOGO_COLOURS, 208), (MON_COLOURS, 16), (BACK_COLOURS, 16), (BACK_COLOURS, 16)];
        let colours = rows.map(|(rel, n)| read_colours(&t.now(rel), rel).unwrap()[..n].to_vec()).concat();
        let text = read(TEXT, if mine.is_some() { 178 } else { 0 });
        let (logo, mon, bands) = (read((LOGO, LOGO_MAP), 0), read(MON, 0), read(BANDS, 0));
        let at = |x: usize, y: usize| {
            let own = logo.at(x, y).map(|(_, n)| n);
            let sixteen = |layer: &Layer| layer.at(x, y).map(|(row, n)| row * 16 + n);
            let behind = |tiles| point(tiles, 1 + y / 8 * 30 + x / 8, x, y);
            match &mine {
                Some(tiles) => own.or_else(|| sixteen(&text)).unwrap_or_else(|| behind(tiles)),
                None => own.or_else(|| [&mon, &text, &bands].into_iter().find_map(sixteen)).unwrap_or(0),
            }
        };
        (0..240 * 160).map(|i| shown(colours[at(i % 240, i / 240)].map(|v| v >> 3))).collect()
    }

    fn firered(tag: &str, check: fn(&Trial)) {
        try_on("firered", tag, made_up, rebuilt, check);
    }

    /// The numbers of the points of the text, on the screen and to its right: as it came and as it is.
    fn texts(t: &Trial, first: u16) -> [Vec<u8>; 2] {
        let was = layer(&t.first[TEXT.0], &t.first[TEXT.1], 0);
        [was, layer(&t.now(TEXT.0), &t.now(TEXT.1), first)]
            .map(|text| (0..256 * 160).map(|i| text.at(i % 256, i / 256).map_or(0, |(_, n)| n as u8)).collect())
    }

    #[test]
    fn a_picture_leaves_only_the_logo_and_the_letters() {
        firered("picture", |t| {
            let (logo, given) = (colourful(), noisy(1));
            // With the game's logo, and then with nothing of the game's: the logo and the words go to the middle.
            for (alone, aside) in [(false, 0), (true, 32)] {
                let mine = Cover { back: Back::Mine, own_logo: alone, hide_version: alone, ..Default::default() };
                t.put(&mine, Images { logo: Some(&logo), picture: Some(&given) });
                let files = [TEXT.1, TEXT.0, LOGO_MAP, LOGO_COLOURS, LOGO].into_iter();
                assert!(t.changed().into_iter().eq(files.filter(|rel| alone || *rel != LOGO_MAP)));
                assert_eq!(hooks(&t.p, &mine), Hook { picture: Some(Game::Firered), ..Default::default() });
                shows_the_picture(t, &mine, 96..112, LOGO, 208);
                let drawn = layer(&t.now(LOGO), &t.now(LOGO_MAP), 0);
                let xs = (0..240 * 56).filter(|i| drawn.at(i % 240, i / 240).is_some()).map(|i| i % 240);
                assert!(!alone || (238..=240).contains(&(xs.clone().min().unwrap() + xs.max().unwrap())));
                // The text fits before the maps, and the engine's code finds the line that says how to start.
                let text = layer(&t.now(TEXT.0), &t.now(TEXT.1), 178);
                assert!(text.tiles.px.len() <= 78 * 64 && blank(&text.tiles.px[..64]));
                assert!((0..22).all(|n| text.map[16 * 32 + 2 + n] as usize == 15 << 12 | (1 + n)));
                // Every letter is there, in its place or that much aside, and only its edge is left of the bands.
                let ([was, now], letter) = (texts(t, 178), |n: u8| matches!(n, 1..=5 | 7..=10));
                let moved = |i: usize| if i / 256 / 8 == 16 { i + aside } else { i };
                let letters: Vec<usize> = (112 * 256..160 * 256).filter(|i| letter(was[*i])).collect();
                assert!(letters.iter().all(|i| now[moved(*i)] == was[*i]));
                assert_eq!(now.iter().filter(|n| letter(**n)).count(), letters.len());
                assert!(now.iter().all(|n| *n <= 10) && blank(&now[..112 * 256]));
                let near = |i: usize| [257, 256, 255, 1].iter().flat_map(move |far| [i - far, i + far]);
                let edge = |i: usize| near(i).any(|i| matches!(now.get(i), Some(7..=10)));
                assert!((0..now.len()).all(|i| now[i] != 6 || edge(i)));
            }
        });
    }

    #[test]
    fn a_hidden_name_takes_no_colours_from_the_picture() {
        let map = map(|x, _| u16::from(x == 0)).to_vec();
        let colours: Vec<[u8; 3]> = (0..8).map(|n| [n * 32, 0, 0]).collect();
        let px = (0..16 * 16).map(|i| (i / 16 / 8 * 2 + i % 16 / 8 + 1) as u8).collect();
        let mut logo = Layer::new(Indexed { w: 16, h: 16, px, colours }, &map, "").unwrap();
        only_shown(&mut logo);
        let tiles: Vec<Vec<u8>> = (0..4).map(|n| tile(&logo.tiles, n)).collect();
        assert_eq!(tiles, [vec![1; 64], vec![2; 64], vec![0; 64], vec![0; 64]]);
        assert_eq!(picture::squeeze(&mut logo.tiles, 96), 2);
    }

    #[test]
    fn another_tint_changes_the_colours_and_not_the_logo() {
        firered("tint", |t| turns_its_colours(t, &[BACK_COLOURS, MON_COLOURS, SPARKS], None));
    }

    #[test]
    fn own_words_change_only_their_line() {
        firered("words", |t| {
            says(t, 144, &[TEXT.1, TEXT.0], |word| {
                // They are over the black band, and all the rest is as it was.
                let [was, now] = texts(t, 0);
                for (i, n) in now.into_iter().enumerate() {
                    let (x, y) = (i % 256, i / 256);
                    let line = y / 8 == 16 && (16..160).contains(&x);
                    let want = if line { word(x - 16, y - 128).unwrap_or(6) } else { was[i] };
                    assert_eq!(n, want, "{x},{y}");
                }
            })
        });
    }

    #[test]
    fn every_combination_comes_and_goes() {
        firered("every", comes_and_goes);
    }
}
