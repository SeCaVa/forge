//! What Forge writes in the engine for the drawings that are the person's own: new people for the maps, new pictures
//! for the trainers, the lists of colours of the people of the game who no longer share theirs, and the last picture
//! of Emerald's credits.
//!
//! Each new person has a number for good, after the ones the engine keeps for whoever changes looks in the middle of
//! a game: those numbers are in the saved games, so they stay where they are. Without anything of the person's, every
//! file is the engine's own again.

use super::berries::{SOIL, SPROUT};
use super::films::own;
use super::people::{INFO, MOVEMENT, OWN, POINTERS};
use super::{moving, Own, Saved, Subject};
use crate::cover::read_indexed;
use crate::cpre::{args, plain, Defs};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::kept::Files;
use crate::page::{without, Page};
use crate::trainers::PICS;
use std::fmt::Write as _;

const START: &str = "// SeCaVa Forge >>> dibujos propios. No lo edites a mano: Forge lo rehace cada vez.";
const EVENTS: &str = "include/constants/event_objects.h";
const TRAINERS: &str = "include/constants/trainers.h";
/// The numbers for the lists of colours: the engine leaves some free between the ones of its people and the ones of
/// the weather.
const TAGS: std::ops::RangeInclusive<i64> = 0x1134..=0x11FD;
/// Lists of colours the person can add: the engine counts all there are with a single byte.
const LISTS: usize = 150;
/// New people, and new pictures of trainers, that fit in the game.
pub(super) const PEOPLE: usize = 100;
pub(super) const FACES: usize = 90;
/// Numbers for whoever changes looks in the middle of a game.
const CHANGING: i64 = 16;
/// The poses of a new person: standing and walking.
pub(super) const POSES: usize = 9;

/// Where the drawing of a new person is, with its colours inside.
pub(super) fn person_png(id: &str) -> String {
    format!("graphics/object_events/pics/people/forge/{}.png", id.to_lowercase())
}

/// Where the picture of a new trainer is, with its colours inside.
pub(super) fn face_png(id: &str) -> String {
    format!("graphics/trainers/front_pics/forge/{}.png", id.to_lowercase())
}

/// Where the colours are of somebody of the game who no longer shares them.
pub(super) fn colours_pal(id: &str) -> String {
    format!("graphics/object_events/palettes/forge/{}.pal", id.to_lowercase())
}

/// Where the colours are of what grows from a berry, when they are its own.
pub(super) fn tree_pal(key: &str) -> String {
    format!("graphics/object_events/palettes/forge/berries/{}.pal", key.to_lowercase())
}

/// What the engine knows those colours by. No list of anybody else begins with `__`.
fn tree_tag(key: &str) -> String {
    format!("__{}", key.to_uppercase())
}

fn page(rel: &'static str, text: &str) -> Page {
    Page::new(rel, text, START, "drawing_engine")
}

/// The names of the lists of colours to add. No name of a person's begins with `_`.
fn lists(saved: &Saved) -> Vec<String> {
    saved.people.iter().map(|p| p.id.clone()).chain(saved.apart.keys().map(|id| format!("_{id}"))).collect()
}

fn block(lines: impl IntoIterator<Item = String>) -> Vec<String> {
    lines.into_iter().collect()
}

/// The numbers the engine gives its people: the one after the last, and the first of the ones that change looks.
struct Numbers {
    count: i64,
    changing: i64,
}

impl Numbers {
    /// The number of the first new person.
    fn first(&self) -> i64 {
        self.count.max(self.changing + CHANGING)
    }
}

const COUNT: &str = "NUM_OBJ_EVENT_GFX";
const VARS: &str = "#define OBJ_EVENT_GFX_VARS";

fn numbers(page: &Page) -> Result<(Numbers, usize)> {
    let bad = || ForgeError::new("drawing_engine", EVENTS);
    let last = page.find(0, |l| l.split(',').next() == Some(COUNT))?;
    let first = page.lines[..last].iter().rposition(|l| l.trim_start().starts_with("enum")).ok_or_else(bad)?;
    let mut defs = Defs::default();
    let list = defs.read(&page.lines[first + 1..last].join("\n"));
    let mut next = 0;
    for one in args(list.trim_start().trim_start_matches('{')) {
        next = 1 + match one.split_once('=') {
            Some((_, n)) => defs.number(n).ok_or_else(bad)?,
            None => next,
        };
    }
    let at = page.find(last, |l| l.starts_with(VARS))?;
    defs.read(&format!("#define {COUNT} {next}\n"));
    let changing = defs.number(page.lines[at].trim()[VARS.len()..].trim()).ok_or_else(bad)?;
    Ok((Numbers { count: next, changing }, at))
}

