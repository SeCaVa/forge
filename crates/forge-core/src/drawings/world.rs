//! What Forge writes in the engine for the drawings of the world that go in a picture of their own: the balls that are
//! thrown, the ones that say how many there are left in a battle, the balloons over the heads of people and the tall
//! grass. The engine paints some of them with the colours of its people, or does not have all of their poses.
//! The two balls that come before a battle too: they have the colours of the black that closes the screen behind them.
//! And the trainer card, when it takes more squares than the engine gets ready for.
//!
//! Without any of them every file is the engine's own again.

use super::films::{drawn, held, how_many, strip, strips};
use super::{Saved, Subject};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::kept::Files;
use crate::page::{without, Page};
use crate::project::{kind_of, Game};

const START: &str = "// SeCaVa Forge >>> dibujos del mundo. No lo edites a mano: Forge lo rehace cada vez.";
const BALLS: &str = "src/pokeball.c";
const TEAM: &str = "src/battle_interface.c";
const BALLOONS: &str = "src/trainer_see.c";
const EFFECTS: &str = "src/field_effect_helpers.c";
const CARD: &str = "src/trainer_card.c";
const BEFORE: &str = "src/battle_transition.c";
const TOUCHED: [&str; 6] = [BALLS, TEAM, BALLOONS, EFFECTS, CARD, BEFORE];

/// The numbers for the lists of colours: none of the engine's is there.
const TAGS: u32 = 0x10F0;

/// How long a balloon is there, in frames of the game: while it opens, twice, and once it is out.
const OPENING: usize = 4;
const BALLOON: usize = 60;

struct Balloon {
    id: &'static str,
    /// What shows it in the engine, and what it calls it.
    function: &'static str,
    effect: &'static str,
    /// How near it is.
    near: &'static str,
    /// When it is not one of these.
    unless: Option<&'static str>,
}

const ABOVE: [Balloon; 5] = [
    Balloon {
        id: "balloon_surprise",
        function: "FldEff_ExclamationMarkIcon",
        effect: "FLDEFF_EXCLAMATION_MARK_ICON",
        near: "0x53",
        unless: None,
    },
    Balloon {
        id: "balloon_doubt",
        function: "FldEff_QuestionMarkIcon",
        effect: "FLDEFF_QUESTION_MARK_ICON",
        near: "0x52",
        // The Pokémon that goes behind has balloons of its own, and asks for them here.
        unless: Some("gFieldEffectArguments[7] >= 0"),
    },
    Balloon {
        id: "balloon_heart",
        function: "FldEff_HeartIcon",
        effect: "FLDEFF_HEART_ICON",
        near: "0x52",
        unless: None,
    },
    Balloon {
        id: "balloon_shock",
        function: "FldEff_DoubleExclMarkIcon",
        effect: "FLDEFF_DOUBLE_EXCL_MARK_ICON",
        near: "0x53",
        unless: None,
    },
    Balloon { id: "balloon_cross", function: "FldEff_XIcon", effect: "FLDEFF_X_ICON", near: "0x53", unless: None },
];

fn block(code: &str) -> Vec<String> {
    code.lines().map(str::to_string).collect()
}

/// The picture of one of them and its colours, in the code.
fn picture(id: &str, how: &str) -> String {
    let rel = strip(id);
    format!(
        "static const u32 sForgeGfx_{id}[] = INCGFX_U32(\"{rel}\", \"{how}\");\n\
         static const u16 sForgePal_{id}[] = INCGFX_U16(\"{rel}\", \".gbapal\");\n"
    )
}

