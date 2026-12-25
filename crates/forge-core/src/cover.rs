//! «Portada e intro»: what the player sees when the game is switched on.
//!
//! The person's choices live in `forge/portada.json`, and their images, just as
//! they gave them, in `forge/portada/`. Before every build [`sync`]
//! turns them into the engine's own graphics. A file of the engine is kept
//! under `forge/original/` the first time Forge writes over it, so «como el
//! juego original» always brings it back, byte for byte. What the graphics
//! alone cannot do (no intro, another song, a picture behind the logo) goes
//! through [`crate::hooks`].
//!
//! What is here is Emerald's title screen, and what both games share;
//! FireRed's, which is made another way, is in [`crate::cover_frlg`], the
//! words that say how to start in [`crate::cover_words`] and the person's
//! picture in [`crate::cover_picture`].

use crate::cover_frlg as frlg;
use crate::cover_picture::{self as picture, Behind, Filled};
use crate::cover_words as words;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::hooks::Title as Hook;
use crate::host::Host;
use crate::kept::{Files, KEPT};
use crate::pokeart::{turned, turned_list};
use crate::project::{Game, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FILE: &str = "forge/portada.json";
pub const FORMAT: u32 = 1;
/// The person's logo, the way they gave it.
const SOURCE: &str = "forge/portada/logo.png";
/// The person's picture for behind the logo, the way they gave it.
const PICTURE_SOURCE: &str = "forge/portada/fondo.png";

const LOGO: &str = "graphics/title_screen/pokemon_logo.png";
const LOGO_COLOURS: &str = "graphics/title_screen/pokemon_logo.pal";
const LOGO_MAP: &str = "graphics/title_screen/pokemon_logo.bin";
const VERSION: &str = "graphics/title_screen/emerald_version.png";
const BACK: &str = "graphics/title_screen/rayquaza";
const CLOUDS: &str = "graphics/title_screen/clouds";
const BACK_COLOURS: &str = "graphics/title_screen/rayquaza_and_clouds.pal";
const START: &str = "graphics/title_screen/press_start.png";
/// Everything that Emerald's title screen is made of.
const NEEDED: [&str; 10] = [
    LOGO,
    LOGO_COLOURS,
    LOGO_MAP,
    VERSION,
    "graphics/title_screen/rayquaza.png",
    "graphics/title_screen/rayquaza.bin",
    "graphics/title_screen/clouds.png",
    "graphics/title_screen/clouds.bin",
    BACK_COLOURS,
    START,
];

pub(crate) const SCREEN: (usize, usize) = (240, 160);
/// The logo's drawing in the game: 32×8 tiles, each used once.
const CANVAS: (usize, usize) = (256, 64);
/// Column of the screen where the game puts the left edge of that drawing.
const CANVAS_LEFT: usize = 29;
/// Largest logo that fits centred on the screen, a little off its top edge.
pub const LOGO_SIZE: (usize, usize) = (182, 60);
/// The logo's layer is `MAP_SIDE` × `MAP_SIDE` places of 8×8 pixels, and its
/// map says which tile of the drawing each one shows. The game's own map
/// fills everything under the drawing with the first tile, which its logo
/// leaves empty; a person's logo may reach that corner, so its map uses
/// `FREE_TILE` there: the last one of the first row, too far right for a
/// logo to touch (and off the screen anyway).
const MAP_SIDE: usize = 32;
const FREE_TILE: u8 = 31;
/// Colours the game loads for the logo. The first one is the see-through one.
const LOGO_COLOURS_N: usize = 224;
/// Colours of the list that go behind the logo: all that follow, but for the last one, which the game changes all
/// the time to make a part of its own drawing glow.
const SHARED_COLOURS: usize = LOGO_COLOURS_N + 15;
/// The two ends of that glow, dark and bright, with the 5 bits a channel of the game.
const GLOW: [[u8; 3]; 2] = [[0, 9, 12], [31, 31, 12]];
/// Where the game puts the name of the version.
const VERSION_AT: (usize, usize) = (66, 50);
/// Tiles of the line that says how to start: the first of its picture is not used, and these come next.
const START_TILES: usize = 20;
/// Largest image a person can give, per side and in bytes.
const MAX_SIDE: usize = 4096;
const MAX_BYTES: usize = 8 * 1024 * 1024;

fn format() -> u32 {
    FORMAT
}

/// What is seen behind the logo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Back {
    /// The game's own drawing.
    #[default]
    Game,
    /// The game's own drawing with other colours.
    Tint,
    /// A picture of the person's.
    Mine,
}

/// What the person chose. Everything left out is the original game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cover {
    #[serde(default = "format")]
    pub format: u32,
    /// The game's opening scenes do not play: the title screen comes right
    /// after the credits.
    #[serde(default)]
    pub skip_intro: bool,
    /// The person's own movie plays instead of them (see [`crate::movie`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_intro: bool,
    /// The title screen shows the person's logo instead of the game's.
    #[serde(default)]
    pub own_logo: bool,
    /// The name of the version under the logo is not shown.
    #[serde(default)]
    pub hide_version: bool,
    #[serde(default)]
    pub back: Back,
    /// For [`Back::Tint`], how far its colours turn round the wheel of tints, in degrees.
    #[serde(default)]
    pub tint: u32,
    /// What the title screen says to start. `None`: the game's words. Empty: nothing.
    #[serde(default)]
    pub start: Option<String>,
    /// Constant of the song of the title screen. `None`: the game's.
    #[serde(default)]
    pub music: Option<String>,
}

impl Default for Cover {
    fn default() -> Self {
        Cover {
            format: FORMAT,
            skip_intro: false,
            own_intro: false,
            own_logo: false,
            hide_version: false,
            back: Back::Game,
            tint: 0,
            start: None,
            music: None,
        }
    }
}

impl Cover {
    /// Something of what is seen on the title screen is not the game's.
    fn redrawn(&self) -> bool {
        self.own_logo || self.hide_version || self.back != Back::Game || self.start.is_some()
    }

    /// How far the colours of the game's own drawing turn.
    pub(crate) fn turn(&self) -> u32 {
        if self.back == Back::Tint {
            self.tint % 360
        } else {
            0
        }
    }
}

/// The person's images: the ones they have just picked, or else the ones they gave before.
#[derive(Debug, Clone, Copy, Default)]
pub struct Images<'a> {
    pub logo: Option<&'a [u8]>,
    pub picture: Option<&'a [u8]>,
}

/// Those images when the interface sends them as text.
#[derive(Debug, Default)]
pub struct Uploads {
    logo: Option<Vec<u8>>,
    picture: Option<Vec<u8>>,
}

impl Uploads {
    pub fn read(logo: Option<&str>, picture: Option<&str>) -> Result<Uploads> {
        Ok(Uploads { logo: logo.map(upload).transpose()?, picture: picture.map(upload).transpose()? })
    }

    pub fn images(&self) -> Images<'_> {
        Images { logo: self.logo.as_deref(), picture: self.picture.as_deref() }
    }
}

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "cover_file")
}

pub fn load(host: &Host, root: &str) -> Result<Cover> {
    let cover: Cover = match files(host, root).maybe(FILE)? {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => Cover::default(),
    };
    if cover.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(cover)
}

/// A song of the person's that is no longer there: the title goes back to the game's.
pub(crate) fn forget_song(host: &Host, root: &str, song: &str) -> Result<()> {
    let cover = load(host, root)?;
    if cover.music.as_deref() != Some(song) {
        return Ok(());
    }
    let cover = Cover { music: None, ..cover };
    files(host, root).write(FILE, (serde_json::to_string_pretty(&cover)? + "\n").as_bytes())
}

/// The title screen can be changed in this project: it has its game's.
pub fn available(host: &Host, project: &Project) -> bool {
    let f = files(host, &project.root);
    needed(project).iter().all(|rel| fs::exists(f.path(rel)))
}

/// The files of the engine that the title screen of this game is made of.
fn needed(project: &Project) -> &'static [&'static str] {
    match project.manifest.game {
        Game::Emerald => &NEEDED,
        Game::Firered => &frlg::NEEDED,
    }
}

/// Everything about the title screen in one trip: the engine's files, the ones Forge keeps and the person's.
fn warm(host: &Host, project: &Project) -> fs::Warm {
    let mut rels = vec![FILE.to_string(), SOURCE.to_string(), PICTURE_SOURCE.to_string()];
    for rel in needed(project) {
        rels.push(rel.to_string());
        rels.push(format!("{KEPT}/{rel}"));
    }
    fs::warm(host, &project.root, &rels)
}

// ---------------------------------------------------------------- pictures

/// A picture whose pixels are numbers of a list of colours, the way the game keeps them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Indexed {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) px: Vec<u8>,
    pub(crate) colours: Vec<[u8; 3]>,
}

pub(crate) fn read_indexed(bytes: &[u8], rel: &str) -> Result<Indexed> {
    let img = read_tiles(bytes, rel)?;
    if img.colours.is_empty() {
        return Err(ForgeError::new("cover_file", format!("{rel}: not a picture with a list of colours")));
    }
    Ok(img)
}

/// The same, or a picture of greys: the game's tools read those the other way round, white first, and their
/// colours are kept somewhere else.
pub(crate) fn read_tiles(bytes: &[u8], rel: &str) -> Result<Indexed> {
    let bad = |e: String| ForgeError::new("cover_file", format!("{rel}: {e}"));
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::IDENTITY);
    let mut reader = dec.read_info().map_err(|e| bad(e.to_string()))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| bad("size".into()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| bad(e.to_string()))?;
    let depth = info.bit_depth as usize;
    let grey = info.color_type == png::ColorType::Grayscale;
    if !(grey || info.color_type == png::ColorType::Indexed) || !matches!(depth, 1 | 2 | 4 | 8) {
        return Err(bad("not a picture with a list of colours".into()));
    }
    let most = 0xFF >> (8 - depth);
    let (w, h) = (info.width as usize, info.height as usize);
    let per_byte = 8 / depth;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * info.line_size..];
        for x in 0..w {
            let shift = (per_byte - 1 - x % per_byte) * depth;
            let n = (row[x / per_byte] >> shift) & most;
            px.push(if grey { most - n } else { n });
        }
    }
    let colours = reader.info().palette.as_deref().unwrap_or(&[]).chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    Ok(Indexed { w, h, px, colours })
}

/// One byte per pixel, as the game's tools read the logo.
pub(crate) fn write_indexed(img: &Indexed) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, img.w as u32, img.h as u32);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(img.colours.iter().flatten().copied().collect::<Vec<u8>>());
        let err = |e: png::EncodingError| ForgeError::new("cover_file", e.to_string());
        enc.write_header().map_err(err)?.write_image_data(&img.px).map_err(err)?;
    }
    Ok(bytes)
}

pub(crate) fn write_rgba(px: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let err = |e: png::EncodingError| ForgeError::new("cover_file", e.to_string());
        enc.write_header().map_err(err)?.write_image_data(px).map_err(err)?;
    }
    Ok(bytes)
}

/// A list of colours in the text form the game's tools read (Windows line ends).
pub(crate) fn read_colours(bytes: &[u8], rel: &str) -> Result<Vec<[u8; 3]>> {
    let bad = || ForgeError::new("cover_file", format!("{rel}: not a list of colours"));
    let text = std::str::from_utf8(bytes).map_err(|_| bad())?;
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("JASC-PAL") {
        return Err(bad());
    }
    lines.next();
    let n: usize = lines.next().and_then(|l| l.trim().parse().ok()).ok_or_else(bad)?;
    let colours: Vec<[u8; 3]> = lines
        .take(n)
        .filter_map(|l| {
            let mut parts = l.split_whitespace().map(|p| p.parse::<u8>().ok());
            Some([parts.next()??, parts.next()??, parts.next()??])
        })
        .collect();
    if colours.len() != n {
        return Err(bad());
    }
    Ok(colours)
}

pub(crate) fn write_colours(colours: &[[u8; 3]]) -> Vec<u8> {
    let mut text = format!("JASC-PAL\r\n0100\r\n{}\r\n", colours.len());
    for c in colours {
        text.push_str(&format!("{} {} {}\r\n", c[0], c[1], c[2]));
    }
    text.into_bytes()
}

/// A colour of the game (5 bits a channel) as a screen shows it.
pub(crate) fn shown(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| (v << 3) | (v >> 2))
}

/// Any image a person may give, as red, green, blue and how solid each pixel is.
pub(crate) struct Picture {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) px: Vec<[u8; 4]>,
}