fn in_events(text: &str, saved: &Saved) -> Result<(String, Numbers)> {
    let mut page = page(EVENTS, text);
    let (numbers, at) = numbers(&page)?;
    let (lists, mut below) = (lists(saved), Vec::new());
    if !saved.people.is_empty() {
        below = block([
            "#undef OBJ_EVENT_GFX_VARS".to_string(),
            format!("#define OBJ_EVENT_GFX_VARS ({})", numbers.changing),
        ]);
    }
    if !lists.is_empty() || !saved.trees.is_empty() {
        let defs = Defs::default();
        let taken: Vec<i64> = page
            .lines
            .iter()
            .filter_map(|l| l.trim().strip_prefix("#define OBJ_EVENT_PAL_TAG_")?.split_once(' '))
            .filter_map(|(_, n)| defs.number(plain(n).trim()))
            .collect();
        let mut free = TAGS.filter(|n| !taken.contains(n));
        if lists.len() > LISTS {
            return Err(full());
        }
        let trees: Vec<String> = saved.trees.iter().map(|key| tree_tag(key)).collect();
        for id in lists.iter().chain(&trees) {
            let n = free.next().ok_or_else(full)?;
            below.push(format!("#define OBJ_EVENT_PAL_TAG_FORGE_{id} {n:#06X}"));
        }
        page.put(at + 1, &below);
    }
    if !saved.people.is_empty() {
        let at = page.find(0, |l| l.split(',').next() == Some(COUNT))?;
        let mut people: Vec<&Own> = saved.people.iter().collect();
        people.sort_by_key(|p| p.slot);
        let one = |p: &&Own| format!("    OBJ_EVENT_GFX_FORGE_{} = {},", p.id, numbers.first() + p.slot as i64);
        page.put(at, &block(people.iter().map(one)));
    }
    Ok((page.text(), numbers))
}

fn full() -> ForgeError {
    ForgeError::new("drawing_full", LISTS.to_string())
}

fn in_pointers(text: &str, saved: &Saved, numbers: &Numbers) -> Result<String> {
    let mut page = page(POINTERS, text);
    let table = page.find(0, |l| l.contains("gObjectEventGraphicsInfoPointers["))?;
    let end = page.find(table, |l| l == "};")?;
    if let Some(last) = saved.people.iter().map(|p| p.slot as i64).max() {
        let first = numbers.first();
        // Every number has somebody: the engine does not look whether there is anybody before it draws them.
        let nobody = "&gObjectEventGraphicsInfo_NinjaBoy";
        let mut rows = Vec::new();
        if first > numbers.count {
            rows.push(format!("    [{} ... {}] = {nobody},", numbers.count, first - 1));
        }
        for n in 0..=last {
            rows.push(match saved.people.iter().find(|p| p.slot as i64 == n) {
                Some(p) => format!("    [OBJ_EVENT_GFX_FORGE_{0}] = &gObjectEventGraphicsInfo_Forge_{0},", p.id),
                None => format!("    [{}] = {nobody},", first + n),
            });
        }
        page.put(end, &rows);
        let one =
            |p: &Own| format!("extern const struct ObjectEventGraphicsInfo gObjectEventGraphicsInfo_Forge_{};", p.id);
        page.put(table, &block(saved.people.iter().map(one)));
    }
    Ok(page.text())
}

/// The people of the game with colours of their own say so.
fn in_info(text: &str, saved: &Saved) -> Result<String> {
    let mut page = page(INFO, text);
    for (id, list) in &saved.apart {
        for who in list.keys() {
            let start = page.find(0, |l| {
                l.split_whitespace().any(|w| w == who) && l.contains('=') && l.contains("ObjectEventGraphicsInfo ")
            })?;
            let at = page.find(start, |l| l.starts_with(".paletteTag") || l == "};")?;
            let line = page.lines[at].clone();
            let Some((before, _)) = line.split_once('=') else {
                return Err(ForgeError::new("drawing_engine", format!("{INFO}: {who}")));
            };
            page.swap(at, &[format!("{before}= OBJ_EVENT_PAL_TAG_FORGE__{id},")]);
        }
    }
    Ok(page.text())
}

