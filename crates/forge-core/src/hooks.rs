//! The few places where Forge touches the engine's own C code.
//!
//! What the person chooses in Forge (where a new game starts, the money, the
//! running shoes…) and «Probar aquí» need the engine to do something it does
//! not do by itself. Each change is written once, only when the project first
//! needs it, and is guarded by a value from a header that Forge rewrites
//! before every build (`include/forge.h`): with everything left as the
//! original game, the engine builds exactly as it came.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::project::Game;

pub const HEADER: &str = "include/forge.h";
/// Forge's own file of the engine's code: what the scenes need and the engine does not do by itself. It is there
/// only while a scene needs it. Left behind, even with nothing in it, the game would not be the engine's own bit by
/// bit: the linker adds small jumps between the two kinds of code of the console and sorts them by the number each
/// file gets, and one more file in the middle gives the ones after it other numbers.
pub const SCENES_FILE: &str = "src/forge_escenas.c";
/// The same for a picture of the person's on the title screen.
pub const PICTURE_FILE: &str = "src/forge_portada.c";
/// The same for the rules of the game (see [`crate::rules`]).
pub const RULES_FILE: &str = "src/forge_reglas.c";
const INCLUDE: &str = "#include \"forge.h\"\n";
/// Forge 0.1 only had «Probar aquí» and called its header after it.
const OLD_HEADER: &str = "include/forge_prueba.h";
const OLD_INCLUDE: &str = "#include \"forge_prueba.h\"\n";

/// Money a new game starts with in the original games.
pub const ORIGINAL_MONEY: u32 = 3000;
pub const MAX_MONEY: u32 = 999_999;

/// A tile of a map, by the map's constant (`MAP_LITTLEROOT_TOWN`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub map: String,
    pub x: i64,
    pub y: i64,
}

/// Letters of the player's name in the game.
pub const NAME_LENGTH: usize = 7;
/// End of a text in the game's letters.
const EOS: u8 = 0xFF;

/// Who the player is when the game starts without the professor's speech,
/// where the player would say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hero {
    pub girl: bool,
    /// The name, in the game's letters. Empty: the player types it on the
    /// game's own screen for names before the game starts.
    pub name: Vec<u8>,
    /// The rival's name, the same way, in the game whose professor asks for
    /// it (FireRed). `None`: this game never asks (Emerald).
    pub rival: Option<Vec<u8>>,
}

/// The options a new game starts with, the way the game's own options
/// screen names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartOptions {
    /// Constant of the text speed, e.g. `OPTIONS_TEXT_SPEED_FAST`.
    pub text_speed: String,
    /// Frame of the windows, counted from 0.
    pub frame: u8,
    pub stereo: bool,
    /// The game does not offer to switch Pokémon when the rival sends another.
    pub battle_set: bool,
    pub no_battle_scene: bool,
}

impl Default for StartOptions {
    /// The ones of the original game.
    fn default() -> Self {
        StartOptions {
            text_speed: "OPTIONS_TEXT_SPEED_MID".into(),
            frame: 0,
            stereo: false,
            battle_set: false,
            no_battle_scene: false,
        }
    }
}

/// What the person changed in the menu the START button opens and in the
/// options of a new game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Menu {
    /// The player has the Pokédex (or the PokéNav) from the first step.
    pub pokedex_from_start: bool,
    pub pokenav_from_start: bool,
    /// The menu never offers it, whatever the story does.
    pub no_pokedex: bool,
    pub no_pokenav: bool,
    /// `None`: the options of the original game.
    pub options: Option<StartOptions>,
}

/// What the person changed in the title screen and its graphics alone cannot do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Title {
    /// The game's opening scenes do not play before it.
    pub skip_intro: bool,
    /// The person's own movie plays instead of them.
    pub own_intro: bool,
    /// Constant of its song. `None`: the game's.
    pub music: Option<String>,
    /// The two ends of the glow of Emerald's drawing (5 bits a channel), when it is not in the game's colours.
    pub glow: Option<[[u8; 3]; 2]>,
    /// There is a picture of the person's behind the logo: whose title screen it is.
    pub picture: Option<Game>,
}

/// What a build asks of the engine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hooks {
    /// «Probar aquí»: no intro, and the title screen opens a new game by itself.
    pub test: bool,
    /// Where a new game starts, instead of the original opening.
    pub start: Option<Spot>,
    /// Money a new game starts with.
    pub money: Option<u32>,
    /// The player can run from the first step.
    pub running_shoes: bool,
    /// Species constant and level of a Pokémon the player has from the start.
    pub first_mon: Option<(String, u8)>,
    /// No professor's speech: «New game» goes straight to the game.
    pub hero: Option<Hero>,
    pub title: Title,
    pub menu: Menu,
    /// What the scenes ask for: the ones that start by themselves have to be looked up, and the player may
    /// choose a look or write a name in the middle of the game.
    pub scenes: crate::scene::Asks,
    /// The rules of the game the engine has no setting for.
    pub rules: crate::rules::Rules,
    /// Somebody the game comes with is taken away (see [`crate::base`]).
    pub people_gone: bool,
    /// One walks between two maps with different graphics of the person's (see [`crate::mapedit::seams`]).
    pub seams: bool,
    /// Going on with a saved game has to show the maps as they are now: how many of their drawings are the ones the
    /// game came with (see [`crate::mapedit::guards_saves`]).
    pub maps: Option<usize>,
    /// Some Pokémon do not move when they come out: the last of the engine's movements from behind (see
    /// [`crate::pokemon::motion`]).
    pub quiet: Option<String>,
    /// The world has words of its own (see [`crate::words`]).
    pub words: bool,
    /// The moment of the game a test starts in, when it is not the beginning.
    pub situation: Option<crate::moment::engine::Situation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Needs {
    Start,
    Test,
    Money,
    Shoes,
    FirstMon,
    NoSpeech,
    NoSpeechFrlg,
    NoIntro,
    MenuFromStart,
    MenuNever,
    DexNever,
    DexFromStart,
    Options,
    TestAsProject,
    Autos,
    Beaten,
    TitleSong,
    TitleGlow,
    TitlePicture,
    TitlePictureFrlg,
    RivalWits,
    RivalItems,
    RivalLevel,
    Cap,
    ShareTeam,
    Shiny,
    NoBag,
    FreeHms,
    PeopleGone,
    Seams,
    SavedView,
    Quiet,
    Words,
    Situation,
}

impl Needs {
    /// The ones of the rules of the game.
    pub(crate) const RULES: [Needs; 8] = [
        Needs::RivalWits,
        Needs::RivalItems,
        Needs::RivalLevel,
        Needs::Cap,
        Needs::ShareTeam,
        Needs::Shiny,
        Needs::NoBag,
        Needs::FreeHms,
    ];
}

impl Hooks {
    fn wants(&self, n: Needs) -> bool {
        match n {
            Needs::Start => self.start.is_some(),
            Needs::Test => self.test,
            Needs::Money => self.money.is_some(),
            Needs::Shoes => self.running_shoes,
            Needs::FirstMon => self.first_mon.is_some(),
            Needs::NoSpeech => self.hero.as_ref().is_some_and(|h| h.rival.is_none()),
            Needs::NoSpeechFrlg => self.hero.as_ref().is_some_and(|h| h.rival.is_some()),
            Needs::NoIntro => self.title.skip_intro || self.title.own_intro,
            Needs::MenuFromStart => self.menu.pokedex_from_start || self.menu.pokenav_from_start,
            Needs::MenuNever => self.menu.no_pokedex || self.menu.no_pokenav,
            Needs::DexNever => self.menu.no_pokedex,
            Needs::DexFromStart => self.menu.pokedex_from_start,
            Needs::Options => self.menu.options.is_some(),
            Needs::TestAsProject => self.test && (self.hero.is_some() || self.menu.options.is_some()),
            Needs::Autos => self.scenes.autos,
            Needs::Beaten => !self.scenes.beaten.is_empty(),
            Needs::TitleSong => self.title.music.is_some(),
            Needs::TitleGlow => self.title.glow.is_some(),
            Needs::TitlePicture => self.title.picture == Some(Game::Emerald),
            Needs::TitlePictureFrlg => self.title.picture == Some(Game::Firered),
            Needs::RivalWits
            | Needs::RivalItems
            | Needs::RivalLevel
            | Needs::Cap
            | Needs::ShareTeam
            | Needs::Shiny
            | Needs::NoBag
            | Needs::FreeHms => self.rules.wants(n),
            Needs::PeopleGone => self.people_gone,
            Needs::Seams => self.seams,
            Needs::SavedView => self.maps.is_some(),
            Needs::Quiet => self.quiet.is_some(),
            Needs::Words => self.words,
            Needs::Situation => self.situation.is_some(),
        }
    }
}

struct Patch {
    needs: Needs,
    file: &'static str,
    /// Text of the engine; only the first match is replaced.
    find: &'static str,
    replace: &'static str,
    /// What earlier versions of Forge wrote in its place.
    old: &'static [&'static str],
    /// Some files exist only in some engine versions.
    optional: bool,
}

