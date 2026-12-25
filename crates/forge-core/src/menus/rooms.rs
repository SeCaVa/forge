//! The game's own screens drawn with the project's graphics, to see their colours: the empty screen, without the
//! words and the Pokémon the game puts on it while playing.

use super::tones::{self, Room};
use super::*;
use crate::cover::Indexed;

/// A piece of a map of tiles on the screen, all of it in tiles.
#[derive(Clone, Copy)]
struct Piece {
    /// Tiles of a row of the map.
    across: usize,
    left: usize,
    top: usize,
    w: usize,
    h: usize,
    /// First row of the map that is seen.
    from: usize,
    /// Number the game gives to the first tile of the drawing.
    base: usize,
    /// The row of colours of all of it, instead of the ones the map says.
    row: Option<usize>,
}

/// A whole screen of a map of 32 tiles across.
const WHOLE: Piece = Piece { across: 32, left: 0, top: 0, w: 30, h: 20, from: 0, base: 0, row: None };

/// The screen as places of a list of colours; `None` where nothing has been drawn.
struct Board {
    px: Vec<Option<usize>>,
}

impl Board {
    fn new() -> Board {
        Board { px: vec![None; SCREEN_WIDTH * SCREEN_HEIGHT] }
    }

    fn lay(&mut self, art: &Indexed, map: &[u8], p: Piece) {
        let per_row = art.w / 8;
        for (ty, tx) in (0..p.h).flat_map(|y| (0..p.w).map(move |x| (y, x))) {
            let at = ((p.from + ty) * p.across + tx) * 2;
            let Some(entry) = map.get(at..at + 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))) else {
                continue;
            };
            let Some(tile) = (entry & 0x3FF).checked_sub(p.base) else { continue };
            let row = p.row.unwrap_or(entry >> 12);
            for (y, x) in (0..8).flat_map(|y| (0..8).map(move |x| (y, x))) {
                let (sx, sy) = (if entry & 0x400 != 0 { 7 - x } else { x }, if entry & 0x800 != 0 { 7 - y } else { y });
                let dot = (tile / per_row * 8 + sy) * art.w + tile % per_row * 8 + sx;
                // The first colour of a row is the see-through one.
                let Some(colour) = art.px.get(dot).map(|c| usize::from(c & 15)).filter(|c| *c != 0) else { continue };
                let (px, py) = ((p.left + tx) * 8 + x, (p.top + ty) * 8 + y);
                if px < SCREEN_WIDTH && py < SCREEN_HEIGHT {
                    self.px[py * SCREEN_WIDTH + px] = Some(row * 16 + colour);
                }
            }
        }
    }

    /// The picture, with the first colour of the list behind, or nothing.
    fn picture(&self, colours: &[Rgb], backed: bool) -> Result<Vec<u8>> {
        let of = |i: usize| {
            let c = colours.get(i).copied().unwrap_or([0; 3]);
            [c[0], c[1], c[2], 255]
        };
        let behind = if backed { of(0) } else { [0; 4] };
        let px: Vec<u8> = self.px.iter().flat_map(|i| i.map_or(behind, of)).collect();
        cover::write_rgba(&px, SCREEN_WIDTH, SCREEN_HEIGHT).map_err(unreadable)
    }
}

/// The files of a screen that are not lists of colours.
struct Art<'a> {
    f: &'a Files<'a>,
    dir: &'static str,
}

impl Art<'_> {
    fn rel(&self, name: &str) -> String {
        format!("graphics/{}/{name}", self.dir)
    }

    fn drawing(&self, name: &str) -> Result<Indexed> {
        let rel = self.rel(name);
        cover::read_tiles(&self.f.bytes(&rel)?, &rel).map_err(unreadable)
    }

    fn map(&self, name: &str) -> Result<Vec<u8>> {
        self.f.bytes(&self.rel(name))
    }
}