fn in_movement(text: &str, saved: &Saved) -> Result<String> {
    let mut page = page(MOVEMENT, text);
    let after = page.find(0, |l| l.ends_with("object_event_graphics_info_followers.h\""))?;
    let at = page.find(after, |l| l.starts_with("{gObjectEventPal_Substitute"))?;
    let lists = lists(saved);
    if !lists.is_empty() {
        let row = |id: &String| format!("    {{gObjectEventPal_Forge_{id}, OBJ_EVENT_PAL_TAG_FORGE_{id}}},");
        page.put(at, &block(lists.iter().map(row)));
        let own = OWN.strip_prefix("src/").unwrap_or(OWN);
        page.put(after + 1, &[format!("#include \"{own}\"")]);
    }
    if !saved.trees.is_empty() {
        planted(&mut page, saved)?;
    }
    if moving::some(&saved.people).next().is_some() {
        goes_on(&mut page)?;
    }
    Ok(page.text())
}

/// What moves by itself is never left still: it goes on while somebody speaks, and with the menu open.
fn goes_on(page: &mut Page) -> Result<()> {
    let at = page.find(0, |l| l.starts_with("static void UpdateObjectEventSpriteAnimPause(") && !l.ends_with(';'))?;
    let end = page.find(at, |l| l == "}")?;
    page.put(end, &["    if (Forge_GoesOn(sprite))".into(), "        sprite->animPaused = FALSE;".into()]);
    Ok(())
}

/// The engine asks Forge which colours what grows there has.
fn planted(page: &mut Page, saved: &Saved) -> Result<()> {
    const ASKS: &str = "UpdateSpritePalette(";
    let at = page.find(0, |l| l.starts_with(ASKS) && l.contains("berryTreePaletteSlotTable[berryStage]"))?;
    let before = page.lines[..at].iter().rposition(|l| l.starts_with("static void SetBerryTreeGraphicsById("));
    let line = page.lines[at].trim();
    let list = line.strip_prefix(ASKS).and_then(|l| l.strip_suffix(", sprite);"));
    let (Some(start), Some(list)) = (before, list) else {
        return Err(ForgeError::new("drawing_engine", format!("{MOVEMENT}: {line}")));
    };
    page.swap(at, &[format!("    {ASKS}Forge_BerryColours(berryId, berryStage, {list}), sprite);")]);
    let mut code = Vec::new();
    for key in &saved.trees {
        let rel = tree_pal(key);
        code.push(format!("static const u16 sForgeBerryPal_{key}[] = INCGFX_U16(\"{rel}\", \".gbapal\");"));
    }
    let list = |key: &str| format!("{{sForgeBerryPal_{key}, OBJ_EVENT_PAL_TAG_FORGE_{}}}", tree_tag(key));
    // The soil and the sprout are the same whatever was planted.
    let shared: Vec<(usize, &str)> =
        [SOIL, SPROUT].into_iter().enumerate().filter(|(_, key)| saved.trees.contains(*key)).collect();
    let trees: Vec<&String> = saved.trees.iter().filter(|key| *key != SOIL && *key != SPROUT).collect();
    code.push(String::new());
    for (_, key) in &shared {
        code.push(format!("static const struct SpritePalette sForgeBerry_{key} = {};", list(key)));
    }
    if !trees.is_empty() {
        code.push("static const struct".into());
        code.extend(
            ["{", "    const struct SpriteFrameImage *images;", "    struct SpritePalette colours;"].map(String::from),
        );
        code.extend(["} sForgeBerryTrees[] =", "{"].map(String::from));
        code.extend(trees.iter().map(|key| format!("    {{gPicTable_{key}, {}}},", list(key))));
        code.push("};".into());
    }
    code.push(String::new());
    code.push("static const struct SpritePalette *Forge_BerryColours(u32 berryId, u32 stage, const struct SpritePalette *engine)".into());
    code.push("{".into());
    for (day, key) in &shared {
        code.push(format!("    if (stage == {day})\n        return &sForgeBerry_{key};"));
    }
    if !trees.is_empty() {
        let look = "    for (u32 i = 0; stage > 1 && i < ARRAY_COUNT(sForgeBerryTrees); i++)\n    {\n        \
                    if (sForgeBerryTrees[i].images == gBerries[berryId].berryTreePicTable)\n            \
                    return &sForgeBerryTrees[i].colours;\n    }";
        code.push(look.into());
    }
    code.push("    return engine;\n}\n".into());
    page.put(start, &block(code.join("\n").lines().map(str::to_string)));
    Ok(())
}