const PATCHES: &[Patch] = &[
    // The player appears on the chosen tile. The engine's own call takes
    // small numbers only, so the tile is set after it; losing a battle before
    // reaching a place to heal brings the player back to the same tile.
    Patch {
        needs: Needs::Start,
        file: "src/new_game.c",
        find: "static void WarpToTruck(void)\n{\n",
        replace: "static void WarpToTruck(void)\n{\n#if FORGE_INICIO\n    SetWarpDestination(MAP_GROUP(FORGE_INICIO_MAPA), MAP_NUM(FORGE_INICIO_MAPA), WARP_ID_NONE, -1, -1);\n    WarpIntoMap();\n    gSaveBlock1Ptr->pos.x = FORGE_INICIO_X;\n    gSaveBlock1Ptr->pos.y = FORGE_INICIO_Y;\n    gSaveBlock1Ptr->lastHealLocation = gSaveBlock1Ptr->location;\n    gSaveBlock1Ptr->lastHealLocation.x = FORGE_INICIO_X;\n    gSaveBlock1Ptr->lastHealLocation.y = FORGE_INICIO_Y;\n    return;\n#endif\n",
        old: &["static void WarpToTruck(void)\n{\n#if FORGE_PRUEBA\n    SetWarpDestination(MAP_GROUP(FORGE_PRUEBA_MAPA), MAP_NUM(FORGE_PRUEBA_MAPA), WARP_ID_NONE, FORGE_PRUEBA_X, FORGE_PRUEBA_Y);\n    WarpIntoMap();\n    return;\n#endif\n"],
        optional: false,
    },
    // No moving truck when the game starts somewhere else.
    Patch {
        needs: Needs::Start,
        file: "src/overworld.c",
        find: "    if (IS_FRLG)\n        gFieldCallback = FieldCB_WarpExitFadeFromBlack;",
        replace: "    if (IS_FRLG || FORGE_INICIO)\n        gFieldCallback = FieldCB_WarpExitFadeFromBlack;",
        old: &["    if (IS_FRLG || FORGE_PRUEBA)\n        gFieldCallback = FieldCB_WarpExitFadeFromBlack;"],
        optional: false,
    },
    Patch {
        needs: Needs::Test,
        file: "src/intro.c",
        find: "#if EXPANSION_INTRO == TRUE\n        SetMainCallback2(CB2_ExpansionIntro);",
        replace: "#if FORGE_PRUEBA\n        SetMainCallback2(CB2_InitTitleScreen);\n#elif EXPANSION_INTRO == TRUE\n        SetMainCallback2(CB2_ExpansionIntro);",
        old: &[],
        optional: false,
    },
    // FireRed has an opening of its own. Line for line in the place of the engine's: the file reserves memory
    // further down, and that writes its line number into the game.
    Patch {
        needs: Needs::Test,
        file: "src/intro_frlg.c",
        find: "#if EXPANSION_INTRO == TRUE\n        SetMainCallback2(CB2_ExpansionIntro);\n        CreateTask(Task_HandleExpansionIntro, 0);\n#else\n        SetMainCallback2(CB2_SetUpIntroFrlg);\n#endif\n",
        replace: "#if EXPANSION_INTRO == TRUE && !FORGE_PRUEBA\n        SetMainCallback2(CB2_ExpansionIntro);\n        CreateTask(Task_HandleExpansionIntro, 0);\n#else\n        SetMainCallback2(FORGE_PRUEBA ? CB2_InitTitleScreen : CB2_SetUpIntroFrlg);\n#endif\n",
        old: &[],
        optional: true,
    },
    Patch {
        needs: Needs::Test,
        file: "src/title_screen.c",
        find: "QUICKSTART && JOY_NEW(SELECT_BUTTON)",
        replace: "QUICKSTART && (JOY_NEW(SELECT_BUTTON) || FORGE_PRUEBA)",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Test,
        file: "src/title_screen_frlg.c",
        find: "QUICKSTART && JOY_NEW(SELECT_BUTTON)",
        replace: "QUICKSTART && (JOY_NEW(SELECT_BUTTON) || FORGE_PRUEBA)",
        old: &[],
        optional: true,
    },
    Patch {
        needs: Needs::Money,
        file: "src/new_game.c",
        find: "    SetMoney(&gSaveBlock1Ptr->money, 3000);\n",
        replace: "    SetMoney(&gSaveBlock1Ptr->money, FORGE_DINERO);\n",
        old: &[],
        optional: false,
    },
    // After the engine has cleared every flag. Each change has a place of its own in the
    // file, so one never splits the text of another.
    Patch {
        needs: Needs::Shoes,
        file: "src/new_game.c",
        find: "    WarpToTruck();\n",
        replace: "    WarpToTruck();\n#if FORGE_ZAPATILLAS\n    FlagSet(FLAG_SYS_B_DASH);\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::FirstMon,
        file: "src/new_game.c",
        find: "#include \"new_game.h\"\n",
        replace: "#include \"new_game.h\"\n#include \"script_pokemon_util.h\"\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::FirstMon,
        file: "src/new_game.c",
        find: "    ResetMiniGamesRecords();\n",
        replace: "#if FORGE_POKEMON\n    ScriptGiveMon(FORGE_POKEMON_ESPECIE, FORGE_POKEMON_NIVEL, ITEM_NONE);\n    FlagSet(FLAG_SYS_POKEMON_GET);\n#endif\n    ResetMiniGamesRecords();\n",
        old: &[],
        optional: false,
    },
    // «New game» goes straight to the game, the way the engine's own quick
    // start does it. The rest of the function stays, so nothing it uses is
    // left without a use.
    Patch {
        needs: Needs::NoSpeech,
        file: "src/main_menu.c",
        find: "static void Task_NewGameBirchSpeech_Init(u8 taskId)\n{\n",
        replace: "static void Task_NewGameBirchSpeech_Init(u8 taskId)\n{\n#if FORGE_SIN_PROFESOR\n    static const u8 sForgeNombre[] = FORGE_PROTA_NOMBRE;\n\n    gSaveBlock2Ptr->playerGender = FORGE_PROTA_CHICA ? FEMALE : MALE;\n    if (sForgeNombre[0] != EOS)\n        StringCopy_PlayerName(gSaveBlock2Ptr->playerName, sForgeNombre);\n    else\n        NewGameBirchSpeech_SetDefaultPlayerName(Random() % NUM_PRESET_NAMES);\n    ResetSpriteData();\n    FreeAllSpritePalettes();\n    DestroyTask(taskId);\n#if FORGE_PROTA_ESCRIBE\n    DoNamingScreen(NAMING_SCREEN_PLAYER, gSaveBlock2Ptr->playerName, gSaveBlock2Ptr->playerGender, 0, 0, CB2_NewGame);\n#else\n    SeedRngAndSetTrainerId();\n    SetMainCallback2(CB2_NewGame);\n#endif\n    return;\n#endif\n",
        old: &[],
        optional: false,
    },
    // FireRed has a professor of its own in `src/oak_speech.c`. That file reserves memory below where he starts,
    // and that writes line numbers into the game, so he is left out from the menu that calls him: this file
    // reserves none. He also asks for the rival's name, on another of the game's screens for names.
    Patch {
        needs: Needs::NoSpeechFrlg,
        file: "src/main_menu.c",
        find: "static void Task_HandleMainMenuAPressed(u8 taskId)\n{\n",
        replace: "#if FORGE_SIN_PROFESOR && IS_FRLG\n#include \"event_scripts.h\"\n\nstatic void ForgeEmpiezaLaPartida(void)\n{\n#if FORGE_RIVAL_ESCRIBE\n    DoNamingScreen(NAMING_SCREEN_RIVAL, gSaveBlock1Ptr->rivalName, 0, 0, 0, CB2_NewGame);\n#else\n    SetMainCallback2(CB2_NewGame);\n#endif\n}\n\nstatic void ForgeSinProfesor(void)\n{\n    static const u8 sForgeNombre[] = FORGE_PROTA_NOMBRE;\n    static const u8 sForgeRival[] = FORGE_RIVAL_NOMBRE;\n\n    gPlttBufferUnfaded[0] = RGB_BLACK;\n    gPlttBufferFaded[0] = RGB_BLACK;\n    gSaveBlock2Ptr->playerGender = FORGE_PROTA_CHICA ? FEMALE : MALE;\n    if (sForgeNombre[0] != EOS)\n        StringCopy_PlayerName(gSaveBlock2Ptr->playerName, sForgeNombre);\n    else\n        StringCopy_PlayerName(gSaveBlock2Ptr->playerName, FORGE_PROTA_CHICA ? gNameChoice_Leaf : gNameChoice_Red);\n    if (sForgeRival[0] != EOS)\n        StringCopy_PlayerName(gSaveBlock1Ptr->rivalName, sForgeRival);\n    else\n        StringCopy_PlayerName(gSaveBlock1Ptr->rivalName, gNameChoice_Green);\n    ResetSpriteData();\n    FreeAllSpritePalettes();\n#if FORGE_PROTA_ESCRIBE\n    DoNamingScreen(NAMING_SCREEN_PLAYER, gSaveBlock2Ptr->playerName, gSaveBlock2Ptr->playerGender, 0, 0, ForgeEmpiezaLaPartida);\n#else\n    SeedRngAndSetTrainerId();\n    ForgeEmpiezaLaPartida();\n#endif\n}\n#endif\n\nstatic void Task_HandleMainMenuAPressed(u8 taskId)\n{\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::NoSpeechFrlg,
        file: "src/main_menu.c",
        find: "                StartNewGameSceneFrlg();\n",
        replace: "#if FORGE_SIN_PROFESOR && IS_FRLG\n                ForgeSinProfesor();\n#else\n                StartNewGameSceneFrlg();\n#endif\n",
        old: &[],
        optional: false,
    },
    // The opening scenes end before they start, the way they do when the
    // player presses a button; the first of them also leaves the link cable
    // as the rest of the game expects it, so that is kept. The person's own
    // movie goes there.
    Patch {
        needs: Needs::NoIntro,
        file: "src/intro.c",
        find: "void Task_Scene1_Load(u8 taskId)\n{\n",
        replace: "void Task_Scene1_Load(u8 taskId)\n{\n#if FORGE_SIN_INTRO\n    ResetSerial();\n    DestroyTask(taskId);\n    SetMainCallback2(FORGE_TRAS_LOS_CREDITOS);\n    return;\n#endif\n",
        old: &["void Task_Scene1_Load(u8 taskId)\n{\n#if FORGE_SIN_INTRO\n    ResetSerial();\n    DestroyTask(taskId);\n    SetMainCallback2(CB2_InitTitleScreen);\n    return;\n#endif\n"],
        optional: false,
    },
    // FireRed's own opening, line for line (see «Probar aquí» above): the maker's logo and the fight.
    Patch {
        needs: Needs::NoIntro,
        file: "src/intro_frlg.c",
        find: "void CB2_SetUpIntroFrlg(void)\n{\n    switch (gMain.state)\n",
        replace: "void CB2_SetUpIntroFrlg(void)\n{   if (FORGE_SIN_INTRO) { SetMainCallback2(FORGE_TRAS_LOS_CREDITOS); return; }\n    switch (gMain.state)\n",
        old: &["void CB2_SetUpIntroFrlg(void)\n{   if (FORGE_SIN_INTRO) { SetMainCallback2(CB2_InitTitleScreen); return; }\n    switch (gMain.state)\n"],
        optional: true,
    },
    // What the story's own scripts do when they hand the Pokédex or the
    // PokéNav over, done before the first step. After the engine has cleared
    // every flag, and on a line of its own (see the running shoes above).
    Patch {
        needs: Needs::MenuFromStart,
        file: "src/new_game.c",
        find: "    UpdateDailySeed();\n",
        replace: "    UpdateDailySeed();\n#if FORGE_POKEDEX_INICIO\n    FlagSet(FLAG_SYS_POKEDEX_GET);\n#endif\n#if FORGE_POKENAV_INICIO\n    FlagSet(FLAG_SYS_POKENAV_GET);\n#endif\n",
        old: &[],
        optional: false,
    },
    // Every kind of START menu (the usual one, the Safari Zone's, the link
    // rooms'…) adds its entries through this one function.
    Patch {
        needs: Needs::MenuNever,
        file: "src/start_menu.c",
        find: "static void AddStartMenuAction(u8 action)\n{\n",
        replace: "static void AddStartMenuAction(u8 action)\n{\n#if FORGE_SIN_POKEDEX\n    if (action == MENU_ACTION_POKEDEX)\n        return;\n#endif\n#if FORGE_SIN_POKENAV\n    if (action == MENU_ACTION_POKENAV)\n        return;\n#endif\n",
        old: &[],
        optional: false,
    },
    // Nothing counts a Pokédex the player never sees: the box of the saved game, the one that comes out on saving
    // and the trainer card.
    Patch {
        needs: Needs::DexNever,
        file: "src/main_menu.c",
        find: "    if (FlagGet(FLAG_SYS_POKEDEX_GET) == TRUE)\n    {\n        if (IsNationalPokedexEnabled())\n",
        replace: "    if (!FORGE_SIN_POKEDEX && FlagGet(FLAG_SYS_POKEDEX_GET) == TRUE)\n    {\n        if (IsNationalPokedexEnabled())\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::DexNever,
        file: "src/start_menu.c",
        find: "    if (!FlagGet(FLAG_SYS_POKEDEX_GET))\n    {\n        saveInfoWindow.height -= 2;\n",
        replace: "    if (FORGE_SIN_POKEDEX || !FlagGet(FLAG_SYS_POKEDEX_GET))\n    {\n        saveInfoWindow.height -= 2;\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::DexNever,
        file: "src/start_menu.c",
        find: "    if (FlagGet(FLAG_SYS_POKEDEX_GET) == TRUE)\n    {\n        // Print Pokédex count\n",
        replace: "    if (!FORGE_SIN_POKEDEX && FlagGet(FLAG_SYS_POKEDEX_GET) == TRUE)\n    {\n        // Print Pokédex count\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::DexNever,
        file: "src/trainer_card.c",
        find: "    u8 top;\n    if (FlagGet(FLAG_SYS_POKEDEX_GET))\n",
        replace: "    u8 top;\n    if (!FORGE_SIN_POKEDEX && FlagGet(FLAG_SYS_POKEDEX_GET))\n",
        old: &[],
        optional: false,
    },
    // In the engine nobody has a Pokédex without having seen a Pokémon. With one from the first step the list can
    // be empty, and its menu would go to the last of none: there it does what going back to the list does.
    Patch {
        needs: Needs::DexFromStart,
        file: "src/pokedex.c",
        find: "static void Task_HandlePokedexStartMenuInput(u8 taskId)\n{\n",
        replace: "static void Task_HandlePokedexStartMenuInput(u8 taskId)\n{   if (FORGE_POKEDEX_INICIO && sPokedexView->pokemonListCount == 0 && sPokedexView->menuCursorPos == 2 && JOY_NEW(A_BUTTON)) gMain.newKeys = START_BUTTON;\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Options,
        file: "src/new_game.c",
        find: "    gSaveBlock2Ptr->optionsTextSpeed = OPTIONS_TEXT_SPEED_MID;\n    gSaveBlock2Ptr->optionsWindowFrameType = 0;\n    gSaveBlock2Ptr->optionsSound = OPTIONS_SOUND_MONO;\n    gSaveBlock2Ptr->optionsBattleStyle = OPTIONS_BATTLE_STYLE_SHIFT;\n    gSaveBlock2Ptr->optionsBattleSceneOff = FALSE;\n",
        replace: "    gSaveBlock2Ptr->optionsTextSpeed = FORGE_OPCION_TEXTO;\n    gSaveBlock2Ptr->optionsWindowFrameType = FORGE_OPCION_MARCO;\n    gSaveBlock2Ptr->optionsSound = FORGE_OPCION_SONIDO;\n    gSaveBlock2Ptr->optionsBattleStyle = FORGE_OPCION_COMBATE;\n    gSaveBlock2Ptr->optionsBattleSceneOff = FORGE_OPCION_SIN_ANIMACIONES;\n",
        old: &[],
        optional: false,
    },
    // The engine only sets the options when there is no saved game: a new game over another one keeps those of the
    // player before. The project's go in there too, unless whoever plays has just been to the menu's own options.
    Patch {
        needs: Needs::Options,
        file: "src/main_menu.c",
        find: "static EWRAM_DATA u16 sCurrItemAndOptionMenuCheck = 0;\n",
        replace: "static EWRAM_DATA u16 sCurrItemAndOptionMenuCheck = 0;\n#if FORGE_OPCIONES\nstatic EWRAM_DATA bool8 sForgeOpcionesVistas = FALSE;\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Options,
        file: "src/main_menu.c",
        find: "            gMain.savedCallback = CB2_ReinitMainMenu;\n",
        replace: "#if FORGE_OPCIONES\n            sForgeOpcionesVistas = TRUE;\n#endif\n            gMain.savedCallback = CB2_ReinitMainMenu;\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Options,
        file: "src/main_menu.c",
        find: "        case ACTION_NEW_GAME:\n        default:\n",
        replace: "        case ACTION_NEW_GAME:\n        default:\n#if FORGE_OPCIONES\n            if (!sForgeOpcionesVistas)\n                FORGE_PONER_OPCIONES();\n#endif\n",
        old: &[],
        optional: false,
    },
    // «Probar aquí» starts with the engine's quick start, which has a player of its own and the options of
    // whatever game is saved: the project's take their place.
    Patch {
        needs: Needs::TestAsProject,
        file: "src/quickstart.c",
        find: "        ResetSpriteData();\n        FreeAllSpritePalettes();\n        ResetTasks();\n        SetMainCallback2(CB2_NewGame);\n",
        replace: "#if FORGE_PRUEBA && FORGE_SIN_PROFESOR\n        static const u8 sForgeNombre[] = FORGE_PROTA_NOMBRE;\n        gSaveBlock2Ptr->playerGender = FORGE_PROTA_CHICA ? FEMALE : MALE;\n        StringCopy_PlayerName(gSaveBlock2Ptr->playerName, FORGE_PROTA_CHICA ? sText_PlayerFemale : sText_PlayerMale);\n        if (sForgeNombre[0] != EOS)\n            StringCopy_PlayerName(gSaveBlock2Ptr->playerName, sForgeNombre);\n#if IS_FRLG\n        static const u8 sForgeRival[] = FORGE_RIVAL_NOMBRE;\n        if (sForgeRival[0] != EOS)\n            StringCopy_PlayerName(gSaveBlock1Ptr->rivalName, sForgeRival);\n#endif\n#endif\n#if FORGE_PRUEBA && FORGE_OPCIONES\n        FORGE_PONER_OPCIONES();\n#endif\n        ResetSpriteData();\n        FreeAllSpritePalettes();\n        ResetTasks();\n        SetMainCallback2(CB2_NewGame);\n",
        old: &[],
        optional: false,
    },
    // The scenes that start by themselves. The engine has two moments for a scene of a map to start: every frame
    // the player can move (its «frame scripts», which is how a scene starts on arriving) and every step (its
    // triggers). In both it now asks Forge too, after its own: `SCENES_FILE` answers from the list the scenes
    // are written with. One line for one line: both files write line numbers into the game further down.
    Patch {
        needs: Needs::Autos,
        file: "src/script.c",
        find: "    const u8 *ptr = MapHeaderCheckScriptTable(MAP_SCRIPT_ON_FRAME_TABLE);\n",
        replace: "    const u8 *ptr = FORGE_ESCENA_AL_LLEGAR(MapHeaderCheckScriptTable(MAP_SCRIPT_ON_FRAME_TABLE));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Autos,
        file: "src/field_control_avatar.c",
        find: "    const u8 *script = GetCoordEventScriptAtPosition(&gMapHeader, position->x - MAP_OFFSET, position->y - MAP_OFFSET, position->elevation);\n",
        replace: "    const u8 *script = FORGE_ESCENA_AL_PISAR(GetCoordEventScriptAtPosition(&gMapHeader, position->x - MAP_OFFSET, position->y - MAP_OFFSET, position->elevation), position->x - MAP_OFFSET, position->y - MAP_OFFSET);\n",
        old: &[],
        optional: false,
    },
    // Whether a trainer is beaten. The engine finds the mark by the trainer's number, and the ones of the project past
    // its last mark have another (see `crate::trainers`): everywhere it is worked out, Forge is asked instead. One
    // line for one line, for the numbers further down.
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    return TRAINER_FLAGS_START + TRAINER_BATTLE_PARAM.opponentA;\n",
        replace: "    return FORGE_MARCA(TRAINER_BATTLE_PARAM.opponentA);\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    return TRAINER_FLAGS_START + TRAINER_BATTLE_PARAM.opponentB;\n",
        replace: "    return FORGE_MARCA(TRAINER_BATTLE_PARAM.opponentB);\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    return FlagGet(TRAINER_FLAGS_START + temp->params.opponentA);\n",
        replace: "    return FlagGet(FORGE_MARCA(temp->params.opponentA));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    return FlagGet(TRAINER_FLAGS_START + trainerId);\n",
        replace: "    return FlagGet(FORGE_MARCA(trainerId));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    FlagSet(TRAINER_FLAGS_START + trainerId);\n",
        replace: "    FlagSet(FORGE_MARCA(trainerId));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/battle_setup.c",
        find: "    FlagClear(TRAINER_FLAGS_START + trainerId);\n",
        replace: "    FlagClear(FORGE_MARCA(trainerId));\n",
        old: &[],
        optional: false,
    },
    // The engine's own menu for trying things turns the mark of any trainer on and off.
    Patch {
        needs: Needs::Beaten,
        file: "src/debug.c",
        find: "        FlagToggle(TRAINER_FLAGS_START + sDebugMenuListData->data[0]);\n",
        replace: "        FlagToggle(FORGE_MARCA(sDebugMenuListData->data[0]));\n",
        old: &[],
        optional: true,
    },
    Patch {
        needs: Needs::Beaten,
        file: "src/debug.c",
        find: "        sDebugMenuListData->data[4] = gPartnerTrainerId - MAX_TRAINERS_COUNT;\n",
        replace: "        sDebugMenuListData->data[4] = gPartnerTrainerId - TRAINER_PARTNER(0);\n",
        old: &[],
        optional: true,
    },
    // A table for the engine's own tests has a place for every trainer up to the last mark, and names the ones who
    // fight on the player's side, whose numbers go after the last trainer. Nothing in the game reads it, and an
    // engine that does not have it needs nothing.
    Patch {
        needs: Needs::Beaten,
        file: "src/trainer_slide.c",
        find: " sTestTrainerSlides[DIFFICULTY_COUNT][MAX_TRAINERS_COUNT_EMERALD + PARTNER_COUNT]",
        replace: " sTestTrainerSlides[DIFFICULTY_COUNT][TRAINER_PARTNER(PARTNER_COUNT)]",
        old: &[],
        optional: true,
    },
    // The song of the title screen, in both games. The game's is what silences the one of the opening; the short
    // ones (a medal, a level) play over whatever there is, so with one of the person's silence goes first. And
    // Emerald goes back to the opening when its own ends: with a short one there would be no time to press START.
    Patch {
        needs: Needs::TitleSong,
        file: "src/title_screen.c",
        find: "        m4aSongNumStart(MUS_TITLE);\n",
        replace: "        if (FORGE_MUSICA_PROPIA)\n            m4aSongNumStart(MUS_DUMMY);\n        m4aSongNumStart(FORGE_MUSICA_PORTADA);\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitleSong,
        file: "src/title_screen.c",
        find: "        if ((gMPlayInfo_BGM.status & 0xFFFF) == 0)\n",
        replace: "        if (!FORGE_MUSICA_PROPIA && (gMPlayInfo_BGM.status & 0xFFFF) == 0)\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitleSong,
        file: "src/title_screen_frlg.c",
        find: "            m4aSongNumStart(MUS_TITLE);\n",
        replace: "            if (FORGE_MUSICA_PROPIA)\n                m4aSongNumStart(MUS_DUMMY);\n            m4aSongNumStart(FORGE_MUSICA_PORTADA);\n",
        old: &[],
        optional: true,
    },
    // «Probar aquí» from another moment of the game: the last thing a new game does, with everything else in place.
    Patch {
        needs: Needs::Situation,
        file: "src/new_game.c",
        find: "    ClearFollowerNPCData();\n",
        replace: "    ClearFollowerNPCData();\n#if FORGE_SITUACION\n    ForgeSituacion();\n#endif\n",
        old: &[],
        optional: false,
    },
    // The marks of Emerald's drawing glow in colours written in the code.
    Patch {
        needs: Needs::TitleGlow,
        file: "src/title_screen.c",
        find: "        u16 color = RGB(r, g, b);\n",
        replace: "        u16 color = FORGE_BRILLO(r, g, b);\n",
        old: &[],
        optional: false,
    },
    // A picture of the person's behind Emerald's logo. Its 600 tiles of 256 colours take the place in the memory of
    // the game's two drawings and go through it, so the logo's map moves out of the way.
    Patch {
        needs: Needs::TitlePicture,
        file: "src/title_screen.c",
        find: "        DecompressDataWithHeaderVram(gTitleScreenPokemonLogoTilemap, (void *)(BG_SCREEN_ADDR(9)));\n",
        replace: "        DecompressDataWithHeaderVram(gTitleScreenPokemonLogoTilemap, (void *)(BG_SCREEN_ADDR(FORGE_FONDO_PROPIO ? 30 : 9)));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePicture,
        file: "src/title_screen.c",
        find: "        // bg3\n        DecompressDataWithHeaderVram(sTitleScreenRayquazaGfx, (void *)(BG_CHAR_ADDR(2)));\n        DecompressDataWithHeaderVram(sTitleScreenRayquazaTilemap, (void *)(BG_SCREEN_ADDR(26)));\n        // bg1\n        DecompressDataWithHeaderVram(sTitleScreenCloudsGfx, (void *)(BG_CHAR_ADDR(3)));\n        DecompressDataWithHeaderVram(gTitleScreenCloudsTilemap, (void *)(BG_SCREEN_ADDR(27)));\n",
        replace: "#if FORGE_FONDO_PROPIO\n        ForgeFondoDePortada();\n#else\n        // bg3\n        DecompressDataWithHeaderVram(sTitleScreenRayquazaGfx, (void *)(BG_CHAR_ADDR(2)));\n        DecompressDataWithHeaderVram(sTitleScreenRayquazaTilemap, (void *)(BG_SCREEN_ADDR(26)));\n        // bg1\n        DecompressDataWithHeaderVram(sTitleScreenCloudsGfx, (void *)(BG_CHAR_ADDR(3)));\n        DecompressDataWithHeaderVram(gTitleScreenCloudsTilemap, (void *)(BG_SCREEN_ADDR(27)));\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePicture,
        file: "src/title_screen.c",
        find: "        SetGpuReg(REG_OFFSET_BG0CNT, BGCNT_PRIORITY(3) | BGCNT_CHARBASE(2) | BGCNT_SCREENBASE(26) | BGCNT_16COLOR | BGCNT_TXT256x256);\n",
        replace: "        SetGpuReg(REG_OFFSET_BG0CNT, FORGE_FONDO_PROPIO ? (BGCNT_PRIORITY(3) | BGCNT_CHARBASE(1) | BGCNT_SCREENBASE(28) | BGCNT_256COLOR | BGCNT_TXT256x256) : (BGCNT_PRIORITY(3) | BGCNT_CHARBASE(2) | BGCNT_SCREENBASE(26) | BGCNT_16COLOR | BGCNT_TXT256x256));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePicture,
        file: "src/title_screen.c",
        find: "BGCNT_PRIORITY(1) | BGCNT_CHARBASE(0) | BGCNT_SCREENBASE(9) | BGCNT_256COLOR | BGCNT_AFF256x256);\n",
        replace: "BGCNT_PRIORITY(1) | BGCNT_CHARBASE(0) | BGCNT_SCREENBASE(FORGE_FONDO_PROPIO ? 30 : 9) | BGCNT_256COLOR | BGCNT_AFF256x256);\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePicture,
        file: "src/title_screen.c",
        find: "                                    | DISPCNT_BG1_ON\n",
        replace: "                                    | (FORGE_FONDO_PROPIO ? 0 : DISPCNT_BG1_ON)\n",
        old: &[],
        optional: false,
    },
    // The same behind FireRed's. There the text has a background of its own over the picture, whose tiles go after
    // it; the one of the game's Pokémon is left empty, and no sparks rise.
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "        .charBaseIndex = 2,\n        .mapBaseIndex = 29,\n        .screenSize = 0,\n        .paletteMode = 0, // 4bpp\n        .priority = 2,\n        .baseTile = 0\n    }, {\n        .bg = 3,\n        .charBaseIndex = 3,\n        .mapBaseIndex = 28,\n        .screenSize = 0,\n        .paletteMode = 0, // 4bpp\n",
        replace: "        .charBaseIndex = FORGE_FONDO_PROPIO ? 3 : 2,\n        .mapBaseIndex = 29,\n        .screenSize = 0,\n        .paletteMode = 0, // 4bpp\n        .priority = 2,\n        .baseTile = FORGE_FONDO_PROPIO ? 178 : 0\n    }, {\n        .bg = 3,\n        .charBaseIndex = FORGE_FONDO_PROPIO ? 1 : 3,\n        .mapBaseIndex = 28,\n        .screenSize = 0,\n        .paletteMode = FORGE_FONDO_PROPIO, // 4bpp\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "        DecompressAndCopyTileDataToVram(1, gGraphics_TitleScreen_BoxArtMonTiles, 0, 0, 0);\n        DecompressAndCopyTileDataToVram(1, gGraphics_TitleScreen_BoxArtMonMap, 0, 0, 1);\n",
        replace: "#if !FORGE_FONDO_PROPIO\n        DecompressAndCopyTileDataToVram(1, gGraphics_TitleScreen_BoxArtMonTiles, 0, 0, 0);\n        DecompressAndCopyTileDataToVram(1, gGraphics_TitleScreen_BoxArtMonMap, 0, 0, 1);\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "        DecompressAndCopyTileDataToVram(3, sBorderBgTiles, 0, 0, 0);\n        DecompressAndCopyTileDataToVram(3, sBorderBgMap, 0, 0, 1);\n",
        replace: "#if FORGE_FONDO_PROPIO\n        ForgeFondoDePortada();\n#else\n        DecompressAndCopyTileDataToVram(3, sBorderBgTiles, 0, 0, 0);\n        DecompressAndCopyTileDataToVram(3, sBorderBgMap, 0, 0, 1);\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "        CreateTask(Task_FlameSpawner, 5);\n",
        replace: "        if (!FORGE_FONDO_PROPIO)\n            CreateTask(Task_FlameSpawner, 5);\n",
        old: &[],
        optional: false,
    },
    // The game takes four seconds to light its Pokémon up, all of them in black without it: what a button does,
    // which is to show everything at once, happens by itself. Nor does a Pokémon that is not there cry.
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "    if (JOY_NEW(A_BUTTON | B_BUTTON | START_BUTTON)\n",
        replace: "    if ((FORGE_FONDO_PROPIO || JOY_NEW(A_BUTTON | B_BUTTON | START_BUTTON))\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "            PlayCry_Normal(TITLE_SPECIES, 0);\n",
        replace: "            if (!FORGE_FONDO_PROPIO)\n                PlayCry_Normal(TITLE_SPECIES, 0);\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::TitlePictureFrlg,
        file: "src/title_screen_frlg.c",
        find: "            data[1] ^= 1;\n",
        replace: "            data[1] ^= 1;\n            FORGE_PARPADEO(data[1]);\n",
        old: &[],
        optional: false,
    },
    // The rules of the game. Every trainer of the maps thinks what its own entry says, or what the person chose for
    // all; the ones of the Battle Frontier and the wild Pokémon are asked for above and stay as they are.
    Patch {
        needs: Needs::RivalWits,
        file: "src/battle_ai_main.c",
        find: "            flags = GetTrainerAIFlagsFromId(trainerId);\n",
        replace: "            flags = FORGE_CONTRARIOS_PIENSAN(GetTrainerAIFlagsFromId(trainerId));\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::RivalItems,
        file: "src/battle_ai_main.c",
        find: "            if (items[itemIndex] != ITEM_NONE)\n",
        replace: "            if (FORGE_CONTRARIOS_OBJETOS && items[itemIndex] != ITEM_NONE)\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::RivalLevel,
        file: "src/trainer_util.c",
        find: "    CreateMon(mon, trainerMon->species, trainerMon->lvl, personality, trainer->otID);\n",
        replace: "    CreateMon(mon, trainerMon->species, FORGE_CONTRARIOS_NIVEL(trainerMon->lvl), personality, trainer->otID);\n",
        old: &[],
        optional: false,
    },
    // The engine's list goes by each badge, in Emerald's order. The person's goes by how many there are: the story
    // of a project may give them in another.
    Patch {
        needs: Needs::Cap,
        file: "src/caps.c",
        find: "u32 GetCurrentLevelCap(void)\n{\n",
        replace: "u32 GetCurrentLevelCap(void)\n{\n#if FORGE_TOPE\n    static const u8 sForgeTopes[] = FORGE_TOPE_NIVELES;\n    u32 medallas = 0;\n\n    if (FlagGet(FLAG_SYS_GAME_CLEAR))\n        return MAX_LEVEL;\n    for (u32 medalla = 0; medalla < NUM_BADGES; medalla++)\n    {\n        if (FlagGet(FLAG_BADGE01_GET + medalla))\n            medallas++;\n    }\n    return sForgeTopes[medallas];\n#endif\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::ShareTeam,
        file: "src/battle_util.c",
        find: "    if (I_EXP_SHARE_FLAG <= TEMP_FLAGS_END)\n        return FALSE;\n",
        replace: "    if (FORGE_EXP_EQUIPO || I_EXP_SHARE_FLAG <= TEMP_FLAGS_END)\n        return FORGE_EXP_EQUIPO;\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::NoBag,
        file: "src/battle_util.c",
        find: "    switch (VarGet(B_VAR_NO_BAG_USE))\n",
        replace: "    switch (FORGE_MOCHILA(VarGet(B_VAR_NO_BAG_USE)))\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::Shiny,
        file: "src/pokemon.c",
        find: "    u32 totalRerolls = 0;\n",
        replace: "    u32 totalRerolls = FORGE_VARIOCOLOR_INTENTOS;\n",
        old: &[],
        optional: false,
    },
    // The hidden moves: what the maps ask before cutting a tree or climbing a waterfall, the water one can surf
    // on, and the two that are only in the team's menu.
    Patch {
        needs: Needs::FreeHms,
        file: "src/scrcmd.c",
        find: " && MonKnowsMove(&gParties[B_TRAINER_PLAYER][i], move) == TRUE)\n",
        replace: " && FORGE_SABE_MO(&gParties[B_TRAINER_PLAYER][i], move) == TRUE)\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::FreeHms,
        file: "src/field_player_avatar.c",
        find: "            if (MonKnowsMove(&gParties[B_TRAINER_PLAYER][i], MOVE_SURF))\n",
        replace: "            if (FORGE_SABE_MO(&gParties[B_TRAINER_PLAYER][i], MOVE_SURF))\n",
        old: &[],
        optional: false,
    },
    Patch {
        needs: Needs::FreeHms,
        file: "src/party_menu.c",
        find: "    if (!InBattlePike())\n    {\n        if (GetMonData(&mons[1], MON_DATA_SPECIES) != SPECIES_NONE)\n            AppendToList(",
        replace: "    FORGE_ANADE_MO(&mons[slotId], sPartyMenuInternal->actions, &sPartyMenuInternal->numActions, MENU_FIELD_MOVES); if (!InBattlePike())\n    {\n        if (GetMonData(&mons[1], MON_DATA_SPECIES) != SPECIES_NONE)\n            AppendToList(",
        old: &[],
        optional: false,
    },
    // Somebody of the game who is taken away keeps their place in the map, because the game's scripts call people by
    // their number in it, with the last of the marks the engine sets aside for itself, that it never uses. For
    // whoever asks it is always up…
    Patch {
        needs: Needs::PeopleGone,
        file: "src/event_data.c",
        find: "bool8 FlagGet(u16 id)\n{\n    u8 *ptr = GetFlagPointer(id);\n",
        replace: "bool8 FlagGet(u16 id)\n{\n    u8 *ptr = GetFlagPointer(id); if (FORGE_GENTE_QUITADA && id == SPECIAL_FLAGS_END) return TRUE;\n",
        old: &[],
        optional: false,
    },
    // …and a script that brings somebody in, without looking at any mark, finds nobody.
    Patch {
        needs: Needs::PeopleGone,
        file: "src/event_object_movement.c",
        find: "    if (!objectEventTemplate)\n        return OBJECT_EVENTS_COUNT;\n",
        replace: "    if (!objectEventTemplate || (FORGE_GENTE_QUITADA && objectEventTemplate->flagId == SPECIAL_FLAGS_END))\n        return OBJECT_EVENTS_COUNT;\n",
        old: &[],
        optional: false,
    },
    // …and so does the map beside, that shows some of them over the border by copying them without looking either.
    Patch {
        needs: Needs::PeopleGone,
        file: "src/event_object_movement.c",
        find: "        template = &(mapHeader->events->objectEvents[localId - 1]);\n",
        replace: "        template = &(mapHeader->events->objectEvents[localId - 1]); if (FORGE_GENTE_QUITADA && template->flagId == SPECIAL_FLAGS_END) return OBJECT_EVENTS_COUNT;\n",
        old: &[],
        optional: false,
    },
    // The game draws two rows more than the ones that are seen, with the graphics of the map one is on, and never again.
    // On the other map they came into sight with the graphics of the one before: with this, all is drawn when one enters.
    Patch {
        needs: Needs::Seams,
        file: "src/field_camera.c",
        find: "static void RedrawMapSlicesForCameraUpdate(struct FieldCameraOffset *cameraOffset, int x, int y)\n{\n    const struct MapLayout *mapLayout = gMapHeader.mapLayout;\n\n    if (x > 0)\n",
        replace: "static void RedrawMapSlicesForCameraUpdate(struct FieldCameraOffset *cameraOffset, int x, int y)\n{\n    const struct MapLayout *mapLayout = gMapHeader.mapLayout;\n    if (FORGE_JUNTAS && gCamera.active) { DrawWholeMapView(); return; }\n    if (x > 0)\n",
        old: &[],
        optional: true,
    },
    // A saved game keeps the squares around the player and puts them over the map. After changing the map they are the
    // ones of before, and with the person's graphics any others. In the part of what is saved that the game does not
    // use goes which map it was: on another one, the saved squares are left. Beside it goes the number of the drawing
    // that is the map's own, that is never 0: they are counted from 1.
    Patch {
        needs: Needs::SavedView,
        file: "src/fieldmap.c",
        find: "void SaveMapView(void)\n{\n    s32 i, j;\n    s32 x, y;\n    u16 *mapView;\n    s32 width;\n    mapView = gSaveBlock1Ptr->mapView;\n    width = gBackupMapLayout.width;\n    x = gSaveBlock1Ptr->pos.x;\n    y = gSaveBlock1Ptr->pos.y;\n    for (i = y; i < y + MAP_OFFSET_H; i++)\n    {\n        for (j = x; j < x + MAP_OFFSET_W; j++)\n            *mapView++ = sBackupMapData[width * i + j];\n    }\n}\n",
        replace: "static u16 ForgeThisMap(void) { const struct MapLayout *l = gMapHeader.mapLayout; u32 i; u32 all = gMapHeader.mapLayoutId; for (i = 0; i < (u32)(l->width * l->height); i++) all = (all ^ l->map[i]) * 16777619; return (all ^ (all >> 16)) | 1; } void SaveMapView(void)\n{\n    s32 i, j;\n    s32 x, y;\n    u16 *mapView;\n    s32 width;\n    mapView = gSaveBlock1Ptr->mapView;\n    width = gBackupMapLayout.width;\n    x = gSaveBlock1Ptr->pos.x;\n    y = gSaveBlock1Ptr->pos.y;\n    for (i = y; i < y + MAP_OFFSET_H; i++)\n    {\n        for (j = x; j < x + MAP_OFFSET_W; j++)\n            *mapView++ = sBackupMapData[width * i + j];\n    } if (FORGE_MAPAS) { gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - 1] = ForgeThisMap(); gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - 2] = gMapHeader.mapLayoutId; }\n}\n",
        old: &["static u16 ForgeThisMap(void) { const struct MapLayout *l = gMapHeader.mapLayout; u32 i; u32 all = gMapHeader.mapLayoutId; for (i = 0; i < (u32)(l->width * l->height); i++) all = (all ^ l->map[i]) * 16777619; return (all ^ (all >> 16)) | 1; } void SaveMapView(void)\n{\n    s32 i, j;\n    s32 x, y;\n    u16 *mapView;\n    s32 width;\n    mapView = gSaveBlock1Ptr->mapView;\n    width = gBackupMapLayout.width;\n    x = gSaveBlock1Ptr->pos.x;\n    y = gSaveBlock1Ptr->pos.y;\n    for (i = y; i < y + MAP_OFFSET_H; i++)\n    {\n        for (j = x; j < x + MAP_OFFSET_W; j++)\n            *mapView++ = sBackupMapData[width * i + j];\n    } if (FORGE_MAPAS) gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - 1] = ForgeThisMap();\n}\n"],
        optional: true,
    },
    Patch {
        needs: Needs::SavedView,
        file: "src/fieldmap.c",
        find: "    if (SavedMapViewIsEmpty())\n        return;\n",
        replace: "    if (SavedMapViewIsEmpty() || (FORGE_MAPAS && gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - 1] != ForgeThisMap()))\n        return;\n",
        old: &[],
        optional: true,
    },
    // The whole map is drawn from the number of the drawing in the saved game, and the map may have another one since: it
    // shared it and now has one of its own. If it was the map's own, and not one that a script of the game had put, it is
    // the one the map has now. A game saved before that was kept does not say it (0): then it is so only when the map has
    // now one that the game did not come with. The maps whose scripts put another share theirs with none, and keep it.
    Patch {
        needs: Needs::SavedView,
        file: "src/overworld.c",
        find: "    gMapHeader.mapLayout = GetMapLayout(gSaveBlock1Ptr->mapLayoutId);\n",
        replace: "    if (FORGE_MAPAS) { u32 own = gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - 2]; if (own != 0 ? own == gSaveBlock1Ptr->mapLayoutId : gMapHeader.mapLayoutId > FORGE_DIBUJOS_DEL_JUEGO || gSaveBlock1Ptr->mapLayoutId > FORGE_DIBUJOS_DEL_JUEGO) gSaveBlock1Ptr->mapLayoutId = gMapHeader.mapLayoutId; } gMapHeader.mapLayout = GetMapLayout(gSaveBlock1Ptr->mapLayoutId);\n",
        old: &[],
        optional: true,
    },
    // «What to do with this PKMN?» has the size of its box, and what they are called in the person's world may be longer:
    // the letters are then the widest ones of the game that fit.
    Patch {
        needs: Needs::Words,
        file: "src/party_menu.c",
        find: "        AddTextPrinterParameterized(*windowPtr, FONT_NORMAL, gStringVar4, 0, 1, 0, 0);\n",
        replace: "        AddTextPrinterParameterized(*windowPtr, FORGE_PALABRAS ? GetFontIdToFit(gStringVar4, FONT_NORMAL, 0, WindowWidthPx(*windowPtr)) : FONT_NORMAL, gStringVar4, 0, 1, 0, 0);\n",
        old: &[],
        optional: true,
    },
    // The engine always moves a Pokémon that comes out. One that is quiet only waits for its poses to be over: it is one
    // more in the list of movements, after the last one, and from behind the same for every nature.
    Patch {
        needs: Needs::Quiet,
        file: "src/pokemon_animation.c",
        find: "static void (*const sMonAnimFunctions[])(struct Sprite *sprite) =\n{\n",
        replace: "static void (*const sMonAnimFunctions[])(struct Sprite *sprite) =\n{ FORGE_QUIETO_DELANTE\n",
        old: &[],
        optional: true,
    },
    Patch {
        needs: Needs::Quiet,
        file: "src/pokemon_animation.c",
        find: "static const u8 sBackAnimationIds[] =\n{\n",
        replace: "static const u8 sBackAnimationIds[] =\n{ FORGE_QUIETO_DETRAS\n",
        old: &[],
        optional: true,
    },
    // The engine's own screen for looking at every Pokémon (SELECT in its data) says what the movement is called, and it
    // has a row for each.
    Patch {
        needs: Needs::Quiet,
        file: "src/pokemon_sprite_visualizer.c",
        find: "const u8 gBackAnimNames[][23 + 1] =\n{\n",
        replace: "const u8 gBackAnimNames[][23 + 1] =\n{ FORGE_QUIETO_DETRAS_NOMBRE\n",
        old: &[],
        optional: true,
    },
    Patch {
        needs: Needs::Quiet,
        file: "src/pokemon_sprite_visualizer.c",
        find: "const u8 gFrontAnimNames[][34] =\n{\n",
        replace: "const u8 gFrontAnimNames[][34] =\n{ FORGE_QUIETO_DELANTE_NOMBRE\n",
        old: &[],
        optional: true,
    },
];