/// What a screen is drawn with, besides its lists of colours: to read it all in one go.
pub(super) fn art(room: Room) -> &'static [&'static str] {
    match room {
        Room::Options => &[],
        Room::Party => &[
            "graphics/party_menu/bg.bin",
            "graphics/party_menu/slot_main.bin",
            "graphics/party_menu/slot_wide.bin",
            "graphics/party_menu/slot_wide_empty.bin",
            "graphics/party_menu/cancel_button.bin",
        ],
        Room::Summary => &[
            "graphics/summary_screen/page_info.bin",
            "graphics/summary_screen/page_skills.bin",
            "graphics/summary_screen/page_battle_moves.bin",
        ],
        Room::Bag => &["graphics/bag/menu.png", "graphics/bag/menu.bin"],
        Room::Shop => &["graphics/shop/menu.bin"],
        Room::Pokedex => &[
            "graphics/pokedex/menu.png",
            "graphics/pokedex/list_underlay.bin",
            "graphics/pokedex/list.bin",
            "graphics/pokedex/search_menu.png",
            "graphics/pokedex/search_menu_national.bin",
        ],
        Room::Storage => &[
            "graphics/pokemon_storage/scrolling_bg.png",
            "graphics/pokemon_storage/scrolling_bg.bin",
            "graphics/pokemon_storage/menu.png",
            "graphics/pokemon_storage/display_menu.bin",
            "graphics/pokemon_storage/pkmn_data.bin",
            "graphics/pokemon_storage/close_box_button.bin",
            "graphics/pokemon_storage/party_menu.bin",
            "graphics/pokemon_storage/wallpapers/forest/frame.png",
            "graphics/pokemon_storage/wallpapers/forest/bg.png",
            "graphics/pokemon_storage/wallpapers/forest/tilemap.bin",
        ],
        Room::Naming => &[
            "graphics/naming_screen/menu.png",
            "graphics/naming_screen/background.bin",
            "graphics/naming_screen/keyboard_upper.bin",
        ],
    }
}

/// Several lists of sixteen colours one after another, the way the game loads them.
fn stacked(lists: &BTreeMap<&str, Vec<Rgb>>, rels: &[&str]) -> Vec<Rgb> {
    rels.iter().flat_map(|rel| lists[rel][..16].to_vec()).collect()
}

/// A screen with a colour of the person's, or with the game's: one picture, or one for each face it has. The options
/// screen, that is made of words, is not here.
pub(super) fn draw(f: &Files, room: Room, picked: Option<Rgb>) -> Result<Vec<Vec<u8>>> {
    let lists = tones::lists(|rel| tones::shown(f, rel), room, picked)?;
    match room {
        Room::Options => Ok(Vec::new()),
        Room::Party => Ok(vec![party(&Art { f, dir: "party_menu" }, &lists[tones::PARTY])?]),
        Room::Summary => {
            let art = Art { f, dir: "summary_screen" };
            let tiles = art.drawing("tiles.png")?;
            let first = art.map("page_info.bin")?;
            ["page_info.bin", "page_skills.bin", "page_battle_moves.bin"]
                .iter()
                .map(|page| {
                    let mut board = Board::new();
                    board.lay(&tiles, &first, WHOLE);
                    board.lay(&tiles, &art.map(page)?, WHOLE);
                    board.picture(&lists[tones::SUMMARY], true)
                })
                .collect()
        }
        Room::Bag => {
            let mut board = Board::new();
            let art = Art { f, dir: "bag" };
            board.lay(&art.drawing("menu.png")?, &art.map("menu.bin")?, WHOLE);
            [tones::BAG_BOY, tones::BAG_GIRL].iter().map(|rel| board.picture(&lists[rel], true)).collect()
        }
        Room::Shop => {
            let mut board = Board::new();
            let art = Art { f, dir: "shop" };
            board.lay(&art.drawing("menu.png")?, &art.map("menu.bin")?, Piece { row: Some(0), ..WHOLE });
            Ok(vec![board.picture(&lists[tones::SHOP], false)?])
        }
        Room::Pokedex => {
            let art = Art { f, dir: "pokedex" };
            let (mut list, mut search) = (Board::new(), Board::new());
            let tiles = art.drawing("menu.png")?;
            for map in ["list_underlay.bin", "list.bin"] {
                list.lay(&tiles, &art.map(map)?, WHOLE);
            }
            search.lay(&art.drawing("search_menu.png")?, &art.map("search_menu_national.bin")?, WHOLE);
            Ok(vec![
                list.picture(&lists[tones::DEX], true)?,
                list.picture(&lists[tones::DEX_WHOLE], true)?,
                search.picture(&lists[tones::DEX_SEARCH], true)?,
            ])
        }
        Room::Storage => Ok(vec![storage(&Art { f, dir: "pokemon_storage" }, &lists)?]),
        Room::Naming => {
            let art = Art { f, dir: "naming_screen" };
            let mut board = Board::new();
            let tiles = art.drawing("menu.png")?;
            for map in ["background.bin", "keyboard_upper.bin"] {
                board.lay(&tiles, &art.map(map)?, WHOLE);
            }
            let rows = [tones::NAMING, tones::NAMING_UPPER, tones::NAMING_LOWER, tones::NAMING_OTHERS];
            let colours = [stacked(&lists, &rows), stacked(&lists, &[tones::NAMING_BUTTONS])].concat();
            Ok(vec![board.picture(&colours, true)?])
        }
    }
}