/// The drawings of the new people, how they move, and the lists of colours.
fn own_people(f: &Files, saved: &Saved) -> Result<String> {
    let mut s = String::from("// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.\n");
    for id in saved.apart.keys() {
        let rel = colours_pal(id);
        let _ = writeln!(s, "\nconst u16 gObjectEventPal_Forge__{id}[] = INCGFX_U16(\"{rel}\", \".gbapal\");");
    }
    for p in &saved.people {
        let (id, rel) = (&p.id, person_png(&p.id));
        let img = read_indexed(&f.bytes(&rel)?, &rel).map_err(|e| f.bad(e.detail))?;
        let (w, h) = (img.w / p.moving.as_ref().map_or(POSES, |m| m.poses), img.h);
        let (across, down) = (w / 8, h / 8);
        let _ = write!(
            s,
            "\n// {name}\n\
             const u32 gObjectEventPic_Forge_{id}[] = INCGFX_U32(\"{rel}\", \".4bpp\", \"-mwidth {across} -mheight {down}\");\n\
             const u16 gObjectEventPal_Forge_{id}[] = INCGFX_U16(\"{rel}\", \".gbapal\");\n\n\
             static const struct SpriteFrameImage sPicTable_Forge_{id}[] = {{\n    \
                 overworld_ascending_frames(gObjectEventPic_Forge_{id}, {across}, {down}),\n\
             }};\n",
            name = p.name,
        );
        // A thing does not turn to whoever speaks to it, leaves no tracks and is drawn with its own shadow.
        let (shadow, thing, tracks, anims) = match &p.moving {
            Some(moving) => {
                s.push_str(&moving::table(id, moving));
                ("NONE", "TRUE", "NONE", format!("Forge_{id}"))
            }
            None => ("M", "FALSE", "FOOT", "Standard".to_string()),
        };
        let _ = write!(
            s,
            "\nconst struct ObjectEventGraphicsInfo gObjectEventGraphicsInfo_Forge_{id} = {{\n    \
                 .tileTag = TAG_NONE,\n    \
                 .paletteTag = OBJ_EVENT_PAL_TAG_FORGE_{id},\n    \
                 .reflectionPaletteTag = OBJ_EVENT_PAL_TAG_NONE,\n    \
                 .size = {size},\n    \
                 .width = {w},\n    \
                 .height = {h},\n    \
                 .paletteSlot = PALSLOT_NPC_1,\n    \
                 .shadowSize = SHADOW_SIZE_{shadow},\n    \
                 .inanimate = {thing},\n    \
                 .tracks = TRACKS_{tracks},\n    \
                 .oam = &gObjectEventBaseOam_{w}x{h},\n    \
                 .subspriteTables = sOamTables_{w}x{h},\n    \
                 .anims = sAnimTable_{anims},\n    \
                 .images = sPicTable_Forge_{id},\n\
             }};\n",
            size = w * h / 2,
        );
    }
    s.push_str(&moving::asked(&saved.people));
    Ok(s)
}

fn in_trainers(text: &str, saved: &Saved) -> Result<String> {
    let mut page = page(TRAINERS, text);
    let at = page.find(0, |l| l.split(',').next() == Some("TRAINER_PIC_COUNT"))?;
    if !saved.faces.is_empty() {
        page.put(at, &block(saved.faces.iter().map(|p| format!("    TRAINER_PIC_FORGE_{},", p.id))));
    }
    Ok(page.text())
}