/// The ones that are thrown. The engine puts the same open one over the third pose of some of them: not over these.
fn in_balls(page: &mut Page, ids: &[&str]) -> Result<()> {
    const PUTS: &str = "void LoadBallGfx(";
    let mut names = Vec::new();
    for id in ids {
        let name = id.trim_start_matches("ball_");
        let engine = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let (gfx, pal) = (format!("gBallGfx_{engine},"), format!("gBallPal_{engine})"));
        let at = page.find(0, |l| l.starts_with("POKE_BALL_SPRITE(") && l.contains(&gfx) && l.contains(&pal))?;
        let line = page.lines[at].replace(&gfx, &format!("sForgeGfx_{id},")).replace(&pal, &format!("sForgePal_{id})"));
        page.swap(at, &[line]);
        names.push(format!("ballId == BALL_{}", name.to_uppercase()));
    }
    let at = page.find(0, |l| l.starts_with(PUTS) && !l.ends_with(';'))?;
    let at = page.find(at, |l| l == "switch (ballId)")?;
    page.put(at, &block(&format!("    if ({})\n        return;\n", names.join("\n     || "))));
    let at = page.find(0, |l| l.starts_with("const struct PokeBallSprite gPokeBalls["))?;
    let code: String = ids.iter().map(|id| picture(id, ".4bpp.smol")).collect();
    page.put(at, &block(&code));
    Ok(())
}

/// The ones that say how many each one has left. The engine paints the bars of life with the same colours.
fn in_team(page: &mut Page, id: &str) -> Result<()> {
    let at = page.find(0, |l| l == "gBattleInterface_BallDisplayPal, TAG_STATUS_SUMMARY_BALLS_PAL")?;
    page.swap(at, &[format!("    sForgePal_{id}, TAG_STATUS_SUMMARY_BALLS_PAL")]);
    let sheet = "&gHealthboxElementsGfxTable[HEALTHBOX_GFX_STATUS_BALL], 0x80, TAG_STATUS_SUMMARY_BALLS_TILE";
    let at = page.find(0, |l| l == sheet)?;
    page.swap(at, &[format!("    sForgeGfx_{id}, 0x80, TAG_STATUS_SUMMARY_BALLS_TILE")]);
    let at = page.find(0, |l| l.starts_with("static const struct SpritePalette sStatusSummaryBallsSpritePal"))?;
    page.put(at, &block(&picture(id, ".4bpp")));
    Ok(())
}

/// How the poses of a balloon go one after another. It always ends in the last one. The ones before it that are still
/// the game's are not seen: they are its whole balloon, and not one that opens.
fn opening(drawn: &[usize]) -> Vec<(usize, usize)> {
    const OUT: usize = 2;
    let mut all: Vec<(usize, usize)> = (0..OUT).filter(|n| drawn.contains(n)).map(|n| (n, OPENING)).collect();
    all.push((OUT, BALLOON - OPENING * all.len()));
    all
}