/// The team: the first one chosen, one in good health, one that has fainted, and three empty places.
fn party(art: &Art, list: &[Rgb]) -> Result<Vec<u8>> {
    let mut board = Board::new();
    let tiles = art.drawing("bg.png")?;
    board.lay(&tiles, &art.map("bg.bin")?, WHOLE);
    // The chosen one takes the box of one row and the border of another.
    let chosen = 11;
    let mut colours = list[..chosen * 16].to_vec();
    colours.extend_from_slice(&list[7 * 16..8 * 16]);
    for place in [1, 7, 8] {
        colours[chosen * 16 + place] = list[6 * 16 + place];
    }
    let mut boxed = |map: &str, w: usize, h: usize, left: usize, top: usize, row: usize| -> Result<()> {
        board.lay(&tiles, &cells(&art.map(map)?), Piece { across: w, left, top, w, h, row: Some(row), ..WHOLE });
        Ok(())
    };
    boxed("slot_main.bin", 10, 7, 1, 3, chosen)?;
    boxed("slot_wide.bin", 18, 3, 12, 1, 3)?;
    boxed("slot_wide.bin", 18, 3, 12, 4, 5)?;
    for top in [7, 10, 13] {
        boxed("slot_wide_empty.bin", 18, 3, 12, top, 1)?;
    }
    board.lay(&tiles, &art.map("cancel_button.bin")?, Piece { across: 7, left: 23, top: 17, w: 7, h: 2, ..WHOLE });
    board.picture(&colours, true)
}

/// The boxes of the team are maps of one byte a tile: its number, without a row of colours.
fn cells(map: &[u8]) -> Vec<u8> {
    map.iter().flat_map(|tile| [*tile, 0]).collect()
}

/// A box of the PC with its first wallpaper, that is the player's to change, and the team open at its side.
fn storage(art: &Art, lists: &BTreeMap<&str, Vec<Rgb>>) -> Result<Vec<u8>> {
    let mut board = Board::new();
    board.lay(&art.drawing("scrolling_bg.png")?, &art.map("scrolling_bg.bin")?, WHOLE);
    let rows = [tones::PC, tones::PC_TEAM, tones::PC_NOBODY, tones::PC_BACK];
    let mut colours = stacked(lists, &rows);
    let (frame, back) = (art.drawing("wallpapers/forest/frame.png")?, art.drawing("wallpapers/forest/bg.png")?);
    colours.extend([&frame, &back].iter().flat_map(|a| (0..16).map(|i| a.colours.get(i).copied().unwrap_or([0; 3]))));
    // Its tiles are the frame's and then the background's, and so are its rows of colours, that begin at the second.
    let map = art.map("wallpapers/forest/tilemap.bin")?;
    let paper = Piece { across: 20, left: 10, top: 2, w: 20, h: 18, ..WHOLE };
    for (row, art, base) in [(1, &frame, 0), (2, &back, FRAME_TILES)] {
        let only: Vec<u8> = map
            .chunks_exact(2)
            .flat_map(|b| if usize::from(b[1] >> 4) == row { [b[0], b[1]] } else { [0, 0] })
            .collect();
        board.lay(art, &only, Piece { base, row: Some(3 + row), ..paper });
    }
    let menu = art.drawing("menu.png")?;
    let of_menu = Piece { base: 0x100, ..WHOLE };
    board.lay(&menu, &art.map("display_menu.bin")?, of_menu);
    board.lay(&menu, &art.map("pkmn_data.bin")?, Piece { across: 8, left: 1, w: 8, h: 2, ..of_menu });
    board.lay(&menu, &art.map("close_box_button.bin")?, Piece { across: 9, left: 21, w: 9, h: 2, ..of_menu });
    board.lay(&menu, &art.map("party_menu.bin")?, Piece { across: 12, left: 10, w: 12, ..of_menu });
    board.picture(&colours, true)
}

