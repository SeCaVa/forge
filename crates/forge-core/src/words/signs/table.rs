//! The signs that the engine has drawn inside its pictures with one of the words of the world: where each one is, what
//! it says in each language and what it is written with. None of the engine is here: a sign is known by a sum of its
//! own points, and one that is not known is left alone.

use super::letters::{Bones, Cut, Letters, FOUR, LOW, SHOP, TALL, THREE, TINY};
use crate::project::Game;

/// Where a sign is.
#[derive(Debug, Clone, Copy)]
pub(super) enum At {
    /// In these squares of its picture, by their numbers in base sixteen: rows with `;`, squares and runs with `,`.
    Squares(&'static str),
    /// Where the screens of the game put it: a screen, how many squares it has across, the first one of the sign and
    /// how many it has. The same sign can be in several screens, that go together while it is the same in all of them.
    Screens { files: &'static [(&'static str, usize, usize)], across: usize, size: (usize, usize) },
}

/// How a sign is drawn. The colours are places in the list of its row, from 0 to 15.
#[derive(Debug, Clone, Copy)]
pub(super) struct Style {
    /// What its letters have been drawn with, to know them and to take them away.
    pub inks: &'static [u8],
    /// The ones to write with, from the top row of the letters. The last one goes on to the end.
    pub rows: &'static [u8],
    pub shadow: Option<u8>,
    /// All around the letters.
    pub edge: Option<u8>,
    /// From the ones it had to the ones that take the least.
    pub letters: &'static [Letters],
}

/// Where the text goes if it is not as wide as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Goes {
    /// It begins where it did.
    Left,
    /// The same, and it ends before this column: the game writes after it.
    Until(usize),
    /// It begins in this column and it ends before this other one, wherever it was: not every engine has it right.
    Between(usize, usize),
    /// Its middle is where it was.
    Middle,
}

/// Whose colours it has, to show it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Hues {
    /// A row of the list that is inside its picture.
    Own(usize),
    List(&'static str),
}

pub(super) struct Sign {
    pub id: &'static str,
    /// The only game that has it, if it is not in both.
    pub game: Option<Game>,
    pub png: &'static str,
    pub at: At,
    /// Where there can be letters: from left to right and from top to bottom, in points of the sign.
    pub room: [usize; 4],
    /// The top row of the capital letters.
    pub top: usize,
    pub goes: Goes,
    pub style: Style,
    pub hues: Hues,
    /// The sums of its points, in every engine there is.
    pub known: &'static [u32],
    /// What it says in Spanish and in English, with the words as the texts of the engine have them, and then what can
    /// be said instead if it does not fit or if none of the words before it has changed. None: that language does not
    /// say any of the words there.
    pub es: &'static [&'static str],
    pub en: &'static [&'static str],
}

/// Every screen that uses a picture whose squares go where a screen says, and the squares that cannot be given to
/// anything else: the code of the game uses them by their number.
pub(super) struct Screens {
    pub png: &'static str,
    pub files: &'static [&'static str],
    pub taken: &'static [usize],
    /// The game only reads these many squares of the picture.
    pub most: usize,
}

pub(super) const SCREENS: [Screens; 3] = [
    Screens {
        png: "graphics/trainer_card/tiles.png",
        files: &[
            "graphics/trainer_card/front.bin",
            "graphics/trainer_card/front_link.bin",
            "graphics/trainer_card/back.bin",
            "graphics/trainer_card/bg.bin",
        ],
        taken: &[0, 140, 141, 143, 156, 157],
        most: 192,
    },
    Screens {
        png: "graphics/trainer_card/frlg/tiles.png",
        files: &[
            "graphics/trainer_card/frlg/front.bin",
            "graphics/trainer_card/frlg/front_link.bin",
            "graphics/trainer_card/frlg/back.bin",
            "graphics/trainer_card/frlg/bg.bin",
        ],
        taken: &[0, 140, 141, 143, 156, 157],
        most: 192,
    },
    Screens { png: "graphics/pokenav/header.png", files: &["graphics/pokenav/header.bin"], taken: &[0], most: 53 },
];

// ---------------------------------------------------------------- letters

