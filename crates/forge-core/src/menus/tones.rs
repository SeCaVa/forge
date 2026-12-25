//! The colours of the game's own screens: the options, the Pokémon team, the bag, the PC…
//!
//! The person picks a colour and each screen turns towards it, keeping how light and how strong each of its own is:
//! what was drawn to be read still is, and two parts of a screen that were told apart by their tint still are, a
//! little. Colours that mean something (the bars of health, the sexes, a shiny one, what a letter is written in) are
//! left out of the groups below, and so is any list that something else uses.
//!
//! The options screen is the only one whose background is a single plain colour: it takes the very one picked.

use super::*;
use crate::kept::KEPT;

/// A screen of the game whose colours can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    Options,
    Party,
    Summary,
    Bag,
    Shop,
    Pokedex,
    Storage,
    Naming,
}

pub const ROOMS: [Room; 8] =
    [Room::Options, Room::Party, Room::Summary, Room::Bag, Room::Shop, Room::Pokedex, Room::Storage, Room::Naming];

/// A colour of a list: its file, its row of sixteen and its place in the row.
type Spot = (&'static str, usize, usize);

/// Colours of a list that turn together. The whites, blacks and greys of the game are not among them: they stay as they
/// are with any colour, and what the person draws there with another program is not turned either.
struct Group {
    rows: Range<usize>,
    picks: &'static [usize],
    /// The colour that becomes the one picked; the rest go with it. The one at the same place of each row leads its row.
    anchor: Spot,
}

/// A file of colours of a screen.
struct Tray {
    rel: &'static str,
    /// Rows of sixteen colours it has.
    rows: usize,
    groups: &'static [Group],
}

const fn group(rows: Range<usize>, picks: &'static [usize], anchor: Spot) -> Group {
    Group { rows, picks, anchor }
}

pub(super) const OPTIONS_TEXT: &str = "graphics/interface/option_menu_text.pal";
pub(super) const PARTY: &str = "graphics/party_menu/bg.png";
pub(super) const SUMMARY: &str = "graphics/summary_screen/tiles.png";
pub(super) const BAG_BOY: &str = "graphics/bag/menu_male.pal";
pub(super) const BAG_GIRL: &str = "graphics/bag/menu_female.pal";
pub(super) const SHOP: &str = "graphics/shop/menu.png";
pub(super) const DEX: &str = "graphics/pokedex/bg_hoenn.pal";
pub(super) const DEX_WHOLE: &str = "graphics/pokedex/bg_national.pal";
const DEX_FOUND: &str = "graphics/pokedex/search_results_bg.pal";
pub(super) const DEX_SEARCH: &str = "graphics/pokedex/search_menu.pal";
pub(super) const PC: &str = "graphics/pokemon_storage/interface.pal";
pub(super) const PC_NOBODY: &str = "graphics/pokemon_storage/pkmn_data_gray.pal";
pub(super) const PC_TEAM: &str = "graphics/pokemon_storage/party_menu.pal";
pub(super) const PC_BACK: &str = "graphics/pokemon_storage/scrolling_bg.pal";
const PC_BACK_ITEMS: &str = "graphics/pokemon_storage/scrolling_bg_move_items.pal";
const PC_CHOOSE: &str = "graphics/pokemon_storage/box_selection_popup.pal";
pub(super) const NAMING: &str = "graphics/naming_screen/menu.pal";
pub(super) const NAMING_UPPER: &str = "graphics/naming_screen/page_swap_upper.pal";
pub(super) const NAMING_LOWER: &str = "graphics/naming_screen/page_swap_lower.pal";
pub(super) const NAMING_OTHERS: &str = "graphics/naming_screen/page_swap_others.pal";
pub(super) const NAMING_BUTTONS: &str = "graphics/naming_screen/buttons.pal";
const NAMING_KEYS: &str = "graphics/naming_screen/keyboard.pal";

const OPTIONS_TRAYS: &[Tray] =
    &[Tray { rel: OPTIONS_TEXT, rows: 1, groups: &[group(0..1, &[2, 3], (OPTIONS_TEXT, 0, 2))] }];
const PARTY_TRAYS: &[Tray] = &[Tray {
    rel: PARTY,
    rows: 11,
    groups: &[
        group(1..3, &[1, 2, 3, 4, 5, 11, 12, 15], (PARTY, 1, 5)),
        // The boxes: whole, fainted, chosen… Nine and ten are the bar of health, and eleven and twelve the sexes.
        group(3..11, &[1, 4, 5, 6, 7, 8], (PARTY, 3, 5)),
    ],
}];
/// Each page has a tint of its own, and all of them become the one picked. The sixth row is a shiny one's.
const SUMMARY_TRAYS: &[Tray] = &[Tray {
    rel: SUMMARY,
    rows: 8,
    groups: &[
        group(0..1, &[1, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], (SUMMARY, 0, 12)),
        group(1..2, &[1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], (SUMMARY, 1, 15)),
        group(2..3, &[1, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], (SUMMARY, 2, 15)),
        group(3..4, &[1, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], (SUMMARY, 3, 15)),
        group(4..5, &[1, 2, 3, 4, 6, 7, 8, 9, 15], (SUMMARY, 4, 3)),
    ],
}];
const BAG_PICKS: &[usize] = &[5, 6, 7, 8, 9, 10, 12, 13, 14];
const BAG_TRAYS: &[Tray] = &[
    Tray {
        rel: BAG_BOY,
        rows: 2,
        groups: &[group(0..1, BAG_PICKS, (BAG_BOY, 0, 12)), group(1..2, &[10, 12, 13], (BAG_BOY, 0, 12))],
    },
    Tray {
        rel: BAG_GIRL,
        rows: 2,
        groups: &[group(0..1, BAG_PICKS, (BAG_GIRL, 0, 12)), group(1..2, &[10, 12, 13], (BAG_GIRL, 0, 12))],
    },
];
/// Its drawing also has the word for the money, that other screens show: the four colours of that word stay.
const SHOP_TRAYS: &[Tray] =
    &[Tray { rel: SHOP, rows: 1, groups: &[group(0..1, &[5, 7, 8, 9, 10, 11], (SHOP, 0, 10))] }];
const DEX_GROUPS: &[Group] = &[group(0..6, &[5, 6, 7, 8, 10, 12, 13, 14], (DEX, 0, 12))];
const DEX_TRAYS: &[Tray] = &[
    Tray { rel: DEX, rows: 6, groups: DEX_GROUPS },
    Tray { rel: DEX_WHOLE, rows: 6, groups: &[group(0..6, &[5, 6, 8, 10, 12, 13, 14], (DEX, 0, 12))] },
    Tray { rel: DEX_FOUND, rows: 6, groups: DEX_GROUPS },
    Tray {
        rel: DEX_SEARCH,
        rows: 4,
        groups: &[
            group(0..2, &[7, 8, 9, 10, 11, 12, 13], (DEX_SEARCH, 0, 13)),
            group(2..4, &[7, 8, 10, 12, 13], (DEX_SEARCH, 0, 13)),
        ],
    },
];
const PC_GROUPS: &[Group] = &[group(0..1, &[1, 2, 3, 4, 6, 8, 9, 11, 12, 13], (PC, 0, 11))];
const PC_BACK_GROUPS: &[Group] = &[group(0..1, &[8, 9, 10], (PC_BACK, 0, 9))];
const PC_TRAYS: &[Tray] = &[
    Tray { rel: PC, rows: 1, groups: PC_GROUPS },
    Tray { rel: PC_NOBODY, rows: 1, groups: PC_GROUPS },
    Tray {
        rel: PC_TEAM,
        rows: 1,
        groups: &[group(0..1, &[1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15], (PC_TEAM, 0, 5))],
    },
    Tray { rel: PC_BACK, rows: 1, groups: PC_BACK_GROUPS },
    Tray { rel: PC_BACK_ITEMS, rows: 1, groups: PC_BACK_GROUPS },
    Tray { rel: PC_CHOOSE, rows: 1, groups: &[group(0..1, &[8, 9, 10, 11], (PC_CHOOSE, 0, 8))] },
];
const PAGE_GROUPS: &[Group] = &[group(0..1, &[11, 12, 13, 14, 15], (NAMING_UPPER, 0, 13))];
const NAMING_TRAYS: &[Tray] = &[
    Tray { rel: NAMING, rows: 1, groups: &[group(0..1, &[7, 8, 9, 12, 13, 14, 15], (NAMING, 0, 13))] },
    Tray { rel: NAMING_UPPER, rows: 1, groups: PAGE_GROUPS },
    Tray { rel: NAMING_LOWER, rows: 1, groups: PAGE_GROUPS },
    Tray { rel: NAMING_OTHERS, rows: 1, groups: PAGE_GROUPS },
    Tray {
        rel: NAMING_BUTTONS,
        rows: 1,
        groups: &[group(0..1, &[12, 13], (NAMING, 0, 13)), group(0..1, &[6, 7, 8, 9, 10, 11], (NAMING_UPPER, 0, 13))],
    },
    // The board behind the letters, the same as the one of each page.
    Tray { rel: NAMING_KEYS, rows: 1, groups: &[group(0..1, &[13, 14, 15], (NAMING_UPPER, 0, 13))] },
];

/// The background of the options screen is written in the code: `sOptionMenuBg_Pal[] = {RGB(r, g, b)}`.
const BACKGROUND: &str = "const u16 sOptionMenuBg_Pal[] = {RGB(";
/// Where the project says whether it uses the other Pokédex the engine has, made of other pictures.
pub(super) const OTHER_DEX: (&str, &str) = ("include/config/pokedex_plus_hgss.h", "#define POKEDEX_PLUS_HGSS");

impl Room {
    fn trays(self) -> &'static [Tray] {
        match self {
            Room::Options => OPTIONS_TRAYS,
            Room::Party => PARTY_TRAYS,
            Room::Summary => SUMMARY_TRAYS,
            Room::Bag => BAG_TRAYS,
            Room::Shop => SHOP_TRAYS,
            Room::Pokedex => DEX_TRAYS,
            Room::Storage => PC_TRAYS,
            Room::Naming => NAMING_TRAYS,
        }
    }
}