pub(crate) fn read_picture(bytes: &[u8]) -> Result<Picture> {
    let bad = |e: String| ForgeError::new("logo_bad", e);
    if bytes.len() > MAX_BYTES {
        return Err(ForgeError::new("logo_big", format!("{} bytes", bytes.len())));
    }
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(|e| bad(e.to_string()))?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(ForgeError::new("logo_big", format!("{w}×{h}")));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| bad("size".into()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| bad(e.to_string()))?;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(bad("colours".into())),
    };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for p in buf[y * info.line_size..][..w * channels].chunks_exact(channels) {
            px.push(match channels {
                1 => [p[0], p[0], p[0], 255],
                2 => [p[0], p[0], p[0], p[1]],
                3 => [p[0], p[1], p[2], 255],
                _ => [p[0], p[1], p[2], p[3]],
            });
        }
    }
    Ok(Picture { w, h, px })
}

// ---------------------------------------------------------------- the person's logo

/// How the person's image ended up in the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fit {
    /// Size of the logo in the game, in pixels.
    pub width: usize,
    pub height: usize,
    /// Size of the drawing in the person's image, without its empty margins.
    pub from_width: usize,
    pub from_height: usize,
    /// It had more colours than the game can show at once: the closest ones were merged.
    pub fewer_colours: bool,
    /// No see-through part: it shows as a box over the title screen.
    pub solid: bool,
    /// It reaches the name of the version, which the game shows over it.
    pub under_version: bool,
}

struct Logo {
    /// The drawing the game loads: `CANVAS` pixels, `LOGO_COLOURS_N` colours.
    art: Indexed,
    /// Which tile of the drawing each place of the logo's layer shows.
    map: Vec<u8>,
    fit: Fit,
}

/// The map of a person's logo: the drawing at the top, tile by tile, and an
/// empty tile everywhere under it.
fn own_map() -> Vec<u8> {
    let drawn = CANVAS.0 / 8 * (CANVAS.1 / 8);
    (0..MAP_SIDE * MAP_SIDE).map(|i| if i < drawn { i as u8 } else { FREE_TILE }).collect()
}

/// The size a drawing takes in the game: its own if it fits, smaller with the same shape if not.
fn fit_size(w: usize, h: usize, (max_w, max_h): (usize, usize)) -> (usize, usize) {
    if w <= max_w && h <= max_h {
        (w, h)
    } else if w * max_h >= h * max_w {
        (max_w, ((h * max_w + w / 2) / w).max(1))
    } else {
        (((w * max_h + h / 2) / h).max(1), max_h)
    }
}

/// A part of a picture made smaller: every new pixel is the average of the
/// ones it covers. `None` where the result is see-through: where less than
/// half of it is drawn, unless it is a line too thin to fill half a pixel.
pub(crate) fn shrink(pic: &Picture, from: (usize, usize, usize, usize), to: (usize, usize)) -> Vec<Option<[u8; 3]>> {
    let (left, top, bw, bh) = from;
    let (w, h) = to;
    let whole = (bw * bh) as u64;
    // Per new pixel: its colour if it is seen, whether half of it is drawn, and how much of it is solid.
    let mut all = Vec::with_capacity(w * h);
    // Lengths are counted in pieces of a pixel: `w` (or `h`) pieces each.
    for y in 0..h {
        let (y0, y1) = (y * bh, (y + 1) * bh);
        for x in 0..w {
            let (x0, x1) = (x * bw, (x + 1) * bw);
            let (mut solid, mut sum, mut ink) = (0u64, [0u64; 3], 0u64);
            for sy in y0 / h..=(y1 - 1) / h {
                let high = (y1.min((sy + 1) * h) - y0.max(sy * h)) as u64;
                for sx in x0 / w..=(x1 - 1) / w {
                    let wide = (x1.min((sx + 1) * w) - x0.max(sx * w)) as u64;
                    let p = pic.px[(top + sy) * pic.w + left + sx];
                    let part = wide * high * p[3] as u64;
                    solid += part;
                    // A soft shadow is not a line.
                    ink += if p[3] >= 128 { wide * high } else { 0 };
                    for c in 0..3 {
                        sum[c] += part * p[c] as u64;
                    }
                }
            }
            let colour = (solid > 0).then(|| sum.map(|s| ((s + solid / 2) / solid) as u8));
            all.push((colour, solid * 2 >= whole * 255, ink));
        }
    }
    // Beside a filled part a pixel is its edge; a thin line has nothing around it more drawn than itself.
    let line = |x: usize, y: usize, ink: u64| {
        let near = (y.saturating_sub(1)..(y + 2).min(h))
            .flat_map(|y| (x.saturating_sub(1)..(x + 2).min(w)).map(move |x| (x, y)));
        ink * 20 >= whole && near.map(|(x, y)| all[y * w + x].2).max().is_some_and(|most| ink * 2 >= most)
    };
    all.iter().enumerate().map(|(i, &(colour, half, ink))| colour.filter(|_| half || line(i % w, i / w, ink))).collect()
}

/// Brings a list of colours (5 bits a channel, with how many pixels have
/// each) down to `max`, cutting again and again the group that spreads the
/// most and keeping the average of each.
pub(crate) fn merge(count: &BTreeMap<[u8; 3], u32>, max: usize) -> Vec<[u8; 3]> {
    let spread = |group: &[([u8; 3], u32)]| -> (usize, u64) {
        let pixels: u64 = group.iter().map(|(_, n)| *n as u64).sum();
        let (channel, range) = (0..3)
            .map(|ch| {
                let low = group.iter().map(|(c, _)| c[ch]).min().unwrap_or(0);
                let high = group.iter().map(|(c, _)| c[ch]).max().unwrap_or(0);
                (ch, (high - low) as u64)
            })
            .max_by_key(|&(ch, range)| (range, std::cmp::Reverse(ch)))
            .unwrap_or((0, 0));
        (channel, range * (pixels.ilog2() as u64 + 1))
    };
    let mut groups: Vec<Vec<([u8; 3], u32)>> = vec![count.iter().map(|(c, n)| (*c, *n)).collect()];
    while groups.len() < max {
        let widest = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.len() > 1)
            .map(|(i, g)| (i, spread(g)))
            .max_by_key(|&(i, (_, size))| (size, std::cmp::Reverse(i)));
        let Some((at, (channel, _))) = widest else { break };
        let mut group = groups.remove(at);
        group.sort_by_key(|(c, _)| (c[channel], *c));
        let half = group.iter().map(|(_, n)| *n as u64).sum::<u64>() / 2;
        let mut seen = 0;
        let cut = group
            .iter()
            .position(|(_, n)| {
                seen += *n as u64;
                seen > half
            })
            .unwrap_or(1)
            .clamp(1, group.len() - 1);
        let rest = group.split_off(cut);
        groups.push(group);
        groups.push(rest);
    }
    let mut colours: Vec<[u8; 3]> = groups
        .iter()
        .map(|g| {
            let pixels: u64 = g.iter().map(|(_, n)| *n as u64).sum();
            [0, 1, 2]
                .map(|ch| ((g.iter().map(|(c, n)| c[ch] as u64 * *n as u64).sum::<u64>() + pixels / 2) / pixels) as u8)
        })
        .collect();
    colours.sort_unstable();
    colours.dedup();
    colours
}

pub(crate) fn closest(colours: &[[u8; 3]], c: [u8; 3]) -> usize {
    let far = |o: &[u8; 3]| (0..3).map(|ch| (o[ch] as i32 - c[ch] as i32).pow(2)).sum::<i32>();
    colours.iter().enumerate().min_by_key(|(_, o)| far(o)).map_or(0, |(i, _)| i)
}

/// A person's image the way the game can show it, before anyone puts it on the screen.
pub(crate) struct Reduced {
    /// A number per pixel of the fitted size: 0 where it is see-through, and from 1 on the place in `colours`.
    pub(crate) px: Vec<u8>,
    /// Its colours, with the 5 bits a channel of the game.
    pub(crate) colours: Vec<[u8; 3]>,
    pub(crate) fit: Fit,
}

/// A person's image without its empty margins, made smaller if it is over `max` and with `room` colours at most.
pub(crate) fn reduce(bytes: &[u8], max: (usize, usize), room: usize) -> Result<Reduced> {
    let pic = read_picture(bytes)?;
    let seen = |x: usize, y: usize| pic.px[y * pic.w + x][3] >= 128;
    let columns: Vec<usize> = (0..pic.w).filter(|&x| (0..pic.h).any(|y| seen(x, y))).collect();
    let rows: Vec<usize> = (0..pic.h).filter(|&y| (0..pic.w).any(|x| seen(x, y))).collect();
    let (Some(&left), Some(&right), Some(&top), Some(&bottom)) =
        (columns.first(), columns.last(), rows.first(), rows.last())
    else {
        return Err(ForgeError::new("logo_empty", ""));
    };
    let (bw, bh) = (right - left + 1, bottom - top + 1);
    let (w, h) = fit_size(bw, bh, max);
    let small: Vec<Option<[u8; 3]>> = if (w, h) == (bw, bh) {
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = pic.px[(top + y) * pic.w + left + x];
                (p[3] >= 128).then_some([p[0], p[1], p[2]])
            })
            .collect()
    } else {
        shrink(&pic, (left, top, bw, bh), (w, h))
    };
    // The game's colours have 5 bits a channel.
    let game: Vec<Option<[u8; 3]>> = small.iter().map(|p| p.map(|c| c.map(|v| v >> 3))).collect();
    let mut count: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    for c in game.iter().flatten() {
        *count.entry(*c).or_default() += 1;
    }
    let fewer_colours = count.len() > room;
    let colours: Vec<[u8; 3]> = if fewer_colours { merge(&count, room) } else { count.keys().copied().collect() };
    let number: BTreeMap<[u8; 3], u8> = count.keys().map(|c| (*c, closest(&colours, *c) as u8 + 1)).collect();
    let solid = pic.px.iter().all(|p| p[3] >= 128);
    Ok(Reduced {
        px: game.iter().map(|p| p.map_or(0, |c| number[&c])).collect(),
        colours,
        fit: Fit { width: w, height: h, from_width: bw, from_height: bh, fewer_colours, solid, under_version: false },
    })
}

/// Turns a person's image into the logo the game loads: without its empty
/// margins, made smaller if it does not fit, centred on the screen and with
/// `room` colours at most.
fn convert(bytes: &[u8], room: usize) -> Result<Logo> {
    let small = reduce(bytes, LOGO_SIZE, room)?;
    let (w, h) = (small.fit.width, small.fit.height);
    let (cw, ch) = CANVAS;
    let x0 = SCREEN.0 / 2 - CANVAS_LEFT - w / 2;
    let y0 = (ch - h) / 2;
    let mut px = vec![0u8; cw * ch];
    for (y, row) in small.px.chunks_exact(w).enumerate() {
        px[(y0 + y) * cw + x0..][..w].copy_from_slice(row);
    }
    let mut colours = vec![[0u8; 3]];
    colours.extend(small.colours.iter().map(|c| shown(*c)));
    colours.resize(LOGO_COLOURS_N, [0; 3]);
    let fit = Fit { under_version: y0 + h > VERSION_AT.1, ..small.fit };
    Ok(Logo { art: Indexed { w: cw, h: ch, px, colours }, map: own_map(), fit })
}

/// The game's own logo, with the colours the game loads for it, and its map.
fn game_logo(f: &Files) -> Result<(Indexed, Vec<u8>)> {
    let mut logo = read_tiles(&f.original(LOGO)?, LOGO)?;
    // One drawn by hand may have its tiles in rows of any length: the map says which goes where.
    if logo.w < 8 {
        return Err(ForgeError::new("cover_file", format!("{LOGO}: {}×{}", logo.w, logo.h)));
    }
    logo.colours = read_colours(&f.original(LOGO_COLOURS)?, LOGO_COLOURS)?;
    logo.colours.resize(LOGO_COLOURS_N, [0; 3]);
    Ok((logo, f.original(LOGO_MAP)?))
}

/// The file of colours of a logo: the game loads the first `LOGO_COLOURS_N`,
/// and the rest of the file stays as the game has it.
fn colours_file(f: &Files, logo: &Indexed) -> Result<Vec<u8>> {
    let mut all = read_colours(&f.original(LOGO_COLOURS)?, LOGO_COLOURS)?;
    all.resize(all.len().max(LOGO_COLOURS_N), [0; 3]);
    all[..LOGO_COLOURS_N].copy_from_slice(&logo.colours[..LOGO_COLOURS_N]);
    Ok(write_colours(&all))
}

// ---------------------------------------------------------------- the title screen, drawn

/// A background of the title screen: 8×8 tiles and where each one goes.
pub(crate) struct Layer {
    pub(crate) tiles: Indexed,
    pub(crate) map: Vec<u16>,
}

/// Places the map of a background needs at least: the ones on the screen, 32 a row.
const MAP_ON_SCREEN: usize = 32 * SCREEN.1 / 8;

impl Layer {
    fn read(f: &Files, base: &str) -> Result<Layer> {
        let (png, bin) = (format!("{base}.png"), format!("{base}.bin"));
        Layer::new(read_tiles(&f.original(&png)?, &png)?, &f.original(&bin)?, &bin)
    }