fn in_pictures(text: &str, saved: &Saved) -> Result<String> {
    let mut page = page(PICS, text);
    let table = page.find(0, |l| l.starts_with("const struct TrainerPicInfo gTrainerPicInfo["))?;
    let end = page.find(table, |l| l == "};")?;
    if !saved.faces.is_empty() {
        let row = |p: &Own| {
            let id = &p.id;
            [
                format!("    [TRAINER_PIC_FORGE_{id}] ="),
                "    {".to_string(),
                format!(
                    "        .frontPic = TRAINER_FRONT_PIC(gTrainerFrontPic_Forge_{id}, gTrainerPalette_Forge_{id}),"
                ),
                "    },".to_string(),
            ]
        };
        page.put(end, &block(saved.faces.iter().flat_map(row)));
        let files = |p: &Own| {
            let (id, rel) = (&p.id, face_png(&p.id));
            [
                format!("const u32 gTrainerFrontPic_Forge_{id}[] = INCGFX_U32(\"{rel}\", \".4bpp.smol\");"),
                format!("const u16 gTrainerPalette_Forge_{id}[] = INCGFX_U16(\"{rel}\", \".gbapal\");"),
            ]
        };
        page.put(table, &block(saved.faces.iter().flat_map(files)));
    }
    Ok(page.text())
}

/// Where Emerald's credits are.
const CREDITS: &str = "src/credits.c";

/// A picture of the credits that has files of its own when it is the person's.
struct Screen {
    /// Its name in the films, and in the code.
    id: &'static str,
    name: &'static str,
    /// The last thing the engine does to put its own there.
    after: &'static str,
    /// Which sixteen colours of the screen it has.
    slot: usize,
}

const SCREENS: [Screen; 2] = [
    // The engine has its files in the screen where the first Pokémon is chosen too.
    Screen {
        id: "credits_meadow",
        name: "Meadow",
        after: "LoadPalette(gBirchBagGrass_Pal + 1, BG_PLTT_ID(0) + 1, PLTT_SIZEOF(2 * 16 - 1));",
        slot: 1,
    },
    // The engine puts it together in its code, square by square.
    Screen { id: "the_end", name: "TheEnd", after: "DrawTheEnd(0x3800, 0);", slot: 0 },
];

/// The person's is put over the engine's, that is written there anyway.
fn in_credits(text: &str, screens: &[&Screen]) -> Result<String> {
    let mut page = page(CREDITS, text);
    for Screen { id, name, after, slot } in screens {
        let at = page.find(0, |l| l == *after)?;
        let before = page.lines[..at].iter().rposition(|l| l.starts_with("static void "));
        let start = before.ok_or_else(|| ForgeError::new("drawing_engine", CREDITS))?;
        page.put(at + 1, &[format!("        Forge_Draw{name}();")]);
        let [png, map, pal] = own(id);
        let code = format!(
            "static const u32 sForge{name}_Gfx[] = INCGFX_U32(\"{png}\", \".4bpp.smol\");\n\
             static const u16 sForge{name}_Pal[] = INCGFX_U16(\"{pal}\", \".gbapal\");\n\
             static const u16 sForge{name}_Map[] = INCBIN_U16(\"{map}\");\n\n\
             static void Forge_Draw{name}(void)\n\
             {{\n    \
                 DecompressDataWithHeaderVram(sForge{name}_Gfx, (void *)VRAM);\n    \
                 LoadPalette(sForge{name}_Pal, BG_PLTT_ID({slot}), sizeof(sForge{name}_Pal));\n    \
                 CpuCopy16(sForge{name}_Map, (void *)(VRAM + 0x3800), sizeof(sForge{name}_Map));\n\
             }}\n"
        );
        page.put(start, &block(code.lines().map(str::to_string)));
    }
    Ok(page.text())
}

/// Leaves those of the credits with the person's picture, or as the engine has them.
fn ending(f: &Files, saved: &Saved) -> Result<()> {
    let own: Vec<&Screen> =
        SCREENS.iter().filter(|s| saved.changed.contains(&Subject::Film { id: s.id.into() })).collect();
    let Some(bytes) = f.maybe(CREDITS)? else {
        return if own.is_empty() { Ok(()) } else { Err(f.bad(CREDITS)) };
    };
    let now = String::from_utf8(bytes).map_err(|_| f.bad(CREDITS))?;
    let text = without(&now, START);
    f.write(CREDITS, if own.is_empty() { text } else { in_credits(&text, &own)? }.as_bytes())
}