/// The files of colours of some screens.
pub(super) fn rels(rooms: &[Room]) -> Vec<&'static str> {
    rooms.iter().flat_map(|r| r.trays()).map(|t| t.rel).collect()
}

// ---------------------------------------------------------------- the colours of a file

/// The colours of a file, be it a list or a picture with one inside.
pub(super) fn read(bytes: &[u8], rel: &str) -> Result<Vec<Rgb>> {
    if rel.ends_with(".png") {
        let range = inner_list(bytes).ok_or_else(|| ForgeError::new("menus_file", rel))?;
        return Ok(bytes[range].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect());
    }
    cover::read_colours(bytes, rel).map_err(unreadable)
}

/// The same file with other colours. A picture keeps everything else as it is, byte for byte.
pub(super) fn written(bytes: &[u8], rel: &str, list: &[Rgb]) -> Result<Vec<u8>> {
    if !rel.ends_with(".png") {
        return Ok(cover::write_colours(list));
    }
    let range = inner_list(bytes).filter(|r| r.len() == list.len() * 3);
    let range = range.ok_or_else(|| ForgeError::new("menus_file", rel))?;
    Ok(listed_as(bytes, range, list))
}

/// A picture with another list of colours in the place of its own, that may have more or fewer.
pub(super) fn listed_as(png: &[u8], range: Range<usize>, list: &[Rgb]) -> Vec<u8> {
    // Each part of a picture says how long it is, and ends with a sum of its name and its contents.
    let part = [&png[range.start - 4..range.start], &list.concat()].concat();
    let sum = crc32fast::hash(&part).to_be_bytes();
    let length = (list.len() as u32 * 3).to_be_bytes();
    [&png[..range.start - 8], &length, &part, &sum, &png[range.end + 4..]].concat()
}