    pub(crate) fn new(tiles: Indexed, map: &[u8], rel: &str) -> Result<Layer> {
        let map: Vec<u16> = map.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        if map.len() < MAP_ON_SCREEN || tiles.w < 8 {
            return Err(ForgeError::new("cover_file", rel));
        }
        Ok(Layer { tiles, map })
    }

    /// Row of colours and colour of the pixel, or `None` where the layer is see-through.
    pub(crate) fn at(&self, x: usize, y: usize) -> Option<(usize, usize)> {
        let entry = self.map[(y / 8) * 32 + x / 8] as usize;
        let (mut tx, mut ty) = (x % 8, y % 8);
        if entry & 0x400 != 0 {
            tx = 7 - tx;
        }
        if entry & 0x800 != 0 {
            ty = 7 - ty;
        }
        let (tile, per_row) = (entry & 0x3FF, self.tiles.w / 8);
        let colour =
            *self.tiles.px.get(((tile / per_row) * 8 + ty) * self.tiles.w + (tile % per_row) * 8 + tx)? as usize;
        (colour != 0).then_some((entry >> 12, colour))
    }
}

/// What is behind the logo, as the game draws it.
enum Scenery {
    Game {
        back: Layer,
        clouds: Layer,
        /// The 16 colours of both, that come after the logo's.
        colours: Vec<[u8; 3]>,
    },
    /// A picture of the person's, with the place in the list of its first colour.
    Mine(Behind, usize),
}

/// The title screen with what the person chose, as the game will find it.
struct Title {
    /// The logo, with its colours and the picture's if they share the list.
    logo: Indexed,
    map: Vec<u8>,
    version: Indexed,
    start: Indexed,
    scenery: Scenery,
    fit: Option<Fit>,
}

impl Title {
    fn new(f: &Files, cover: &Cover, own: &Own) -> Result<Title> {
        let (mut logo, map, fit) = if let Some(image) = &own.logo {
            let made = convert(image, if own.picture.is_some() { picture::LOGO_ROOM } else { LOGO_COLOURS_N - 1 })?;
            (made.art, made.map, Some(made.fit))
        } else {
            let (art, map) = game_logo(f)?;
            (art, map, None)
        };
        let scenery = if let Some(image) = &own.picture {
            let first = picture::squeeze(&mut logo, picture::LOGO_ROOM) + 1;
            let made = picture::fill(image, SHARED_COLOURS - first)?;
            logo.colours.truncate(first);
            logo.colours.extend(made.colours.iter().map(|c| shown(*c)));
            logo.colours.resize(SHARED_COLOURS, [0; 3]);
            Scenery::Mine(made, first)
        } else {
            let colours = read_colours(&f.original(BACK_COLOURS)?, BACK_COLOURS)?;
            Scenery::Game { back: Layer::read(f, BACK)?, clouds: Layer::read(f, CLOUDS)?, colours }
        };
        let mut version = read_indexed(&f.original(VERSION)?, VERSION)?;
        if cover.hide_version {
            version.px.fill(0);
        }
        let mut start = read_indexed(&f.original(START)?, START)?;
        if let Some(text) = &cover.start {
            write_start(&mut start, text)?;
        }
        Ok(Title { logo, map, version, start, scenery, fit })
    }

    /// The colours that follow the logo's in the game's list, for the engine's file: 16.
    fn colours_behind(&self, f: &Files, turn: u32) -> Result<Vec<[u8; 3]>> {
        match &self.scenery {
            Scenery::Game { colours, .. } => Ok(turned_list(colours, turn)),
            Scenery::Mine(..) => {
                let mut colours = read_colours(&f.original(BACK_COLOURS)?, BACK_COLOURS)?;
                for (place, c) in colours.iter_mut().zip(&self.logo.colours[LOGO_COLOURS_N..]) {
                    *place = *c;
                }
                Ok(colours)
            }
        }
    }

    /// The files of the engine that the person's choices change.
    fn files(&self, f: &Files, cover: &Cover) -> Result<Vec<Changed>> {
        let mut out = Vec::new();
        if cover.own_logo || cover.back == Back::Mine {
            out.push((LOGO_COLOURS, colours_file(f, &self.logo)?));
            out.push((LOGO, write_indexed(&self.logo)?));
        }
        if cover.own_logo {
            out.push((LOGO_MAP, self.map.clone()));
        }
        if cover.back != Back::Game {
            out.push((BACK_COLOURS, write_colours(&self.colours_behind(f, cover.turn())?)));
        }
        if cover.hide_version {
            out.push((VERSION, write_indexed(&self.version)?));
        }
        if cover.start.is_some() {
            out.push((START, write_indexed(&self.start)?));
        }
        if let Scenery::Mine(made, first) = &self.scenery {
            out.push((picture::FILE, made.tiles(*first)?));
        }
        Ok(out)
    }
}

/// The person's images that this title screen has.
pub(crate) struct Own {
    pub(crate) logo: Option<Vec<u8>>,
    pub(crate) picture: Option<Vec<u8>>,
}

impl Own {
    /// The new ones, or else the ones that are kept in the project.
    fn new(f: &Files, cover: &Cover, images: Images) -> Result<Own> {
        let given = |new: Option<&[u8]>, kept: &str, missing: &'static str| match new {
            Some(bytes) => Ok(bytes.to_vec()),
            None => f.maybe(kept)?.ok_or_else(|| ForgeError::new(missing, "")),
        };
        let logo = cover.own_logo.then(|| given(images.logo, SOURCE, "logo_missing"));
        let picture = cover.back == Back::Mine;
        let picture = picture.then(|| given(images.picture, PICTURE_SOURCE, "cover_picture_missing"));
        Ok(Own { logo: logo.transpose()?, picture: picture.transpose()? })
    }
}

/// A file of the engine and what the person's choices leave in it.
pub(crate) type Changed = (&'static str, Vec<u8>);

/// The title screen of either game with what the person chose.
enum Made {
    Emerald(Title),
    Firered(frlg::Title),
}

impl Made {
    fn new(host: &Host, project: &Project, cover: &Cover, images: Images) -> Result<Made> {
        if !available(host, project) {
            return Err(ForgeError::new("cover_unavailable", ""));
        }
        let f = files(host, &project.root);
        let own = Own::new(&f, cover, images)?;
        Ok(match project.manifest.game {
            Game::Emerald => Made::Emerald(Title::new(&f, cover, &own)?),
            Game::Firered => Made::Firered(frlg::Title::new(&f, cover, &own)?),
        })
    }

    /// A picture of the screen, with the game's own drawing in colours turned that much.
    fn draw(&self, turn: u32) -> Result<Vec<u8>> {
        let screen = match self {
            Made::Emerald(title) => draw(title, turn)?,
            Made::Firered(title) => title.draw(turn),
        };
        write_rgba(&screen, SCREEN.0, SCREEN.1)
    }

    fn files(&self, f: &Files, cover: &Cover) -> Result<Vec<Changed>> {
        match self {
            Made::Emerald(title) => title.files(f, cover),
            Made::Firered(title) => title.files(f, cover),
        }
    }
}

/// Puts the person's words in the game's picture, in the middle of the line that says how to start.
fn write_start(start: &mut Indexed, text: &str) -> Result<()> {
    let made = words::draw(text, START_TILES * 8)?;
    let per_row = (start.w / 8).max(1);
    let left = (START_TILES * 8 - made.w) / 2;
    for y in 0..words::HEIGHT {
        for x in 0..START_TILES * 8 {
            let tile = 1 + x / 8;
            let at = ((tile / per_row) * 8 + y) * start.w + (tile % per_row) * 8 + x % 8;
            let n = x.checked_sub(left).filter(|x| *x < made.w).map_or(0, |x| made.px[y * made.w + x]);
            *start.px.get_mut(at).ok_or_else(|| ForgeError::new("cover_file", START))? = n;
        }
    }
    Ok(())
}

/// The game's glow halfway, with its colours turned that much.
fn half_glow(turn: u32) -> [u8; 3] {
    let [dark, bright] = glow(turn);
    [0, 1, 2].map(|c| (dark[c] + bright[c]).div_ceil(2))
}

/// The two ends of the game's glow with its colours turned that much.
fn glow(turn: u32) -> [[u8; 3]; 2] {
    GLOW.map(|c| turned(shown(c), turn).map(|v| v >> 3))
}

/// The title screen as the game shows it once everything has slid into
/// place, from the project's own graphics: red, green, blue and a solid
/// fourth byte per pixel.
fn draw(title: &Title, turn: u32) -> Result<Vec<u8>> {
    let (sw, sh) = SCREEN;
    let Title { logo, map, version, start, scenery, .. } = title;
    if map.len() < MAP_SIDE * MAP_SIDE || logo.w < 8 {
        return Err(ForgeError::new("cover_file", LOGO_MAP));
    }
    // The logo's layer starts at the top of the screen, `CANVAS_LEFT` pixels in.
    let logo_at = |x: usize, y: usize| -> usize {
        let Some(lx) = x.checked_sub(CANVAS_LEFT).filter(|lx| *lx < MAP_SIDE * 8 && y < MAP_SIDE * 8) else {
            return 0;
        };
        let (tile, per_row) = (map[(y / 8) * MAP_SIDE + lx / 8] as usize, logo.w / 8);
        let at = ((tile / per_row) * 8 + y % 8) * logo.w + (tile % per_row) * 8 + lx % 8;
        logo.px.get(at).copied().unwrap_or(0) as usize
    };
    // The backgrounds' colours come after the logo's.
    let mut colours: Vec<[u8; 3]> = logo.colours.iter().map(|c| c.map(|v| v >> 3)).collect();
    if let Scenery::Game { colours: behind, .. } = scenery {
        colours.resize(LOGO_COLOURS_N, [0; 3]);
        colours.extend(turned_list(behind, turn).iter().map(|c| c.map(|v| v >> 3)));
        // The game makes the last one glow; this is the middle of the glow.
        if let Some(last) = colours.get_mut(LOGO_COLOURS_N + 15) {
            *last = half_glow(turn);
        }
    }
    let colour = |row: usize, n: usize| colours.get(row * 16 + n).copied().unwrap_or([0; 3]);

    let mut screen = vec![colours[0]; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let px = &mut screen[y * sw + x];
            match scenery {
                Scenery::Mine(made, first) => *px = colour(0, first + made.px[y * sw + x] as usize),
                Scenery::Game { back, clouds, .. } => {
                    if let Some((row, n)) = back.at(x, y) {
                        *px = colour(row, n);
                    }
                    // The clouds let what is behind show through.
                    if let Some((row, n)) = clouds.at(x, y) {
                        let cloud = colour(row, n);
                        *px = [0, 1, 2].map(|c| ((cloud[c] as u32 * 6 + px[c] as u32 * 15) / 16).min(31) as u8);
                    }
                }
            }
            let n = logo_at(x, y);
            if n != 0 {
                *px = colour(0, n);
            }
        }
    }
    // What the game draws on top: the version's name, «press start» and the line under it.
    let mut stamp = |img: &Indexed, from: (usize, usize), size: (usize, usize), to: (usize, usize)| {
        for y in 0..size.1 {
            for x in 0..size.0 {
                let (sx, sy, dx, dy) = (from.0 + x, from.1 + y, to.0 + x, to.1 + y);
                if sx >= img.w || sy >= img.h || dx >= sw || dy >= sh {
                    continue;
                }
                let n = img.px[sy * img.w + sx] as usize;
                if n != 0 {
                    screen[dy * sw + dx] = img.colours.get(n).map_or([0; 3], |c| c.map(|v| v >> 3));
                }
            }
        }
    };
    // The game cuts the picture into pieces of 64×32, row by row, and shows the first two side by side
    // (side by side in the picture too, or one above the other, as in a translated game).
    let per_row = (version.w / 64).max(1);
    for piece in 0..2 {
        stamp(
            version,
            ((piece % per_row) * 64, (piece / per_row) * 32),
            (64, 32),
            (VERSION_AT.0 + piece * 64, VERSION_AT.1),
        );
    }
    // Two lines of five pieces of four tiles; the first tile of the picture is not used.
    let per_row = (start.w / 8).max(1);
    for (line, top) in [104, 144].into_iter().enumerate() {
        for piece in 0..START_TILES {
            let tile = 1 + line * START_TILES + piece;
            stamp(start, ((tile % per_row) * 8, (tile / per_row) * 8), (8, 8), (48 + piece * 8, top));
        }
    }
    Ok(screen.iter().flat_map(|c| shown(*c).into_iter().chain([255])).collect())
}

#[derive(Serialize)]
pub struct Preview {
    /// The title screen, 240×160, as a PNG.
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
    /// How the person's logo fits, when it is theirs.
    pub fit: Option<Fit>,
    /// How the person's picture fills the screen, when there is one behind the logo.
    pub filled: Option<Filled>,
}

