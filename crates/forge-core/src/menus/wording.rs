//! The words of the menus: where the engine writes each one, how much room it has there and which ones share a line.

use super::*;

/// Where the engine writes a word.
#[derive(Debug, Clone, Copy)]
pub(super) enum At {
    /// `name[] = _("…")`, without the orders about its colours it may begin with.
    Text(&'static str),
    /// `[ITEM] = COMPOUND_STRING("…")`.
    Item(&'static str),
    /// One of the four pieces of a text that writes two lines of two words (see [`COLUMN`]).
    Piece(&'static str, usize),
}

/// A word of a menu: where the engine has it and how wide it can be.
pub(super) struct Def {
    pub(super) id: &'static str,
    /// `main` (the first menu), `saved` (its box of the saved game), `pause` (the START menu), `lines` and `answers`
    /// (the options screen), `battle` or `safari`.
    pub(super) group: &'static str,
    pub(super) file: &'static str,
    /// The engine's texts that say it; all of them get the same word.
    pub(super) at: &'static [At],
    pub(super) width: u32,
    /// Most letters the engine's code makes room for, if it does not take any number of them.
    pub(super) letters: Option<usize>,
    /// The only game that has it, if it is not in both.
    pub(super) game: Option<Game>,
}

const fn def(id: &'static str, group: &'static str, file: &'static str, at: &'static [At], width: u32) -> Def {
    Def { id, group, file, at, width, letters: None, game: None }
}

const fn main(id: &'static str, at: &'static [At]) -> Def {
    def(id, "main", MAIN_FILE, at, MAIN_WIDTH)
}

const fn pause(id: &'static str, at: &'static [At]) -> Def {
    def(id, "pause", PAUSE_FILE, at, PAUSE_WIDTH)
}

const fn line(id: &'static str, at: &'static [At], width: u32) -> Def {
    def(id, "lines", OPTIONS_FILE, at, width)
}

const fn answer(id: &'static str, at: &'static [At], width: u32) -> Def {
    Def { letters: Some(ANSWER_LETTERS), ..def(id, "answers", OPTIONS_FILE, at, width) }
}

const fn fight(id: &'static str, at: &'static [At], width: u32) -> Def {
    def(id, "battle", BATTLE_FILE, at, width)
}

const fn safari(id: &'static str, game: Game, at: &'static [At], width: u32) -> Def {
    Def { game: Some(game), ..def(id, "safari", BATTLE_FILE, at, width) }
}

/// The words, in the order the player reads them.
pub(super) const WORDS: &[Def] = &[
    main("continue", &[At::Text("gText_MainMenuContinue")]),
    main("new_game", &[At::Text("gText_MainMenuNewGame")]),
    main("option", &[At::Text("gText_MainMenuOption")]),
    main("mystery_gift", &[At::Text("gText_MainMenuMysteryGift"), At::Text("gText_MainMenuMysteryGift2")]),
    main("mystery_events", &[At::Text("gText_MainMenuMysteryEvents")]),
    def("saved_player", "saved", MAIN_FILE, &[At::Text("gText_ContinueMenuPlayer")], SAVED_PLAYER_WIDTH),
    def("saved_time", "saved", MAIN_FILE, &[At::Text("gText_ContinueMenuTime")], SAVED_TIME_WIDTH),
    def("saved_pokedex", "saved", MAIN_FILE, &[At::Text("gText_ContinueMenuPokedex")], SAVED_POKEDEX_WIDTH),
    def("saved_badges", "saved", MAIN_FILE, &[At::Text("gText_ContinueMenuBadges")], SAVED_BADGES_WIDTH),
    pause("pokedex", &[At::Text("gText_MenuPokedex")]),
    pause("pokemon", &[At::Text("gText_MenuPokemon")]),
    pause("bag", &[At::Text("gText_MenuBag")]),
    pause("pokenav", &[At::Text("gText_MenuPokenav")]),
    pause("save", &[At::Text("gText_MenuSave")]),
    pause("pause_option", &[At::Text("gText_MenuOption")]),
    pause("exit", &[At::Text("gText_MenuExit")]),
    line("opt_title", &[At::Text("gText_Option")], TITLE_WIDTH),
    line("opt_speed", &[At::Item("MENUITEM_TEXTSPEED")], LINE_WIDTH),
    line("opt_scene", &[At::Item("MENUITEM_BATTLESCENE")], LINE_WIDTH),
    line("opt_style", &[At::Item("MENUITEM_BATTLESTYLE")], LINE_WIDTH),
    line("opt_sound", &[At::Item("MENUITEM_SOUND")], LINE_WIDTH),
    line("opt_buttons", &[At::Item("MENUITEM_BUTTONMODE")], LINE_WIDTH),
    line("opt_frame", &[At::Item("MENUITEM_FRAMETYPE")], LINE_WIDTH),
    line("opt_exit", &[At::Item("MENUITEM_CANCEL")], TITLE_WIDTH),
    answer("opt_slow", &[At::Text("gText_TextSpeedSlow")], ANSWERS_WIDTH),
    answer("opt_mid", &[At::Text("gText_TextSpeedMid")], ANSWERS_WIDTH),
    answer("opt_fast", &[At::Text("gText_TextSpeedFast")], ANSWERS_WIDTH),
    answer("opt_scene_on", &[At::Text("gText_BattleSceneOn")], ANSWERS_WIDTH),
    answer("opt_scene_off", &[At::Text("gText_BattleSceneOff")], ANSWERS_WIDTH),
    answer("opt_shift", &[At::Text("gText_BattleStyleShift")], ANSWERS_WIDTH),
    answer("opt_set", &[At::Text("gText_BattleStyleSet")], ANSWERS_WIDTH),
    answer("opt_mono", &[At::Text("gText_SoundMono")], ANSWERS_WIDTH),
    answer("opt_stereo", &[At::Text("gText_SoundStereo")], ANSWERS_WIDTH),
    answer("opt_normal", &[At::Text("gText_ButtonTypeNormal")], ANSWERS_WIDTH),
    answer("opt_lr", &[At::Text("gText_ButtonTypeLR")], ANSWERS_WIDTH),
    answer("opt_la", &[At::Text("gText_ButtonTypeLEqualsA")], ANSWERS_WIDTH),
    answer("opt_type", &[At::Text("gText_FrameType")], FRAME_WORD_WIDTH),
    fight("battle_fight", &[At::Piece(BATTLE, 0)], BATTLE_LEFT_WIDTH),
    fight("battle_bag", &[At::Piece(BATTLE, 1)], BATTLE_RIGHT_WIDTH),
    fight("battle_pokemon", &[At::Piece(BATTLE, 2)], BATTLE_LEFT_WIDTH),
    fight("battle_run", &[At::Piece(BATTLE, 3)], BATTLE_RIGHT_WIDTH),
    safari("safari_ball", Game::Emerald, &[At::Piece(SAFARI, 0)], BATTLE_LEFT_WIDTH),
    safari("safari_block", Game::Emerald, &[At::Piece(SAFARI, 1)], BATTLE_RIGHT_WIDTH),
    safari("safari_near", Game::Emerald, &[At::Piece(SAFARI, 2)], BATTLE_LEFT_WIDTH),
    safari("safari_run", Game::Emerald, &[At::Piece(SAFARI, 3)], BATTLE_RIGHT_WIDTH),
    safari("safari_ball", Game::Firered, &[At::Piece(SAFARI_FRLG, 0)], BATTLE_LEFT_WIDTH),
    safari("safari_bait", Game::Firered, &[At::Piece(SAFARI_FRLG, 1)], BATTLE_RIGHT_WIDTH),
    safari("safari_rock", Game::Firered, &[At::Piece(SAFARI_FRLG, 2)], BATTLE_LEFT_WIDTH),
    safari("safari_run", Game::Firered, &[At::Piece(SAFARI_FRLG, 3)], BATTLE_RIGHT_WIDTH),
];

/// The menus Forge has to know to touch any of them. The other groups are left alone one by one.
pub(super) const NEEDED: [&str; 3] = ["main", "saved", "pause"];

/// The words of one game.
pub(super) fn of(game: Game) -> impl Iterator<Item = &'static Def> {
    WORDS.iter().filter(move |d| d.game.is_none_or(|g| g == game))
}

const BATTLE: &str = "gText_BattleMenu";
const SAFARI: &str = "gText_SafariZoneMenu";
const SAFARI_FRLG: &str = "gText_SafariZoneMenuFrlg";
/// Between the two words of a line of the battle menu: the second one starts at this pixel.
const COLUMN: &str = "{CLEAR_TO 56}";
/// Orders about colours, that stay before the word whatever it says.
const DRESS: [&str; 4] = ["{COLOR ", "{SHADOW ", "{PALETTE ", "{COLOR_HIGHLIGHT_SHADOW "];

/// The word at a place of a file, without its quotes, and where it is.
pub(super) fn find(text: &str, at: At) -> Option<(Range<usize>, String)> {
    let range = match at {
        At::Text(name) => dressed(text, quoted(text, &format!("const u8 {name}[]"), "_")?),
        At::Item(name) => quoted(text, &format!("[{name}]"), "COMPOUND_STRING")?,
        At::Piece(name, n) => piece(text, dressed(text, quoted(text, &format!("const u8 {name}[]"), "_")?), n)?,
    };
    Some((range.clone(), text[range].to_string()))
}

/// What is between the quotes of `head = macro("…")`, with any spaces around the sign.
fn quoted(text: &str, head: &str, call: &str) -> Option<Range<usize>> {
    let mut from = 0;
    while let Some(i) = text[from..].find(head) {
        from += i + head.len();
        let rest = text[from..].trim_start().strip_prefix('=').map(str::trim_start);
        let Some(body) = rest.and_then(|r| r.strip_prefix(call)).and_then(|r| r.strip_prefix("(\"")) else { continue };
        let start = text.len() - body.len();
        // A quote of the text itself has a bar before it, and the bracket does not follow it.
        return body.find("\")").map(|len| start..start + len);
    }
    None
}

/// The same place without the orders about colours it begins with.
fn dressed(text: &str, mut range: Range<usize>) -> Range<usize> {
    while DRESS.iter().any(|d| text[range.clone()].starts_with(d)) {
        let Some(end) = text[range.clone()].find('}') else { break };
        range.start += end + 1;
    }
    range
}

/// One of the four words of a battle menu, if the text is two lines of two words.
fn piece(text: &str, range: Range<usize>, n: usize) -> Option<Range<usize>> {
    let mut found = Vec::new();
    let mut start = range.start;
    for (i, line) in text[range].split("\\n").enumerate() {
        let (left, right) = line.split_once(COLUMN)?;
        if i > 1 || left.is_empty() || right.is_empty() || right.contains(COLUMN) {
            return None;
        }
        found.push(start..start + left.len());
        found.push(start + left.len() + COLUMN.len()..start + line.len());
        start += line.len() + "\\n".len();
    }
    (found.len() == 4).then(|| found.swap_remove(n))
}

/// Name of a word's original in [`ORIGINALS`].
pub(super) fn key(id: &str) -> String {
    format!("menu.{id}")
}

/// What a typed word becomes in the game's files, or why the game cannot take it.
pub(super) fn game_form(font: &Font, d: &Def, text: &str) -> Result<String> {
    match wrong(font, d, text.trim()) {
        Some(issue) => Err(issue.into()),
        None => Ok(scene::escape(text.trim())),
    }
}

/// The word as the game came with it: the kept one, or the one in its files.
pub(super) fn own_word(
    originals: &BTreeMap<String, String>,
    texts: &BTreeMap<&'static str, String>,
    d: &Def,
) -> Option<String> {
    if let Some(kept) = originals.get(&key(d.id)) {
        return Some(kept.clone());
    }
    find(texts.get(d.file)?, d.at[0]).map(|(_, body)| body)
}

// ---------------------------------------------------------------- what the game cannot take

/// Something of the chosen menus the game would show wrong.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    pub code: &'static str,
    /// The words it is about; more than one if they share a line.
    pub words: Vec<&'static str>,
    /// How much they take, in pixels or letters, and how much there is.
    pub now: u32,
    pub most: u32,
    /// The letter the game does not have.
    pub sign: Option<char>,
}

impl From<Issue> for ForgeError {
    fn from(i: Issue) -> ForgeError {
        let what = i.sign.map_or_else(|| format!("{}/{}", i.now, i.most), |c| format!("«{c}»"));
        ForgeError::new(i.code, format!("{}: {what}", i.words[0]))
    }
}

/// Why the game cannot take a word by itself.
fn wrong(font: &Font, d: &Def, text: &str) -> Option<Issue> {
    let issue = |code, now, most, sign| Some(Issue { code, words: vec![d.id], now, most, sign });
    if let Some(c) = font.unsupported(text).or_else(|| text.chars().find(|c| "\n\\${}".contains(*c))) {
        return issue("menus_word_bad", 0, 0, Some(c));
    }
    let (letters, width) = (text.chars().count(), font.measure(text));
    match d.letters {
        Some(most) if letters > most => issue("menus_word_letters", letters as u32, most as u32, None),
        _ if width > d.width => issue("menus_word_wide", width, d.width, None),
        _ => None,
    }
}

/// The answers that share a line of the options screen, and the pixels each has to keep from the next one.
const SHARED: [(&[&str], u32); 5] = [
    (&["opt_slow", "opt_mid", "opt_fast"], 5),
    (&["opt_scene_on", "opt_scene_off"], 6),
    (&["opt_shift", "opt_set"], 6),
    (&["opt_mono", "opt_stereo"], 6),
    (&["opt_normal", "opt_lr", "opt_la"], 5),
];

/// Everything the game would show wrong of the person's words: each one by itself, and the lines where one of them
/// runs into the next. What the game has wrong on its own is not the person's to answer for.
pub(super) fn issues(kit: &Reader, menus: &Menus) -> Vec<Issue> {
    let mine: Vec<&Def> = of(kit.game).filter(|d| menus.words.contains_key(d.id)).collect();
    let mut out: Vec<Issue> = mine.iter().filter_map(|d| wrong(&kit.font, d, menus.words[d.id].trim())).collect();
    for (line, gap) in SHARED {
        if !line.iter().any(|id| menus.words.contains_key(*id)) {
            continue;
        }
        let said: Vec<String> = line.iter().map(|id| kit.read(menus, id)).collect();
        let taken: u32 = said.iter().map(|word| kit.font.measure(word)).sum();
        let most = ANSWERS_WIDTH - gap * (line.len() as u32 - 1);
        if taken > most && !out.iter().any(|i| line.contains(&i.words[0])) {
            out.push(Issue { code: "menus_line_tight", words: line.to_vec(), now: taken, most, sign: None });
        }
    }
    out
}

// ---------------------------------------------------------------- how they read

/// The five narrow pictures of the sheet of letters the game writes `{POKEBLOCK}` with, one after another. They are
/// told by their number in the sheet from a sign that is no letter: [`Letters::glyph`] draws them.
pub(super) const SIGNS: &str = "\u{E055}\u{E056}\u{E057}\u{E058}\u{E059}";
pub(super) const SIGNS_FROM: u32 = 0xE000;

/// The words of a project as the player will read them.
pub(super) struct Reader {
    pub(super) game: Game,
    pub(super) font: Font,
    originals: BTreeMap<String, String>,
    texts: BTreeMap<&'static str, String>,
    /// The words of «Tu mundo», that change the texts of the whole game.
    world: Box<dyn Fn(&str) -> String>,
    block: &'static str,
}

impl Reader {
    /// A file with words that cannot be read is an error, and not a game without that menu: what the person has
    /// written for it would be lost with the next thing they save.
    pub(super) fn new(f: Files, project: &Project) -> Result<Reader> {
        let game = project.manifest.game;
        let mut texts = BTreeMap::new();
        for d in of(game) {
            if !texts.contains_key(d.file) {
                let text = f.maybe(d.file)?.map(|b| String::from_utf8(b).map_err(|_| f.bad(d.file))).transpose()?;
                texts.insert(d.file, text.unwrap_or_default());
            }
        }
        Ok(Reader {
            game,
            font: Font::load(f.host, f.root)?,
            originals: f.own(ORIGINALS)?.unwrap_or_default(),
            texts,
            world: Box::new(words::teller(f.host, f.root)?),
            block: words::own_name(Kind::Pokeblock, project),
        })
    }