/// Where the list of colours of a picture is. Its parts are: length, name of four letters, contents and sum. One that
/// says the colour of each point, and not its place in a list, has none that counts.
pub(super) fn inner_list(png: &[u8]) -> Option<Range<usize>> {
    let mut at = 8;
    png.get(25).filter(|kind| **kind == 3)?;
    loop {
        let len = u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?) as usize;
        let body = at + 8..(at + 8).checked_add(len)?;
        png.get(body.start..body.end.checked_add(4)?)?;
        if &png[at + 4..at + 8] == b"PLTE" {
            return Some(body);
        }
        at = body.end + 4;
    }
}

/// Whether a picture is there from its first part to its last one, and not empty or cut in the middle.
fn whole(png: &[u8]) -> bool {
    let mut at = 8;
    while let Some(len) = png.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes) {
        let end = at.saturating_add(len as usize).saturating_add(12);
        if png.get(at + 4..at + 8) == Some(b"IEND") {
            return png.starts_with(b"\x89PNG") && end <= png.len();
        }
        at = end;
    }
    false
}

/// The game's own file, to show it. To ask whether there is a copy kept of it takes much less than trying to read
/// one that is not there, and the screens have many files.
pub(super) fn shown(f: &Files, rel: &str) -> Result<Vec<u8>> {
    if fs::exists(f.path(&format!("{KEPT}/{rel}"))) {
        f.original(rel)
    } else {
        f.bytes(rel)
    }
}