/// Tiles of the frame of a wallpaper that its drawing has before the background's.
const FRAME_TILES: usize = 55;

// ---------------------------------------------------------------- what is made of words

const TEXTBOX: &str = "graphics/battle_interface/textbox.png";
const TEXTBOX_MAP: &str = "graphics/battle_interface/textbox_map.bin";
const TEXTBOX_COLOURS: [&str; 2] =
    ["graphics/battle_interface/textbox_0.pal", "graphics/battle_interface/textbox_1.pal"];
const BATTLE_COLOURS: &str = "graphics/battle_interface/text.pal";
#[cfg(test)]
pub(super) const BATTLE_ART: [&str; 5] = [TEXTBOX, TEXTBOX_MAP, TEXTBOX_COLOURS[0], TEXTBOX_COLOURS[1], BATTLE_COLOURS];
/// The rows of that map with the box of the orders: the game scrolls down to them when it is the player's turn.
const ORDERS_FROM: usize = 20;
/// The window of the orders, the pixel where its second words begin, and the places of its colours.
const ORDERS: Window = Window { x: 136, y: 120, w: 96, h: 32 };
const SECOND_WORD: usize = 56;
const ORDERS_COLOURS: [usize; 3] = [14, 13, 15];

/// The box where the player says what to do in a battle, with its four words. The battle behind is left out.
pub(super) fn battle(f: &Files, letters: &Letters, words: [String; 4]) -> Result<Vec<u8>> {
    let mut colours = Vec::new();
    for rel in TEXTBOX_COLOURS {
        colours.extend(colours_of(f, rel)?.into_iter().chain([[0; 3]; 16]).take(16));
    }
    let list = colours_of(f, BATTLE_COLOURS)?;
    let place = |i: usize| list.get(i).map(|c| c.map(|v| v >> 3)).ok_or_else(|| f.bad(BATTLE_COLOURS));
    let [inside, ink, shadow] = ORDERS_COLOURS.map(place);
    let (inside, ink, shadow) = (inside?, ink?, shadow?);

    let art = cover::read_tiles(&f.bytes(TEXTBOX)?, TEXTBOX).map_err(unreadable)?;
    let mut board = Board::new();
    board.lay(&art, &f.bytes(TEXTBOX_MAP)?, Piece { from: ORDERS_FROM, ..WHOLE });
    // The arrow, two tiles tall, before the first word.
    let arrow = [1, 0, 2, 0];
    let mut screen = Screen::new();
    for (i, colour) in board.px.iter().enumerate() {
        screen.px[i] = colour.map(|c| colours.get(c).copied().unwrap_or([0; 3]).map(|v| v >> 3));
    }
    for (y, x) in (0..ORDERS.h).flat_map(|y| (0..ORDERS.w).map(move |x| (y, x))) {
        screen.set(ORDERS.x + x, ORDERS.y + y, inside);
    }
    let mut pointer = Board::new();
    pointer.lay(&art, &arrow, Piece { across: 1, left: 16, top: 15, w: 1, h: 2, ..WHOLE });
    for (i, colour) in pointer.px.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))) {
        screen.px[i] = colours.get(colour).map(|c| c.map(|v| v >> 3));
    }
    for (i, word) in words.iter().enumerate() {
        screen.write(letters, ORDERS, (i % 2 * SECOND_WORD, i / 2 * 16 + 1), word, ink, shadow);
    }
    screen.picture(None, None)
}

/// The two windows of the options screen, and where its answers begin and end.
const ANSWERS_FROM: usize = 104;
const ANSWERS_TO: usize = 198;
const FRAME_NUMBER_AT: usize = 128;
/// How much the game darkens the lines that are not chosen, in sixteenths.
const OPTIONS_DIM: u16 = 4;