fn in_balloons(page: &mut Page, all: &[(&Balloon, Vec<usize>)]) -> Result<()> {
    for (balloon, _) in all {
        let Balloon { id, function, effect, near, unless } = balloon;
        let head = format!("u8 {function}(void)");
        let at = page.find(0, |l| l == head)?;
        let at = page.find(at, |l| l == "{")?;
        let when = unless.map(|what| format!("!({what}) && ")).unwrap_or_default();
        let call = format!("Forge_ShowBalloon(&sForgeBalloon_{id}, &sForgeColours_{id}, {effect}, {near})");
        page.put(at + 1, &block(&format!("    if ({when}{call})\n        return 0;\n")));
    }
    let mut code = String::from("#include \"field_weather.h\"\n\n");
    for (balloon, drawn) in all {
        let id = balloon.id;
        let n = ABOVE.iter().position(|b| b.id == id).unwrap() as u32;
        let tag = TAGS + 1 + n;
        let steps: String =
            opening(drawn).iter().map(|(pose, frames)| format!("    ANIMCMD_FRAME({pose}, {frames}),\n")).collect();
        code += &picture(id, ".4bpp");
        code += &format!(
            "\nstatic const struct SpriteFrameImage sForgeImages_{id}[] =\n\
             {{\n    \
                 overworld_frame(sForgeGfx_{id}, 2, 2, 0),\n    \
                 overworld_frame(sForgeGfx_{id}, 2, 2, 1),\n    \
                 overworld_frame(sForgeGfx_{id}, 2, 2, 2),\n\
             }};\n\n\
             static const union AnimCmd sForgeAnim_{id}[] =\n\
             {{\n{steps}    \
                 ANIMCMD_END\n\
             }};\n\n\
             static const union AnimCmd *const sForgeAnims_{id}[] =\n\
             {{\n    \
                 sForgeAnim_{id}\n\
             }};\n\n\
             static const struct SpritePalette sForgeColours_{id} = {{sForgePal_{id}, {tag:#06X}}};\n\n\
             static const struct SpriteTemplate sForgeBalloon_{id} =\n\
             {{\n    \
                 .tileTag = TAG_NONE,\n    \
                 .paletteTag = {tag:#06X},\n    \
                 .oam = &sOamData_Icons,\n    \
                 .anims = sForgeAnims_{id},\n    \
                 .images = sForgeImages_{id},\n    \
                 .callback = SpriteCB_TrainerIcons\n\
             }};\n\n"
        );
    }
    // With no room for one more list of colours, the engine shows its own.
    code += "static bool32 Forge_ShowBalloon(const struct SpriteTemplate *balloon, const struct SpritePalette *colours, u32 effect, u32 near)\n\
             {\n    \
                 u32 id, slot = IndexOfSpritePaletteTag(colours->tag);\n\n    \
                 if (slot == 0xFF)\n    \
                 {\n        \
                     slot = LoadSpritePalette(colours);\n        \
                     if (slot == 0xFF)\n            \
                         return FALSE;\n        \
                     UpdateSpritePaletteWithWeather(slot, FALSE);\n    \
                 }\n    \
                 id = CreateSpriteAtEndUnchecked(balloon, 0, 0, near);\n    \
                 if (id != MAX_SPRITES)\n        \
                     SetIconSpriteData(&gSprites[id], effect, 0);\n    \
                 return TRUE;\n\
             }\n";
    let at = page.find(0, |l| l == format!("u8 {}(void)", ABOVE[0].function))?;
    page.put(at, &block(&code));
    Ok(())
}

/// The tall grass around the feet of whoever walks in it. The engine paints with the same colours all that grows, and
/// the water.
fn in_effects(page: &mut Page, id: &str) -> Result<()> {
    const ASKS: &str = "gFieldEffectObjectTemplatePointers[FLDEFFOBJ_TALL_GRASS]";
    let start = page.find(0, |l| l == "u32 FldEff_TallGrass(void)")?;
    let at = page.find(start, |l| l.contains(ASKS))?;
    let line = page.lines[at].replace(ASKS, "Forge_TallGrass()");
    page.swap(at, &[line]);
    let tag = TAGS;
    let code = format!(
        "{}\n\
         static const struct SpriteFrameImage sForgeImages_{id}[] =\n\
         {{\n    \
             overworld_ascending_frames(sForgeGfx_{id}, 2, 2),\n\
         }};\n\n\
         static const union AnimCmd sForgeAnim_{id}[] =\n\
         {{\n    \
             ANIMCMD_FRAME(1, 10),\n    \
             ANIMCMD_FRAME(2, 10),\n    \
             ANIMCMD_FRAME(3, 10),\n    \
             ANIMCMD_FRAME(4, 10),\n    \
             ANIMCMD_FRAME(0, 10),\n    \
             ANIMCMD_END,\n\
         }};\n\n\
         static const union AnimCmd *const sForgeAnims_{id}[] =\n\
         {{\n    \
             sForgeAnim_{id},\n\
         }};\n\n\
         static const struct SpritePalette sForgeColours_{id} = {{sForgePal_{id}, {tag:#06X}}};\n\n\
         static const struct SpriteTemplate *Forge_TallGrass(void)\n\
         {{\n    \
             static const struct OamData oam =\n    \
             {{\n        \
                 .shape = SPRITE_SHAPE(16x16),\n        \
                 .size = SPRITE_SIZE(16x16),\n        \
                 .priority = 2,\n    \
             }};\n    \
             static const struct SpriteTemplate grass =\n    \
             {{\n        \
                 .tileTag = TAG_NONE,\n        \
                 .paletteTag = {tag:#06X},\n        \
                 .oam = &oam,\n        \
                 .anims = sForgeAnims_{id},\n        \
                 .images = sForgeImages_{id},\n        \
                 .callback = UpdateTallGrassFieldEffect,\n    \
             }};\n    \
             u32 slot = IndexOfSpritePaletteTag(FLDEFF_PAL_TAG_GENERAL_1);\n\n    \
             // The engine has just put its own colours there for this grass.\n    \
             if (slot != 0xFF)\n        \
                 FieldEffectFreePaletteIfUnused(slot);\n    \
             if (IndexOfSpritePaletteTag(grass.paletteTag) == 0xFF)\n    \
             {{\n        \
                 slot = LoadSpritePalette(&sForgeColours_{id});\n        \
                 if (slot == 0xFF)\n            \
                     return {ASKS};\n        \
                 UpdateSpritePaletteWithWeather(slot, FALSE);\n    \
             }}\n    \
             return &grass;\n\
         }}\n",
        picture(id, ".4bpp")
    );
    page.put(start, &block(&code));
    Ok(())
}