/// A picture that has a colour picked may have been drawn on since with another program. What was drawn is the
/// person's: it goes to the copy that is kept, with the colours the game had where Forge had changed them, so it is
/// there with any other colour and also when the game's own come back. Returns whether Forge can colour it: one without
/// a list is left just as it is, and so is the copy, that has the colours of the game for when it has a list again.
fn drawn_since(f: &Files, tray: &Tray) -> Result<bool> {
    let rel = tray.rel;
    if !rel.ends_with(".png") {
        return Ok(true);
    }
    let (Some(kept), Some(now)) = (f.kept(rel)?, f.maybe(rel)?) else { return Ok(true) };
    if !whole(&now) {
        // It is made again from the copy.
        return Ok(true);
    }
    let (Some(range), Ok(own)) = (inner_list(&now), read(&kept, rel)) else { return Ok(false) };
    // Some programs leave out of the list the colours after the last one that is used, and others fill it up.
    let list = read(&now, rel)?;
    let room = 1 << now[24].min(8);
    let turned = |at: usize| tray.groups.iter().any(|g| g.rows.contains(&(at / 16)) && g.picks.contains(&(at % 16)));
    let colour = |at: usize| match (own.get(at), list.get(at)) {
        // The greys stay as they are with any colour (see [`Turn::of`]): one that is another now is the person's.
        (Some(own), Some(_)) if turned(at) && seen(*own).1 > GREY => *own,
        (own, theirs) => *theirs.or(own).expect("one of the two has it"),
    };
    let list: Vec<Rgb> = (0..list.len().max(own.len().min(room))).map(colour).collect();
    f.write(&format!("{KEPT}/{rel}"), &listed_as(&now, range, &list))?;
    Ok(true)
}

type Lists = BTreeMap<&'static str, Vec<Rgb>>;