/// What the options screen says and shows.
pub(super) struct Options<'a> {
    pub(super) word: &'a mut dyn FnMut(&str) -> String,
    pub(super) menus: &'a Menus,
    pub(super) frame: (usize, Indexed),
}

pub(super) fn options(f: &Files, letters: &Letters, o: Options) -> Result<Vec<u8>> {
    let Options { word, menus, frame: (number, frame) } = o;
    let picked = menus.tints.get(&Room::Options).map(|c| colour(c)).transpose()?;
    let list = &tones::lists(|rel| tones::shown(f, rel), Room::Options, picked.map(listed))?[tones::OPTIONS_TEXT];
    let at = |i: usize| list[i].map(|v| v >> 3);
    let (inside, plain) = (at(1), (at(2), at(3)));
    // An answer has the colours of the chosen one or the others'.
    let style = |chosen: bool| if chosen { (at(4), at(5)) } else { (at(6), at(7)) };
    let behind = match picked {
        Some(c) => c,
        None => tones::own_background(f)?.ok_or_else(|| ForgeError::new("menus_missing", OPTIONS_FILE))?,
    };
    let mut screen = Screen::new();
    let title = screen.window(&frame, 2, 1, 26, 2, inside);
    let body = screen.window(&frame, 2, 5, 26, 14, inside);
    screen.write(letters, title, (8, 1), &word("opt_title"), plain.0, plain.1);
    let lines =
        ["opt_speed", "opt_scene", "opt_style", "opt_sound", "opt_buttons", "opt_frame", "opt_exit"].map(&mut *word);
    for (i, line) in lines.iter().enumerate() {
        screen.write(letters, body, (8, i * 16 + 1), line, plain.0, plain.1);
    }
    let speed = match menus.text_speed.unwrap_or(Speed::Mid) {
        Speed::Slow => 0,
        Speed::Mid => 1,
        Speed::Fast => 2,
        Speed::Instant => 3,
    };
    let answers: [(&[&str], usize); 5] = [
        (&["opt_slow", "opt_mid", "opt_fast"], speed),
        (&["opt_scene_on", "opt_scene_off"], menus.no_battle_scene.into()),
        (&["opt_shift", "opt_set"], menus.battle_set.into()),
        (&["opt_mono", "opt_stereo"], menus.stereo.into()),
        (&["opt_normal", "opt_lr", "opt_la"], 0),
    ];
    for (row, (ids, chosen)) in answers.into_iter().enumerate() {
        let said: Vec<String> = ids.iter().map(|id| word(id)).collect();
        let wide: Vec<usize> = said.iter().map(|w| letters.width(w)).collect();
        for (i, one) in said.iter().enumerate() {
            let x = match i {
                0 => ANSWERS_FROM,
                _ if i + 1 == said.len() => ANSWERS_TO.saturating_sub(wide[i]),
                // The one in the middle is at the same distance of both, or over them if there is no room.
                _ => {
                    (ANSWERS_FROM
                        + ((ANSWERS_TO - ANSWERS_FROM + wide[0]) as isize - (wide[1] + wide[2]) as isize).max(0)
                            as usize
                            / 2) as usize
                }
            };
            let (ink, shadow) = style(i == chosen);
            screen.write(letters, body, (x, row * 16 + 1), one, ink, shadow);
        }
    }
    let (ink, shadow) = style(false);
    screen.write(letters, body, (ANSWERS_FROM, 5 * 16 + 1), &word("opt_type"), ink, shadow);
    let (ink, shadow) = style(true);
    screen.write(letters, body, (FRAME_NUMBER_AT, 5 * 16 + 1), &number.to_string(), ink, shadow);
    // The line that is chosen keeps its light.
    for (y, x) in (16..body.h).flat_map(|y| (0..body.w).map(move |x| (y, x))) {
        let px = &mut screen.px[(body.y + y) * SCREEN_WIDTH + body.x + x];
        *px = px.map(|c| c.map(|v| (u16::from(v) - u16::from(v) * OPTIONS_DIM / 16) as u8));
    }
    screen.picture(Some(behind), None)
}