const NORMAL: Letters = Letters::Game("Normal", "normal");
const NARROW: Letters = Letters::Game("Narrow", "narrow");
const NARROWER: Letters = Letters::Game("Narrower", "narrower");
const SMALL: Letters = Letters::Game("Small", "small");
const SMALL_NARROWER: Letters = Letters::Game("SmallNarrower", "small_narrower");

const SIX: &[usize] = &[0, 1, 2, 3, 4, 5];

/// Letters of Forge's own: which ones, where their columns begin, how wide the stroke is and what is between two.
const fn six(bones: Bones, columns: &'static [usize], pen: usize, gap: usize) -> Letters {
    Letters::Own(bones, Cut { columns, rows: SIX, pen: (pen, 1), gap })
}

const fn low(bones: Bones, rows: &'static [usize]) -> Letters {
    Letters::Own(bones, Cut { columns: &[0, 1, 2], rows, pen: (1, 1), gap: 1 })
}

const THICK: Letters = six(FOUR, &[0, 1, 3, 4], 2, 1);
const THICK_NARROW: Letters = six(THREE, &[0, 1, 3], 2, 1);
const THIN: Letters = six(FOUR, &[0, 1, 2, 3], 1, 1);
const THIN_NARROW: Letters = six(THREE, &[0, 1, 2], 1, 1);

const BAR: Style = Style { inks: &[1], rows: &[1], shadow: Some(2), edge: None, letters: &[NARROW, NARROWER] };
const LINE: Style = Style { inks: &[9], rows: &[9], shadow: Some(5), edge: None, letters: &[NORMAL, NARROW, NARROWER] };
const TITLE: Style = Style {
    inks: &[15],
    rows: &[15],
    shadow: None,
    edge: None,
    letters: &[
        six(FOUR, &[0, 2, 5, 7], 4, 3),
        six(FOUR, &[0, 2, 4, 6], 3, 2),
        six(FOUR, &[0, 1, 3, 4], 2, 2),
        THICK,
        THICK_NARROW,
        THIN,
        THIN_NARROW,
    ],
};
const PLATE: Style = Style {
    inks: &[14, 10, 5],
    rows: &[14, 14, 14, 10, 10, 5],
    shadow: None,
    edge: Some(3),
    letters: &[THICK_NARROW, THIN, THIN_NARROW],
};
const BUTTON: Style = Style { inks: &[8], rows: &[8], shadow: Some(7), edge: None, letters: &[SMALL, SMALL_NARROWER] };
const NAVIGATOR: Style = Style {
    inks: &[1, 5, 6],
    rows: &[1],
    shadow: None,
    edge: None,
    letters: &[
        Letters::Own(TALL, Cut { columns: &[0, 1, 2, 4, 5], rows: &[0, 2, 4, 5, 7, 9, 11], pen: (2, 2), gap: 1 }),
        Letters::Own(THREE, Cut { columns: &[0, 1, 3], rows: &[0, 2, 4, 6, 8, 11], pen: (2, 2), gap: 1 }),
    ],
};
/// Nothing to write with: the sign is taken away.
const GONE: Style = Style { inks: &[1, 5], rows: &[1], shadow: None, edge: None, letters: &[] };
const fn zoom(ink: &'static [u8]) -> Style {
    Style { inks: ink, rows: ink, shadow: None, edge: None, letters: &[THIN, THIN_NARROW] }
}
const CARD: Style =
    Style { inks: &[15, 8], rows: &[15], shadow: None, edge: None, letters: &[THICK, THICK_NARROW, THIN, THIN_NARROW] };
const NINE: &[usize] = &[0, 1, 2, 4, 6, 7, 8];
const CARD_FRLG: Style = Style {
    inks: &[8, 9],
    rows: &[8],
    shadow: None,
    edge: None,
    letters: &[
        Letters::Own(TALL, Cut { columns: &[0, 1, 2, 4, 5], rows: NINE, pen: (2, 1), gap: 1 }),
        Letters::Own(THREE, Cut { columns: &[0, 1, 3], rows: &[0, 1, 3, 4, 6, 8], pen: (2, 1), gap: 1 }),
        Letters::Own(THREE, Cut { columns: &[0, 1, 2], rows: &[0, 1, 3, 4, 6, 8], pen: (1, 1), gap: 1 }),
    ],
};
const BACK_FRLG: Style =
    Style { inks: &[5], rows: &[5], shadow: None, edge: None, letters: &[THICK, THICK_NARROW, THIN, THIN_NARROW] };