/// The ones that are seen before a battle: the ball that rolls from side to side, and the one as big as the screen.
const ROLLS: &str = "battle_ball";
const BIG: &str = "battle_big_ball";

/// The engine paints both with a list that is also the black they leave behind, and the one of other ways to come into
/// a battle. Each one brings its own instead. The big one goes in the picture and the map of the engine.
fn in_before(page: &mut Page, ids: &[&str]) -> Result<()> {
    let own = |id: &str, rel: &str| format!("static const u16 sForgePal_{id}[] = INCGFX_U16(\"{rel}\", \".gbapal\");");
    if ids.contains(&ROLLS) {
        const PICTURE: &str = "\"graphics/battle_transitions/pokeball.png\"";
        let rel = strip(ROLLS);
        let at = page.find(0, |l| l.starts_with("static const u8 sPokeball_Gfx[] =") && l.contains(PICTURE))?;
        let line = page.lines[at].replace(PICTURE, &format!("\"{rel}\""));
        page.swap(at, &[line]);
        let at = page.find(0, |l| l.starts_with("const struct SpritePalette gSpritePalette_Pokeball = {"))?;
        let line = page.lines[at].replace("{sFieldEffectPal_Pokeball,", &format!("{{sForgePal_{ROLLS},"));
        page.swap(at, &[own(ROLLS, &rel), line]);
    }
    if ids.contains(&BIG) {
        let at = page.find(0, |l| l == "static bool8 BigPokeball_Init(struct Task *task)")?;
        let at = page.find(at, |l| l.starts_with("LoadPalette(sFieldEffectPal_Pokeball,"))?;
        let line = page.lines[at].replace("sFieldEffectPal_Pokeball", &format!("sForgePal_{BIG}"));
        page.swap(at, &[line]);
        let at = page.find(0, |l| l.starts_with("static const u16 sBigPokeball_Tilemap[] ="))?;
        page.put(at, &[own(BIG, "graphics/battle_transitions/big_pokeball.png")]);
    }
    Ok(())
}

/// The sides of the trainer card, that are made with the squares of the same picture.
const SIDES: [&str; 4] = ["card_front", "card_back", "card_behind", "card_link"];
/// The squares of it that the engine takes to the screen, and the bytes of each.
const CARRIED: usize = 192;
const SQUARE: usize = 32;