    /// The game writes the name of one thing with an order of its own. This is how it is told.
    fn plain(&self, text: &str) -> String {
        text.replace("{POKEBLOCK}", self.block)
    }

    /// The game's own word, and what the words of «Tu mundo» make of it.
    pub(super) fn own(&self, d: &Def) -> Option<(String, String)> {
        let raw = own_word(&self.originals, &self.texts, d)?;
        Some((self.plain(&raw), self.plain(&(self.world)(&raw))))
    }

    /// What the game will say in a place with these menus, to be drawn.
    pub(super) fn read(&self, menus: &Menus, id: &str) -> String {
        match menus.words.get(id).map(|w| w.trim()).filter(|w| !w.is_empty()) {
            Some(mine) => (self.world)(mine),
            None => {
                let own = of(self.game).find(|d| d.id == id).and_then(|d| own_word(&self.originals, &self.texts, d));
                (self.world)(&own.unwrap_or_default()).replace("{POKEBLOCK}", SIGNS)
            }
        }
    }
}

// ---------------------------------------------------------------- view

/// Words of the Spanish engine that read badly where they are, and what fits there and reads well.
const BETTER: [(&str, &str, &str); 9] = [
    ("opt_frame", "Imagen", "Marco"),
    ("opt_slow", "Lento", "Baja"),
    ("opt_mid", "media", "Media"),
    ("opt_fast", "rápido", "Alta"),
    ("opt_scene_on", "en", "Sí"),
    ("opt_scene_off", "fuera", "No"),
    ("opt_lr", "Lr", "LR"),
    ("opt_type", "tipo", "Tipo"),
    ("safari_rock", "ROCA", "Roca"),
];

/// A word of a menu as the original game has it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Word {
    pub id: &'static str,
    pub group: &'static str,
    pub game: String,
    /// What it says with the words of «Tu mundo», if they change it.
    pub said: Option<String>,
    /// One that reads better, if the game's own does not read well.
    pub better: Option<&'static str>,
    /// Widest it can be, in pixels.
    pub max_width: u32,
    pub max_letters: Option<usize>,
}

/// The words of the menus of this engine: a menu that is not as Forge knows it is left out whole, and without the
/// first ones there are none.
pub(super) fn all(kit: &Reader) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut unknown = Vec::new();
    for d in of(kit.game) {
        let Some((game, said)) = kit.own(d) else {
            unknown.push(d.group);
            continue;
        };
        // What «Tu mundo» changes already says something else.
        let better = BETTER.iter().find(|(id, bad, _)| *id == d.id && *bad == said).map(|b| b.2);
        let said = (said != game).then_some(said);
        out.push(Word { id: d.id, group: d.group, game, said, better, max_width: d.width, max_letters: d.letters });
    }
    if unknown.iter().any(|g| NEEDED.contains(g)) {
        out.clear();
    }
    // The answers mean nothing without their lines.
    let both = ["lines", "answers"];
    if unknown.iter().any(|g| both.contains(g)) {
        unknown.extend(both);
    }
    out.retain(|w| !unknown.contains(&w.group));
    out
}