const MEMO: Style =
    Style { inks: &[2], rows: &[2], shadow: Some(6), edge: None, letters: &[SMALL, SMALL_NARROWER, THIN, THIN_NARROW] };
const COUNTER: Style = Style { inks: &[1], rows: &[1], shadow: Some(15), edge: None, letters: &[SMALL_NARROWER] };
const SMALLEST: &[Letters] = &[low(TINY, &[0, 1, 2])];
const SMALL_CARD: Style = Style { inks: &[15, 8], rows: &[15], shadow: None, edge: None, letters: SMALLEST };
const SMALL_LINE: Style =
    Style { inks: &[15, 14], rows: &[15], shadow: None, edge: None, letters: &[low(LOW, &[0, 1, 2, 3])] };
const FIVE_ROWS: Letters = low(SHOP, &[0, 1, 2, 3, 4]);
const DOOR: Style =
    Style { inks: &[11, 13, 14], rows: &[13, 13, 13, 14], shadow: None, edge: None, letters: &[FIVE_ROWS] };
const DOOR_FRLG: Style =
    Style { inks: &[10, 11, 12, 13, 14], rows: &[11, 12, 13, 14], shadow: None, edge: None, letters: &[FIVE_ROWS] };
const fn post(inks: &'static [u8], rows: &'static [u8]) -> Style {
    Style { inks, rows, shadow: None, edge: None, letters: SMALLEST }
}

// ---------------------------------------------------------------- the signs

const DEX: &str = "graphics/pokedex/menu.png";
const PC: &str = "graphics/pokemon_storage/menu.png";
const ZOOM: &str = "graphics/pokenav/region_map/city_zoom_text.png";
const SUMMARY: [&str; 2] = ["graphics/summary_screen/tiles.png", "graphics/summary_screen/iv_ev_tiles.png"];
const PASS: &str = "graphics/frontier_pass/bg.png";
const PASS_NEAR: &str = "graphics/frontier_pass/map_and_card.png";
const TOWN: &str = "data/tilesets/primary/general/tiles.png";
const TOWN_COLOURS: Hues = Hues::List("data/tilesets/primary/general/palettes/01.pal");
const TOWN_FRLG: &str = "data/tilesets/primary/general_frlg/tiles.png";
const TOWN_FRLG_COLOURS: Hues = Hues::List("data/tilesets/primary/general_frlg/palettes/02.pal");
/// Pieces of 32×16 points that go one beside the other.
const PIECES: At = At::Squares("0-3,8-b,10-13,18-1b;4-7,c-f,14-17,1c-1f");
const PIECES_WIDE: At = At::Squares("0-7,20-27;8-f,28-2f;10-17,30-37");
/// The front of the card, and how the ones of the others are seen: the same screen but for some of its squares.
const CARD_FRONT: At = At::Screens {
    files: &[("graphics/trainer_card/front.bin", 3, 2), ("graphics/trainer_card/front_link.bin", 3, 2)],
    across: 30,
    size: (11, 2),
};
const CARD_FRONT_FRLG: At = At::Screens {
    files: &[("graphics/trainer_card/frlg/front.bin", 2, 2), ("graphics/trainer_card/frlg/front_link.bin", 2, 2)],
    across: 30,
    size: (12, 2),
};

const POKEDEX: &[&str] = &["Pokédex"];
const CENTER: [&[&str]; 2] = [&["Centro Pokémon"], &["Pokémon Center"]];
const MART: [&[&str]; 2] = [&["Tienda Pokémon"], &["Poké Mart"]];
const GYM: [&[&str]; 2] = [&["Gimnasio"], &["Gym"]];
const TRAINER_CARD: [&[&str]; 2] = [&["Ficha Entrenador", "Entrenador"], &["Trainer Card", "Trainer"]];