/// Where the engine says whether the first Pokémon goes behind the hero.
const WORLD: &str = "include/config/overworld.h";
const FOLLOW: &str = "OW_FOLLOWERS_ENABLED";
/// Without the drawings of the Pokémon on the maps there is nobody to go behind.
const WALKERS: &str = "OW_POKEMON_OBJECT_EVENTS";

/// The value of a setting of the engine that is said in a line of its own.
fn setting(text: &str, name: &str) -> Option<bool> {
    let said =
        |l: &str| l.trim().strip_prefix("#define ")?.trim().strip_prefix(name)?.split_whitespace().next().map(on);
    fn on(word: &str) -> bool {
        matches!(word, "TRUE" | "1")
    }
    text.lines().find_map(said)
}

/// Whether the first Pokémon goes behind the hero in the engine as it came. `None` if it does not know how.
pub(super) fn follows(f: &Files) -> Result<Option<bool>> {
    let Some(bytes) = f.maybe(WORLD)? else { return Ok(None) };
    let text = without(&String::from_utf8(bytes).map_err(|_| f.bad(WORLD))?, START);
    Ok(setting(&text, FOLLOW).filter(|_| setting(&text, WALKERS) == Some(true)))
}

/// Has the first Pokémon go behind the hero, or not, if the person wants something else than the engine.
fn walking(f: &Files, saved: &Saved) -> Result<()> {
    let Some(bytes) = f.maybe(WORLD)? else {
        return if saved.follow.is_some() { Err(f.bad(WORLD)) } else { Ok(()) };
    };
    let now = String::from_utf8(bytes).map_err(|_| f.bad(WORLD))?;
    let mut text = without(&now, START);
    if let Some(on) = saved.follow {
        let mut page = page(WORLD, &text);
        let at = page.find(0, |l| setting(l, FOLLOW).is_some())?;
        page.swap(at, &[format!("#define {FOLLOW} {}", if on { "TRUE" } else { "FALSE" })]);
        text = page.text();
    }
    f.write(WORLD, text.as_bytes())
}

const TOUCHED: [&str; 6] = [EVENTS, POINTERS, INFO, MOVEMENT, TRAINERS, PICS];

/// The engine has every place Forge writes in: there can be new people and new pictures.
pub(super) fn available(f: &Files) -> Result<bool> {
    let _kept = fs::warm(f.host, f.root, &TOUCHED);
    let mut texts = Vec::new();
    for rel in TOUCHED {
        match f.maybe(rel)?.map(String::from_utf8) {
            Some(Ok(text)) => texts.push(without(&text, START)),
            _ => return Ok(false),
        }
    }
    Ok(made(&texts, &Saved::default()).is_ok())
}

/// The six files with what is the person's in them.
fn made(texts: &[String], saved: &Saved) -> Result<Vec<String>> {
    let (events, numbers) = in_events(&texts[0], saved)?;
    Ok(vec![
        events,
        in_pointers(&texts[1], saved, &numbers)?,
        in_info(&texts[2], saved)?,
        in_movement(&texts[3], saved)?,
        in_trainers(&texts[4], saved)?,
        in_pictures(&texts[5], saved)?,
    ])
}

/// Leaves the engine with what is the person's, and nothing more.
pub(super) fn write(f: &Files, saved: &Saved) -> Result<()> {
    let _kept = fs::warm(f.host, f.root, &[&TOUCHED[..], &[CREDITS, WORLD]].concat());
    ending(f, saved)?;
    walking(f, saved)?;
    super::world::write(f, saved)?;
    let own = !saved.people.is_empty() || !saved.apart.is_empty();
    let any = own || !saved.faces.is_empty() || !saved.trees.is_empty();
    if !any && !available(f)? {
        // An engine without these places has nothing of Forge's to take back.
        return Ok(());
    }
    let mut texts = Vec::new();
    for rel in TOUCHED {
        texts.push(without(&f.text(rel)?, START));
    }
    let made = if any { made(&texts, saved)? } else { texts };
    if own {
        f.write(OWN, own_people(f, saved)?.as_bytes())?;
    } else {
        f.retire(OWN)?;
    }
    for (rel, text) in TOUCHED.iter().zip(&made) {
        f.write(rel, text.as_bytes())?;
    }
    Ok(())
}