/// What `SCENES_FILE` holds. Each part is compiled only when the header says a scene needs it.
///
/// The first part answers the engine's two questions (see the changes for `Needs::Autos`) from the list in the
/// scripts file: the scenes of the map the player is on, the ones that start on arriving first; one that has a
/// mark and already happened is left out, and the game's own scene always goes first.
///
/// The second part is the two orders a scene gives when the player says who they are. A Pokémon the player
/// already had stays theirs: the game tells whose a Pokémon is by the name written in it, and one of another
/// trainer does not always obey and cannot be given another name.
///
/// The third part says which mark remembers that a trainer is beaten, for the ones the engine keeps none for.
const SCENES_CODE: &str = r#"// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.
// Lo que las escenas hechas con Forge necesitan y el motor no hace por sí solo.
#include "global.h"
#include "forge.h"
#include "event_data.h"
#include "event_object_movement.h"
#include "field_player_avatar.h"
#include "naming_screen.h"
#include "new_game.h"
#include "overworld.h"
#include "pokemon.h"
#include "pokemon_storage_system.h"
#include "script.h"
#include "string_util.h"
#include "constants/flags.h"
#include "constants/opponents.h"

#if FORGE_ESCENAS_SOLAS
// Una escena que empieza sola, como está escrita en data/forge/escenas.inc.
struct ForgeSola
{
    u8 grupo;
    u8 numero;
    u16 marca;
    s16 x;
    s16 y;
    const u8 *guion;
};