/// The title screen with the game's drawing in other colours.
#[derive(Serialize)]
pub struct Tinted {
    pub tint: u32,
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
}

/// How the title screen will look, without changing anything.
pub fn preview(host: &Host, project: &Project, cover: &Cover, images: Images) -> Result<Preview> {
    let _files = warm(host, project);
    let made = Made::new(host, project, cover, images)?;
    let png = made.draw(cover.turn())?;
    let (fit, filled) = match made {
        Made::Emerald(title) => match title.scenery {
            Scenery::Mine(behind, _) => (title.fit, Some(behind.filled)),
            Scenery::Game { .. } => (title.fit, None),
        },
        Made::Firered(title) => (title.fit, title.behind.map(|(behind, _)| behind.filled)),
    };
    Ok(Preview { png, fit, filled })
}

/// The title screen with the rest of what the person chose and the game's drawing in each of the other colours
/// there are.
pub fn tints(host: &Host, project: &Project, cover: &Cover, images: Images) -> Result<Vec<Tinted>> {
    let _files = warm(host, project);
    let made = Made::new(host, project, &Cover { back: Back::Game, ..cover.clone() }, images)?;
    crate::pokemon::turns().map(|tint| Ok(Tinted { tint, png: made.draw(tint)? })).collect()
}

// ---------------------------------------------------------------- view, save, build

/// What the interface needs to ask about the title screen.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub settings: Cover,
    /// `false`: this project does not have its game's title screen, so it cannot be changed.
    pub available: bool,
    /// The person gave a logo before; it is kept even while the game's own is shown.
    pub has_logo: bool,
    /// Largest logo that fits, in pixels. A bigger image is made smaller.
    pub logo_width: usize,
    pub logo_height: usize,
    /// The person gave a picture for behind the logo before.
    pub has_picture: bool,
    /// They made an opening of their own before.
    pub has_intro: bool,
}

fn logo_size(project: &Project) -> (usize, usize) {
    match project.manifest.game {
        Game::Emerald => LOGO_SIZE,
        Game::Firered => frlg::LOGO_SIZE,
    }
}

/// One of the person's images, to draw on it: the one they have just picked or, without any, the one that is kept.
/// If its points go to the game one by one it is given as it is, and if not, as the game shows it.
pub fn alone(host: &Host, project: &Project, logo: bool, new: Option<&[u8]>) -> Result<Vec<u8>> {
    let (kept, missing) = if logo { (SOURCE, "logo_missing") } else { (PICTURE_SOURCE, "cover_picture_missing") };
    let bytes = match new {
        Some(bytes) => bytes.to_vec(),
        None => files(host, &project.root).maybe(kept)?.ok_or_else(|| ForgeError::new(missing, ""))?,
    };
    let (pic, most) = (read_picture(&bytes)?, logo_size(project));
    let as_it_is = if logo { pic.w <= most.0 && pic.h <= most.1 } else { (pic.w, pic.h) == SCREEN };
    if as_it_is {
        return Ok(bytes);
    }
    if logo {
        let small = reduce(&bytes, most, LOGO_COLOURS_N - 1)?;
        let see = |&n: &u8| {
            n.checked_sub(1).map_or([0; 4], |n| {
                let [r, g, b] = shown(small.colours[n as usize]);
                [r, g, b, 255]
            })
        };
        return write_rgba(&small.px.iter().flat_map(see).collect::<Vec<u8>>(), small.fit.width, small.fit.height);
    }
    let made = picture::fill(&bytes, LOGO_COLOURS_N)?;
    let px: Vec<u8> = made.px.iter().flat_map(|&n| shown(made.colours[n as usize]).into_iter().chain([255])).collect();
    write_rgba(&px, SCREEN.0, SCREEN.1)
}

pub fn view(host: &Host, project: &Project) -> Result<View> {
    let _files = warm(host, project);
    let f = files(host, &project.root);
    let (logo_width, logo_height) = logo_size(project);
    Ok(View {
        settings: load(host, &project.root)?,
        available: available(host, project),
        has_logo: fs::exists(f.path(SOURCE)),
        logo_width,
        logo_height,
        has_picture: fs::exists(f.path(PICTURE_SOURCE)),
        has_intro: crate::movie::has_intro(host, &project.root)?,
    })
}

/// Keeps the person's choices, and the images they have just picked, after making sure the game can take them.
pub fn save(host: &Host, project: &Project, cover: &Cover, new: Images) -> Result<Cover> {
    fs::together(host, &project.root, || {
        let _files = warm(host, project);
        let f = files(host, &project.root);
        let start = cover.start.as_deref().map(words::tidy);
        let mut cover = Cover { format: FORMAT, tint: cover.turn(), start, ..cover.clone() };
        if cover.back == Back::Tint && cover.tint == 0 {
            cover.back = Back::Game;
        }
        if cover.own_intro {
            cover.skip_intro = false;
            if !crate::movie::has_intro(host, &project.root)? {
                return Err(ForgeError::new("cover_no_intro", ""));
            }
        }
        if cover != Cover::default() && !available(host, project) {
            return Err(ForgeError::new("cover_unavailable", ""));
        }
        if cover.music.as_ref().is_some_and(|m| !crate::hooks::constant(m, "MUS_")) {
            return Err(ForgeError::new("cover_music", cover.music.unwrap_or_default()));
        }
        if cover.redrawn() {
            // Made once whole: what the game cannot take says so here.
            Made::new(host, project, &cover, new)?;
        }
        for (wanted, bytes, rel) in
            [(cover.own_logo, new.logo, SOURCE), (cover.back == Back::Mine, new.picture, PICTURE_SOURCE)]
        {
            if let Some(bytes) = bytes.filter(|_| wanted) {
                f.write(rel, bytes)?;
            }
        }
        f.write(FILE, (serde_json::to_string_pretty(&cover)? + "\n").as_bytes())?;
        Ok(cover)
    })
}

/// Puts the person's title screen in the engine's graphics, or gives the
/// game's own back.
pub fn sync(host: &Host, project: &Project, cover: &Cover) -> Result<()> {
    fs::together(host, &project.root, || {
        let _files = warm(host, project);
        let f = files(host, &project.root);
        // Where the game's title screen is no longer whole there is nothing to make, but what Forge made is taken away.
        let whole = available(host, project);
        if !whole && cover.redrawn() {
            return Ok(());
        }
        let own = if cover.redrawn() {
            Made::new(host, project, cover, Images::default())?.files(&f, cover)?
        } else {
            Vec::new()
        };
        for rel in needed(project).iter().filter(|rel| whole || fs::exists(f.path(rel))) {
            f.put(rel, own.iter().find(|(own, _)| own == rel).map(|(_, bytes)| &bytes[..]))?;
        }
        if let Some((rel, bytes)) = own.iter().find(|(rel, _)| *rel == picture::FILE) {
            f.write(rel, bytes)?;
        }
        Ok(())
    })
}

/// What the title screen asks of the engine's code.
pub fn hooks(project: &Project, cover: &Cover) -> Hook {
    let game = project.manifest.game;
    Hook {
        skip_intro: cover.skip_intro,
        own_intro: cover.own_intro,
        music: cover.music.as_deref().map(|m| crate::gamedata::played(m).to_string()),
        glow: (game == Game::Emerald && cover.turn() != 0).then(|| glow(cover.turn())),
        picture: (cover.back == Back::Mine).then_some(game),
    }
}

