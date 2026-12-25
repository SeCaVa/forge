//! What the engine is told about the person's sets: their files under `data/tilesets/`, their names in the lists of
//! sets and the code that moves them. Only of the ones some map is drawn with: with none, everything of the engine is
//! as it came.

use super::family::{books, Book, Family};
use super::*;
use crate::page;

/// The line the blocks of this start with.
const START: &str = "// SeCaVa Forge >>> gráficos propios";
const ANIMS: &str = "src/tileset_anims.c";
/// The code that moves them, which goes with the engine's own of that file.
const MOVING: &str = "src/data/forge_tileset_anims.h";

/// Who is by the water is drawn in it over the lowest layer, and a thing on the land has its ground there too: the
/// game does not draw it if it would be seen on one of those (see [`super::does::NORMAL`]).
const REFLECTIONS: (&str, &str, &str) = (
    "src/event_object_movement.c",
    "    s16 one = 1;",
    "    s16 one = 1; if (({ bool32 ForgeOwnLand(struct ObjectEvent *, s32, s32); \
     ForgeOwnLand(objEvent, width, height); })) return REFL_TYPE_NONE;",
);

/// A square with a screen, that the engine changes for one of its own houses, by its number: on another set, that
/// number is any other drawing, or none. One of the person's is left as it is drawn.
struct Screen {
    /// What its square does (see [`super::does`]).
    does: &'static str,
    file: &'static str,
    /// What the engine asks before it changes it, and the same with the question of whether it is the person's.
    game: &'static str,
    forge: &'static str,
    /// The function that answers: its name, what it is given and which square that is.
    asks: [&'static str; 3],
    /// Without the question, the piece is not made. The others came later, and there may be projects with one and an
    /// engine somebody has changed: they go on as they were.
    must: bool,
}

const SCREENS: [Screen; 2] = [
    // Every television of the map, on entering it.
    Screen {
        does: "tele",
        file: "src/tv.c",
        game: "(MapGridGetMetatileBehaviorAt(x, y) == MB_TELEVISION)",
        forge: "(MapGridGetMetatileBehaviorAt(x, y) == MB_TELEVISION && \
                !({ bool32 ForgeOwnTv(s32, s32); ForgeOwnTv(x, y); }))",
        asks: ["ForgeOwnTv", "s32 x, s32 y", "MapGridGetMetatileIdAt(x, y)"],
        must: true,
    },
    // The PC in front of the player, when it is turned on and off. FireRed already asks for the set.
    Screen {
        does: "pc",
        file: "src/field_specials.c",
        game: "return (MetatileBehavior_IsPC(GetAttributeByMetatileIdAndMapLayout(tileId, METATILE_ATTRIBUTE_BEHAVIOR, FALSE)));",
        forge: "return (MetatileBehavior_IsPC(GetAttributeByMetatileIdAndMapLayout(tileId, METATILE_ATTRIBUTE_BEHAVIOR, FALSE)) && \
                !({ bool32 ForgeOwnPc(u32); ForgeOwnPc(tileId); }));",
        asks: ["ForgeOwnPc", "u32 tile", "tile"],
        must: false,
    },
];

/// A set some map is drawn with.
struct Used {
    names: Names,
    book: Book,
}

/// What each of the three lists of sets says of one: its tiles and colours, its squares, and the set itself.
fn said(n: &Names, moves: bool) -> [String; 3] {
    let (tag, dir) = (&n.tag, &n.dir);
    let lists: String =
        (0..16).map(|i| format!("    INCGFX_U16(\"{dir}/palettes/{i:02}.pal\", \".gbapal\"),\n")).collect();
    // As the engine has its own: the basic ones made smaller, the others quicker to open.
    let kind = if n.basic { "smol" } else { "fastSmol" };
    let graphics = format!(
        "const u32 gTilesetTiles_{tag}[] = INCGFX_U32(\"{dir}/tiles.png\", \".4bpp.{kind}\");\n\n\
         const u16 gTilesetPalettes_{tag}[][16] =\n{{\n{lists}}};\n"
    );
    let squares = format!(
        "const u16 gMetatiles_{tag}[] = INCBIN_U16(\"{dir}/metatiles.bin\");\n\
         const u16 gMetatileAttributes_{tag}[] = INCBIN_U16(\"{dir}/metatile_attributes.bin\");\n"
    );
    let init = format!("InitTilesetAnim_{tag}");
    let (told, callback) =
        if moves { (format!("void {init}(void);\n"), init.as_str()) } else { (String::new(), "NULL") };
    let second = if n.basic { "FALSE" } else { "TRUE" };
    let set = format!(
        "{told}const struct Tileset {} =\n{{\n    .isCompressed = TRUE,\n    .isSecondary = {second},\n    \
         .tiles = gTilesetTiles_{tag},\n    .palettes = gTilesetPalettes_{tag},\n    .metatiles = gMetatiles_{tag},\n    \
         .metatileAttributes = gMetatileAttributes_{tag},\n    .callback = {callback},\n}};\n",
        n.sym
    );
    [graphics, squares, set]
}

/// The code that tells the screens of the person's from the game's.
fn screens(sets: &[&str], asks: &[&Screen]) -> String {
    let mut code: String = sets.iter().map(|sym| format!("extern const struct Tileset {sym};\n")).collect();
    let is: Vec<String> = sets.iter().map(|sym| format!("set == &{sym}")).collect();
    for [name, given, square] in asks.iter().map(|s| s.asks) {
        code.push_str(&format!(
            "bool32 {name}({given});\nbool32 {name}({given})\n{{\n    \
             const struct MapLayout *layout = gMapHeader.mapLayout;\n    \
             bool32 basic = {square} < GetNumMetatilesInPrimary(layout);\n    \
             const struct Tileset *set = basic ? layout->primaryTileset : layout->secondaryTileset;\n    \
             return {};\n}}\n",
            is.join(" || ")
        ));
    }
    code
}

/// The code that knows what of the person's is land with something on it.
fn land(sets: &[&str]) -> String {
    let mut code = String::from("#include \"constants/metatile_behaviors.h\"\n");
    code.extend(sets.iter().map(|sym| format!("extern const struct Tileset {sym};\n")));
    let is: Vec<String> = sets.iter().map(|sym| format!("set != &{sym}")).collect();
    let water: String = super::does::low_names().map(|name| format!("            case {name}:\n")).collect();
    code.push_str(&format!(
        "bool32 ForgeOwnLand(struct ObjectEvent *object, s32 width, s32 height);\n\
         bool32 ForgeOwnLand(struct ObjectEvent *object, s32 width, s32 height)\n{{\n    \
         const struct MapLayout *layout = gMapHeader.mapLayout;\n    s32 i, x, y;\n\n    \
         for (i = 0; i < 2 * height * (2 * width - 1); i++)\n    {{\n        \
         const struct Coords16 *at = i % 2 == 0 ? &object->currentCoords : &object->previousCoords;\n        \
         const struct Tileset *set;\n\n        \
         x = at->x + i / 2 % (2 * width - 1) - width + 1;\n        \
         y = at->y + i / 2 / (2 * width - 1) + 1;\n        \
         set = MapGridGetMetatileIdAt(x, y) < GetNumMetatilesInPrimary(layout) ? layout->primaryTileset : layout->secondaryTileset;\n        \
         if (({}) || MapGridGetMetatileLayerTypeAt(x, y) != METATILE_LAYER_TYPE_COVERED)\n            continue;\n        \
         switch (MapGridGetMetatileBehaviorAt(x, y))\n        {{\n{water}            break;\n        \
         default:\n            return TRUE;\n        }}\n    }}\n    return FALSE;\n}}\n",
        is.join(" && ")
    ));
    code
}

/// A file of the engine without anything of this. The first versions of Forge put each set by itself, with no line to
/// say where it ended: they are known by being word for word what was written.
fn clean(text: &str, which: usize, all: &[(String, Book)]) -> String {
    let mut text = page::without(text, START);
    for (tag, book) in all.iter().filter(|(_, book)| !book.basic) {
        let Some(dir) = book.dir.clone().or_else(|| old_dir(&text, tag)) else { continue };
        let names = Names { sym: format!("gTileset_{tag}"), tag: tag.clone(), dir, basic: false };
        let old = format!("\n// Gráficos propios, añadidos con SeCaVa Forge.\n{}", said(&names, false)[which]);
        text = text.replacen(&old, "", 1);
    }
    text
}

/// The folder a list of sets says for one, when its book does not.
fn old_dir(text: &str, tag: &str) -> Option<String> {
    let at =
        [format!("gTilesetTiles_{tag}[]"), format!("gMetatiles_{tag}[]")].iter().find_map(|name| text.find(name))?;
    let path = text[at..].split('"').nth(1)?;
    Some(path.rsplit_once('/')?.0.to_string())
}

/// Leaves the engine with the sets the maps are drawn with, and no others. `family`: the ones that may have changed.
pub(super) fn sync(c: &Ctx, family: Option<&mut Family>) -> Result<()> {
    let all = books(c)?;
    let layouts = map::layouts(c)?;
    let is_used = |tag: &str| {
        let sym = format!("gTileset_{tag}");
        layouts.iter().any(|l| l["secondary_tileset"] == sym.as_str() || l["primary_tileset"] == sym.as_str())
    };
    let mut used: Vec<Used> = Vec::new();
    for (tag, book) in &all {
        let names = |dir: String| Names { sym: format!("gTileset_{tag}"), tag: tag.clone(), dir, basic: book.basic };
        let graphics = || c.read(GRAPHICS).map(|b| String::from_utf8_lossy(&b).into_owned());
        let Some(dir) = book.dir.clone().or_else(|| old_dir(&graphics().ok()?, tag)) else { continue };
        if is_used(tag) {
            used.push(Used { names: names(dir), book: book.clone() });
        } else {
            retire(c, &dir, &[])?;
        }
    }
    if let Some(family) = family {
        for s in 0..family.sets.len() {
            let names = family.sets[s].names.clone();
            if !used.iter().any(|u| u.names.tag == names.tag) {
                continue;
            }
            let files = family.files(s)?;
            for (name, bytes) in &files {
                write(c, &format!("{}/{name}", names.dir), bytes)?;
            }
            retire(c, &names.dir, &files.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>())?;
        }
    }

    for (which, rel) in [GRAPHICS, METATILES, HEADERS].into_iter().enumerate() {
        let told: Vec<String> = used.iter().map(|u| said(&u.names, !u.book.clips.is_empty())[which].clone()).collect();
        let text = String::from_utf8_lossy(&c.read(rel)?).into_owned();
        write(c, rel, with(&clean(&text, which, &all), &told.join("\n")).as_bytes())?;
    }
    let moving: Vec<&Used> = used.iter().filter(|u| !u.book.clips.is_empty()).collect();
    let mut code: Vec<String> =
        moving.iter().map(|u| moving::code(&u.names.tag, &u.names.dir, u.names.basic, &u.book.clips)).collect();
    let has = |u: &Used, s: &Screen| u.book.pieces.iter().flat_map(|p| &p.does).any(|what| what == s.does);
    let mut asks: Vec<&Screen> = Vec::new();
    for screen in &SCREENS {
        let there = used.iter().any(|u| has(u, screen));
        if turned(c, screen.file, (screen.game, screen.forge), there, screen.must)? {
            asks.push(screen);
        }
    }
    let seen: Vec<&str> =
        used.iter().filter(|u| asks.iter().any(|s| has(u, s))).map(|u| u.names.sym.as_str()).collect();
    if !seen.is_empty() {
        code.push(screens(&seen, &asks));
    }
    let (file, game, forge) = REFLECTIONS;
    if turned(c, file, (game, forge), !used.is_empty(), false)? {
        code.push(land(&used.iter().map(|u| u.names.sym.as_str()).collect::<Vec<_>>()));
    }
    let include = if code.is_empty() {
        retire_file(c, MOVING)?;
        String::new()
    } else {
        write(
            c,
            MOVING,
            format!("// Hecho por SeCaVa Forge: no lo cambies a mano.\n\n{}", code.join("\n")).as_bytes(),
        )?;
        format!("#include \"{}\"\n", MOVING.trim_start_matches("src/"))
    };
    // Nothing moves in a project that never had anything moving, and its engine may not even have the file.
    if let (true, Ok(bytes)) = (fs::exists(c.path(ANIMS)), c.read(ANIMS)) {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        write(c, ANIMS, with(&page::without(&text, START), &include).as_bytes())?;
    } else if !code.is_empty() {
        return Err(ForgeError::new("tiles_engine_other", ANIMS));
    }
    Ok(())
}

/// Has the engine ask Forge something, or not: how a file of its says it on its own, and how it does with Forge.
/// `must`: without it nothing is made. Whether it asks.
fn turned(c: &Ctx, file: &str, (game, forge): (&str, &str), asks: bool, must: bool) -> Result<bool> {
    let text = match c.read(file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) if !asks || !must => return Ok(false),
        Err(e) => return Err(e),
    };
    // What Forge says may have in it what the game does.
    let plain = text.replacen(forge, game, 1);
    let now = match plain.matches(game).count() {
        1 if asks => plain.replacen(game, forge, 1),
        _ if !asks => plain,
        _ if !must => return Ok(false),
        _ => return Err(ForgeError::new("tiles_engine_other", file)),
    };
    if now != text {
        write(c, file, now.as_bytes())?;
    }
    Ok(asks)
}

/// A file of the engine with a block of Forge's at its end, or as it is with nothing to put.
fn with(text: &str, block: &str) -> String {
    if block.is_empty() {
        return text.to_string();
    }
    let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    format!("{text}{gap}{START}\n{block}{}\n", page::END)
}

fn retire_file(c: &Ctx, rel: &str) -> Result<()> {
    if c.read(rel).is_ok_and(|had| !had.is_empty()) {
        fs::retire(c.path(rel), b"").map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))?;
    }
    Ok(())
}

/// Takes away the files of a set that are not among `kept`: the folder is only Forge's.
pub(super) fn retire(c: &Ctx, dir: &str, kept: &[&str]) -> Result<()> {
    for part in ["", "palettes/", "anim/"] {
        let names = match fs::names(c.path(&format!("{dir}/{part}"))) {
            Err(e) if fs::absent(&e) => continue,
            names => names?,
        };
        for name in names.iter().map(|n| format!("{part}{n}")).filter(|n| !kept.contains(&n.as_str())) {
            retire_file(c, &format!("{dir}/{name}"))?;
        }
    }
    Ok(())
}