// Cuántas empiezan al llegar y cuántas al pisar, y todas ellas en ese orden.
extern const u16 gForgeSolasNumero[2];
extern const struct ForgeSola gForgeSolas[];

// La escena que empieza ahora, o NULL. La del propio juego (`suya`) va siempre antes.
const u8 *ForgeEscenaSola(const u8 *suya, u32 alPisar, s32 x, s32 y)
{
    u32 i = alPisar ? gForgeSolasNumero[0] : 0;
    u32 fin = alPisar ? i + gForgeSolasNumero[1] : gForgeSolasNumero[0];

    if (suya != NULL)
        return suya;
    for (; i < fin; i++)
    {
        const struct ForgeSola *sola = &gForgeSolas[i];

        if (sola->grupo != (u8)gSaveBlock1Ptr->location.mapGroup || sola->numero != (u8)gSaveBlock1Ptr->location.mapNum)
            continue;
        // Al llegar solo pasa una vez: sin marca que lo recuerde no empezaría nunca de acabar.
        if (alPisar ? (sola->x != x || sola->y != y) : sola->marca == 0)
            continue;
        if (sola->marca != 0 && FlagGet(sola->marca))
            continue;
        return sola->guion;
    }
    return NULL;
}
#endif

#if FORGE_ESCENAS_PROTA
static EWRAM_DATA u8 sForgeNombreDeAntes[PLAYER_NAME_LENGTH + 1] = {0};

// Un Pokémon que ya era de quien juega lo sigue siendo: lleva su nombre de ahora y si es chico o chica.
static void ForgeSigueSiendoSuyo(struct BoxPokemon *mon)
{
    u8 dueno[PLAYER_NAME_LENGTH + 1];
    u8 genero = gSaveBlock2Ptr->playerGender;

    if (!GetBoxMonData(mon, MON_DATA_SANITY_HAS_SPECIES))
        return;
    if (GetBoxMonData(mon, MON_DATA_OT_ID) != GetTrainerId(gSaveBlock2Ptr->playerTrainerId))
        return;
    GetBoxMonData(mon, MON_DATA_OT_NAME, dueno);
    if (StringCompare(dueno, sForgeNombreDeAntes) != 0)
        return;
    SetBoxMonData(mon, MON_DATA_OT_NAME, gSaveBlock2Ptr->playerName);
    SetBoxMonData(mon, MON_DATA_OT_GENDER, &genero);
}

static void ForgeSusPokemon(void)
{
    u32 i, caja;

    for (i = 0; i < PARTY_SIZE; i++)
        ForgeSigueSiendoSuyo(&gPlayerParty[i].box);
    for (caja = 0; caja < TOTAL_BOXES_COUNT; caja++)
    {
        for (i = 0; i < IN_BOX_COUNT; i++)
            ForgeSigueSiendoSuyo(GetBoxedMonPtr(caja, i));
    }
    for (i = 0; i < DAYCARE_MON_COUNT; i++)
        ForgeSigueSiendoSuyo(&gSaveBlock1Ptr->daycare.mons[i].mon);
}

// Orden de una escena: quien juega es chico o chica según lo que acaba de contestar (la primera respuesta es
// chico), y se le ve así al momento.
void ForgeElegirAspecto(struct ScriptContext *ctx)
{
    struct ObjectEvent *yo = &gObjectEvents[gPlayerAvatar.objectEventId];

    gSaveBlock2Ptr->playerGender = gSpecialVar_Result == 1 ? FEMALE : MALE;
    gPlayerAvatar.gender = gSaveBlock2Ptr->playerGender;
    ObjectEventSetGraphicsId(yo, GetPlayerAvatarGraphicsIdByCurrentState());
    ObjectEventTurn(yo, yo->movementDirection);
    StringCopy_PlayerName(sForgeNombreDeAntes, gSaveBlock2Ptr->playerName);
    ForgeSusPokemon();
}

static void ForgeNombrePuesto(void)
{
    ForgeSusPokemon();
    CB2_ReturnToFieldContinueScriptPlayMapMusic();
}

// Orden de una escena: quien juega escribe su nombre en la pantalla del juego para eso. La escena sigue al volver.
void ForgePonerNombre(struct ScriptContext *ctx)
{
    StringCopy_PlayerName(sForgeNombreDeAntes, gSaveBlock2Ptr->playerName);
    DoNamingScreen(NAMING_SCREEN_PLAYER, gSaveBlock2Ptr->playerName, gSaveBlock2Ptr->playerGender, 0, 0, ForgeNombrePuesto);
}
#endif

#if FORGE_AQUI_VUELVES
// Orden de una escena: si quien juega se queda sin Pokémon, vuelve a la casilla donde está ahora. El motor no
// conoce ese sitio (los suyos están en una lista), así que no hay nadie que lo reciba: aparece allí, ya con sus
// Pokémon curados.
void ForgeAquiVuelves(struct ScriptContext *ctx)
{
    struct WarpData *vuelta = &gSaveBlock1Ptr->lastHealLocation;

    vuelta->mapGroup = gSaveBlock1Ptr->location.mapGroup;
    vuelta->mapNum = gSaveBlock1Ptr->location.mapNum;
    vuelta->warpId = WARP_ID_NONE;
    vuelta->x = gSaveBlock1Ptr->pos.x;
    vuelta->y = gSaveBlock1Ptr->pos.y;
}
#endif

#if FORGE_ENTRENADORES
// La marca de cada entrenador del proyecto para el que el juego no guarda ninguna, por el orden de sus números.
static const u16 sForgeMarcas[] = FORGE_MARCAS;

// La marca que recuerda que un entrenador ya ha perdido.
u16 ForgeMarcaDeEntrenador(u16 entrenador)
{
    if (entrenador >= MAX_TRAINERS_COUNT && entrenador - MAX_TRAINERS_COUNT < ARRAY_COUNT(sForgeMarcas))
        return sForgeMarcas[entrenador - MAX_TRAINERS_COUNT];
    return TRAINER_FLAGS_START + entrenador;
}
#endif
"#;

/// What `PICTURE_FILE` holds while there is a picture of the person's on the title screen.
///
/// The numbers of the tiles and of the memory are the ones of the changes for `Needs::TitlePicture` and
/// `Needs::TitlePictureFrlg`, and the ones the graphics are made with ([`crate::cover_picture`],
/// [`crate::cover_frlg`]).
const PICTURE_CODE: &str = r#"// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.
// La imagen que se ve detrás del logo en la pantalla de título.
#include "global.h"
#include "forge.h"

#if FORGE_FONDO_PROPIO
// Cuadros de 8×8 con 256 colores: uno vacío y después los 600 de la pantalla, de izquierda a derecha y de arriba
// abajo. Van sin comprimir: una foto apenas se deja.
static const u32 sForgeFondo[] = INCGFX_U32("graphics/forge/portada_fondo.png", ".8bpp");

void ForgeFondoDePortada(void)
{
    u16 *mapa = (u16 *)BG_SCREEN_ADDR(28);
    u32 x, y;

    CpuFastCopy(sForgeFondo, (void *)BG_CHAR_ADDR(1), sizeof(sForgeFondo));
    for (y = 0; y < DISPLAY_TILE_HEIGHT; y++)
    {
        for (x = 0; x < DISPLAY_TILE_WIDTH; x++)
            mapa[y * 32 + x] = 1 + y * DISPLAY_TILE_WIDTH + x;
    }
}

#if IS_FRLG
// Rojo Fuego hace parpadear la línea que dice cómo empezar pintándola del color de su franja negra. Sobre una imagen
// no hay franja: aquí se quita y se pone.
void ForgeParpadeo(u32 apagada)
{
    u16 *mapa = (u16 *)BG_SCREEN_ADDR(29) + 16 * 32 + 2;
    u32 i;

    for (i = 0; i < 22; i++)
        mapa[i] = (15 << 12) | (178 + (apagada ? 0 : 1 + i));
}
#endif
#endif
"#;

/// What is in one of Forge's own files when nothing needs it and it could not be taken away.
pub(crate) const NOT_NEEDED: &str =
    "// Generado por SeCaVa Forge. Ahora mismo tu juego no necesita nada de este archivo.\n";

/// The engine's files Forge may write a change in. A change that is no longer needed stays in its file,
/// switched off by the header.
pub fn patched_files() -> Vec<&'static str> {
    let mut files: Vec<&str> = PATCHES.iter().map(|p| p.file).collect();
    files.sort_unstable();
    files.dedup();
    files
}

fn path(host: &Host, root: &str, rel: &str) -> std::path::PathBuf {
    host.file(root, rel)
}

/// The file with the change in place, or `None` if the engine's text is not
/// there (another engine version). A change the build does not need is left
/// for the day it does.
fn patched(text: &str, p: &Patch, wanted: bool) -> Option<String> {
    let mut out = if text.contains(p.replace) {
        text.to_string()
    } else if let Some(old) = p.old.iter().find(|old| text.contains(**old)) {
        text.replacen(old, p.replace, 1)
    } else if !wanted {
        text.to_string()
    } else if text.contains(p.find) {
        text.replacen(p.find, p.replace, 1)
    } else {
        return None;
    };
    if out.contains(OLD_INCLUDE) {
        out = out.replacen(OLD_INCLUDE, INCLUDE, 1);
    }
    if out.contains(p.replace) && !out.contains(INCLUDE) {
        include_header(&mut out)?;
    }
    Some(out)
}

/// Gives a changed file the header with Forge's values without moving any of its lines. The engine writes file
/// and line numbers into the game where it reserves memory or reports an error (`AllocZeroed`, `errorf`), so one
/// line more above them would make a different game even with every change switched off.
fn include_header(text: &mut String) -> Option<()> {
    // The block of `#include` lines the file opens with (the first is always `global.h`).
    let mut end = text.find("#include")?;
    while text[end..].starts_with("#include") {
        end += text[end..].find('\n')? + 1;
    }
    let line = text[end..].find('\n')?;
    if text[end..end + line].trim().is_empty() {
        // The empty line that closes the block becomes the header's line.
        text.replace_range(end..=end + line, INCLUDE);
    } else {
        // No line to take: the header is one line more, and `#line` gives the lines below their numbers back.
        let number = text[..end].matches('\n').count() + 1;
        text.insert_str(end, &format!("{INCLUDE}#line {number}\n"));
    }
    Some(())
}

pub(crate) fn constant(s: &str, prefix: &str) -> bool {
    s.len() > prefix.len()
        && s.starts_with(prefix)
        && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The options of the project, put over the ones there are. The files that use it do not all bring in the sound
/// engine's header, which is full of short names of its own: the one order of it that is needed is said here.
const PUT_OPTIONS: &str = "void SetPokemonCryStereo(u32 val);
#define FORGE_PONER_OPCIONES() do { \\
    gSaveBlock2Ptr->optionsTextSpeed = FORGE_OPCION_TEXTO; \\
    gSaveBlock2Ptr->optionsWindowFrameType = FORGE_OPCION_MARCO; \\
    gSaveBlock2Ptr->optionsSound = FORGE_OPCION_SONIDO; \\
    gSaveBlock2Ptr->optionsBattleStyle = FORGE_OPCION_COMBATE; \\
    gSaveBlock2Ptr->optionsBattleSceneOff = FORGE_OPCION_SIN_ANIMACIONES; \\
    SetPokemonCryStereo(gSaveBlock2Ptr->optionsSound); \\
} while (0)
";