/// The engine only takes to the screen the first squares of the card, that are not even enough for its two sides drawn
/// again. After them it has the badges, the party and the person, but what is between them and behind is empty: the
/// rest of the squares go there. `all`: how many there are; `held`: where it has the others.
fn in_card(page: &mut Page, all: usize, held: &[[usize; 2]]) -> Result<()> {
    let at = page.find(0, |l| l == "u8 cardTiles[0x2300];")?;
    page.swap(at, &[format!("    u8 cardTiles[{:#X}];", (all * SQUARE).max(0x2300))]);
    let carry = format!("LoadBgTiles(0, sData->cardTiles, {:#x}, 0);", CARRIED * SQUARE);
    let at = page.find(0, |l| l == carry)?;
    let ends = held.iter().skip(1).map(|h| h[0]).chain([all]);
    let parts = held.iter().map(|h| h[1]).zip(ends).map(|(from, to)| (from, to.min(all)));
    let lines = parts.filter(|(from, to)| from < to).map(|(from, to)| {
        format!("        LoadBgTiles(0, sData->cardTiles + {from} * {SQUARE}, {} * {SQUARE}, {from});", to - from)
    });
    let lines: Vec<String> = lines.collect();
    page.put(at + 1, &lines);
    Ok(())
}

/// Leaves the engine looking for the ones that are the person's where they are, and for the rest where it did.
pub(super) fn write(f: &Files, saved: &Saved) -> Result<()> {
    let films = |id: &str| saved.changed.contains(&Subject::Film { id: id.into() });
    let any = saved.changed.iter().any(|s| matches!(s, Subject::Film { .. }));
    let game = if any { kind_of(f.host, f.root).0 } else { Game::Emerald };
    let mut own: Vec<&str> = strips(game).filter(|id| films(id)).collect();
    let squares = if SIDES.iter().any(|id| films(id)) { how_many(f, game, SIDES[0])? } else { 0 };
    if squares > CARRIED {
        own.push(SIDES[0]);
    }
    if films(BIG) {
        own.push(BIG);
    }
    let _kept = fs::warm(f.host, f.root, &TOUCHED);
    for rel in TOUCHED {
        let mine: Vec<&str> = own.iter().copied().filter(|id| place(id) == rel).collect();
        let Some(bytes) = f.maybe(rel)? else {
            // An engine without this has nothing of Forge's to take back.
            if mine.is_empty() {
                continue;
            }
            return Err(ForgeError::new("drawing_engine", rel));
        };
        let now = String::from_utf8(bytes).map_err(|_| f.bad(rel))?;
        let text = without(&now, START);
        if mine.is_empty() {
            f.write(rel, text.as_bytes())?;
            continue;
        }
        let mut page = Page::new(rel, &text, START, "drawing_engine");
        match rel {
            BALLS => in_balls(&mut page, &mine)?,
            TEAM => in_team(&mut page, mine[0])?,
            BALLOONS => {
                let all = ABOVE.iter().filter(|b| mine.contains(&b.id));
                let all: Vec<_> = all.map(|b| Ok((b, drawn(f, game, b.id)?))).collect::<Result<_>>()?;
                in_balloons(&mut page, &all)?;
            }
            BEFORE => in_before(&mut page, &mine)?,
            CARD => in_card(&mut page, squares, held(game, SIDES[0])?)?,
            _ => in_effects(&mut page, mine[0])?,
        }
        f.write(rel, page.text().as_bytes())?;
    }
    Ok(())
}

/// The file of the engine that shows one of them.
fn place(id: &str) -> &'static str {
    match id {
        "team_balls" => TEAM,
        "map_tall_grass" => EFFECTS,
        "card_front" => CARD,
        ROLLS | BIG => BEFORE,
        _ if id.starts_with("ball_") => BALLS,
        _ => BALLOONS,
    }
}

#[cfg(test)]
mod tests;