/// The lists of colours of a screen: the game's own, as `file` reads them, or turned towards the colour picked.
pub(super) fn lists(file: impl Fn(&str) -> Result<Vec<u8>>, room: Room, picked: Option<Rgb>) -> Result<Lists> {
    let mut own = BTreeMap::new();
    for t in room.trays() {
        let list = read(&file(t.rel)?, t.rel)?;
        if list.len() < t.rows * 16 {
            return Err(ForgeError::new("menus_file", t.rel));
        }
        own.insert(t.rel, list);
    }
    let Some(picked) = picked else { return Ok(own) };
    let mut out = own.clone();
    for t in room.trays() {
        let list = out.get_mut(t.rel).expect("just read");
        for g in t.groups {
            let (rel, row, place) = g.anchor;
            let turn = Turn::towards(picked, own[rel][row * 16 + place]);
            for row in g.rows.clone() {
                let turn = if g.picks.contains(&place) { turn.led_by(own[t.rel][row * 16 + place]) } else { turn };
                for at in g.picks.iter().map(|p| row * 16 + p) {
                    list[at] = turn.of(own[t.rel][at]);
                }
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- turning a colour

/// How much of the difference between two tints of a screen is left once both have been turned.
const KEEP_APART: f64 = 0.35;
/// From this strength on, the colour picked is a colour and not a shade of grey.
const COLOURFUL: f64 = 0.06;
/// Below this strength, a colour of the game is a grey, and stays.
const GREY: f64 = 0.012;

/// How the colours of a group change. Lightness, strength and tint are the ones of OKLab, where two colours that
/// look as light as each other have the same number: turning a blue into a yellow does not make it shine.
#[derive(Clone, Copy)]
pub(super) struct Turn {
    tint: f64,
    from: f64,
    strength: f64,
}

impl Turn {
    pub(super) fn towards(picked: Rgb, anchor: Rgb) -> Turn {
        let (_, strength, tint) = seen(picked);
        Turn { tint, from: seen(anchor).2, strength: (strength / COLOURFUL).min(1.0) }
    }

    /// The same for a row whose main colour is another one: the row goes all together where that one goes. Without
    /// this, two shades of an orange box could end at both sides of a blue one's opposite, one green and one pink.
    fn led_by(self, lead: Rgb) -> Turn {
        let (_, strength, tint) = seen(lead);
        if strength <= GREY {
            return self;
        }
        Turn { tint: self.tint + KEEP_APART * around(self.from, tint), from: tint, ..self }
    }

    pub(super) fn of(&self, c: Rgb) -> Rgb {
        let (light, strength, tint) = seen(c);
        if strength <= GREY {
            return c;
        }
        painted(light, strength * self.strength, self.tint + KEEP_APART * around(self.from, tint))
    }
}

/// How far a tint is from another, by the shortest way round.
pub(super) fn around(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// How light a colour is, how strong and its tint, in degrees.
pub(super) fn seen(c: Rgb) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|v| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    let light = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    (light, a.hypot(bb), bb.atan2(a).to_degrees().rem_euclid(360.0))
}

/// The colour of the game nearest to these three, as strong as a screen can show it.
fn painted(light: f64, strength: f64, tint: f64) -> Rgb {
    let (sin, cos) = tint.to_radians().sin_cos();
    let at = |strength: f64| linear(light, strength * cos, strength * sin);
    let fits = |c: [f64; 3]| c.iter().all(|v| (-0.001..=1.001).contains(v));
    let (mut low, mut high) = (0.0, strength);
    if fits(at(strength)) {
        low = strength;
    } else {
        for _ in 0..16 {
            let half = (low + high) / 2.0;
            if fits(at(half)) {
                low = half;
            } else {
                high = half;
            }
        }
    }
    listed(at(low).map(|v| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 31.0).round() as u8
    }))
}

fn linear(light: f64, a: f64, b: f64) -> [f64; 3] {
    let l = (light + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (light - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (light - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

// ---------------------------------------------------------------- the options screen's background

/// Where its three numbers are in the code, and what they say.
pub(super) fn background(code: &str) -> Option<(Range<usize>, String)> {
    let start = code.find(BACKGROUND)? + BACKGROUND.len();
    let len = code[start..].find(")}")?;
    Some((start..start + len, code[start..start + len].to_string()))
}

/// Those numbers as a colour of the game.
pub(super) fn numbers(said: &str) -> Option<Rgb> {
    let all: Vec<u8> = said.split(',').map(|n| n.trim().parse().ok().filter(|v| *v < 32)).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// The name its original is kept under in [`ORIGINALS`].
pub(super) const BACKGROUND_KEY: &str = "menu.opt_background";

/// The game's own background of the options screen, with 32 steps a channel.
pub(super) fn own_background(f: &Files) -> Result<Option<Rgb>> {
    let originals: BTreeMap<String, String> = f.own(ORIGINALS)?.unwrap_or_default();
    if let Some(kept) = originals.get(BACKGROUND_KEY) {
        return Ok(numbers(kept));
    }
    let code = f.maybe(OPTIONS_FILE)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    Ok(background(&code).and_then(|(_, said)| numbers(&said)))
}

// ---------------------------------------------------------------- view, save, build

/// A screen whose colours can be changed.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tinted {
    pub id: Room,
    /// The game's own colour that stands for it, as `#rrggbb`.
    pub colour: String,
}

/// The files of colours of some screens and the game's own of each.
pub(super) fn kept_rels(rooms: &[Room]) -> Vec<String> {
    rels(rooms).iter().flat_map(|rel| [rel.to_string(), format!("{KEPT}/{rel}")]).collect()
}

/// The screens this engine has as Forge knows them. One whose files are not there or have another shape is not known;
/// a file that cannot be read is an error.
pub(super) fn known(f: &Files) -> Result<Vec<Tinted>> {
    let dex = f.maybe(OTHER_DEX.0)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    let other_dex = dex.lines().filter_map(|l| l.strip_prefix(OTHER_DEX.1)).any(|l| l.trim().starts_with("TRUE"));
    let mut out = Vec::new();
    for id in ROOMS {
        if id == Room::Pokedex && other_dex {
            continue;
        }
        let there: Vec<bool> = id.trays().iter().map(|t| Ok(f.maybe(t.rel)?.is_some())).collect::<Result<_>>()?;
        if there.contains(&false) {
            continue;
        }
        let Ok(lists) = lists(|rel| shown(f, rel), id, None) else { continue };
        let (rel, row, place) = id.trays()[0].groups[0].anchor;
        let colour = match id {
            Room::Options => own_background(f)?.map(listed),
            _ => Some(lists[rel][row * 16 + place]),
        };
        out.extend(colour.map(|c| Tinted { id, colour: hex(c) }));
    }
    Ok(out)
}

/// The colours picked, as the game will keep them. One that is already the background of the options screen is no
/// change. The one a screen had stays with it also while the engine does not have that screen as Forge knows it (the
/// other Pokédex, for one): it is there again when the screen is.
pub(super) fn checked(
    f: &Files,
    tints: &BTreeMap<Room, String>,
    had: &BTreeMap<Room, String>,
) -> Result<BTreeMap<Room, String>> {
    if tints.is_empty() {
        return Ok(BTreeMap::new());
    }
    let _kept = fs::warm(f.host, f.root, &kept_rels(&ROOMS));
    let known = known(f)?;
    let mut out = BTreeMap::new();
    for (room, typed) in tints {
        let here = known.iter().find(|k| k.id == *room);
        if here.is_none() && had.get(room) != Some(typed) {
            return Err(ForgeError::new("menus_missing", format!("{room:?}")));
        }
        let wanted = hex(listed(colour(typed)?));
        if *room != Room::Options || here.is_none_or(|h| wanted != h.colour) {
            out.insert(*room, wanted);
        }
    }
    Ok(out)
}

/// Leaves the files of colours of every screen as they were chosen, or as the game came with them.
pub(super) fn sync(f: &Files, tints: &BTreeMap<Room, String>) -> Result<()> {
    let _kept = fs::warm(f.host, f.root, &kept_rels(&ROOMS));
    let mut apart: Vec<&str> = Vec::new();
    for t in ROOMS.iter().flat_map(|r| r.trays()) {
        if !drawn_since(f, t)? {
            apart.push(t.rel);
        }
    }
    let known: Vec<Room> = if tints.is_empty() { Vec::new() } else { known(f)?.iter().map(|k| k.id).collect() };
    for room in ROOMS {
        let picked = tints.get(&room).filter(|_| known.contains(&room));
        let picked = picked.map(|c| colour(c)).transpose()?.map(listed);
        let lists = picked.map(|c| lists(|rel| f.original(rel), room, Some(c))).transpose()?;
        for t in room.trays() {
            if apart.contains(&t.rel) {
                // With no colour picked it is the person's file from here on, whatever they save there next.
                if lists.is_none() {
                    f.write(&format!("{KEPT}/{}", t.rel), b"")?;
                }
                continue;
            }
            match &lists {
                Some(lists) => f.put(t.rel, Some(&written(&f.original(t.rel)?, t.rel, &lists[t.rel])?))?,
                None => f.put(t.rel, None)?,
            }
        }
    }
    Ok(())
}