/// The values of this build. Every name is always there, so the engine's
/// changed files compile whatever the project uses.
pub fn header(h: &Hooks) -> String {
    let mut s = String::from("// Generado por SeCaVa Forge antes de cada compilación. No lo edites a mano.\n#ifndef GUARD_FORGE_H\n#define GUARD_FORGE_H\n\n");
    s.push_str(&format!("#define FORGE_PRUEBA {}\n", u8::from(h.test)));
    match &h.start {
        Some(st) => s.push_str(&format!(
            "#define FORGE_INICIO 1\n#define FORGE_INICIO_MAPA {}\n#define FORGE_INICIO_X {}\n#define FORGE_INICIO_Y {}\n",
            st.map, st.x, st.y
        )),
        None => s.push_str("#define FORGE_INICIO 0\n"),
    }
    s.push_str(&format!("#define FORGE_DINERO {}\n", h.money.unwrap_or(ORIGINAL_MONEY)));
    s.push_str(&format!("#define FORGE_ZAPATILLAS {}\n", u8::from(h.running_shoes)));
    match &h.first_mon {
        Some((species, level)) => s.push_str(&format!(
            "#define FORGE_POKEMON 1\n#define FORGE_POKEMON_ESPECIE {species}\n#define FORGE_POKEMON_NIVEL {level}\n"
        )),
        None => s.push_str("#define FORGE_POKEMON 0\n"),
    }
    match &h.hero {
        Some(hero) => {
            // Always a whole name long, so the game never reads past it.
            let letters = |name: &[u8]| {
                let whole = (0..=NAME_LENGTH).map(|i| name.get(i).copied().unwrap_or(EOS));
                whole.map(|b| format!("0x{b:02X}")).collect::<Vec<_>>().join(", ")
            };
            // The end of a name, for the files that have no other use for the game's letters.
            s.push_str("#include \"constants/characters.h\"\n");
            s.push_str(&format!(
                "#define FORGE_SIN_PROFESOR 1\n#define FORGE_PROTA_CHICA {}\n#define FORGE_PROTA_ESCRIBE {}\n#define FORGE_PROTA_NOMBRE {{{}}}\n",
                u8::from(hero.girl),
                u8::from(hero.name.is_empty()),
                letters(&hero.name)
            ));
            if let Some(rival) = &hero.rival {
                s.push_str(&format!(
                    "#define FORGE_RIVAL_ESCRIBE {}\n#define FORGE_RIVAL_NOMBRE {{{}}}\n",
                    u8::from(rival.is_empty()),
                    letters(rival)
                ));
            }
        }
        None => s.push_str("#define FORGE_SIN_PROFESOR 0\n"),
    }
    let title = &h.title;
    s.push_str(&format!(
        "#define FORGE_SIN_INTRO {}\n#define FORGE_MUSICA_PORTADA {}\n#define FORGE_MUSICA_PROPIA {}\n",
        u8::from(title.skip_intro || title.own_intro),
        title.music.as_deref().unwrap_or("MUS_TITLE"),
        u8::from(title.music.is_some())
    ));
    // What comes after the credits, when it is not the game's opening.
    s.push_str(if title.own_intro {
        "void ForgeIntro(void);\n#define FORGE_TRAS_LOS_CREDITOS ForgeIntro\n"
    } else {
        "#define FORGE_TRAS_LOS_CREDITOS CB2_InitTitleScreen\n"
    });
    match &title.glow {
        // The game's own goes from no red to all of it: that much is how far each colour is between its two ends.
        Some([dark, bright]) => {
            let channel = |c: usize| format!("{} + {} * (s32)(r) / 31", dark[c], bright[c] as i32 - dark[c] as i32);
            s.push_str(&format!(
                "#define FORGE_BRILLO(r, g, b) ((void)(g), (void)(b), RGB({}, {}, {}))\n",
                channel(0),
                channel(1),
                channel(2)
            ));
        }
        None => s.push_str("#define FORGE_BRILLO(r, g, b) RGB(r, g, b)\n"),
    }
    s.push_str(&format!("#define FORGE_FONDO_PROPIO {}\n", u8::from(title.picture.is_some())));
    if title.picture.is_some() {
        s.push_str("void ForgeFondoDePortada(void);\n");
    }
    s.push_str(if title.picture == Some(Game::Firered) {
        "void ForgeParpadeo(u32 apagada);\n#define FORGE_PARPADEO(apagada) ForgeParpadeo(apagada)\n"
    } else {
        "#define FORGE_PARPADEO(apagada)\n"
    });
    let m = &h.menu;
    s.push_str(&format!(
        "#define FORGE_POKEDEX_INICIO {}\n#define FORGE_POKENAV_INICIO {}\n#define FORGE_SIN_POKEDEX {}\n#define FORGE_SIN_POKENAV {}\n",
        u8::from(m.pokedex_from_start),
        u8::from(m.pokenav_from_start),
        u8::from(m.no_pokedex),
        u8::from(m.no_pokenav)
    ));
    let o = m.options.clone().unwrap_or_default();
    s.push_str(&format!(
        "#define FORGE_OPCION_TEXTO {}\n#define FORGE_OPCION_MARCO {}\n#define FORGE_OPCION_SONIDO {}\n#define FORGE_OPCION_COMBATE {}\n#define FORGE_OPCION_SIN_ANIMACIONES {}\n",
        o.text_speed,
        o.frame,
        if o.stereo { "OPTIONS_SOUND_STEREO" } else { "OPTIONS_SOUND_MONO" },
        if o.battle_set { "OPTIONS_BATTLE_STYLE_SET" } else { "OPTIONS_BATTLE_STYLE_SHIFT" },
        if o.no_battle_scene { "TRUE" } else { "FALSE" }
    ));
    s.push_str(&format!("#define FORGE_OPCIONES {}\n", u8::from(m.options.is_some())));
    if m.options.is_some() {
        s.push_str(PUT_OPTIONS);
    }
    s.push_str(&format!(
        "#define FORGE_ESCENAS_SOLAS {}\n#define FORGE_ESCENAS_PROTA {}\n",
        u8::from(h.scenes.autos),
        u8::from(h.scenes.hero)
    ));
    // What the engine's two changed lines read: Forge's scene after the game's own, or the game's own alone.
    s.push_str(if h.scenes.autos {
        "const u8 *ForgeEscenaSola(const u8 *suya, u32 alPisar, s32 x, s32 y);\n#define FORGE_ESCENA_AL_LLEGAR(suya) ForgeEscenaSola(suya, FALSE, 0, 0)\n#define FORGE_ESCENA_AL_PISAR(suya, x, y) ForgeEscenaSola(suya, TRUE, x, y)\n"
    } else {
        "#define FORGE_ESCENA_AL_LLEGAR(suya) (suya)\n#define FORGE_ESCENA_AL_PISAR(suya, x, y) (suya)\n"
    });
    s.push_str(&format!("#define FORGE_AQUI_VUELVES {}\n", u8::from(h.scenes.home)));
    // Where the engine works out a trainer's mark: its own sum, or Forge's answer.
    let beaten = &h.scenes.beaten;
    s.push_str(&format!("#define FORGE_ENTRENADORES {}\n", beaten.len()));
    if beaten.is_empty() {
        s.push_str("#define FORGE_MARCA(entrenador) (TRAINER_FLAGS_START + (entrenador))\n");
    } else {
        let marks: Vec<String> =
            beaten.iter().map(|(trainer, flag)| format!("[{trainer} - MAX_TRAINERS_COUNT] = {flag}")).collect();
        s.push_str(&format!(
            "u16 ForgeMarcaDeEntrenador(u16 entrenador);\n#define FORGE_MARCA(entrenador) ForgeMarcaDeEntrenador(entrenador)\n#define FORGE_MARCAS {{ {} }}\n",
            marks.join(", ")
        ));
    }
    s.push_str(&h.rules.header());
    s.push_str(&format!("#define FORGE_GENTE_QUITADA {}\n", u8::from(h.people_gone)));
    s.push_str(&format!("#define FORGE_JUNTAS {}\n", u8::from(h.seams)));
    s.push_str(&format!(
        "#define FORGE_MAPAS {}\n#define FORGE_DIBUJOS_DEL_JUEGO {}\n",
        u8::from(h.maps.is_some()),
        h.maps.unwrap_or_default()
    ));
    s.push_str(&crate::pokemon::motion::header(h.quiet.as_deref()));
    s.push_str(&format!("#define FORGE_PALABRAS {}\n", u8::from(h.words)));
    s.push_str(if h.situation.is_some() {
        "#define FORGE_SITUACION 1\nvoid ForgeSituacion(void);\n"
    } else {
        "#define FORGE_SITUACION 0\n"
    });
    s.push_str("\n#endif\n");
    s
}

/// Whether the engine has where to put the changes for `needs`.
pub(crate) fn fits(host: &Host, root: &str, needs: &[Needs]) -> Result<bool> {
    let wanted: Vec<&Patch> = PATCHES.iter().filter(|p| needs.contains(&p.needs)).collect();
    let _kept = fs::warm(host, root, &wanted.iter().map(|p| p.file).collect::<Vec<_>>());
    Ok(wanted.iter().all(|p| {
        let text = fs::read_to_string(path(host, root, p.file)).ok();
        text.is_some_and(|text| patched(&text, p, true).is_some())
    }))
}

/// Refuses values that would not compile or that the game cannot hold.
pub fn check(h: &Hooks) -> Result<()> {
    if let Some(st) = &h.start {
        if !constant(&st.map, "MAP_") || !(0..=255).contains(&st.x) || !(0..=255).contains(&st.y) {
            return Err(ForgeError::new("start_bad", format!("{} {},{}", st.map, st.x, st.y)));
        }
    }
    if h.money.is_some_and(|m| m > MAX_MONEY) {
        return Err(ForgeError::new("new_game_bad", format!("money {}", h.money.unwrap_or_default())));
    }
    if let Some((species, level)) = &h.first_mon {
        if !constant(species, "SPECIES_") || !(1..=100).contains(level) {
            return Err(ForgeError::new("new_game_bad", format!("{species} {level}")));
        }
    }
    for name in h.hero.iter().flat_map(|hero| std::iter::once(&hero.name).chain(&hero.rival)) {
        if name.len() > NAME_LENGTH || name.iter().any(|&b| b >= crate::scene::FIRST_CONTROL) {
            return Err(ForgeError::new("new_game_bad", format!("name {name:02X?}")));
        }
    }
    for (trainer, flag) in &h.scenes.beaten {
        // The flags nothing uses are named after their number: `FLAG_UNUSED_0x020`.
        if !constant(trainer, "TRAINER_") || !constant(&flag.replacen("_0x", "_0X", 1), "FLAG_") {
            return Err(ForgeError::new("trainers_missing", format!("{trainer} {flag}")));
        }
    }
    if h.title.music.as_ref().is_some_and(|m| !constant(m, "MUS_")) {
        return Err(ForgeError::new("cover_music", h.title.music.clone().unwrap_or_default()));
    }
    h.situation.iter().try_for_each(|s| s.check())?;
    let m = &h.menu;
    if (m.pokedex_from_start && m.no_pokedex) || (m.pokenav_from_start && m.no_pokenav) {
        return Err(ForgeError::new("menus_bad", "from the start and never"));
    }
    if let Some(o) = &m.options {
        // The game keeps the frame in five bits.
        if !constant(&o.text_speed, "OPTIONS_TEXT_SPEED_") || o.frame > 31 {
            return Err(ForgeError::new("menus_bad", format!("{} {}", o.text_speed, o.frame)));
        }
    }
    Ok(())
}

/// Makes sure the engine has the changes this build needs and writes the header.
pub fn prepare(host: &Host, root: &str, h: &Hooks) -> Result<()> {
    fs::together(host, root, || {
        check(h)?;
        for p in PATCHES {
            let file = path(host, root, p.file);
            let wanted = h.wants(p.needs);
            let Ok(text) = fs::read_to_string(&file) else {
                if p.optional || !wanted {
                    continue;
                }
                return Err(ForgeError::new("engine_hook", p.file));
            };
            match patched(&text, p, wanted) {
                Some(new) if new != text => fs::write(&file, new)?,
                Some(_) => {}
                None if p.optional => {}
                None => return Err(ForgeError::new("engine_hook", p.file)),
            }
        }
        write_if_changed(&path(host, root, HEADER), &header(h))?;
        let situation = h.situation.as_ref().map(|s| s.code());
        for (rel, code, wanted) in [
            (SCENES_FILE, SCENES_CODE, h.scenes != Default::default()),
            (PICTURE_FILE, PICTURE_CODE, h.title.picture.is_some()),
            (RULES_FILE, crate::rules::CODE, h.rules.free_hms),
            (crate::moment::engine::FILE, situation.as_deref().unwrap_or_default(), situation.is_some()),
        ] {
            let file = path(host, root, rel);
            if wanted {
                write_if_changed(&file, code)?;
            } else if fs::exists(&file) {
                fs::retire(&file, NOT_NEEDED)?;
            }
        }
        // A file an older Forge changed and this one could not read just now still finds its values.
        let old = path(host, root, OLD_HEADER);
        if fs::exists(&old) {
            write_if_changed(&old, "// Sustituido por forge.h (SeCaVa Forge).\n#include \"forge.h\"\n")?;
        }
        Ok(())
    })
}