/// The bytes of a file the interface sends as text: `data:image/png;base64,…` or the bare base64.
pub fn upload(text: &str) -> Result<Vec<u8>> {
    let data = text.rsplit_once("base64,").map_or(text, |(_, data)| data);
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for c in data.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' => continue,
            _ => return Err(ForgeError::new("logo_bad", "base64")),
        };
        held = held << 6 | six as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The logo a title screen is looked at with.
    pub(crate) enum LogoFrom<'a> {
        Game,
        Saved,
        New(&'a [u8]),
    }

    pub(crate) fn preview(host: &Host, project: &Project, logo: LogoFrom, hide_version: bool) -> Result<Preview> {
        let own_logo = !matches!(logo, LogoFrom::Game);
        let logo = if let LogoFrom::New(bytes) = logo { Some(bytes) } else { None };
        let cover = Cover { own_logo, hide_version, ..Default::default() };
        super::preview(host, project, &cover, Images { logo, picture: None })
    }

    pub(crate) fn save(host: &Host, project: &Project, cover: &Cover, logo: Option<&[u8]>) -> Result<Cover> {
        super::save(host, project, cover, Images { logo, picture: None })
    }

    fn convert(bytes: &[u8]) -> Result<Logo> {
        super::convert(bytes, LOGO_COLOURS_N - 1)
    }

    /// Lines thinner than half a pixel of the game are still lines; a soft shadow and the edge of a shape are not.
    #[test]
    fn thin_lines_are_not_lost_when_a_logo_shrinks() {
        let seen = |f: fn(usize, usize) -> [u8; 4]| -> Vec<String> {
            let px = (0..80 * 40).map(|i| f(i % 80, i / 80)).collect();
            let small = shrink(&Picture { w: 80, h: 40, px }, (0, 0, 80, 40), (10, 5));
            let rows = small.chunks(10);
            rows.map(|row| row.iter().map(|p| p.map_or('.', |c| if c == [255, 0, 0] { 'r' } else { '?' })).collect())
                .collect()
        };
        // A frame one pixel wide of the eight that make one.
        let frame = seen(|x, y| if x == 3 || x == 75 || y == 3 || y == 35 { RED } else { CLEAR });
        assert_eq!(frame, ["rrrrrrrrrr", "r........r", "r........r", "r........r", "rrrrrrrrrr"]);
        // A solid box that takes a quarter of the pixels around it.
        let solid = seen(|x, y| if (14..66).contains(&x) && (8..32).contains(&y) { RED } else { CLEAR });
        assert_eq!(solid, ["..........", "..rrrrrr..", "..rrrrrr..", "..rrrrrr..", ".........."]);
        assert_eq!(seen(|_, _| [255, 0, 0, 100]), [".........."; 5]);
    }

    /// A made-up image, pixel by pixel.
    pub(crate) fn image(w: usize, h: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let px: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
        write_rgba(&px, w, h).unwrap()
    }

    fn indexed(w: usize, h: usize, colours: &[[u8; 3]], pixel: impl Fn(usize, usize) -> u8) -> Indexed {
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect();
        Indexed { w, h, px, colours: colours.to_vec() }
    }

    /// The same picture with 4 bits a pixel, like the game's backgrounds.
    fn four_bits(img: &Indexed) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut bytes, img.w as u32, img.h as u32);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Four);
            enc.set_palette(img.colours.iter().flatten().copied().collect::<Vec<u8>>());
            let rows: Vec<u8> = img.px.chunks(2).map(|p| p[0] << 4 | p[1]).collect();
            enc.write_header().unwrap().write_image_data(&rows).unwrap();
        }
        bytes
    }

    pub(crate) fn project(dir: &std::path::Path, game: &str) -> Project {
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        let manifest = format!(
            "{{\"format\":1,\"name\":\"Prueba\",\"game\":\"{game}\",\"engine\":{{\"repo\":\"\",\"tag\":\"\"}}}}"
        );
        std::fs::write(dir.join(crate::project::MANIFEST), manifest).unwrap();
        crate::project::open(&Host::Native, &dir.to_string_lossy()).unwrap()
    }

    pub(crate) fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("forge-cover-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn pixel(png: &[u8], x: usize, y: usize) -> [u8; 3] {
        let pic = read_picture(png).unwrap();
        assert_eq!((pic.w, pic.h), SCREEN);
        let p = pic.px[y * pic.w + x];
        [p[0], p[1], p[2]]
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    pub(crate) const CLEAR: [u8; 4] = [9, 9, 9, 0];

    #[test]
    fn reads_what_the_interface_sends() {
        assert_eq!(upload("data:image/png;base64,SG9sYSwgRm9yamEh").unwrap(), b"Hola, Forja!");
        assert_eq!(upload("SG9sYQ==\n").unwrap(), b"Hola");
        assert_eq!(upload("AP8Q").unwrap(), [0x00, 0xFF, 0x10]);
        assert_eq!(upload("data:image/png;base64,¡no!").unwrap_err().code, "logo_bad");
    }

    #[test]
    fn a_small_logo_keeps_every_pixel() {
        // A 20×10 drawing with an empty margin of 3 around it.
        let made = convert(&image(26, 16, |x, y| {
            if !(3..23).contains(&x) || !(3..13).contains(&y) {
                CLEAR
            } else if x < 13 {
                RED
            } else {
                [16, 200, 64, 255]
            }
        }))
        .unwrap();
        let fit = Fit {
            width: 20,
            height: 10,
            from_width: 20,
            from_height: 10,
            fewer_colours: false,
            solid: false,
            under_version: false,
        };
        assert_eq!(made.fit, fit);
        assert_eq!((made.art.w, made.art.h, made.art.colours.len()), (256, 64, 224));
        // Centred on the screen: its middle is the screen's middle.
        let (left, top) = (120 - 29 - 10, 27);
        let at = |x: usize, y: usize| made.art.colours[made.art.px[y * 256 + x] as usize];
        assert_eq!(made.art.px[top * 256 + left - 1], 0);
        assert_eq!(made.art.px[(top - 1) * 256 + left], 0);
        assert_eq!(at(left, top), [255, 0, 0]);
        // The game's colours are coarser than a screen's: the closest one.
        assert_eq!(at(left + 19, top + 9), [16, 206, 66]);
        assert_eq!(made.art.px[(top + 10) * 256 + left + 19], 0);
        assert_eq!(made.art.px.iter().filter(|&&n| n != 0).count(), 200);
        // The see-through colour is the black behind the whole screen.
        assert_eq!(made.art.colours[0], [0, 0, 0]);
        assert_eq!(made.art.px.iter().max(), Some(&2));
    }

    /// To draw on them: what goes to the game point by point comes back as it was given, and anything else as it is seen.
    #[test]
    fn an_image_to_draw_on_is_the_one_the_game_shows() {
        let dir = temp("alone");
        let (host, project) = (Host::Native, project(&dir, "emerald"));
        let alone = |logo, new: Option<&[u8]>| super::alone(&host, &project, logo, new);
        assert_eq!(alone(true, None).unwrap_err().code, "logo_missing");
        assert_eq!(alone(false, None).unwrap_err().code, "cover_picture_missing");
        let halves = |w: usize, h: usize| image(w, h, move |x, _| if x < w / 2 { RED } else { CLEAR });
        for (logo, rel, (w, h)) in [(true, SOURCE, LOGO_SIZE), (false, PICTURE_SOURCE, SCREEN)] {
            files(&host, &project.root).write(rel, &halves(w, h)).unwrap();
            assert_eq!(alone(logo, None).unwrap(), halves(w, h));
        }
        // Without its margins and as big as there is room for, or all over the screen.
        let logo = read_picture(&alone(true, Some(&halves(1456, 240))).unwrap()).unwrap();
        assert_eq!((logo.w, logo.h, logo.px[0], logo.px[182 * 60 - 1]), (182, 60, RED, RED));
        let back = read_picture(&alone(false, Some(&halves(480, 320))).unwrap()).unwrap();
        assert_eq!((back.w, back.h, back.px[119], back.px[120]), (240, 160, RED, [0, 0, 0, 255]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_big_logo_is_made_smaller_with_the_same_shape() {
        assert_eq!(fit_size(182, 60, LOGO_SIZE), (182, 60));
        assert_eq!(fit_size(182, 64, LOGO_SIZE), (171, 60));
        assert_eq!(fit_size(728, 128, LOGO_SIZE), (182, 32));
        assert_eq!(fit_size(100, 600, LOGO_SIZE), (10, 60));
        assert_eq!(fit_size(183, 3, LOGO_SIZE), (182, 3));
        assert_eq!(fit_size(4000, 2, LOGO_SIZE), (182, 1));
        // Left half red, right half blue, four times too big, without margins.
        let made = convert(&image(728, 240, |x, _| if x < 364 { RED } else { BLUE })).unwrap();
        let fit = Fit {
            width: 182,
            height: 60,
            from_width: 728,
            from_height: 240,
            fewer_colours: false,
            solid: true,
            under_version: true,
        };
        assert_eq!(made.fit, fit);
        let at = |x: usize, y: usize| made.art.colours[made.art.px[y * 256 + x] as usize];
        assert_eq!(
            (at(0, 2), at(90, 61), at(91, 2), at(181, 61)),
            ([255, 0, 0], [255, 0, 0], [0, 0, 255], [0, 0, 255])
        );
        // The tallest logo still leaves two rows free above and below, and nothing to its right.
        // One that ends above the name of the version is not under it.
        assert!(!convert(&image(20, 36, |_, _| RED)).unwrap().fit.under_version);
        assert!(convert(&image(20, 38, |_, _| RED)).unwrap().fit.under_version);
        assert!(made.art.px[..2 * 256].iter().chain(&made.art.px[62 * 256..]).all(|&n| n == 0));
        assert_eq!(made.art.px[2 * 256 + 182], 0);
        // A soft edge: where half a pixel or more is see-through, nothing is drawn.
        let soft = convert(&image(400, 100, |x, _| [0, 255, 0, if x < 200 { 255 } else { 100 }])).unwrap();
        assert_eq!((soft.fit.from_width, soft.fit.width, soft.fit.height), (200, 120, 60));
        let uneven = image(364, 120, |x, _| if x % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] });
        let grey = convert(&uneven).unwrap();
        assert_eq!(grey.art.colours[grey.art.px[2 * 256 + 5] as usize], shown([128 >> 3; 3]));
    }

    #[test]
    fn too_many_colours_are_merged_into_close_ones() {
        // 60 × 60 different colours, far more than the game can show at once.
        let source = |x: usize, y: usize| [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255];
        let made = convert(&image(60, 60, source)).unwrap();
        assert!(made.fit.fewer_colours);
        assert_eq!(made.art.px.iter().filter(|&&n| n != 0).count(), 60 * 60);
        assert!(*made.art.px.iter().max().unwrap() as usize <= LOGO_COLOURS_N - 1);
        let (left, top) = (120 - 29 - 30, 2);
        let mut worst = 0;
        for y in 0..60 {
            for x in 0..60 {
                let got = made.art.colours[made.art.px[(top + y) * 256 + left + x] as usize];
                let want = source(x, y);
                for c in 0..3 {
                    worst = worst.max((got[c] as i32 - want[c] as i32).abs());
                }
            }
        }
        assert!(worst <= 40, "{worst}");
        // The same image gives the same logo, so a build does not rewrite it for nothing.
        assert_eq!(made.art, convert(&image(60, 60, source)).unwrap().art);
        // As many colours as there is room for: nothing is merged. One more, and they are.
        let colours = |n: usize| {
            convert(&image(32, 7, |x, y| {
                let i = (y * 32 + x).min(n - 1);
                [(i % 32 * 8) as u8, (i / 32 * 8) as u8, 0, 255]
            }))
            .unwrap()
        };
        let exact = colours(223);
        assert!(!exact.fit.fewer_colours);
        assert_eq!(exact.art.px.iter().max(), Some(&223));
        // In order: the last one is the reddest.
        assert_eq!(exact.art.colours[223], shown([31, 5, 0]));
        let over = colours(224);
        assert!(over.fit.fewer_colours && *over.art.px.iter().max().unwrap() <= 223);
    }

    #[test]
    fn refuses_what_cannot_be_a_logo() {
        assert_eq!(convert(b"esto no es una imagen").err().unwrap().code, "logo_bad");
        assert_eq!(convert(&image(8, 8, |_, _| CLEAR)).err().unwrap().code, "logo_empty");
        assert_eq!(convert(&image(MAX_SIDE + 1, 1, |_, _| RED)).err().unwrap().code, "logo_big");
        assert_eq!(convert(&vec![0; MAX_BYTES + 1]).err().unwrap().code, "logo_big");
    }

    #[test]
    fn colours_read_back_as_written() {
        let colours = vec![[0, 0, 0], [255, 238, 16], [8, 16, 24]];
        let file = write_colours(&colours);
        assert_eq!(file, b"JASC-PAL\r\n0100\r\n3\r\n0 0 0\r\n255 238 16\r\n8 16 24\r\n");
        assert_eq!(read_colours(&file, "x").unwrap(), colours);
        assert!(read_colours(b"JASC-PAL\r\n0100\r\n3\r\n0 0 0\r\n", "x").is_err());
        assert!(read_colours(b"nada", "x").is_err());
    }

    /// A made-up title screen with the shape of the game's files.
    fn made_up(dir: &std::path::Path) {
        let w = |rel: &str, bytes: &[u8]| {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::write(dir.join(rel), bytes).unwrap();
        };
        // The game's logo: a bar of colour 5 across the top of its drawing, with
        // the first tile left empty, since the game's map shows it under the logo.
        let mut list = vec![[0u8; 3]; 256];
        list[5] = [248, 248, 0];
        list[230] = [1, 2, 3];
        w(LOGO_COLOURS, &write_colours(&list));
        w(LOGO, &write_indexed(&indexed(256, 64, &list, |x, y| if y < 4 && x >= 8 { 5 } else { 0 })).unwrap());
        w(LOGO_MAP, &game_map());
        // The version's name: all colour 1.
        let sixteen: Vec<[u8; 3]> = (0..16).map(|i| [i * 16, 0, 255 - i * 16]).collect();
        w(VERSION, &write_indexed(&indexed(128, 32, &sixteen, |_, _| 1)).unwrap());
        // Backgrounds: tile 0 is empty and tile 1 is all one colour.
        let back: Vec<[u8; 3]> = (0..16).map(|i| [0, i * 16, 0]).collect();
        w(BACK_COLOURS, &write_colours(&back));
        w(&format!("{BACK}.png"), &four_bits(&indexed(16, 8, &back, |x, _| if x < 8 { 0 } else { 2 })));
        w(&format!("{CLOUDS}.png"), &four_bits(&indexed(16, 8, &back, |x, _| if x < 8 { 0 } else { 15 })));
        // The background fills the screen with the last row of colours; the clouds cover its lower half.
        let map = |tile: fn(usize, usize) -> u16| -> Vec<u8> {
            (0..32 * 32).flat_map(|i| (14 << 12 | tile(i % 32, i / 32)).to_le_bytes()).collect()
        };
        w(&format!("{BACK}.bin"), &map(|_, _| 1));
        w(&format!("{CLOUDS}.bin"), &map(|_, y| u16::from(y >= 10)));
        // «Press start»: every tile a different colour, to see which one lands where.
        w(START, &write_indexed(&indexed(160, 24, &sixteen, |x, y| ((x / 8 + y / 8 * 20) % 15 + 1) as u8)).unwrap());
    }

    /// The shape of the game's map of the logo: the drawing at the top and its first tile everywhere else.
    fn game_map() -> Vec<u8> {
        (0..32 * 32).map(|i| if i < 256 { i as u8 } else { 0 }).collect()
    }

    #[test]
    fn draws_the_title_screen_the_way_the_game_layers_it() {
        let dir = temp("draw");
        made_up(&dir);
        let (host, p) = (Host::Native, project(&dir, "emerald"));
        let with = preview(&host, &p, LogoFrom::Game, false).unwrap();
        assert!(with.fit.is_none());
        let at = |x, y| pixel(&with.png, x, y);
        // Background: its colour 2, as the game shows it.
        let green = shown([0, 32 >> 3, 0]);
        assert_eq!(at(0, 40), green);
        // The logo's drawing starts at column 29 (its bar, one tile further) and covers the background.
        assert_eq!((at(36, 0), at(37, 0), at(239, 3), at(239, 4)), (green, [255, 255, 0], [255, 255, 0], green));
        // The clouds let the background through: 6 parts of theirs, 15 of what is behind.
        let glow = [16u32, 20, 12];
        let cloudy = shown([0, 1, 2].map(|c| ((glow[c] * 6 + [0, 4, 0][c] * 15) / 16).min(31) as u8));
        assert_eq!((at(0, 79), at(0, 80)), (green, cloudy));
        // The version's name, above everything, in its own colours.
        let name = shown([16 >> 3, 0, 239 >> 3]);
        assert_eq!((at(65, 50), at(66, 50), at(193, 81), at(194, 79), at(66, 82)), (green, name, name, green, cloudy));
        // «Press start» and the line under it: twenty tiles each, from the picture's second one.
        let tile = |n: usize| shown(sixteen_colour(n % 15 + 1));
        assert_eq!((at(47, 104), at(48, 104), at(207, 111), at(208, 111)), (cloudy, tile(1), tile(20), cloudy));
        assert_eq!((at(48, 144), at(207, 151), at(48, 152)), (tile(21), tile(40), cloudy));

        // Without the version's name only its place changes.
        let without = preview(&host, &p, LogoFrom::Game, true).unwrap();
        assert_eq!(pixel(&without.png, 66, 50), green);
        assert_eq!(pixel(&without.png, 48, 104), tile(1));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn sixteen_colour(i: usize) -> [u8; 3] {
        [(i * 16) as u8 >> 3, 0, (255 - i * 16) as u8 >> 3]
    }

    #[test]
    fn puts_the_logo_in_the_game_and_gives_the_original_back() {
        let dir = temp("sync");
        made_up(&dir);
        let (host, p) = (Host::Native, project(&dir, "emerald"));
        let now = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let first: Vec<Vec<u8>> = [LOGO, LOGO_COLOURS, VERSION, LOGO_MAP].iter().map(|rel| now(rel)).collect();
        let v = view(&host, &p).unwrap();
        assert!(v.available && !v.has_logo && v.settings == Cover::default());
        assert_eq!((v.logo_width, v.logo_height), (182, 60));

        // Nothing chosen: nothing is written.
        sync(&host, &p, &v.settings).unwrap();
        assert!(!dir.join(KEPT).exists() && !dir.join(FILE).exists());

        // A logo of the person's has to come with its image.
        let mine = Cover { own_logo: true, skip_intro: true, ..Default::default() };
        assert_eq!(save(&host, &p, &mine, None).unwrap_err().code, "logo_missing");
        assert_eq!(save(&host, &p, &mine, Some(b"nada")).unwrap_err().code, "logo_bad");
        assert!(!dir.join(FILE).exists() && !dir.join(SOURCE).exists());
        let picture = image(40, 20, |x, _| if x < 20 { RED } else { BLUE });
        assert_eq!(save(&host, &p, &mine, Some(&picture)).unwrap(), mine);
        assert_eq!(load(&host, &p.root).unwrap(), mine);
        assert_eq!(now(SOURCE), picture);
        assert!(view(&host, &p).unwrap().has_logo);
        // Saving changes nothing in the game until it is built.
        assert_eq!(now(LOGO), first[0]);

        sync(&host, &p, &mine).unwrap();
        let logo = read_indexed(&now(LOGO), LOGO).unwrap();
        assert_eq!((logo.w, logo.h, logo.colours.len()), (256, 64, 224));
        assert_eq!(logo.px.iter().filter(|&&n| n != 0).count(), 40 * 20);
        let colours = read_colours(&now(LOGO_COLOURS), LOGO_COLOURS).unwrap();
        // Blue sorts before red; what the game does not load stays as it was.
        assert_eq!((colours.len(), colours[0], colours[1], colours[2]), (256, [0, 0, 0], [0, 0, 255], [255, 0, 0]));
        assert_eq!(colours[230], [1, 2, 3]);
        assert_eq!(now(VERSION), first[2]);
        // The game's own files are kept, and a second build writes nothing.
        assert_eq!(now(&format!("{KEPT}/{LOGO}")), first[0]);
        assert_eq!(now(&format!("{KEPT}/{LOGO_COLOURS}")), first[1]);
        assert!(!dir.join(format!("{KEPT}/{VERSION}")).exists());
        // Its map shows an empty tile under the drawing, not the drawing's first one.
        assert_eq!(now(&format!("{KEPT}/{LOGO_MAP}")), first[3]);
        assert_eq!(now(LOGO_MAP), own_map());
        let date = |rel: &str| std::fs::metadata(dir.join(rel)).unwrap().modified().unwrap();
        let before = (date(LOGO), date(LOGO_COLOURS), date(LOGO_MAP));
        std::thread::sleep(std::time::Duration::from_millis(20));
        sync(&host, &p, &mine).unwrap();
        assert_eq!((date(LOGO), date(LOGO_COLOURS), date(LOGO_MAP)), before);

        // The preview shows it, and still knows the game's own.
        let shown_now = preview(&host, &p, LogoFrom::Saved, false).unwrap();
        assert_eq!(shown_now.fit.as_ref().map(|f| (f.width, f.height)), Some((40, 20)));
        assert_eq!(pixel(&shown_now.png, 120 - 20, 22), [255, 0, 0]);
        assert_eq!(pixel(&shown_now.png, 120, 22), [0, 0, 255]);
        let game = preview(&host, &p, LogoFrom::Game, false).unwrap();
        assert_eq!(pixel(&game.png, 37, 0), [255, 255, 0]);
        let other = image(4, 4, |_, _| [0, 255, 0, 255]);
        let new = preview(&host, &p, LogoFrom::New(&other), true).unwrap();
        assert_eq!(pixel(&new.png, 119, 31), [0, 255, 0]);
        assert_eq!(now(SOURCE), picture);

        // Without the version's name: an empty picture with the same colours.
        let both = Cover { hide_version: true, ..mine.clone() };
        save(&host, &p, &both, None).unwrap();
        sync(&host, &p, &both).unwrap();
        let version = read_indexed(&now(VERSION), VERSION).unwrap();
        let was = read_indexed(&first[2], VERSION).unwrap();
        assert!(version.px.iter().all(|&n| n == 0));
        assert_eq!((version.w, version.h, &version.colours), (128, 32, &was.colours));
        assert_eq!(now(&format!("{KEPT}/{VERSION}")), first[2]);

        // Back to the original game: every file as it came. The person's image is kept.
        let back = save(&host, &p, &Cover::default(), None).unwrap();
        sync(&host, &p, &back).unwrap();
        let last: Vec<Vec<u8>> = [LOGO, LOGO_COLOURS, VERSION, LOGO_MAP].iter().map(|rel| now(rel)).collect();
        assert_eq!(last, first);
        assert_eq!(now(SOURCE), picture);
        // And the person's again, from the kept image.
        sync(&host, &p, &save(&host, &p, &mine, None).unwrap()).unwrap();
        assert_eq!(read_indexed(&now(LOGO), LOGO).unwrap(), logo);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The game shows the first tile of the logo's drawing everywhere under
    /// it. Its own logo leaves that tile empty; a person's may not.
    #[test]
    fn a_logo_that_fills_its_corner_does_not_repeat_under_itself() {
        let dir = temp("corner");
        made_up(&dir);
        let (host, p) = (Host::Native, project(&dir, "emerald"));
        let f = files(&host, &p.root);
        let picture = image(182, 60, |_, _| RED);
        let made = convert(&picture).unwrap();
        // It reaches the first tile, and leaves the one its map uses for «nothing» empty.
        assert_ne!(made.art.px[2 * 256], 0);
        let free = FREE_TILE as usize * 8;
        assert!((0..8).all(|y| made.art.px[y * 256 + free..][..8].iter().all(|&n| n == 0)));
        assert_eq!(made.map.len(), 32 * 32);
        assert!(made.map[..256].iter().enumerate().all(|(i, &tile)| tile as usize == i));
        assert!(made.map[256..].iter().all(|&tile| tile == FREE_TILE));
        let at = |screen: &[u8], x: usize, y: usize| [0, 1, 2].map(|c| screen[(y * 240 + x) * 4 + c]);
        let (red, green) = ([255, 0, 0], shown([0, 32 >> 3, 0]));
        // With the game's map the corner would cover the screen under the logo.
        let cover = Cover { own_logo: true, hide_version: true, ..Default::default() };
        let mut title = Title::new(&f, &cover, &Own { logo: Some(picture.clone()), picture: None }).unwrap();
        assert_eq!((&title.logo, &title.map), (&made.art, &made.map));
        let right = draw(&title, 0).unwrap();
        title.map = game_map();
        let wrong = draw(&title, 0).unwrap();
        assert_eq!(
            (at(&wrong, 29, 2), at(&wrong, 120, 61), at(&wrong, 120, 66), at(&wrong, 29, 74)),
            (red, red, red, red)
        );
        // With its own, the logo ends where its drawing ends.
        assert_eq!(
            (at(&right, 29, 2), at(&right, 120, 61), at(&right, 120, 66), at(&right, 29, 74)),
            (red, red, green, green)
        );
        assert_eq!((at(&right, 28, 30), at(&right, 211, 30)), (green, green));
        let shown_now = preview(&host, &p, LogoFrom::New(&picture), true).unwrap();
        assert_eq!(pixel(&shown_now.png, 29, 74), green);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: the real title screen is made the way this
    /// module counts on, takes a logo, and comes back byte for byte.
    #[test]
    fn real_title_screen_takes_a_logo_and_comes_back() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = temp("real");
        let layers = [BACK, CLOUDS].map(|base| [format!("{base}.png"), format!("{base}.bin")]).concat();
        let fixed = [LOGO, LOGO_COLOURS, LOGO_MAP, VERSION, BACK_COLOURS, START].map(String::from);
        for rel in fixed.iter().chain(&layers) {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
        }
        let (host, p) = (Host::Native, project(&dir, "emerald"));
        let first = |rel: &str| std::fs::read(decomp.join(rel)).unwrap();
        let now = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let depth = |bytes: &[u8]| png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap().info().bit_depth;

        // What the game's code does with the files.
        let code = |rel: &str| std::fs::read_to_string(decomp.join(rel)).unwrap();
        let title = code("src/title_screen.c");
        for needed in [
            "BGCNT_256COLOR | BGCNT_AFF256x256",
            "LoadPalette(gTitleScreenBgPalettes, BG_PLTT_ID(0), 15 * PLTT_SIZE_4BPP);",
            "SetGpuReg(REG_OFFSET_BG2X_L, -29 * 256);",
            "gTasks[taskId].tBg2Y != 0)\n        gTasks[taskId].tBg2Y++;",
            "SetGpuReg(REG_OFFSET_BLDCNT, BLDCNT_TGT1_BG1 | BLDCNT_EFFECT_BLEND | BLDCNT_TGT2_BG0 | BLDCNT_TGT2_BD);",
            "SetGpuReg(REG_OFFSET_BLDALPHA, BLDALPHA_BLEND(6, 15));",
            "#define VERSION_BANNER_LEFT_X 98\n",
            "#define VERSION_BANNER_RIGHT_X 162\n",
            "#define VERSION_BANNER_Y_GOAL 66\n",
            "    .shape = SPRITE_SHAPE(64x32),",
            "#define START_BANNER_X 128\n",
            "CreatePressStartBanner(START_BANNER_X, 108);",
            "CreateCopyrightBanner(START_BANNER_X, 148);",
            "    .shape = SPRITE_SHAPE(32x8),",
            "    ANIMCMD_FRAME(1, 4),",
        ] {
            assert!(title.contains(needed), "src/title_screen.c: {needed}");
        }
        let graphics = code("src/graphics.c");
        for needed in [
            r#"INCBIN_U16("graphics/title_screen/pokemon_logo.gbapal","#,
            r#""graphics/title_screen/rayquaza_and_clouds.gbapal");"#,
            r#"INCGFX_U32("graphics/title_screen/pokemon_logo.png", ".8bpp.smol");"#,
            r#"INCGFX_U32("graphics/title_screen/pokemon_logo.bin", ".smolTM");"#,
            r#"INCGFX_U16("graphics/title_screen/emerald_version.png", ".gbapal");"#,
            r#"INCGFX_U32("graphics/title_screen/emerald_version.png", ".8bpp.smol", "-mwidth 8 -mheight 4");"#,
        ] {
            assert!(graphics.contains(needed), "src/graphics.c: {needed}");
        }
        assert!(code("graphics_file_rules.mk")
            .contains("$(TITLESCREENGFXDIR)/pokemon_logo.gbapal: %.gbapal: %.pal\n\t$(GFX) $< $@ -num_colors 224\n"));

        // And the files themselves: the logo's drawing, one byte a pixel, with
        // its first tile empty because its map shows it under the drawing.
        let logo = read_indexed(&first(LOGO), LOGO).unwrap();
        assert_eq!(((logo.w, logo.h), depth(&first(LOGO))), (CANVAS, png::BitDepth::Eight));
        assert_eq!(first(LOGO_MAP), game_map());
        assert!((0..8).all(|y| logo.px[y * 256..][..8].iter().all(|&n| n == 0)));
        let colours = read_colours(&first(LOGO_COLOURS), LOGO_COLOURS).unwrap();
        assert_eq!((colours.len(), colours[0]), (256, [0, 0, 0]));
        assert_eq!(write_colours(&colours), first(LOGO_COLOURS));
        // The version's name: two pieces of 64×32, side by side or one above the other.
        let version = read_indexed(&first(VERSION), VERSION).unwrap();
        assert!(matches!((version.w, version.h), (128, 32) | (64, 64)), "{}×{}", version.w, version.h);
        assert_eq!(version.colours.len(), 16);
        let start = read_indexed(&first(START), START).unwrap();
        assert_eq!((start.w, start.h), (160, 24));
        assert_eq!(read_colours(&first(BACK_COLOURS), BACK_COLOURS).unwrap().len(), 16);

        // The game's own title screen: every pixel of the logo lands 29 to the right of its drawing.
        let v = view(&host, &p).unwrap();
        assert!(v.available && !v.has_logo);
        let seen = read_picture(&preview(&host, &p, LogoFrom::Game, true).unwrap().png).unwrap();
        assert_eq!((seen.w, seen.h), SCREEN);
        let mut checked = 0;
        for y in 0..64 {
            for x in 0..240 - 29 {
                let n = logo.px[y * 256 + x] as usize;
                if n != 0 {
                    let want = shown(colours[n].map(|c| c >> 3));
                    assert_eq!(seen.px[y * 240 + x + 29][..3], want, "{x},{y}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 3000, "{checked}");
        // Under the logo, the background and not the logo's colours.
        let with_name = read_picture(&preview(&host, &p, LogoFrom::Game, false).unwrap().png).unwrap();
        let differ = (0..240 * 160).filter(|&i| seen.px[i] != with_name.px[i]).map(|i| (i % 240, i / 240));
        let (xs, ys): (Vec<usize>, Vec<usize>) = differ.unzip();
        // The version's name only changes its own place, and both of its pieces are there.
        assert!(xs.iter().any(|x| *x < 130) && xs.iter().any(|x| *x >= 130));
        assert!(xs.iter().all(|x| (66..194).contains(x)) && ys.iter().all(|y| (50..82).contains(y)));

        // A made-up logo, bigger than the game can show.
        let picture = image(400, 150, |x, y| match ((x / 40 + y / 30) % 3, x < 20 || y < 20) {
            (_, true) => CLEAR,
            (0, _) => [255, 196, 0, 255],
            (1, _) => [40, 60, 200, 255],
            _ => [250, 250, 250, 255],
        });
        let mine = Cover { skip_intro: true, own_logo: true, hide_version: true, ..Default::default() };
        assert_eq!(save(&host, &p, &mine, Some(&picture)).unwrap(), mine);
        sync(&host, &p, &mine).unwrap();
        let made = read_indexed(&now(LOGO), LOGO).unwrap();
        assert_eq!(((made.w, made.h), depth(&now(LOGO)), made.colours.len()), (CANVAS, png::BitDepth::Eight, 224));
        // 380×130 without its margin: 175×60 in the game, centred.
        let drawn: Vec<(usize, usize)> =
            (0..256 * 64).filter(|&i| made.px[i] != 0).map(|i| (i % 256, i / 256)).collect();
        let (left, right) = (drawn.iter().map(|d| d.0).min().unwrap(), drawn.iter().map(|d| d.0).max().unwrap());
        let (top, bottom) = (drawn.iter().map(|d| d.1).min().unwrap(), drawn.iter().map(|d| d.1).max().unwrap());
        assert_eq!((left, right, top, bottom), (91 - 87, 91 - 87 + 174, 2, 61));
        let colours_now = read_colours(&now(LOGO_COLOURS), LOGO_COLOURS).unwrap();
        assert_eq!((colours_now.len(), colours_now[0]), (256, [0, 0, 0]));
        assert_eq!(colours_now[224..], colours[224..]);
        assert_eq!(now(LOGO_MAP), own_map());
        let blank = read_indexed(&now(VERSION), VERSION).unwrap();
        assert!(blank.px.iter().all(|&n| n == 0));
        assert_eq!((blank.w, blank.h, &blank.colours), (version.w, version.h, &version.colours));
        for rel in [LOGO, LOGO_COLOURS, LOGO_MAP, VERSION] {
            assert_eq!(now(&format!("{KEPT}/{rel}")), first(rel), "{rel}");
        }
        // The preview of what was saved is the title screen with that logo and no version's name.
        let mine_seen = read_picture(&preview(&host, &p, LogoFrom::Saved, true).unwrap().png).unwrap();
        let yellow = shown([255 >> 3, 196 >> 3, 0]);
        assert!((0..240 * 64).filter(|&i| mine_seen.px[i][..3] == yellow).count() > 500);
        assert_eq!(mine_seen.px[100 * 240..], seen.px[100 * 240..]);

        // Back to the game's own: the four files, byte for byte.
        let back = save(&host, &p, &Cover::default(), None).unwrap();
        sync(&host, &p, &back).unwrap();
        for rel in [LOGO, LOGO_COLOURS, LOGO_MAP, VERSION] {
            assert_eq!(now(rel), first(rel), "{rel}");
        }
        assert_eq!(now(SOURCE), picture);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_project_without_its_games_title_screen_is_left_alone() {
        let dir = temp("firered");
        made_up(&dir);
        // The files are Emerald's, and this is FireRed.
        let (host, p) = (Host::Native, project(&dir, "firered"));
        assert!(!view(&host, &p).unwrap().available);
        let mine = Cover { skip_intro: true, ..Default::default() };
        assert_eq!(save(&host, &p, &mine, None).unwrap_err().code, "cover_unavailable");
        assert_eq!(preview(&host, &p, LogoFrom::Game, false).err().unwrap().code, "cover_unavailable");
        assert_eq!(save(&host, &p, &Cover::default(), None).unwrap(), Cover::default());
        sync(&host, &p, &mine).unwrap();
        assert!(!dir.join(KEPT).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What is on the screen going by the files of the engine alone, read the way its code reads them.
    type Screen = fn(&Trial, &Cover) -> Vec<[u8; 3]>;

    /// A project to try things on, with the title screen of its game as it came.
    pub(crate) struct Trial {
        pub(crate) p: Project,
        screen: Screen,
        real: bool,
        dir: PathBuf,
        pub(crate) first: BTreeMap<&'static str, Vec<u8>>,
    }

    /// Tries it on a made-up title screen and, with `FORGE_TEST_DECOMP`, on the real one.
    pub(crate) fn try_on(game: &str, tag: &str, made_up: fn(&std::path::Path), screen: Screen, check: fn(&Trial)) {
        let real = std::env::var_os("FORGE_TEST_DECOMP").map(PathBuf::from);
        for decomp in std::iter::once(None).chain(real.map(Some)) {
            let dir = temp(&format!("{game}-{tag}"));
            let p = project(&dir, game);
            made_up(&dir);
            for (rel, decomp) in needed(&p).iter().zip(decomp.iter().cycle()) {
                std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
            }
            let first = needed(&p).iter().map(|rel| (*rel, std::fs::read(dir.join(rel)).unwrap())).collect();
            eprintln!("{decomp:?}");
            check(&Trial { p, screen, real: decomp.is_some(), dir: dir.clone(), first });
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    impl Trial {
        pub(crate) fn now(&self, rel: &str) -> Vec<u8> {
            std::fs::read(self.dir.join(rel)).unwrap()
        }

        /// Saves it and makes the graphics, which have to be what the preview shows. Answers what was kept.
        pub(crate) fn put(&self, cover: &Cover, images: Images) -> Cover {
            let kept = super::save(&Host::Native, &self.p, cover, images).unwrap();
            assert_eq!(load(&Host::Native, &self.p.root).unwrap(), kept);
            sync(&Host::Native, &self.p, &kept).unwrap();
            let seen = read_picture(&self.seen(&kept)).unwrap().px;
            let same = (self.screen)(self, &kept).iter().zip(&seen).all(|(made, seen)| made[..] == seen[..3]);
            assert!(same, "los archivos no dan lo que enseña la vista previa: {kept:?}");
            kept
        }

        fn seen(&self, cover: &Cover) -> Vec<u8> {
            super::preview(&Host::Native, &self.p, cover, Images::default()).unwrap().png
        }

        fn refused(&self, cover: &Cover, images: Images) -> &'static str {
            super::save(&Host::Native, &self.p, cover, images).unwrap_err().code
        }

        /// The files of the engine that are not the game's own.
        pub(crate) fn changed(&self) -> Vec<&'static str> {
            self.first.iter().filter(|(rel, was)| self.now(rel) != **was).map(|(rel, _)| *rel).collect()
        }

        fn back_to_the_game(&self) {
            let game = super::save(&Host::Native, &self.p, &Cover::default(), Images::default()).unwrap();
            sync(&Host::Native, &self.p, &game).unwrap();
            assert_eq!(self.changed(), [""; 0]);
        }

        /// What Forge has written of its own: the settings, the images, the picture's tiles and the game's files.
        fn written(&self) -> [bool; 5] {
            [FILE, SOURCE, PICTURE_SOURCE, picture::FILE, KEPT].map(|rel| self.dir.join(rel).exists())
        }
    }

    fn noise(x: usize, y: usize) -> [u8; 4] {
        let n = (x * 7919 + y * 104_729 + 1) * 2_654_435_761 >> 9;
        [x + n % 16, y + (n >> 8) % 40, (x + y) / 2 + (n >> 16) % 24, 255].map(|v| v as u8)
    }

    /// A picture with the shape of the screen, that many times smaller. The whole one has thousands of colours.
    pub(crate) fn noisy(times: usize) -> Vec<u8> {
        image(240 / times, 160 / times, |x, y| noise(x * times, y * times))
    }

    /// A logo without its corners and with more colours than the game can show, a little bigger than fits.
    pub(crate) fn colourful() -> Vec<u8> {
        let cut = |x: usize, y: usize| x.abs_diff(100) + y.abs_diff(35) > 110;
        image(200, 70, |x, y| if cut(x, y) { CLEAR } else { [x as u8, (y * 3) as u8, (250 - x) as u8, 255] })
    }

    /// The colour a point of a tile has in its drawing.
    pub(crate) fn point(img: &Indexed, tile: usize, x: usize, y: usize) -> usize {
        let per_row = img.w / 8;
        img.px[(tile / per_row * 8 + y % 8) * img.w + tile % per_row * 8 + x % 8] as usize
    }

    /// The person's picture is on those rows of the screen, which nothing covers, and its tiles only have the
    /// numbers that go after the logo's and before `end`.
    pub(crate) fn shows_the_picture(t: &Trial, cover: &Cover, rows: std::ops::Range<usize>, logo: &str, end: u8) {
        let seen = (t.screen)(t, cover);
        let far = |i: usize| (0..3).map(|c| seen[i][c].abs_diff(noise(i % 240, i / 240)[c])).max().unwrap();
        let worst = (rows.start * 240..rows.end * 240).map(far).max().unwrap();
        assert!(worst <= 40, "{worst}");
        let [logo, tiles] = [logo, picture::FILE].map(|rel| read_indexed(&t.now(rel), rel).unwrap().px);
        let first = logo.iter().max().unwrap() + 1;
        assert_eq!(tiles.len(), 601 * 64);
        assert!(tiles[..64].iter().all(|n| *n == 0) && tiles[64..].iter().all(|n| (first..end).contains(n)));
    }

    fn rebuilt(t: &Trial, cover: &Cover) -> Vec<[u8; 3]> {
        let art = |rel: &str| read_indexed(&t.now(rel), rel).unwrap();
        let list = |rel: &str| read_colours(&t.now(rel), rel).unwrap();
        let layer = |base: &str| Layer::new(art(&format!("{base}.png")), &t.now(&format!("{base}.bin")), base).unwrap();
        let (logo, places, version, start) = (art(LOGO), t.now(LOGO_MAP), art(VERSION), art(START));
        let (back, clouds) = (layer(BACK), layer(CLOUDS));
        let asked = hooks(&t.p, cover);
        let mine = asked.picture.map(|_| art(picture::FILE));
        let mut colours = [&list(LOGO_COLOURS)[..224], &list(BACK_COLOURS)[..16]].concat();
        // The engine's code makes the last one glow: halfway.
        let [dark, bright] = asked.glow.unwrap_or(GLOW);
        colours[239] = [0, 1, 2].map(|c| (dark[c] + bright[c]).div_ceil(2) << 3);
        let at = |x: usize, y: usize| -> [u8; 3] {
            // «Press start», the line under it and the name of the version have colours of their own.
            let line = [(13, 1), (18, 21)].into_iter().find(|(row, _)| *row == y / 8 && (48..208).contains(&x));
            let words = line.map_or(0, |(_, first)| point(&start, first + (x - 48) / 8, x, y));
            let name = ((66..194).contains(&x) && (50..82).contains(&y)).then(|| (x - 66, y - 50));
            let name = name.map(|(x, y)| if version.w == 64 { (x % 64, y + x / 64 * 32) } else { (x, y) });
            let name = name.map_or(0, |(x, y)| version.px[y * version.w + x] as usize);
            let own = x.checked_sub(29).map_or(0, |x| point(&logo, places[y / 8 * 32 + x / 8] as usize, x, y));
            let sixteen = |layer: &Layer| layer.at(x, y).map(|(row, n)| colours[row * 16 + n].map(|v| v as u32 >> 3));
            match (words, name, own, &mine) {
                (1.., ..) => start.colours[words],
                (_, 1.., ..) => version.colours[name],
                (_, _, 1.., _) => colours[own],
                (.., Some(mine)) => colours[point(mine, 1 + y / 8 * 30 + x / 8, x, y)],
                _ => {
                    let far = sixteen(&back).unwrap_or([0; 3]);
                    let through = |c: [u32; 3]| [0, 1, 2].map(|i| ((c[i] * 6 + far[i] * 15) / 16).min(31));
                    sixteen(&clouds).map_or(far, through).map(|v| (v << 3) as u8)
                }
            }
        };
        (0..240 * 160).map(|i| shown(at(i % 240, i / 240).map(|v| v >> 3))).collect()
    }

    fn emerald(tag: &str, check: fn(&Trial)) {
        try_on("emerald", tag, made_up, rebuilt, check);
    }

    #[test]
    fn a_picture_and_a_logo_are_what_the_files_show() {
        emerald("picture", |t| {
            let (logo, given) = (colourful(), noisy(1));
            let mine = Cover { own_logo: true, back: Back::Mine, ..Default::default() };
            t.put(&mine, Images { logo: Some(&logo), picture: Some(&given) });
            assert_eq!((t.now(SOURCE), t.now(PICTURE_SOURCE)), (logo, given));
            assert_eq!(t.changed(), [LOGO_MAP, LOGO_COLOURS, LOGO, BACK_COLOURS]);
            assert_eq!(hooks(&t.p, &mine), Hook { picture: Some(Game::Emerald), ..Default::default() });
            // The last colour is the one that glows: nobody has it, and it stays as the game has it.
            shows_the_picture(t, &mine, 112..144, LOGO, 239);
            let last = |file: &[u8]| read_colours(file, BACK_COLOURS).unwrap()[15];
            assert_eq!(last(&t.now(BACK_COLOURS)), last(&t.first[BACK_COLOURS]));
        });
    }

    /// The tints of either game: the ones there are to choose from, and the files whose colours change.
    pub(crate) fn turns_its_colours(t: &Trial, files: &[&str], glow: Option<[[u8; 3]; 2]>) {
        let tinted = |tint| Cover { back: Back::Tint, tint, ..Default::default() };
        for none in [tinted(0), tinted(360), Cover { tint: 90, ..Default::default() }] {
            assert_eq!(t.put(&none, Images::default()), Cover::default());
        }
        assert_eq!(t.changed(), [""; 0]);
        // With the rest of what was chosen, and whatever is behind now.
        let rest = Cover { back: Back::Mine, hide_version: true, start: Some("YA".into()), ..Default::default() };
        let all = tints(&Host::Native, &t.p, &rest, Images::default()).unwrap();
        assert!(all.iter().map(|one| one.tint).eq((30..360).step_by(30)));
        for Tinted { tint, png } in all {
            assert!(png == t.seen(&Cover { start: rest.start.clone(), hide_version: true, ..tinted(tint) }), "{tint}");
        }
        // One after another: the second starts from the game's colours too.
        t.put(&tinted(210), Images::default());
        assert_eq!(t.put(&tinted(480), Images::default()), tinted(120));
        assert_eq!(hooks(&t.p, &tinted(120)), Hook { glow, ..Default::default() });
        assert_eq!(t.changed(), files);
        for rel in files {
            let [was, now] = [&t.first[rel], &t.now(rel)].map(|file| match rel.ends_with(".pal") {
                true => (read_colours(file, rel).unwrap(), Vec::new()),
                false => read_indexed(file, rel).map(|img| (img.colours, img.px)).unwrap(),
            });
            // A third of the wheel: each channel takes the place of the next.
            let turned = was.0.iter().map(|[r, g, b]| [b, r, g].map(|v| v & 0xF8));
            assert!(now.0[0] == was.0[0] && now.0.iter().copied().skip(1).eq(turned.skip(1)), "{rel}");
            assert!(now.1 == was.1, "{rel}");
        }
    }

    #[test]
    fn another_tint_changes_only_a_list_of_colours() {
        emerald("tint", |t| turns_its_colours(t, &[BACK_COLOURS], Some([[12, 0, 9], [12, 31, 31]])));
    }

    /// Words of the person's in either game: the ones that are not taken, how the others are kept and the files that
    /// change. `check` gets each one with what gives the colour of a point of its line, if there is any there.
    pub(crate) fn says(t: &Trial, room: usize, files: &[&str], check: impl Fn(&dyn Fn(usize, usize) -> Option<u8>)) {
        let says = |text: &str| Cover { start: Some(text.into()), ..Default::default() };
        assert_eq!(t.refused(&says(&"COMENZAR ".repeat(4)), Images::default()), "cover_words_long");
        assert_eq!(t.refused(&says("PULSA ♥"), Images::default()), "cover_letter");
        for (text, kept) in [(" \n", ""), ("  ¡pulsa   ya, ñu! ", "¡PULSA YA, ÑU!")] {
            assert_eq!(t.put(&says(text), Images::default()), says(kept));
            assert_eq!(t.changed(), files);
            let drawn = words::draw(kept, room).unwrap();
            check(&|x, y| {
                let x = x.checked_sub((room - drawn.w) / 2).filter(|x| *x < drawn.w)?;
                Some(drawn.px[y * drawn.w + x]).filter(|n| *n != 0)
            });
        }
    }

    #[test]
    fn own_words_change_only_their_line() {
        emerald("words", |t| {
            says(t, 160, &[START], |word| {
                let [was, now] = [&t.first[START], &t.now(START)].map(|file| read_indexed(file, START).unwrap());
                assert_eq!((now.w, now.h, &now.colours), (was.w, was.h, &was.colours));
                // The first tile, the line under it and what is left of the picture stay.
                for i in 0..now.px.len() {
                    let (tile, x, y) = (i / now.w / 8 * (now.w / 8) + i % now.w / 8, i % now.w % 8, i / now.w % 8);
                    let line = (1..=20).contains(&tile);
                    let want = if line { word((tile - 1) * 8 + x, y).unwrap_or(0) } else { was.px[i] };
                    assert_eq!(now.px[i], want, "{tile}: {x},{y}");
                }
            })
        });
    }

    #[test]
    fn a_song_is_kept_and_changes_no_graphics() {
        emerald("song", |t| {
            let song = |name: &str| Cover { music: Some(name.into()), ..Default::default() };
            for bad in ["", "MUS_", "SE_SELECT", "mus_title", "MUS_TITLE; x"] {
                assert_eq!(t.refused(&song(bad), Images::default()), "cover_music", "{bad}");
            }
            assert_eq!(t.written(), [false; 5]);
            let kept = t.put(&song("MUS_RG_TITLE2"), Images::default());
            assert_eq!(kept, song("MUS_RG_TITLE2"));
            assert_eq!(hooks(&t.p, &kept), Hook { music: kept.music, ..Default::default() });
            assert_eq!(t.written(), [true, false, false, false, false]);
        });
    }

    /// The same sheet with its tiles in rows of another length, in greys, as another program may leave it.
    fn by_hand(sheet: &Indexed, per_row: usize) -> Vec<u8> {
        let tiles = sheet.px.len() / 64;
        let (w, h) = (per_row * 8, tiles / per_row * 8);
        let at = |i: usize| (i / w / 8 * per_row + i % w / 8, i % w % 8, i / w % 8);
        // The game's tools read the greys the other way round.
        let px: Vec<u8> = (0..w * h).map(at).map(|(tile, x, y)| 255 - point(sheet, tile, x, y) as u8).collect();
        let mut out = Vec::new();
        let mut png = png::Encoder::new(&mut out, w as u32, h as u32);
        png.set_color(png::ColorType::Grayscale);
        png.write_header().unwrap().write_image_data(&px).unwrap();
        out
    }

    #[test]
    fn a_title_screen_drawn_by_hand_can_be_changed_too() {
        emerald("by-hand", |t| {
            let was = t.seen(&Cover::default());
            let (back, clouds) = (format!("{BACK}.png"), format!("{CLOUDS}.png"));
            for (rel, per_row) in [(LOGO, 16), (&back, 1), (&clouds, 2)] {
                let sheet = read_tiles(&t.first[rel], rel).unwrap();
                std::fs::write(t.dir.join(rel), by_hand(&sheet, per_row)).unwrap();
            }
            assert!(t.seen(&Cover::default()) == was);
            // What has nothing to do with those drawings leaves them alone.
            for mine in [
                Cover { hide_version: true, ..Default::default() },
                Cover { start: Some("YA".into()), ..Default::default() },
                Cover { back: Back::Tint, tint: 90, ..Default::default() },
            ] {
                let hand = [LOGO, &back, &clouds].map(|rel| t.now(rel));
                let kept = super::save(&Host::Native, &t.p, &mine, Images::default()).unwrap();
                sync(&Host::Native, &t.p, &kept).unwrap();
                assert!([LOGO, &back, &clouds].map(|rel| t.now(rel)) == hand);
            }
        });
    }

    #[test]
    fn what_is_given_back_is_the_persons_to_change() {
        emerald("given-back", |t| {
            let mine = Cover { hide_version: true, back: Back::Tint, tint: 90, ..Default::default() };
            t.put(&mine, Images::default());
            t.back_to_the_game();
            // Changed with another program: it stays through any number of builds…
            let theirs = [t.now(BACK_COLOURS), b"\r\n".to_vec()].concat();
            std::fs::write(t.dir.join(BACK_COLOURS), &theirs).unwrap();
            for _ in 0..2 {
                sync(&Host::Native, &t.p, &Cover::default()).unwrap();
                assert!(t.now(BACK_COLOURS) == theirs);
            }
            // …and is what comes back the next time.
            t.put(&mine, Images::default());
            assert!(t.now(BACK_COLOURS) != theirs);
            sync(&Host::Native, &t.p, &Cover::default()).unwrap();
            assert!(t.now(BACK_COLOURS) == theirs);
        });
    }

    #[test]
    fn a_title_screen_that_is_no_longer_whole_can_go_back() {
        emerald("not-whole", |t| {
            let logo = colourful();
            let mine =
                t.put(&Cover { own_logo: true, ..Default::default() }, Images { logo: Some(&logo), picture: None });
            let gone = format!("{CLOUDS}.png");
            std::fs::remove_file(t.dir.join(&gone)).unwrap();
            assert!(!available(&Host::Native, &t.p));
            sync(&Host::Native, &t.p, &mine).unwrap();
            assert_eq!(t.refused(&mine, Images::default()), "cover_unavailable");
            let game = super::save(&Host::Native, &t.p, &Cover::default(), Images::default()).unwrap();
            sync(&Host::Native, &t.p, &game).unwrap();
            assert!([LOGO, LOGO_COLOURS, LOGO_MAP].iter().all(|rel| t.now(rel) == t.first[rel]));
            assert!(!t.dir.join(gone).exists());
        });
    }

    #[test]
    fn a_picture_has_to_be_given_once() {
        emerald("once", |t| {
            let (logo, given) = (colourful(), noisy(8));
            let mine = Cover { own_logo: true, back: Back::Mine, ..Default::default() };
            // The logo is good, but it is not kept either.
            let bad = |picture: Option<&[u8]>| t.refused(&mine, Images { logo: Some(&logo), picture });
            assert_eq!((bad(None), bad(Some(b"nada"))), ("cover_picture_missing", "logo_bad"));
            assert_eq!(t.written(), [false; 5]);
            t.put(&mine, Images { logo: Some(&logo), picture: Some(&given) });
            // A bad one leaves the one there was, which is still there after going back to the game's own.
            let files = || [FILE, PICTURE_SOURCE, LOGO, picture::FILE].map(|rel| t.now(rel));
            let before = files();
            assert_eq!((bad(Some(b"nada")), files() == before), ("logo_bad", true));
            t.back_to_the_game();
            t.put(&mine, Images::default());
            assert!(files() == before);
        });
    }

    /// Every combination of what is seen: each one from the game's own and back, and then from one to another.
    pub(crate) fn comes_and_goes(t: &Trial) {
        let covers: [Cover; 24] = std::array::from_fn(|n| Cover {
            back: [Back::Game, Back::Tint, Back::Mine][n % 3],
            tint: [0, 210, 0][n % 3],
            own_logo: n / 3 % 2 == 1,
            hide_version: n / 6 % 2 == 1,
            start: (n / 12 == 1).then(|| "JUGAR".into()),
            ..Default::default()
        });
        let (logo, given) = if t.real { (colourful(), noisy(1)) } else { (noisy(8), noisy(8)) };
        let files = |cover: &Cover| -> Vec<Vec<u8>> {
            assert_eq!(&t.put(cover, Images { logo: Some(&logo), picture: Some(&given) }), cover);
            let mine = (cover.back == Back::Mine).then_some(&picture::FILE);
            t.first.keys().chain(mine).map(|rel| t.now(rel)).collect()
        };
        let direct = covers.each_ref().map(|cover| (files(cover), t.back_to_the_game()).0);
        // Each kind of background comes after each of the others: in order, and then in reverse.
        for n in (0..12).chain((12..24).rev()) {
            assert!(files(&covers[n]) == direct[n], "queda algo de lo anterior: {:?}", covers[n]);
        }
        t.back_to_the_game();
    }

    #[test]
    fn every_combination_comes_and_goes() {
        emerald("every", comes_and_goes);
    }

    #[test]
    fn settings_from_before_load_the_same() {
        emerald("before", |t| {
            let old = r#"{ "format": 1, "skip_intro": true, "own_logo": false, "hide_version": true }"#;
            std::fs::write(t.dir.join(FILE), old).unwrap();
            let cover = load(&Host::Native, &t.p.root).unwrap();
            assert_eq!(cover, Cover { skip_intro: true, hide_version: true, ..Default::default() });
            t.put(&cover, Images::default());
            assert_eq!(t.changed(), [VERSION]);
        });
    }
}