#[rustfmt::skip]
pub(super) const SIGNS: &[Sign] = &[
    // The Pokédex: its name over the list and over the search, and two lines of its menu.
    Sign { id: "dex_title", game: None, png: DEX, at: At::Squares("10-1e"), room: [1, 0, 119, 8], top: 1,
        goes: Goes::Middle, style: TITLE, hues: Hues::Own(0), known: &[0xd7c5_5fd0], es: POKEDEX, en: POKEDEX },
    Sign { id: "dex_search", game: None, png: "graphics/pokedex/search_menu.png", at: At::Squares("10-1e"),
        room: [1, 0, 119, 8], top: 1, goes: Goes::Middle, style: TITLE, hues: Hues::Own(0), known: &[0xd7c5_5fd0],
        es: POKEDEX, en: POKEDEX },
    Sign { id: "dex_back", game: None, png: DEX, at: At::Squares("c0-ca;d0-da"), room: [0, 0, 88, 14], top: 3,
        goes: Goes::Left, style: LINE, hues: Hues::Own(0), known: &[0x83d5_7106, 0x91ba_25da],
        es: &["Ver la Pokédex", "Pokédex"], en: &["Back to Pokédex", "Pokédex"] },
    Sign { id: "dex_close", game: None, png: DEX, at: At::Squares("e0-ea;f0-fa"), room: [0, 0, 88, 14], top: 3,
        goes: Goes::Left, style: LINE, hues: Hues::Own(0), known: &[0x6722_1da6, 0x9689_7159],
        es: &["Cerrar Pokédex", "Pokédex"], en: &["Close Pokédex", "Pokédex"] },
    Sign { id: "dex_region", game: Some(Game::Emerald), png: "graphics/pokedex/interface.png",
        at: At::Squares("a0-a3;a4-a7"), room: [0, 2, 32, 14], top: 4, goes: Goes::Left, style: COUNTER,
        hues: Hues::Own(0), known: &[0x3ffa_870c, 0x3f0e_daf9], es: &["Hoenn"], en: &["Hoenn"] },
    // The engine says «HOENN» in FireRed too, over how many there are of Kanto.
    Sign { id: "dex_region_frlg", game: Some(Game::Firered), png: "graphics/pokedex/interface.png",
        at: At::Squares("a0-a3;a4-a7"), room: [0, 2, 32, 14], top: 4, goes: Goes::Left, style: COUNTER,
        hues: Hues::Own(0), known: &[0x3ffa_870c, 0x3f0e_daf9], es: &["Kanto"], en: &["Kanto"] },
    // The PC: the plate over the Pokémon and the button of the team.
    Sign { id: "pc_data", game: None, png: PC, at: At::Squares("1-8;11-18"), room: [3, 4, 61, 14], top: 6,
        goes: Goes::Middle, style: PLATE, hues: Hues::Own(0), known: &[0x0f8d_e631, 0x8c7f_69c6],
        es: &["Info Pokémon", "Pokémon"], en: &["Pokémon Data", "Pokémon"] },
    Sign { id: "pc_party", game: None, png: PC, at: At::Squares("28-2f,66;38-3f,67"), room: [5, 2, 67, 14], top: 4,
        goes: Goes::Middle, style: BUTTON, hues: Hues::Own(1), known: &[0x22ff_15df, 0x98d6_93fd],
        es: &["Equipo Pokémon", "Pokémon"], en: &["Party Pokémon", "Pokémon"] },
    // The PokéNav: its name, the titles that come in from the left, its buttons and the buildings of the map.
    // A smaller name goes out from under the screen while the other one comes in: it is taken away, and the bigger one
    // has more squares to be written in.
    Sign { id: "nav_name", game: Some(Game::Emerald), png: "graphics/pokenav/header.png",
        at: At::Screens { files: &[("graphics/pokenav/header.bin", 0, 22)], across: 32, size: (30, 2) },
        room: [0, 0, 240, 16], top: 3, goes: Goes::Left, style: GONE, hues: Hues::Own(0),
        known: &[0x1d2b_dd40, 0x5e7b_60c8, 0xc3ac_7dc6], es: &["Pokénav"], en: &["Pokémon PokéNav"] },
    Sign { id: "nav_title", game: Some(Game::Emerald), png: "graphics/pokenav/header.png",
        at: At::Screens { files: &[("graphics/pokenav/header.bin", 0, 0)], across: 32, size: (30, 2) },
        room: [0, 0, 240, 16], top: 3, goes: Goes::Between(24, 200), style: NAVIGATOR, hues: Hues::Own(0),
        known: &[0xec9b_657a, 0x200c_b4aa, 0x1f57_8b1c], es: &["Pokénav"], en: &["PokéNav", "Pokémon Navigator"] },
    Sign { id: "nav_party", game: Some(Game::Emerald), png: "graphics/pokenav/left_headers/party.png",
        at: At::Squares("0-3,8-b;4-7,c-f"), room: [2, 2, 62, 16], top: 4, goes: Goes::Middle, style: BAR,
        hues: Hues::Own(0), known: &[0x60f2_bb00, 0xd79d_8253], es: &["Equipo Pokémon", "Pokémon"],
        en: &["Party Pokémon", "Pokémon"] },
    Sign { id: "nav_condition", game: Some(Game::Emerald), png: "graphics/pokenav/left_headers/condition.png",
        at: PIECES_WIDE, room: [2, 4, 85, 22], top: 7, goes: Goes::Left, style: BAR, hues: Hues::Own(0),
        known: &[0xa224_bc51], es: &["Perfil Pokémon", "Pokémon"], en: &[] },
    Sign { id: "nav_map", game: Some(Game::Emerald), png: "graphics/pokenav/left_headers/hoenn_map.png",
        at: At::Squares("0-7;8-f;10-17"), room: [3, 4, 55, 22], top: 7, goes: Goes::Left, style: BAR,
        hues: Hues::Own(0), known: &[0x38db_9e7c], es: &[], en: &["Hoenn Map", "Hoenn"] },
    Sign { id: "button_party", game: Some(Game::Emerald), png: "graphics/pokenav/options/party.png", at: PIECES,
        room: [16, 2, 126, 16], top: 4, goes: Goes::Left, style: BAR, hues: Hues::Own(0),
        known: &[0xd79d_8253, 0x60f2_bb00], es: &["Equipo Pokémon", "Pokémon"], en: &["Party Pokémon", "Pokémon"] },
    Sign { id: "button_condition", game: Some(Game::Emerald), png: "graphics/pokenav/options/condition.png",
        at: PIECES, room: [16, 2, 126, 16], top: 4, goes: Goes::Left, style: BAR, hues: Hues::Own(0),
        known: &[0xa224_bc51], es: &["Perfil Pokémon", "Pokémon"], en: &[] },
    Sign { id: "button_map", game: Some(Game::Emerald), png: "graphics/pokenav/options/hoenn_map.png", at: PIECES,
        room: [16, 2, 126, 16], top: 4, goes: Goes::Left, style: BAR, hues: Hues::Own(0),
        known: &[0x38db_9e7c, 0x18a4_8a22], es: &["Mapa de Hoenn", "Hoenn"], en: &["Hoenn Map", "Hoenn"] },
    Sign { id: "zoom_center", game: Some(Game::Emerald), png: ZOOM, at: At::Squares("0-b"), room: [14, 0, 96, 8],
        top: 1, goes: Goes::Left, style: zoom(&[3]), hues: Hues::Own(0), known: &[0x2e66_4b4d, 0x3f3e_0342],
        es: CENTER[0], en: CENTER[1] },
    Sign { id: "zoom_mart", game: Some(Game::Emerald), png: ZOOM, at: At::Squares("c-17"), room: [14, 0, 96, 8],
        top: 1, goes: Goes::Left, style: zoom(&[5]), hues: Hues::Own(0), known: &[0x2077_ddc1, 0xbc18_8ea9],
        es: MART[0], en: MART[1] },
    Sign { id: "zoom_gym", game: Some(Game::Emerald), png: ZOOM, at: At::Squares("18-23"), room: [14, 0, 96, 8],
        top: 1, goes: Goes::Left, style: zoom(&[15]), hues: Hues::Own(0), known: &[0x07ab_6197, 0xbb61_2e4b],
        es: &["Gimnasio Pokémon", "Gimnasio"], en: &["Pokémon Gym"] },
    Sign { id: "zoom_contest", game: Some(Game::Emerald), png: ZOOM, at: At::Squares("30-3b"), room: [14, 0, 96, 8],
        top: 1, goes: Goes::Left, style: zoom(&[4]), hues: Hues::Own(0), known: &[0x3f98_f073, 0x83d6_f798],
        es: &["Concurso Pokémon", "Concurso"], en: &["Pokémon Contest", "Contest"] },
    Sign { id: "block_condition", game: Some(Game::Emerald), png: "graphics/pokeblock/use_screen/condition.png",
        at: PIECES_WIDE, room: [2, 4, 85, 22], top: 7, goes: Goes::Left, style: BAR, hues: Hues::Own(0),
        known: &[0xa224_bc51], es: &["Perfil Pokémon", "Pokémon"], en: &[] },
    // The card of the player, by its front and, in FireRed, by its back too.
    Sign { id: "card", game: Some(Game::Emerald), png: SCREENS[0].png, at: CARD_FRONT, room: [0, 3, 88, 13], top: 5,
        goes: Goes::Middle, style: CARD, hues: Hues::List("graphics/trainer_card/green.pal"),
        known: &[0x0341_37df, 0xe1f0_149f], es: TRAINER_CARD[0], en: TRAINER_CARD[1] },
    Sign { id: "card_frlg", game: Some(Game::Firered), png: SCREENS[1].png, at: CARD_FRONT_FRLG, room: [0, 1, 96, 14],
        top: 4, goes: Goes::Middle, style: CARD_FRLG, hues: Hues::List("graphics/trainer_card/frlg/blue.pal"),
        known: &[0xe958_8ac2, 0x460d_b2db], es: TRAINER_CARD[0], en: TRAINER_CARD[1] },
    Sign { id: "card_back", game: Some(Game::Firered), png: SCREENS[1].png,
        at: At::Screens { files: &[(SCREENS[1].files[2], 10, 3)], across: 30, size: (9, 1) }, room: [0, 0, 72, 7],
        top: 0, goes: Goes::Until(63), style: BACK_FRLG, hues: Hues::List("graphics/trainer_card/frlg/blue.pal"),
        known: &[0x8567_a1a6, 0x715d_c6de], es: &["Entrenador:", "Entrenador"], en: &["Trainer:", "Trainer"] },
    // What the trainer has written of a Pokémon. The second one is of the summary that also says what it was born with.
    // The Spanish engines show the last square twice, so there it stays empty.
    Sign { id: "memo", game: None, png: SUMMARY[0], at: At::Squares("e0-e8"), room: [0, 0, 72, 8], top: 0,
        goes: Goes::Left, style: MEMO, hues: Hues::Own(0), known: &[0x6e9d_ee2b], es: &[],
        en: &["Trainer Memo", "Trainer"] },
    Sign { id: "memo_born", game: None, png: SUMMARY[1], at: At::Squares("e0-e8"), room: [0, 0, 72, 8], top: 0,
        goes: Goes::Left, style: MEMO, hues: Hues::Own(0), known: &[0x6e9d_ee2b], es: &[],
        en: &["Trainer Memo", "Trainer"] },
    Sign { id: "memo_es", game: None, png: SUMMARY[0], at: At::Squares("e0-e8"), room: [0, 0, 72, 8], top: 0,
        goes: Goes::Until(64), style: MEMO, hues: Hues::Own(0), known: &[0x25e8_53f9, 0x6e9d_ee2b],
        es: &["Notas Entrenador", "Entrenador"], en: &[] },
    Sign { id: "memo_es_born", game: None, png: SUMMARY[1], at: At::Squares("e0-e8"), room: [0, 0, 72, 8], top: 0,
        goes: Goes::Until(64), style: MEMO, hues: Hues::Own(0), known: &[0x25e8_53f9, 0x6e9d_ee2b],
        es: &["Notas Entrenador", "Entrenador"], en: &[] },
    // The card of the player again, very small, in the Frontier Pass: as it is there and as it comes nearer.
    Sign { id: "pass_card", game: Some(Game::Emerald), png: PASS, at: At::Squares("180-186"), room: [8, 0, 48, 3],
        top: 0, goes: Goes::Middle, style: SMALL_CARD, hues: Hues::Own(1), known: &[0x48b1_7966, 0xbed7_d4c1],
        es: TRAINER_CARD[0], en: TRAINER_CARD[1] },
    Sign { id: "pass_dex", game: Some(Game::Emerald), png: PASS, at: At::Squares("1a0-1a6;1b0-1b6"),
        room: [10, 7, 54, 11], top: 7, goes: Goes::Left, style: SMALL_LINE, hues: Hues::Own(1), known: &[0x7f5c_eb99],
        es: POKEDEX, en: POKEDEX },
    Sign { id: "near_card", game: Some(Game::Emerald), png: PASS_NEAR, at: At::Squares("85-89"), room: [0, 0, 39, 3],
        top: 0, goes: Goes::Middle, style: SMALL_CARD, hues: Hues::Own(1), known: &[0xbed7_d4c1, 0x48b1_7966],
        es: TRAINER_CARD[0], en: TRAINER_CARD[1] },
    Sign { id: "near_dex", game: Some(Game::Emerald), png: PASS_NEAR, at: At::Squares("a5-aa;b5-ba"),
        room: [2, 7, 46, 11], top: 7, goes: Goes::Left, style: SMALL_LINE, hues: Hues::Own(1), known: &[0x7f5c_eb99],
        es: POKEDEX, en: POKEDEX },
    // The towns: over the doors, and beside the one of a gym.
    Sign { id: "town_center", game: Some(Game::Emerald), png: TOWN, at: At::Squares("147,148"), room: [0, 0, 16, 5],
        top: 0, goes: Goes::Middle, style: DOOR, hues: TOWN_COLOURS, known: &[0x824d_0920, 0x0e00_2a80],
        es: CENTER[0], en: CENTER[1] },
    Sign { id: "town_mart", game: Some(Game::Emerald), png: TOWN, at: At::Squares("149,14a"), room: [0, 0, 16, 5],
        top: 0, goes: Goes::Middle, style: DOOR, hues: TOWN_COLOURS, known: &[0xbb57_3e0b, 0x72be_f7a9], es: MART[0],
        en: MART[1] },
    Sign { id: "town_gym", game: Some(Game::Emerald), png: TOWN, at: At::Squares("157,166"), room: [3, 3, 16, 6],
        top: 3, goes: Goes::Left, style: post(&[14, 12], &[14]), hues: TOWN_COLOURS,
        known: &[0x2d0e_2197, 0xf696_d9fe], es: GYM[0], en: GYM[1] },
    Sign { id: "town_post", game: Some(Game::Emerald), png: TOWN, at: At::Squares("de,df;ee,ef"),
        room: [3, 7, 14, 10], top: 7, goes: Goes::Left, style: post(&[14, 12], &[14]), hues: TOWN_COLOURS,
        known: &[0x2d0e_2197, 0xf696_d9fe], es: GYM[0], en: GYM[1] },
    Sign { id: "city_center", game: Some(Game::Firered), png: TOWN_FRLG, at: At::Squares("d3,e3"),
        room: [1, 2, 16, 7], top: 2, goes: Goes::Middle, style: DOOR_FRLG, hues: TOWN_FRLG_COLOURS,
        known: &[0xab4f_79f1, 0xfba1_d788], es: CENTER[0], en: CENTER[1] },
    Sign { id: "city_mart", game: Some(Game::Firered), png: TOWN_FRLG, at: At::Squares("e1,e2"), room: [1, 2, 16, 7],
        top: 2, goes: Goes::Middle, style: DOOR_FRLG, hues: TOWN_FRLG_COLOURS, known: &[0xd4ff_0704, 0x594d_5ed8],
        es: MART[0], en: MART[1] },
    Sign { id: "city_gym", game: Some(Game::Firered), png: TOWN_FRLG, at: At::Squares("108,109,10e;118,119,11e"),
        room: [4, 6, 19, 9], top: 6, goes: Goes::Middle, style: post(&[2, 11, 12, 13, 14], &[13]),
        hues: TOWN_FRLG_COLOURS, known: &[0xb2d4_a209, 0x694c_5a60], es: GYM[0], en: GYM[1] },
    Sign { id: "city_post", game: Some(Game::Firered), png: TOWN_FRLG, at: At::Squares("16e,16f"),
        room: [2, 4, 13, 7], top: 4, goes: Goes::Left, style: post(&[4, 5, 6], &[5]), hues: TOWN_FRLG_COLOURS,
        known: &[0x3415_10d6, 0xef8d_e8bf], es: GYM[0], en: GYM[1] },
    // The post of a gym that can be put on a map as one more thing.
    Sign { id: "gym_board", game: Some(Game::Firered), png: "graphics/object_events/pics/misc/gym_sign.png",
        at: At::Squares("4,5"), room: [2, 5, 13, 8], top: 5, goes: Goes::Left, style: post(&[12, 13], &[13]),
        hues: Hues::Own(0), known: &[0x3415_10d6, 0xef8d_e8bf], es: GYM[0], en: GYM[1] },
];