/// An unchanged file keeps its date, and `make` does not rebuild what uses it.
fn write_if_changed(file: &std::path::Path, contents: &str) -> Result<()> {
    if fs::read_to_string(file).ok().as_deref() != Some(contents) {
        fs::write(file, contents)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whether a line of the engine is one Forge changes when there are trainers past the last mark, for the test
    /// that looks for them all.
    pub(crate) fn for_trainers(file: &str, line: &str) -> bool {
        PATCHES.iter().any(|p| p.needs == Needs::Beaten && p.file == file && line.contains(p.find.trim_end()))
    }

    /// Forge's own file of the engine's code, for the tests of what is written for it to read.
    pub(crate) fn scenes_code() -> &'static str {
        SCENES_CODE
    }

    const NEW_GAME: &str = "#include \"global.h\"\n#include \"new_game.h\"\n\nstatic void SetDefaultOptions(void)\n{\n    gSaveBlock2Ptr->optionsTextSpeed = OPTIONS_TEXT_SPEED_MID;\n    gSaveBlock2Ptr->optionsWindowFrameType = 0;\n    gSaveBlock2Ptr->optionsSound = OPTIONS_SOUND_MONO;\n    gSaveBlock2Ptr->optionsBattleStyle = OPTIONS_BATTLE_STYLE_SHIFT;\n    gSaveBlock2Ptr->optionsBattleSceneOff = FALSE;\n    gSaveBlock2Ptr->regionMapZoom = FALSE;\n}\n\nstatic void WarpToTruck(void)\n{\n    WarpIntoMap();\n}\n\nvoid NewGameInitData(void)\n{\n    SetMoney(&gSaveBlock1Ptr->money, 3000);\n    UpdateDailySeed();\n    WarpToTruck();\n    ResetMiniGamesRecords();\n    ClearFollowerNPCData();\n}\n";

    /// Everything that can be changed in a title screen.
    fn whole_title(game: Game) -> Title {
        Title {
            skip_intro: false,
            own_intro: true,
            music: Some("MUS_SURF".into()),
            glow: (game == Game::Emerald).then_some([[12, 0, 5], [31, 12, 20]]),
            picture: Some(game),
        }
    }

    fn of(needs: Needs) -> Vec<&'static Patch> {
        PATCHES.iter().filter(|p| p.needs == needs && p.file == "src/new_game.c").collect()
    }

    #[test]
    fn patches_once_and_only_when_needed() {
        let start = of(Needs::Start)[0];
        assert_eq!(patched(NEW_GAME, start, false).unwrap(), NEW_GAME);
        let once = patched(NEW_GAME, start, true).unwrap();
        // The header takes the empty line that closes the includes: no line of the file moves.
        assert!(once.starts_with("#include \"global.h\"\n#include \"new_game.h\"\n#include \"forge.h\"\nstatic void"));
        assert!(once.contains("#if FORGE_INICIO\n    SetWarpDestination"));
        assert_eq!(patched(&once, start, true).unwrap(), once);
        assert_eq!(patched(&once, start, false).unwrap(), once);
        assert!(patched("#include \"a.h\"\nnothing", start, true).is_none());
        assert!(patched("#include \"a.h\"\nnothing", start, false).is_some());
    }

    #[test]
    fn every_change_fits_in_the_same_file() {
        let mut text = NEW_GAME.to_string();
        for p in PATCHES.iter().filter(|p| p.file == "src/new_game.c") {
            text = patched(&text, p, true).unwrap();
        }
        assert_eq!(text.matches("#include \"forge.h\"").count(), 1);
        assert!(text.contains("#include \"new_game.h\"\n#include \"script_pokemon_util.h\"\n"));
        assert!(text.contains("SetMoney(&gSaveBlock1Ptr->money, FORGE_DINERO);"));
        let shoes = text.find("FlagSet(FLAG_SYS_B_DASH)").unwrap();
        let mon = text.find("ScriptGiveMon(").unwrap();
        let after = text.find("    ResetMiniGamesRecords();").unwrap();
        assert!(text.find("    WarpToTruck();").unwrap() < shoes && shoes < mon && mon < after);
        // The Pokédex and the PokéNav go before the truck, each change whole.
        let dex = text.find("FlagSet(FLAG_SYS_POKEDEX_GET)").unwrap();
        assert!(text.find("    UpdateDailySeed();").unwrap() < dex && dex < text.find("    WarpToTruck();").unwrap());
        assert!(text.contains("#endif\n    WarpToTruck();\n#if FORGE_ZAPATILLAS\n"));
        assert!(text.contains("optionsTextSpeed = FORGE_OPCION_TEXTO;") && !text.contains("OPTIONS_TEXT_SPEED_MID"));
        assert!(text.contains("    gSaveBlock2Ptr->regionMapZoom = FALSE;\n"));
        // A second pass changes nothing.
        let mut again = text.clone();
        for p in PATCHES.iter().filter(|p| p.file == "src/new_game.c") {
            again = patched(&again, p, true).unwrap();
        }
        assert_eq!(again, text);
    }

    #[test]
    fn upgrades_what_an_older_forge_wrote() {
        let start = of(Needs::Start)[0];
        let old = NEW_GAME
            .replace("#include \"global.h\"\n", "#include \"global.h\"\n#include \"forge_prueba.h\"\n")
            .replace(start.find, start.old[0]);
        // Even in a build that does not start anywhere special: the old header is gone.
        let new = patched(&old, start, false).unwrap();
        assert!(!new.contains("FORGE_PRUEBA") && !new.contains("forge_prueba.h"));
        // Its header stays where that Forge put it, on a line of its own after the first one.
        let there = NEW_GAME.replacen("#include \"global.h\"\n", &format!("#include \"global.h\"\n{INCLUDE}"), 1);
        assert_eq!(new, there.replacen(start.find, start.replace, 1));
        // A file whose change is the same as before only gets the new header.
        let title = PATCHES.iter().find(|p| p.file == "src/title_screen.c").unwrap();
        let old_title = format!("#include \"global.h\"\n{OLD_INCLUDE}\nif ({})\n", title.replace);
        let new_title = patched(&old_title, title, false).unwrap();
        assert_eq!(new_title, format!("#include \"global.h\"\n{INCLUDE}\nif ({})\n", title.replace));
    }

    #[test]
    fn a_saved_game_goes_on_in_the_drawing_the_map_has_now() {
        let of: Vec<&Patch> = PATCHES.iter().filter(|p| p.needs == Needs::SavedView).collect();
        let [save, paste, draw] = of[..] else { panic!("{}", of.len()) };
        // What is kept with the game and what is asked of it are the same two places, the last ones, that the engine
        // leaves empty; and all of it is only there when it is wanted.
        let slot = |n: usize| format!("gSaveBlock1Ptr->mapView[ARRAY_COUNT(gSaveBlock1Ptr->mapView) - {n}]");
        assert!(save.replace.contains(&format!(
            "if (FORGE_MAPAS) {{ {} = ForgeThisMap(); {} = gMapHeader.mapLayoutId; }}\n}}\n",
            slot(1),
            slot(2)
        )));
        assert!(paste.replace.contains(&format!("(FORGE_MAPAS && {} != ForgeThisMap())", slot(1))));
        assert!(draw.replace.starts_with(&format!("    if (FORGE_MAPAS) {{ u32 own = {}; if (", slot(2))));
        assert!(draw.replace.ends_with(&format!("}} {}", draw.find.trim_start())));
        // What the engine does stays as it was, and so do the lines.
        for p in &of {
            assert_eq!(p.find.lines().count(), p.replace.lines().count(), "{}", p.find);
            assert_eq!(p.replace.matches("FORGE_MAPAS").count(), 1, "{}", p.find);
        }
        // A project that already had the change gets the number of the drawing too, whatever is asked of this game.
        let had = format!("#include \"global.h\"\n{INCLUDE}\n{}", save.old[0]);
        for wanted in [true, false] {
            assert_eq!(patched(&had, save, wanted).unwrap(), had.replace(save.old[0], save.replace));
        }
    }

    #[test]
    fn header_modes() {
        let plain = header(&Hooks::default());
        for line in [
            "FORGE_PRUEBA 0",
            "FORGE_INICIO 0",
            "FORGE_DINERO 3000",
            "FORGE_ZAPATILLAS 0",
            "FORGE_POKEMON 0",
            "FORGE_SIN_PROFESOR 0",
            "FORGE_SIN_INTRO 0",
            "FORGE_TRAS_LOS_CREDITOS CB2_InitTitleScreen",
            "FORGE_MUSICA_PORTADA MUS_TITLE",
            "FORGE_MUSICA_PROPIA 0",
            "FORGE_BRILLO(r, g, b) RGB(r, g, b)",
            "FORGE_FONDO_PROPIO 0",
            "FORGE_PARPADEO(apagada)",
            "FORGE_POKEDEX_INICIO 0",
            "FORGE_POKENAV_INICIO 0",
            "FORGE_SIN_POKEDEX 0",
            "FORGE_SIN_POKENAV 0",
            "FORGE_OPCION_TEXTO OPTIONS_TEXT_SPEED_MID",
            "FORGE_OPCION_MARCO 0",
            "FORGE_OPCION_SONIDO OPTIONS_SOUND_MONO",
            "FORGE_OPCION_COMBATE OPTIONS_BATTLE_STYLE_SHIFT",
            "FORGE_OPCION_SIN_ANIMACIONES FALSE",
            "FORGE_OPCIONES 0",
            "FORGE_ESCENAS_SOLAS 0",
            "FORGE_ESCENAS_PROTA 0",
            "FORGE_AQUI_VUELVES 0",
            "FORGE_SITUACION 0",
            // A trainer's mark is the engine's own sum.
            "FORGE_ENTRENADORES 0",
            "FORGE_MARCA(entrenador) (TRAINER_FLAGS_START + (entrenador))",
            // The engine's two lines read the game's own scene and nothing else.
            "FORGE_ESCENA_AL_LLEGAR(suya) (suya)",
            "FORGE_ESCENA_AL_PISAR(suya, x, y) (suya)",
            // And so do the ones of the rules (the rest of them, in their own tests).
            "FORGE_TOPE 0",
            "FORGE_CONTRARIOS_PIENSAN(suyas) (suyas)",
        ] {
            assert!(plain.contains(&format!("#define {line}\n")), "{line}");
        }
        assert!(!plain.contains("ForgeEscenaSola") && !plain.contains("FORGE_PONER_OPCIONES"));
        let full = header(&Hooks {
            test: true,
            start: Some(Spot { map: "MAP_ROUTE101".into(), x: 3, y: 140 }),
            money: Some(0),
            running_shoes: true,
            first_mon: Some(("SPECIES_TORCHIC".into(), 5)),
            hero: Some(Hero { girl: true, name: vec![0xBB, 0xC8, 0xBB], rival: None }),
            title: whole_title(Game::Emerald),
            menu: Menu {
                pokedex_from_start: true,
                no_pokenav: true,
                options: Some(StartOptions {
                    text_speed: "OPTIONS_TEXT_SPEED_FAST".into(),
                    frame: 4,
                    stereo: true,
                    battle_set: true,
                    no_battle_scene: true,
                }),
                ..Default::default()
            },
            scenes: crate::scene::Asks {
                autos: true,
                hero: true,
                home: true,
                beaten: vec![
                    ("TRAINER_FORGE_TOWN_ANA".into(), "FLAG_UNUSED_0x020".into()),
                    ("TRAINER_FORGE_TOWN_LEO".into(), "FLAG_UNUSED_0x021".into()),
                ],
            },
            rules: crate::rules::tests::EVERY,
            people_gone: true,
            seams: true,
            maps: Some(785),
            quiet: Some("BACK_ANIM_SHAKE_GLOW_BLUE".into()),
            words: true,
            situation: Some(Default::default()),
        });
        // Nobody is taken away unless somebody is.
        assert!(plain.contains("#define FORGE_GENTE_QUITADA 0\n") && full.contains("#define FORGE_GENTE_QUITADA 1\n"));
        assert!(plain.contains("#define FORGE_JUNTAS 0\n") && full.contains("#define FORGE_JUNTAS 1\n"));
        assert!(plain.contains("#define FORGE_MAPAS 0\n") && full.contains("#define FORGE_MAPAS 1\n"));
        assert!(full.contains("#define FORGE_DIBUJOS_DEL_JUEGO 785\n"));
        assert!(plain.contains("#define FORGE_PALABRAS 0\n") && full.contains("#define FORGE_PALABRAS 1\n"));
        for line in [
            "FORGE_SITUACION 1\nvoid ForgeSituacion(void);",
            "FORGE_ENTRENADORES 2",
            "FORGE_MARCA(entrenador) ForgeMarcaDeEntrenador(entrenador)",
            "FORGE_MARCAS { [TRAINER_FORGE_TOWN_ANA - MAX_TRAINERS_COUNT] = FLAG_UNUSED_0x020, [TRAINER_FORGE_TOWN_LEO - MAX_TRAINERS_COUNT] = FLAG_UNUSED_0x021 }",
            "FORGE_ESCENAS_SOLAS 1",
            "FORGE_ESCENAS_PROTA 1",
            "FORGE_AQUI_VUELVES 1",
            "FORGE_ESCENA_AL_LLEGAR(suya) ForgeEscenaSola(suya, FALSE, 0, 0)",
            "FORGE_ESCENA_AL_PISAR(suya, x, y) ForgeEscenaSola(suya, TRUE, x, y)",
            "FORGE_POKEDEX_INICIO 1",
            "FORGE_POKENAV_INICIO 0",
            "FORGE_SIN_POKEDEX 0",
            "FORGE_SIN_POKENAV 1",
            "FORGE_OPCION_TEXTO OPTIONS_TEXT_SPEED_FAST",
            "FORGE_OPCION_MARCO 4",
            "FORGE_OPCION_SONIDO OPTIONS_SOUND_STEREO",
            "FORGE_OPCION_COMBATE OPTIONS_BATTLE_STYLE_SET",
            "FORGE_OPCION_SIN_ANIMACIONES TRUE",
            "FORGE_OPCIONES 1",
            "FORGE_SIN_INTRO 1",
            "FORGE_TRAS_LOS_CREDITOS ForgeIntro",
            "FORGE_MUSICA_PORTADA MUS_SURF",
            "FORGE_MUSICA_PROPIA 1",
            "FORGE_BRILLO(r, g, b) ((void)(g), (void)(b), RGB(12 + 19 * (s32)(r) / 31, 0 + 12 * (s32)(r) / 31, 5 + 15 * (s32)(r) / 31))",
            "FORGE_FONDO_PROPIO 1",
            "FORGE_PARPADEO(apagada)",
            "FORGE_SIN_PROFESOR 1",
            "FORGE_PROTA_CHICA 1",
            "FORGE_PROTA_ESCRIBE 0",
            "FORGE_PROTA_NOMBRE {0xBB, 0xC8, 0xBB, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}",
            "FORGE_PRUEBA 1",
            "FORGE_INICIO 1",
            "FORGE_INICIO_MAPA MAP_ROUTE101",
            "FORGE_INICIO_Y 140",
            "FORGE_DINERO 0",
            "FORGE_ZAPATILLAS 1",
            "FORGE_POKEMON_ESPECIE SPECIES_TORCHIC",
            "FORGE_POKEMON_NIVEL 5",
        ] {
            assert!(full.contains(&format!("#define {line}\n")), "{line}");
        }
        // One option of the project's for each one the header gives, on lines the compiler joins.
        let put = &full[full.find("#define FORGE_PONER_OPCIONES() do { \\\n").unwrap()..];
        let put = &put[..put.find("} while (0)\n").unwrap()];
        assert_eq!((put.matches(" = FORGE_OPCION_").count(), put.matches("\\\n").count()), (5, put.lines().count()));
        // The changed files of the engine learn of Forge's answer before they use it, and it is the one
        // `SCENES_FILE` gives.
        let asked = "const u8 *ForgeEscenaSola(const u8 *suya, u32 alPisar, s32 x, s32 y)";
        assert!(full.find(&format!("{asked};\n")).unwrap() < full.find("#define FORGE_ESCENA_AL_LLEGAR").unwrap());
        assert!(SCENES_CODE.contains(&format!("{asked}\n{{")));
        // A name the player types: the game starts from one of its own.
        let typed =
            header(&Hooks { hero: Some(Hero { girl: false, name: vec![], rival: None }), ..Default::default() });
        for line in [
            "FORGE_PROTA_CHICA 0",
            "FORGE_PROTA_ESCRIBE 1",
            "FORGE_PROTA_NOMBRE {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}",
        ] {
            assert!(typed.contains(&format!("#define {line}\n")), "{line}");
        }
        // Only FireRed's professor asks for the rival's name: the person's, or one the player types.
        assert!(!full.contains("RIVAL") && !typed.contains("RIVAL"));
        let with_rival = |rival: Vec<u8>| {
            header(&Hooks { hero: Some(Hero { girl: false, name: vec![], rival: Some(rival) }), ..Default::default() })
        };
        assert!(with_rival(vec![0xBC, 0xD5]).contains(
            "#define FORGE_RIVAL_ESCRIBE 0\n#define FORGE_RIVAL_NOMBRE {0xBC, 0xD5, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}\n"
        ));
        assert!(with_rival(vec![]).contains("#define FORGE_RIVAL_ESCRIBE 1\n#define FORGE_RIVAL_NOMBRE {0xFF, 0xFF,"));
    }

    #[test]
    fn refuses_what_would_not_compile() {
        let bad_map = Hooks { start: Some(Spot { map: "MAP_X; evil()".into(), x: 0, y: 0 }), ..Default::default() };
        assert_eq!(check(&bad_map).unwrap_err().code, "start_bad");
        let far = Hooks { start: Some(Spot { map: "MAP_ROUTE101".into(), x: 256, y: 0 }), ..Default::default() };
        assert!(check(&far).is_err());
        let rich = Hooks { money: Some(1_000_000), ..Default::default() };
        assert_eq!(check(&rich).unwrap_err().code, "new_game_bad");
        let mon = Hooks { first_mon: Some(("TORCHIC".into(), 5)), ..Default::default() };
        assert!(check(&mon).is_err());
        let level = Hooks { first_mon: Some(("SPECIES_TORCHIC".into(), 0)), ..Default::default() };
        assert!(check(&level).is_err());
        let hero = |name: Vec<u8>| Hooks { hero: Some(Hero { girl: false, name, rival: None }), ..Default::default() };
        assert!(check(&hero(vec![0xBB; 7])).is_ok());
        assert_eq!(check(&hero(vec![0xBB; 8])).unwrap_err().code, "new_game_bad");
        assert!(check(&hero(vec![0xBB, 0xFF, 0xBB])).is_err());
        let rival = |rival: Vec<u8>| Hooks {
            hero: Some(Hero { girl: false, name: vec![0xBB], rival: Some(rival) }),
            ..Default::default()
        };
        assert!(check(&rival(vec![])).is_ok() && check(&rival(vec![0xBB; 7])).is_ok());
        assert_eq!(check(&rival(vec![0xBB; 8])).unwrap_err().code, "new_game_bad");
        let menu = |menu: Menu| Hooks { menu, ..Default::default() };
        let both = menu(Menu { pokedex_from_start: true, no_pokedex: true, ..Default::default() });
        assert_eq!(check(&both).unwrap_err().code, "menus_bad");
        let options = |text_speed: &str, frame| {
            menu(Menu {
                options: Some(StartOptions { text_speed: text_speed.into(), frame, ..Default::default() }),
                ..Default::default()
            })
        };
        assert!(check(&options("OPTIONS_TEXT_SPEED_FAST", 19)).is_ok());
        assert_eq!(check(&options("FAST; evil()", 0)).unwrap_err().code, "menus_bad");
        assert!(check(&options("OPTIONS_TEXT_SPEED_FAST", 32)).is_err());
    }

    #[test]
    fn the_header_moves_no_line() {
        let mut text = "// A file.\n#include \"global.h\"\n#include \"a.h\"\n\nint a;\n".to_string();
        include_header(&mut text).unwrap();
        assert_eq!(text, "// A file.\n#include \"global.h\"\n#include \"a.h\"\n#include \"forge.h\"\nint a;\n");
        // Without an empty line to take, the compiler is told the number of the next line.
        let mut text = "#include \"global.h\"\nint a;\nint b;\n".to_string();
        include_header(&mut text).unwrap();
        assert_eq!(text, "#include \"global.h\"\n#include \"forge.h\"\n#line 2\nint a;\nint b;\n");
        assert!(include_header(&mut "int a;\n".to_string()).is_none());
        assert!(include_header(&mut "#include \"global.h\"".to_string()).is_none());
    }

    /// The lines of an engine file that write their own number into the game, each with its number.
    fn numbered(text: &str) -> Vec<(usize, String)> {
        const NAMES: [&str; 6] = ["Alloc", "AllocUnchecked", "AllocZeroed", "AllocZeroedUnchecked", "errorf", "fatalf"];
        let writes = |word: &str| {
            NAMES.contains(&word)
                || word == "__LINE__"
                || word.ends_with("assertf")
                || word.starts_with("AGB_ASSERT")
                || word.starts_with("AGB_WARNING")
        };
        let words = |line: &str| line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(writes);
        text.lines().enumerate().filter(|(_, line)| words(line)).map(|(n, line)| (n, line.to_string())).collect()
    }

    /// With `FORGE_TEST_DECOMP`: every change finds its place in the real engine.
    #[test]
    fn real_engine_takes_every_change() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let dir = std::env::temp_dir().join(format!("forge-hooks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for p in PATCHES {
            let to = dir.join(p.file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(std::path::Path::new(&decomp).join(p.file), &to).unwrap();
        }
        std::fs::create_dir_all(dir.join("include")).unwrap();
        let root = dir.to_string_lossy().into_owned();
        let before = |rel: &str| std::fs::read_to_string(std::path::Path::new(&decomp).join(rel)).unwrap();
        let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();

        // Nothing chosen: the engine stays as it came.
        prepare(&Host::Native, &root, &Hooks::default()).unwrap();
        for p in PATCHES {
            assert_eq!(now(p.file), before(p.file), "{}", p.file);
        }
        assert!(now(HEADER).contains("#define FORGE_INICIO 0\n"));
        assert!(!dir.join(SCENES_FILE).exists() && !dir.join(PICTURE_FILE).exists());

        // Only the money: one line of one file.
        prepare(&Host::Native, &root, &Hooks { money: Some(500), ..Default::default() }).unwrap();
        assert_eq!(now("src/overworld.c"), before("src/overworld.c"));
        let money = now("src/new_game.c");
        assert_eq!(money.lines().count(), before("src/new_game.c").lines().count());
        assert!(money.contains("SetMoney(&gSaveBlock1Ptr->money, FORGE_DINERO);"));

        // Everything, in the game of each professor. The changes of the other one stay out of the file.
        let all = |rival: Option<Vec<u8>>| Hooks {
            test: true,
            start: Some(Spot { map: "MAP_ROUTE119".into(), x: 20, y: 130 }),
            money: Some(500),
            running_shoes: true,
            first_mon: Some(("SPECIES_MUDKIP".into(), 7)),
            title: whole_title(if rival.is_some() { Game::Firered } else { Game::Emerald }),
            hero: Some(Hero { girl: true, name: vec![], rival }),
            menu: Menu {
                pokedex_from_start: true,
                no_pokenav: true,
                options: Some(StartOptions { frame: 2, ..Default::default() }),
                ..Default::default()
            },
            // Any trainer will do to see what is written.
            scenes: crate::scene::Asks {
                autos: true,
                hero: true,
                home: true,
                beaten: vec![("TRAINER_LEAF".into(), "FLAG_UNUSED_0x020".into())],
            },
            rules: crate::rules::Rules { share: Some(crate::rules::Share::Team), ..crate::rules::tests::EVERY },
            people_gone: true,
            seams: true,
            maps: Some(785),
            quiet: Some("BACK_ANIM_SHAKE_GLOW_BLUE".into()),
            words: true,
            situation: Some(crate::moment::engine::Situation { money: Some(5), ..Default::default() }),
        };
        prepare(&Host::Native, &root, &all(None)).unwrap();
        let menu = now("src/main_menu.c");
        let frlg =
            |text: &str| PATCHES.iter().filter(|p| p.needs == Needs::NoSpeechFrlg && text.contains(p.replace)).count();
        assert_eq!(frlg(&menu), 0);
        assert_eq!(now(PICTURE_FILE), PICTURE_CODE);
        assert!(now(crate::moment::engine::FILE).contains("    SetMoney(&gSaveBlock1Ptr->money, 5);\n"));
        assert!(!now("src/title_screen_frlg.c").contains("FORGE_FONDO_PROPIO"));
        let other = dir.join("src/main_menu.c");
        std::fs::write(&other, before("src/main_menu.c")).unwrap();
        prepare(&Host::Native, &root, &all(Some(vec![]))).unwrap();
        assert_eq!(frlg(&now("src/main_menu.c")), 2);
        assert!(!now("src/main_menu.c").contains("u8 taskId)\n{\n#if FORGE_SIN_PROFESOR\n"));
        // And both together, for a project of somebody who tries one after the other.
        prepare(&Host::Native, &root, &all(None)).unwrap();
        let no_dex = Menu { no_pokedex: true, ..Default::default() };
        prepare(&Host::Native, &root, &Hooks { menu: no_dex, ..Default::default() }).unwrap();
        // The moment of a test goes with the test.
        assert!(!dir.join(crate::moment::engine::FILE).exists());
        for p in PATCHES {
            assert!(now(p.file).contains(p.replace), "{}", p.file);
            assert_eq!(now(p.file).matches(INCLUDE).count(), 1, "{}", p.file);
            // The lines that carry their own number into the game keep it.
            assert_eq!(numbered(&now(p.file)), numbered(&before(p.file)), "{}", p.file);
        }
        let new_game = now("src/new_game.c");
        let body = &new_game[new_game.find("void NewGameInitData(void)").unwrap()..];
        let order = [
            "InitEventData();",
            "FlagSet(FLAG_SYS_POKEDEX_GET);",
            "FlagSet(FLAG_SYS_POKENAV_GET);",
            "WarpToTruck();",
            "FlagSet(FLAG_SYS_B_DASH);",
            "ResetMiniGamesRecords();",
            "ResetItemFlags();",
            "    ClearFollowerNPCData();\n#if FORGE_SITUACION\n    ForgeSituacion();\n#endif\n}\n",
        ];
        let at: Vec<usize> = order.iter().map(|s| body.find(s).unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        // What the changes call exists in this engine.
        for (file, name) in [
            ("include/overworld.h", "void SetWarpDestination(s8 mapGroup, s8 mapNum, s8 warpId, s8 x, s8 y);"),
            ("include/overworld.h", "void WarpIntoMap(void);"),
            ("include/script_pokemon_util.h", "u32 ScriptGiveMon(enum Species species, u8 level, enum Item item);"),
            // What a test from another moment of the game calls.
            ("include/pokemon.h", "void SetMonMoveSlot(struct Pokemon *mon, enum Move move, "),
            ("include/pokemon.h", "u8 CalculatePlayerPartyCount(void);"),
            ("include/item.h", "bool32 AddBagItem(enum Item itemId, u16 count);"),
            ("include/battle_setup.h", "void SetTrainerFlag(u16 trainerId);"),
            ("include/money.h", "void SetMoney(u32 *moneyPtr, u32 newValue);"),
            ("include/event_data.h", "bool8 VarSet(u16 id, u16 value);"),
            ("include/event_data.h", "u8 FlagClear(u16 id);"),
            ("include/global.h", "struct WarpData lastHealLocation;"),
            ("include/global.h", "struct Coords16 pos;"),
            ("include/constants/flags.h", "#define FLAG_SYS_B_DASH "),
            ("include/constants/flags.h", "#define FLAG_SYS_POKEMON_GET "),
            ("include/constants/maps.h", "#define WARP_ID_NONE "),
            ("include/string_util.h", "u8 *StringCopy_PlayerName(u8 *dest, const u8 *src);"),
            ("include/main_menu.h", "void NewGameBirchSpeech_SetDefaultPlayerName(u8);"),
            ("include/naming_screen.h", "void DoNamingScreen(u8 templateNum, u8 *destBuffer, u16 monSpeciesOrPlayerGender, u16 monGender, u32 monPersonality, MainCallback returnCallback);"),
            ("include/main.h", "void SeedRngAndSetTrainerId(void);"),
            ("include/overworld.h", "void CB2_NewGame(void);"),
            ("include/sprite.h", "void ResetSpriteData(void);"),
            ("include/sprite.h", "void FreeAllSpritePalettes(void);"),
            ("include/global.h", "u8 playerName[PLAYER_NAME_LENGTH + 1];"),
            ("include/constants/global.h", "#define PLAYER_NAME_LENGTH 7\n"),
            ("include/constants/characters.h", "#define EOS                    0xFF"),
            ("include/constants/flags.h", "#define FLAG_SYS_POKEDEX_GET "),
            ("include/constants/flags.h", "#define FLAG_SYS_POKENAV_GET "),
            ("include/constants/global.h", "#define OPTIONS_TEXT_SPEED_MID "),
            ("include/constants/global.h", "#define OPTIONS_SOUND_STEREO "),
            ("include/constants/global.h", "#define OPTIONS_BATTLE_STYLE_SET "),
            ("include/global.h", "u16 optionsWindowFrameType:5;"),
            // FireRed's: the names the game starts from, the screen for the rival's, and where that name is kept.
            ("include/event_scripts.h", "extern const u8 gNameChoice_Red[];"),
            ("include/event_scripts.h", "extern const u8 gNameChoice_Leaf[];"),
            ("include/event_scripts.h", "extern const u8 gNameChoice_Green[];"),
            ("data/event_scripts.s", "\t.include \"data/text/new_game_intro_frlg.inc\"\n"),
            ("include/naming_screen.h", "    NAMING_SCREEN_RIVAL,\n"),
            ("src/oak_speech.c", "DoNamingScreen(NAMING_SCREEN_RIVAL, gSaveBlock1Ptr->rivalName, 0, 0, 0, CB2_ReturnFromNamingScreen);"),
            ("include/global.h", "#if IS_FRLG\n    u8 rivalName[PLAYER_NAME_LENGTH + 1];\n"),
            ("src/new_game.c", "#if IS_FRLG\n        StringCopy(gSaveBlock1Ptr->rivalName, rivalName);\n#endif\n"),
            ("src/main_menu.c", "#include \"constants/rgb.h\"\n"),
            ("src/intro_frlg.c", "#include \"title_screen.h\"\n"),
            ("src/expansion_intro.c", "SetMainCallback2(CB2_SetUpIntroFrlg);"),
        ] {
            assert!(before(file).contains(name), "{file}: {name}");
        }
        // The mark of the people who are taken away is one that both games set aside and neither of them uses.
        for flags in ["include/constants/flags.h", "include/constants/flags_frlg.h"] {
            assert!(before(flags).contains("#define SPECIAL_FLAGS_END "), "{flags}");
        }
        let there = "#define SPECIAL_FLAGS_END                       (SPECIAL_FLAGS_START + 0x7F)";
        assert!(before("include/constants/flags.h").contains(there));
        assert_eq!(before("src/event_data.c").matches("sSpecialFlags").count(), 4);
        // Off, that code leaves the game as it was, and so do the lines: some of the engine's are written into it.
        let gone: Vec<&Patch> = PATCHES.iter().filter(|p| p.needs == Needs::PeopleGone).collect();
        assert_eq!(gone.len(), 3);
        for p in gone {
            assert_eq!(before(p.file).matches(p.find).count(), 1, "{}", p.find);
            assert_eq!(p.find.lines().count(), p.replace.lines().count(), "{}", p.find);
        }
        // The START menu: one function adds every entry, after the entries have their names,
        // and the usual menu asks the story for the two that can be left out.
        let pause = before("src/start_menu.c");
        let never = PATCHES.iter().find(|p| p.needs == Needs::MenuNever).unwrap();
        assert_eq!(pause.matches(never.find).count(), 1);
        assert!(pause.find("    MENU_ACTION_POKENAV,\n").unwrap() < pause.find(never.find).unwrap());
        assert_eq!(
            pause.matches("    AppendToList(sCurrentStartMenuActions, &sNumStartMenuActions, action);").count(),
            1
        );
        assert!(pause.contains(
            "    if (FlagGet(FLAG_SYS_POKEDEX_GET) == TRUE)\n        AddStartMenuAction(MENU_ACTION_POKEDEX);"
        ));
        assert!(pause.contains(
            "    if (FlagGet(FLAG_SYS_POKENAV_GET) == TRUE)\n        AddStartMenuAction(MENU_ACTION_POKENAV);"
        ));
        // The box of the saved game writes the Pokédex in one place.
        let saved = PATCHES.iter().find(|p| p.needs == Needs::DexNever && p.file == "src/main_menu.c").unwrap();
        assert_eq!(before("src/main_menu.c").matches(saved.find).count(), 1);
        assert!(before("src/main_menu.c").contains(&format!(
            "static void MainMenu_FormatSavegamePokedex(void)\n{{\n    u8 str[0x20];\n    u16 dexCount;\n\n{}",
            saved.find
        )));
        // The options of a new game are set in one place, also for a cartridge with no saved game.
        let options = PATCHES.iter().find(|p| p.needs == Needs::Options).unwrap();
        assert_eq!(before("src/new_game.c").matches(options.find).count(), 1);
        assert!(before("src/new_game.c")
            .contains("void Sav2_ClearSetDefault(void)\n{\n    ClearSav2();\n    SetDefaultOptions();\n}"));
        // Every place where the player is told of the Pokédex, and the empty list of one from the first step.
        for p in PATCHES {
            if [Needs::DexNever, Needs::DexFromStart, Needs::Options, Needs::TestAsProject].contains(&p.needs) {
                assert_eq!(before(p.file).matches(p.find).count(), 1, "{}: {}", p.file, p.find);
            }
        }
        for (file, places) in [("src/start_menu.c", 4), ("src/main_menu.c", 1), ("src/trainer_card.c", 2)] {
            assert_eq!(before(file).matches("FlagGet(FLAG_SYS_POKEDEX_GET)").count(), places, "{file}");
        }
        assert!(before("src/pokedex.c").contains(
            "            case 2: //LIST BOTTOM\n                sPokedexView->selectedPokemon = sPokedexView->pokemonListCount - 1;"
        ));
        assert!(before("include/gba/m4a_internal.h").contains("void SetPokemonCryStereo(u32 val);"));
        // The menu's file already brings in what the new start calls, and
        // counts the game's own names before the place of the change.
        let menu = before("src/main_menu.c");
        for inc in ["naming_screen.h", "string_util.h", "random.h", "overworld.h", "main.h", "sprite.h", "task.h"] {
            assert!(menu.contains(&format!("#include \"{inc}\"\n")), "{inc}");
        }
        let speech = PATCHES.iter().find(|p| p.needs == Needs::NoSpeech).unwrap();
        assert_eq!(menu.matches(speech.find).count(), 1);
        assert!(menu.find("#define NUM_PRESET_NAMES ").unwrap() < menu.find(speech.find).unwrap());
        // The engine's own quick start skips the speech the same way.
        let quick = before("src/quickstart.c");
        assert!(
            quick.contains("StringCopy_PlayerName(gSaveBlock2Ptr->playerName, textPtr);")
                && quick.contains("SetMainCallback2(CB2_NewGame);")
        );
        assert_eq!(NAME_LENGTH, 7);
        // The opening scenes have one way in, from the copyright screen and from the
        // engine's own credits; what the change calls is within reach of that file,
        // and pressing a button during them ends them the same way.
        let intro = before("src/intro.c");
        let no_intro = PATCHES.iter().find(|p| p.needs == Needs::NoIntro).unwrap();
        assert_eq!(intro.matches(no_intro.find).count(), 1);
        assert_eq!(
            intro.matches("CreateTask(Task_Scene1_Load, 0);\n        SetMainCallback2(MainCB2_Intro);").count(),
            1
        );
        assert!(before("src/expansion_intro.c")
            .contains("CreateTask(Task_Scene1_Load, 0);\n                SetMainCallback2(MainCB2_Intro);"));
        assert!(intro.contains("    if (!UpdatePaletteFade())\n        SetMainCallback2(CB2_InitTitleScreen);"));
        assert!(intro.contains("    m4aSongNumStart(MUS_INTRO);\n    ResetSerial();\n"));
        for inc in ["link.h", "task.h", "main.h", "title_screen.h"] {
            assert!(intro.contains(&format!("#include \"{inc}\"\n")), "{inc}");
        }
        for (file, name) in [
            ("include/link.h", "void ResetSerial(void);"),
            ("include/title_screen.h", "void CB2_InitTitleScreen(void);"),
            ("include/task.h", "void DestroyTask(u8 taskId);"),
            ("include/main.h", "void SetMainCallback2(MainCallback callback);"),
        ] {
            assert!(before(file).contains(name), "{file}: {name}");
        }
        saved_view_fits(&decomp, &before);
        scenes_fit(&before, &now);
        title_fits(&before);
        // Every name the changes use is one the file knows by then: the compiler takes no other, and here nothing
        // is compiled.
        for (hooks, game) in [(all(None), "Esmeralda"), (all(Some(vec![])), "Rojo Fuego")] {
            let unknown = names_out_of_reach(&decomp, &header(&hooks), |needs| hooks.wants(needs));
            assert!(unknown.is_empty(), "{game}: {unknown:#?}");
        }
        // And doing it again changes nothing.
        let snapshot: Vec<String> = PATCHES.iter().map(|p| now(p.file)).collect();
        prepare(&Host::Native, &root, &all(None)).unwrap();
        assert_eq!((now(SCENES_FILE).as_str(), now(PICTURE_FILE).as_str()), (SCENES_CODE, PICTURE_CODE));
        assert_eq!(snapshot, PATCHES.iter().map(|p| now(p.file)).collect::<Vec<_>>());
        // With no scene and no picture that need them, Forge's own files go: every file of code counts in the order
        // the game is put together in, even an empty one.
        prepare(&Host::Native, &root, &Hooks::default()).unwrap();
        assert!(!dir.join(SCENES_FILE).exists() && !dir.join(PICTURE_FILE).exists() && !dir.join(RULES_FILE).exists());
        assert!(now(HEADER).contains("#define FORGE_ESCENAS_SOLAS 0\n#define FORGE_ESCENAS_PROTA 0\n"));
        assert_eq!(snapshot, PATCHES.iter().map(|p| now(p.file)).collect::<Vec<_>>());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A piece of C with no comments, no texts and no names of files.
    fn bare(code: &str) -> String {
        let mut clean = String::new();
        let mut rest = code;
        while let Some(at) = rest.find(['/', '"', '\'']) {
            let (skipped, tail) = rest.split_at(at);
            clean.push_str(skipped);
            clean.push(' ');
            let end = if tail.starts_with("//") {
                tail.find('\n')
            } else if tail.starts_with("/*") {
                tail.find("*/").map(|i| i + 2)
            } else if tail.starts_with('/') {
                Some(1)
            } else {
                let quote = tail.chars().next().unwrap();
                tail[1..].find([quote, '\n']).map(|i| i + 2)
            };
            rest = &tail[end.unwrap_or(tail.len())..];
        }
        clean.push_str(rest);
        clean
    }

    /// The names of a piece of C.
    fn names(code: &str) -> Vec<String> {
        bare(code)
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
            .map(str::to_string)
            .collect()
    }

    /// The names a piece of C gives to things of its own: the ones that come after the name of a type.
    fn given(code: &str) -> Vec<String> {
        let code = bare(code);
        let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = vec![];
        for (at, _) in code.match_indices(part).filter(|(at, _)| !code[..*at].ends_with(part)) {
            let end = code[at..].find(|c| !part(c)).map_or(code.len(), |i| at + i);
            let line = code[..at].rsplit('\n').next().unwrap().trim_end_matches(' ');
            let kind = line.trim_end_matches('*').trim_end().rsplit(|c| !part(c)).next().unwrap();
            let before = line.trim_start();
            // `u32 i, j;`
            if before.ends_with(',') && !before.contains('(') {
                out.push(code[at..end].to_string());
            }
            if !kind.is_empty() && !before.starts_with('#') && !["return", "else", "case"].contains(&kind) {
                out.push(code[at..end].to_string());
            }
        }
        out
    }

    type Names = std::collections::HashSet<String>;

    /// Adds to `known` every name of the engine's headers a piece of C brings in, and of the ones those bring in.
    fn bring(engine: &std::path::Path, code: &str, seen: &mut Names, known: &mut Names) {
        for line in code.lines() {
            let Some(name) = line.trim().strip_prefix("#include \"").and_then(|l| l.split('"').next()) else {
                continue;
            };
            if !seen.insert(name.to_string()) {
                continue;
            }
            // Some are written while compiling (the numbers of the maps): they stay in `seen`.
            for place in ["include", "src"] {
                if let Ok(text) = std::fs::read_to_string(engine.join(place).join(name)) {
                    known.extend(names(&text));
                    bring(engine, &text, seen, known);
                    break;
                }
            }
        }
    }

    /// The names used by what Forge writes that the file they go to has not heard of at that point.
    fn names_out_of_reach(decomp: &str, header: &str, wants: impl Fn(Needs) -> bool) -> Vec<String> {
        const LANGUAGE: &str =
            "define undef include if elif else endif static const void return for while do switch case default break continue sizeof struct enum extern";
        let engine = std::path::Path::new(decomp);
        // What the header says, and what each of its names stands for.
        let mut said: std::collections::HashMap<String, String> = Default::default();
        let header = header.replace("\\\n", " ");
        for line in header.lines() {
            if let Some(define) = line.strip_prefix("#define ") {
                let end = define.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(define.len());
                let (name, mut body) = define.split_at(end);
                let mut own = vec![];
                if let Some(inside) = body.strip_prefix('(') {
                    let (arguments, rest) = inside.split_once(')').unwrap();
                    own = names(arguments);
                    body = rest;
                }
                let body = names(body).into_iter().filter(|w| !own.contains(w)).collect::<Vec<_>>().join(" ");
                said.insert(name.to_string(), body);
            } else if !line.starts_with('#') && line.ends_with(");") {
                said.extend(names(line.split('(').next().unwrap()).into_iter().map(|w| (w, String::new())));
            }
        }
        let mut out = vec![];
        let mut look = |file: &str, before: &str, written: &str| {
            let mut known: Names = names(LANGUAGE).into_iter().chain(names(before)).collect();
            let mut seen = Names::new();
            bring(engine, &format!("{before}\n{written}\n{header}"), &mut seen, &mut known);
            known.extend(given(written));
            let mut left = names(written);
            while let Some(word) = left.pop() {
                let map = word.starts_with("MAP_") && seen.contains("constants/map_groups.h");
                if known.contains(&word) || map {
                    continue;
                }
                match said.get(&word) {
                    Some(body) => left.extend(names(body)),
                    None => out.push(format!("{file}: {word}")),
                }
                known.insert(word);
            }
        };
        for p in PATCHES.iter().filter(|p| wants(p.needs)) {
            let text = std::fs::read_to_string(engine.join(p.file)).unwrap();
            let at = text.find(p.find).unwrap();
            // The other changes of the file that stand above this one say things too.
            let above =
                |other: &&Patch| other.file == p.file && wants(other.needs) && text.find(other.find).unwrap() < at;
            let others: String = PATCHES.iter().filter(above).map(|other| other.replace).collect();
            let before = format!("{}\n{others}", &text[..at + p.find.len()]);
            // What only FireRed compiles counts only there.
            let written = match p.replace.split_once("#if IS_FRLG\n") {
                Some((start, rest)) if !header.contains("FORGE_RIVAL") => {
                    format!("{start}{}", rest.split_once("#endif\n").unwrap().1)
                }
                _ => p.replace.to_string(),
            };
            look(p.file, &before, &written);
        }
        look(SCENES_FILE, "", SCENES_CODE);
        look(PICTURE_FILE, "", PICTURE_CODE);
        if wants(Needs::FreeHms) {
            look(RULES_FILE, "", crate::rules::CODE);
        }
        out.sort();
        out
    }

    /// What a changed title screen counts on, in the real engine.
    fn title_fits(before: &dyn Fn(&str) -> String) {
        let (emerald, firered) = (before("src/title_screen.c"), before("src/title_screen_frlg.c"));
        // Each change has one place to go.
        for p in PATCHES {
            if matches!(p.needs, Needs::TitleSong | Needs::TitleGlow | Needs::TitlePicture | Needs::TitlePictureFrlg) {
                assert_eq!(before(p.file).matches(p.find).count(), 1, "{}: {}", p.file, p.find);
            }
        }
        // The glow is the one Forge turns: from no red to all of it, with these greens and this blue.
        assert!(emerald.contains("        u32 r = 31 - Q_8_8_TO_INT(intensity * 31);\n        u32 g = 31 - Q_8_8_TO_INT(intensity * 22);\n        u32 b = 12;\n"));
        // Nothing else of Emerald's writes where the picture and the maps go, nor counts on where they were.
        assert_eq!(emerald.matches("BG_CHAR_ADDR(").count(), 3);
        assert_eq!(emerald.matches("BG_SCREEN_ADDR(").count(), 3);
        assert_eq!(emerald.matches("REG_OFFSET_BG0CNT").count(), 2);
        // FireRed's has one background for each thing, and the text is moved sideways only.
        for bg in [
            "        .bg = 0,\n        .charBaseIndex = 0,\n        .mapBaseIndex = 31,",
            "        .bg = 1,\n        .charBaseIndex = 1,\n        .mapBaseIndex = 30,",
            "        .bg = 2,\n        .charBaseIndex = 2,\n        .mapBaseIndex = 29,",
        ] {
            assert!(firered.contains(bg), "{bg}");
        }
        assert_eq!((firered.matches("ChangeBgX(").count(), firered.matches("ChangeBgY(").count()), (2, 0));
        assert_eq!(firered.matches("BgTilemapBuffer").count(), 0);
        // A button skips to the end of the lighting up and to nowhere else, and nothing waits for the cry.
        assert!(firered.contains("    if (JOY_NEW(A_BUTTON | B_BUTTON | START_BUTTON)\n        && tSceneNum != TITLESCREENSCENE_RUN\n        && tSceneNum != TITLESCREENSCENE_RESTART\n        && tSceneNum != TITLESCREENSCENE_CRY)\n    {\n        ScheduleStopScanlineEffect();\n        LoadMainTitleScreenPalsAndResetBgs();\n"));
        assert!(!firered.contains("IsCryFinished") && !firered.contains("IsCryPlaying"));
        // The way the game blinks touches the colours of the line that says how to start and no others.
        assert!(firered.contains("                for (i = 0; i < 5; i++)\n                {\n                    gPlttBufferUnfaded[BG_PLTT_ID(15) + 1 + i] = gGraphics_TitleScreen_BackgroundPals[6];\n"));
        // The numbers of the code are the ones of the graphics.
        use crate::cover_frlg::{START_COLUMN, START_ROW, START_WHOLE, TEXT_FIRST};
        assert_eq!((0xD640 - 0xC000) / 32, TEXT_FIRST);
        assert_eq!(0x4000 + 601 * 64, 0xD640);
        assert!(PICTURE_CODE.contains(&format!("(u16 *)BG_SCREEN_ADDR(29) + {START_ROW} * 32 + {START_COLUMN};")));
        assert!(PICTURE_CODE.contains(&format!("for (i = 0; i < {START_WHOLE}; i++)")));
        assert!(PICTURE_CODE.contains(&format!("(15 << 12) | ({TEXT_FIRST} + (apagada")));
        assert!(PICTURE_CODE.contains(&format!("INCGFX_U32(\"{}\", \".8bpp\")", crate::cover_picture::FILE)));
        assert!(PATCHES
            .iter()
            .any(|p| p.replace.contains(&format!(".baseTile = FORGE_FONDO_PROPIO ? {TEXT_FIRST} : 0"))));
        // How a picture that is not made smaller goes into the game.
        assert!(before("Makefile").contains("%.8bpp:     %.png  ; $(GFX) $< $@"));
        // The memory of a background: 16 KB for each place of tiles and 2 KB for each one of maps.
        let memory = before("include/gba/defines.h");
        for said in
            ["#define BG_CHAR_SIZE      0x4000", "#define BG_SCREEN_SIZE    0x800", "#define DISPLAY_TILE_WIDTH "]
        {
            assert!(memory.contains(said), "{said}");
        }
    }

    /// What going on with a saved game counts on, in the real engine.
    fn saved_view_fits(decomp: &str, before: &dyn Fn(&str) -> String) {
        for p in PATCHES.iter().filter(|p| p.needs == Needs::SavedView) {
            assert_eq!(before(p.file).matches(p.find).count(), 1, "{}: {}", p.file, p.find);
        }
        // Of the 256 squares there is room for in the saved game, the 15 × 14 around the player are used: the last two
        // are free. No other code reads or writes there.
        assert!(before("include/global.h").contains(" u16 mapLayoutId;\n    /*0x34*/ u16 mapView[0x100];\n"));
        assert!(before("include/fieldmap.h").contains(
            "#define MAP_OFFSET 7\n#define MAP_OFFSET_W (MAP_OFFSET * 2 + 1)\n#define MAP_OFFSET_H (MAP_OFFSET * 2)\n"
        ));
        let code = std::fs::read_dir(std::path::Path::new(decomp).join("src")).unwrap();
        let code = code.map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "c"));
        let users: Vec<String> = code
            .filter(|p| String::from_utf8_lossy(&std::fs::read(p).unwrap()).contains("->mapView"))
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(users, ["fieldmap.c"]);
        // The drawings are counted from 1, so a 0 there is that nobody has written it.
        assert!(before("tools/mapjson/mapjson.cpp").contains("    int i = 1;\n    for (auto &layout : layouts_data"));
        let world = before("src/overworld.c");
        assert!(world.contains("    return gMapLayouts[mapLayoutId - 1];\n"));
        // Which drawing goes with the map is read before the squares are put over it, and with the map's own number.
        let draw = PATCHES.iter().find(|p| p.needs == Needs::SavedView && p.file == "src/overworld.c").unwrap();
        assert!(world.contains(&format!("static void LoadSaveblockMapHeader(void)\n{{\n    gMapHeader = *Overworld_GetMapHeaderByGroupAndId(gSaveBlock1Ptr->location.mapGroup, gSaveBlock1Ptr->location.mapNum);\n{}}}\n", draw.find)));
        let goes_on = &world[world.find("void CB2_ContinueSavedGame(void)\n{").unwrap()..];
        let at = |call: &str| goes_on.find(call).unwrap();
        assert!(at("    LoadSaveblockMapHeader();") < at("        InitMapFromSavedGame();"));
    }

    /// What the scenes that start by themselves count on, in the real engine: the two places it is asked from
    /// and everything Forge's own file calls.
    fn scenes_fit(before: &dyn Fn(&str) -> String, now: &dyn Fn(&str) -> String) {
        // The engine starts a scene of a map on a frame the player can move, and its own goes first: the
        // function hands whatever it gets to the scripts, and it is asked on every such frame.
        let script = now("src/script.c");
        assert!(script.contains("bool8 TryRunOnFrameMapScript(void)\n{\n    const u8 *ptr = FORGE_ESCENA_AL_LLEGAR(MapHeaderCheckScriptTable(MAP_SCRIPT_ON_FRAME_TABLE));\n\n    if (!ptr)\n        return FALSE;\n\n    ScriptContext_SetupScript(ptr);\n    return TRUE;\n}\n"));
        let field = now("src/field_control_avatar.c");
        assert!(field.contains("    if (CheckForTrainersWantingBattle() == TRUE)\n        return TRUE;\n\n    if (TryRunOnFrameMapScript() == TRUE)\n        return TRUE;\n"));
        // …and on a step: the script it gets starts like any trigger of the game.
        assert!(field.contains("static bool8 TryStartCoordEventScript(struct MapPosition *position)\n{\n    const u8 *script = FORGE_ESCENA_AL_PISAR(GetCoordEventScriptAtPosition(&gMapHeader, position->x - MAP_OFFSET, position->y - MAP_OFFSET, position->elevation), position->x - MAP_OFFSET, position->y - MAP_OFFSET);\n\n    if (script == NULL)\n        return FALSE;\n"));
        assert!(field.contains("    if (input->tookStep)\n"));
        assert!(field.contains("    if (TryStartCoordEventScript(position) == TRUE)\n        return TRUE;\n"));
        // A scene of Forge's stops everybody first, which is what tells the engine that it does something.
        let orders = before("src/scrcmd.c");
        assert!(orders
            .contains("bool8 ScrCmd_lockall(struct ScriptContext *ctx)\n{\n    Script_RequestEffects(SCREFF_V1 | SCREFF_HARDWARE);\n"));
        // The order a scene calls Forge's own code with, and the way the list names a map.
        assert!(orders.contains("    ctx->waitAfterCallNative = FALSE;\n    func(ctx);\n"));
        assert!(before("asm/macros/event.inc").contains("\t.macro callnative func:req, requests_effects=0, waitstate=0\n\t.byte SCR_OP_CALLNATIVE\n\t.if \\requests_effects == 0\n\t.4byte \\func\n"));
        assert!(before("asm/macros/map.inc").contains("\t.macro map map_id:req\n\t.ifdef \\map_id\n\t.byte \\map_id >> 8    @ map group\n\t.byte \\map_id & 0xFF  @ map num\n"));
        // A new file of C is compiled and placed without anyone listing it.
        assert!(before("Makefile").contains("C_SRCS_IN := $(wildcard $(C_SUBDIR)/*.c "));
        let placed = before("ld_script_modern.ld");
        assert!(placed.contains("        *.o(.text*);\n") && placed.contains("        *.o(.sbss);\n"));
        // What the file brings in exists, and says what the file calls the way the file calls it.
        for line in SCENES_CODE.lines().filter_map(|l| l.strip_prefix("#include \"")) {
            let name = line.trim_end_matches('"');
            assert!(name == "forge.h" || !before(&format!("include/{name}")).is_empty(), "{name}");
        }
        for (file, name) in [
            ("include/event_data.h", "bool8 FlagGet(u16 id);"),
            ("include/event_data.h", "extern u16 gSpecialVar_Result;"),
            ("include/event_object_movement.h", "void ObjectEventSetGraphicsId(struct ObjectEvent *objectEvent, u16 graphicsId);"),
            ("include/event_object_movement.h", "void ObjectEventTurn(struct ObjectEvent *objectEvent, enum Direction direction);"),
            ("include/field_player_avatar.h", "u16 GetPlayerAvatarGraphicsIdByCurrentState(void);"),
            ("include/naming_screen.h", "    NAMING_SCREEN_PLAYER,\n"),
            ("include/naming_screen.h", "void DoNamingScreen(u8 templateNum, u8 *destBuffer, u16 monSpeciesOrPlayerGender, u16 monGender, u32 monPersonality, MainCallback returnCallback);"),
            ("include/new_game.h", "u32 GetTrainerId(u8 *trainerId);"),
            ("include/overworld.h", "void CB2_ReturnToFieldContinueScriptPlayMapMusic(void);"),
            ("include/pokemon.h", "#define GetBoxMonData(...) CAT(GetBoxMonData, NARG_8(__VA_ARGS__))(__VA_ARGS__)"),
            ("include/pokemon.h", "u32 GetBoxMonData3(struct BoxPokemon *boxMon, s32 field, u8 *data);"),
            ("include/pokemon.h", "u32 GetBoxMonData2(struct BoxPokemon *boxMon, s32 field);"),
            ("include/pokemon.h", "void SetBoxMonData(struct BoxPokemon *boxMon, s32 field, const void *dataArg);"),
            ("include/pokemon.h", "extern struct Pokemon (*const gPlayerPartyPtr)[6];\n#define gPlayerParty (*gPlayerPartyPtr)\n"),
            ("include/pokemon.h", "    struct BoxPokemon box;\n"),
            ("include/pokemon.h", "    MON_DATA_SANITY_HAS_SPECIES,\n"),
            ("include/pokemon.h", "    MON_DATA_OT_ID,\n"),
            ("include/pokemon.h", "    MON_DATA_OT_NAME,\n"),
            ("include/pokemon.h", "    MON_DATA_OT_GENDER,\n"),
            ("include/pokemon_storage_system.h", "struct BoxPokemon *GetBoxedMonPtr(u8 boxId, u8 boxPosition);"),
            ("include/pokemon_storage_system.h", "#define TOTAL_BOXES_COUNT "),
            ("include/pokemon_storage_system.h", "#define IN_BOX_COUNT "),
            ("include/string_util.h", "s32 StringCompare(const u8 *str1, const u8 *str2);"),
            ("include/string_util.h", "u8 *StringCopy_PlayerName(u8 *dest, const u8 *src);"),
            ("include/script.h", "struct ScriptContext\n{"),
            ("include/global.h", "    s8 mapGroup;\n    s8 mapNum;\n    s8 warpId;\n"),
            ("include/global.h", " struct WarpData location;\n"),
            ("include/global.h", " u8 playerGender; // MALE, FEMALE\n"),
            ("include/global.h", " u8 playerTrainerId[TRAINER_ID_LENGTH];\n"),
            ("include/global.h", " struct DayCare daycare;\n"),
            ("include/global.h", "    struct DaycareMon mons[DAYCARE_MON_COUNT];\n"),
            ("include/global.h", "struct DaycareMon\n{\n    struct BoxPokemon mon;\n"),
            ("include/global.h", "#include \"pokemon.h\"\n"),
            ("include/global.fieldmap.h", " u8 objectEventId;\n"),
            ("include/global.fieldmap.h", " u8 gender;\n"),
            ("include/global.fieldmap.h", " movementDirection:4;\n"),
            ("include/global.fieldmap.h", "extern struct ObjectEvent gObjectEvents[OBJECT_EVENTS_COUNT];"),
            ("include/global.fieldmap.h", "extern struct PlayerAvatar gPlayerAvatar;"),
            ("include/constants/global.h", "enum Gender\n{\n    MALE,\n    FEMALE,\n"),
            ("include/constants/global.h", "#define DAYCARE_MON_COUNT "),
            ("include/gba/defines.h", "#define EWRAM_DATA __attribute__((section(\".sbss\")))"),
        ] {
            assert!(before(file).contains(name), "{file}: {name}");
        }
        // The look the player is seen with comes from whether they are a boy or a girl, in every state.
        let avatar = before("src/field_player_avatar.c");
        assert!(avatar.contains(
            "u16 GetPlayerAvatarGraphicsIdByCurrentState(void)\n{\n    u8 i;\n    u8 flags = gPlayerAvatar.flags;\n"
        ));
        assert!(avatar.contains("sPlayerAvatarGfxToStateFlag[gPlayerAvatar.gender][i]"));
        // The engine's own menu for trying things opens the screen for the player's name the same way in the
        // middle of the game, and its scripts wait for a screen that names a Pokémon the same way.
        assert!(before("src/debug.c").contains("DoNamingScreen(NAMING_SCREEN_PLAYER, gSaveBlock2Ptr->playerName, gSaveBlock2Ptr->playerGender, 0, 0, CB2_ReturnToFieldContinueScript);"));
        assert!(before("data/event_scripts.s").contains(
            "Common_EventScript_NameReceivedPartyMon::\n\tfadescreen FADE_TO_BLACK\n\tspecial ChangePokemonNickname\n"
        ));
        assert!(before("data/specials.inc").contains("\tdef_special ChangePokemonNickname, waitstate=1\n"));
        // Whose a Pokémon is, for the game: the number and the name written in it.
        assert!(before("src/pokemon.c").contains("bool8 IsOtherTrainer(u32 otId, u8 *otName)\n{\n    if (otId == READ_OTID_FROM_SAVE)\n    {\n        int i;\n        for (i = 0; otName[i] != EOS; i++)\n            if (otName[i] != gSaveBlock2Ptr->playerName[i])\n                return TRUE;\n        return FALSE;\n"));
    }
}
