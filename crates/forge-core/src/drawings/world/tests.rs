use super::*;
use crate::cover::{read_tiles, Indexed};
use crate::drawings::sheet::COLOURS;
use crate::drawings::tests::{engine, everything, same_as};
use crate::drawings::{self, Sheet};
use crate::host::Host;
use crate::kept::KEPT;
use crate::project::Project;
use serde_json::json;
use std::path::Path;
use std::process::Command;

fn film(id: &str) -> Subject {
    Subject::Film { id: id.into() }
}

/// The poses `which` of it painted all over with a colour that was not there.
fn painted(sheet: &Sheet, which: &[usize]) -> Sheet {
    let mut out = sheet.clone();
    let mut points = sheet.points().unwrap();
    for &n in which {
        points[n].iter_mut().enumerate().for_each(|(i, p)| *p = (i + n) as u8 % 15 + 1);
    }
    out.put(&points);
    out.colours[7] = [248, 0, 248];
    out
}

#[test]
fn a_balloon_opens_with_what_is_drawn() {
    assert_eq!(opening(&[]), [(2, 60)]);
    assert_eq!(opening(&[0, 1, 2]), [(0, 4), (1, 4), (2, 52)]);
    assert_eq!(opening(&[2]), [(2, 60)]);
    assert_eq!(opening(&[0, 2]), [(0, 4), (2, 56)]);
    // With only the way it comes out, it still ends as a balloon.
    assert_eq!(opening(&[0]), [(0, 4), (2, 56)]);
    assert_eq!(opening(&[0, 1]), [(0, 4), (1, 4), (2, 52)]);
}

/// What Forge puts in a file of the engine, without the engine's.
fn ours(dir: &Path, rel: &str) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join(rel)).unwrap();
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        match line.trim() {
            l if l == START => {
                inside = true;
                out.push(String::new());
            }
            l if l == crate::page::END => inside = false,
            _ if inside => {
                let last = out.last_mut().unwrap();
                last.push_str(line);
                last.push('\n');
            }
            _ => {}
        }
    }
    out
}

/// With `FORGE_TEST_DECOMP`: each of the ones with a picture of their own is told to the engine, that is as it came
/// when they go back.
#[test]
fn the_engine_looks_for_them_where_they_are() {
    let host = Host::Native;
    for game in [Game::Emerald, Game::Firered] {
        let Some((root, dir)) = engine("world", game) else { return };
        let first = everything(&dir);
        let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
        let save = |id: &str, sheet: &Sheet| drawings::save(&host, &root, &film(id), sheet, false).unwrap();
        let code = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        for id in strips(game) {
            let was = open(id);
            let mine = painted(&was.sheet, &[was.sheet.poses.len() - 1]);
            assert!(save(id, &mine).sheet.same(&mine), "{id}");
            let rel = strip(id);
            assert!(dir.join(&rel).exists() && code(place(id)).contains(&format!("\"{rel}\"")), "{id}");
            // The engine's pictures stay as they were: other things are painted with them.
            let now = everything(&dir);
            let mut changed = first.iter().filter(|(rel, bytes)| now.get(*rel) != Some(*bytes));
            assert!(changed.all(|(rel, _)| TOUCHED.iter().any(|t| rel == Path::new(t))), "{id}");
            // The project is written again and nothing changes.
            drawings::sync(&host, &root).unwrap();
            assert!(everything(&dir) == now, "{id}");
        }
        // All of them at once, and each file with what is its own.
        for (rel, how_many) in [(BALLS, 1 + 28 + 1), (TEAM, 3), (BALLOONS, 6), (EFFECTS, 2), (BEFORE, 2)] {
            assert_eq!(ours(&dir, rel).len(), how_many, "{rel}");
            assert!(without(&code(rel), START).as_bytes() == first[Path::new(rel)], "{rel}");
        }
        let throws = code(BALLS);
        assert!(throws.contains("POKE_BALL_SPRITE(GFX_TAG_POKE_BALL, sForgeGfx_ball_poke, sForgePal_ball_poke),"));
        let skips = throws.find("if (ballId == BALL_POKE\n     || ballId == BALL_GREAT").unwrap();
        assert!(throws.find("void LoadBallGfx(").unwrap() < skips);
        assert!(skips < throws.find("DecompressDataWithHeaderVram(gOpenPokeballGfx").unwrap());
        for id in strips(game) {
            assert!(!drawings::give_back(&host, &root, &film(id)).unwrap().changed, "{id}");
        }
        same_as(&dir, &first);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// With `FORGE_TEST_DECOMP`: the open ball the engine shares is what is seen until it is drawn, and the drawing of
/// one ball changes no other.
#[test]
fn a_ball_opens_as_the_one_the_engine_shares() {
    let host = Host::Native;
    let Some((root, dir)) = engine("world_balls", Game::Emerald) else { return };
    let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
    let [poke, great, dive] = ["ball_poke", "ball_great", "ball_dive"].map(open);
    assert!(poke.sheet.poses[2].contains('1') && poke.sheet.poses[2] == great.sheet.poses[2]);
    assert!(poke.sheet.colours != great.sheet.colours && dive.sheet.poses[2] != poke.sheet.poses[2]);
    let mine = painted(&poke.sheet, &[2]);
    drawings::save(&host, &root, &film("ball_poke"), &mine, false).unwrap();
    assert!(open("ball_great").sheet.same(&great.sheet) && open("ball_poke").sheet.same(&mine));
    // A ball is known by how it is when shut, and a balloon by how it is when it is out: before, it can be just a dot.
    let coming = painted(&open("balloon_heart").sheet, &[0]);
    drawings::save(&host, &root, &film("balloon_heart"), &coming, false).unwrap();
    let known = drawings::pictures(&host, &root, &[film("ball_great"), film("balloon_heart")]).unwrap();
    for (seen, id, pose) in [(&known[0], "ball_great", 0), (&known[1], "balloon_heart", 2)] {
        let mut sheet = open(id).sheet;
        let px = sheet.points().unwrap().swap_remove(pose);
        sheet.colours.truncate(COLOURS);
        let img = Indexed { w: sheet.width, h: sheet.height, px, colours: Vec::new() };
        assert_eq!(seen.as_ref().unwrap(), &drawings::whole(&img, &sheet.colours).unwrap(), "{id}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// The tall grass has the colours of all that grows until it is drawn: whoever changes them is told so.
#[test]
fn the_tall_grass_leaves_the_colours_it_shares() {
    let host = Host::Native;
    let Some((root, dir)) = engine("world_grass", Game::Firered) else { return };
    let theirs = |id: &str| drawings::open(&host, &root, &film(id)).unwrap().film.unwrap().theirs;
    assert!(!theirs("map_long_grass")["map_tall_grass"].is_empty());
    assert!(theirs("map_tall_grass").is_empty());
    let was = drawings::open(&host, &root, &film("map_tall_grass")).unwrap().sheet;
    drawings::save(&host, &root, &film("map_tall_grass"), &painted(&was, &[0, 1]), false).unwrap();
    assert!(theirs("map_long_grass")["map_tall_grass"].is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// The words of the engine that Forge's code uses, as small as they can be.
const ENGINE: &str = r#"
#include <stdio.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32; typedef int bool32; typedef u8 bool8;
#define FALSE 0
#define TRUE 1
#define NULL_TAG 0
#define TAG_NONE 0xFFFF
#define MAX_SPRITES 64
#define INCGFX_U32(...) {1, 2, 3}
#define INCGFX_U16(...) {1, 2, 3}
#define overworld_frame(ptr, w, h, n) {.data = (u8 *)ptr + (w * h * n * 64) / 2, .size = (w * h * 64) / 2}
#define overworld_ascending_frames(ptr, w, h) {.data = (u8 *)ptr, .size = (w * h * 64) / 2, .relativeFrames = TRUE}
#define ANIMCMD_FRAME(n, t) {.frame = {n, t}}
#define ANIMCMD_END {.type = -1}
#define SPRITE_SHAPE(x) 0
#define SPRITE_SIZE(x) 1
#define FLDEFF_PAL_TAG_GENERAL_1 0x1005
#define FLDEFFOBJ_TALL_GRASS 4
enum { FLDEFF_EXCLAMATION_MARK_ICON = 1, FLDEFF_QUESTION_MARK_ICON, FLDEFF_HEART_ICON, FLDEFF_DOUBLE_EXCL_MARK_ICON, FLDEFF_X_ICON };
struct OamData { u32 shape:2; u32 size:2; u32 priority:2; u32 paletteNum:4; };
union AnimCmd { short type; struct { u32 n:16; u32 t:6; } frame; };
struct SpriteFrameImage { const void *data; u16 size; bool8 relativeFrames; };
struct SpritePalette { const u16 *data; u16 tag; };
struct Sprite { struct OamData oam; u32 effect; };
struct SpriteTemplate { u16 tileTag, paletteTag; const struct OamData *oam; const union AnimCmd *const *anims; const struct SpriteFrameImage *images; void (*callback)(struct Sprite *); };
static struct Sprite gSprites[MAX_SPRITES + 1];
static short gFieldEffectArguments[8];
static u16 tags[16];
static const struct SpriteTemplate *made;
static u32 IndexOfSpritePaletteTag(u16 tag) { for (u32 i = 0; i < 16; i++) if (tags[i] == tag) return i; return 0xFF; }
static u32 LoadSpritePalette(const struct SpritePalette *p) { u32 i = IndexOfSpritePaletteTag(p->tag); if (i != 0xFF) return i; i = IndexOfSpritePaletteTag(0); if (i != 0xFF) tags[i] = p->tag; return i; }
static void UpdateSpritePaletteWithWeather(u8 slot, bool8 fog) { (void)fog; if (slot > 15) printf("!"); }
static u32 CreateSpriteAtEndUnchecked(const struct SpriteTemplate *t, int x, int y, u32 near) { (void)x; (void)y; (void)near; made = t; return 3; }
"#;

fn compiled(dir: &Path, name: &str, code: String) -> String {
    let [from, to] = [dir.join(format!("{name}.c")), dir.join(name)];
    std::fs::write(&from, code).unwrap();
    let mut gcc = Command::new("gcc");
    let said = gcc.args(["-std=gnu17", "-Wall", "-Werror", "-o"]).arg(&to).arg(&from).output().unwrap();
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8(Command::new(to).output().unwrap().stdout).unwrap()
}

/// With `FORGE_TEST_DECOMP` and a compiler: what Forge writes is C, and it does what it says.
#[test]
fn the_code_shows_them() {
    let host = Host::Native;
    if Command::new("gcc").arg("--version").output().is_err() {
        return;
    }
    let Some((root, dir)) = engine("world_code", Game::Emerald) else { return };
    let save = |id: &str, which: &[usize]| {
        let was = drawings::open(&host, &root, &film(id)).unwrap().sheet;
        drawings::save(&host, &root, &film(id), &painted(&was, which), false).unwrap();
    };
    save("balloon_surprise", &[0, 1, 2]);
    save("balloon_doubt", &[2]);
    save("map_tall_grass", &[0, 1, 2, 3, 4]);
    save("ball_poke", &[0]);
    save("ball_dusk", &[0]);
    let play = "static void Look(const char *who) { printf(\"%s:\", who); if (!made) { printf(\"- \"); return; } \
                for (const union AnimCmd *a = made->anims[0]; a->type != -1; a++) printf(\" %d/%d\", a->frame.n, a->frame.t); \
                printf(\" %04x; \", made->paletteTag); made = 0; }\n";

    // The balloons: each function of the engine asks first, and goes on by itself if there is no room.
    let blocks = ours(&dir, BALLOONS);
    let [code, surprise, doubt] = &blocks[..] else { panic!("{blocks:?}") };
    let code = code.replace("#include \"field_weather.h\"\n", "");
    let main = format!(
        "{ENGINE}static const struct OamData sOamData_Icons;\n\
         static void SpriteCB_TrainerIcons(struct Sprite *s) {{ (void)s; }}\n\
         static void SetIconSpriteData(struct Sprite *s, u16 effect, u8 n) {{ s->effect = effect * 10 + n; }}\n\
         {code}{play}\
         static u8 Surprise(void) {{\n{surprise}    return 1;\n}}\n\
         static u8 Doubt(void) {{\n{doubt}    return 1;\n}}\n\
         int main(void) {{\n\
             printf(\"%d\", Surprise()); Look(\"s\"); printf(\"%d %d\", gSprites[3].effect, tags[0]);\n\
             gFieldEffectArguments[7] = -1; printf(\" %d\", Doubt()); Look(\"d\");\n\
             gFieldEffectArguments[7] = 2; printf(\"%d\", Doubt()); Look(\"d\");\n\
             for (int i = 0; i < 16; i++) tags[i] = 7;\n\
             printf(\"%d\", Surprise()); Look(\"s\"); return 0; }}\n"
    );
    let said = compiled(&dir, "balloons", main);
    assert_eq!(said, "0s: 0/4 1/4 2/52 10f1; 10 4337 0d: 2/60 10f2; 1d:- 1s:- ");

    // The grass: the engine's colours leave their place, unless somebody has them.
    let blocks = ours(&dir, EFFECTS);
    assert!(blocks[1].contains("CreateSpriteAtEndUnchecked(Forge_TallGrass(), x, y, 0);"));
    let main = format!(
        "{ENGINE}static const struct SpriteTemplate engine; static bool32 busy;\n\
         static const struct SpriteTemplate *const gFieldEffectObjectTemplatePointers[] = {{0, 0, 0, 0, &engine}};\n\
         static void FieldEffectFreePaletteIfUnused(u8 slot) {{ if (!busy) tags[slot] = 0; }}\n\
         static void UpdateTallGrassFieldEffect(struct Sprite *s) {{ (void)s; }}\n\
         {}{play}\
         int main(void) {{\n\
             gSprites[0].effect = gFieldEffectArguments[0]; tags[0] = FLDEFF_PAL_TAG_GENERAL_1;\n\
             CreateSpriteAtEndUnchecked(Forge_TallGrass(), 0, 0, 0); Look(\"g\"); printf(\"%x \", tags[0]);\n\
             for (int i = 0; i < 16; i++) tags[i] = 7;\n\
             tags[5] = FLDEFF_PAL_TAG_GENERAL_1; busy = TRUE;\n\
             printf(\"%d \", Forge_TallGrass() == &engine); busy = FALSE;\n\
             printf(\"%d \", Forge_TallGrass() == &engine); printf(\"%x\", tags[5]); return 0; }}\n",
        blocks[0]
    );
    let said = compiled(&dir, "grass", main);
    assert_eq!(said, "g: 1/10 2/10 3/10 4/10 0/10 10f0; 10f0 1 0 10f0");

    // The balls: the ones that are not the person's go on opening with the engine's.
    let blocks = ours(&dir, BALLS);
    let main = format!(
        "{ENGINE}enum {{ BALL_STRANGE, BALL_POKE, BALL_GREAT, BALL_DUSK }};\n\
         {}static u32 Opens(u32 ballId) {{\n{}    return 1;\n}}\n\
         int main(void) {{ u32 all = sForgeGfx_ball_poke[0] + sForgePal_ball_poke[0] + sForgeGfx_ball_dusk[0] + sForgePal_ball_dusk[0];\n\
             printf(\"%d %d%d%d\", all, Opens(BALL_POKE), Opens(BALL_GREAT), Opens(BALL_DUSK)); \
             return IndexOfSpritePaletteTag(0) + gFieldEffectArguments[0] + gSprites[0].effect + (made != 0); }}\n",
        blocks[0],
        blocks.last().unwrap().replace("return;", "return 0;"),
    );
    let main = main.replace("static u32 LoadSpritePalette", "__attribute__((unused)) static u32 LoadSpritePalette");
    let main =
        main.replace("static void UpdateSpritePalette", "__attribute__((unused)) static void UpdateSpritePalette");
    let main = main.replace("static u32 CreateSprite", "__attribute__((unused)) static u32 CreateSprite");
    assert_eq!(compiled(&dir, "balls", main), "4 010");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The function of a file of the engine that starts like that, whole.
fn function<'a>(code: &'a str, head: &str) -> &'a str {
    let from = code.find(&format!("{head}\n{{")).unwrap();
    &code[from..from + code[from..].find("\n}\n").unwrap() + 3]
}

const TABLE: &str = r#"
#include <stdio.h>
#include <string.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32;
#define ARRAY_COUNT(a) (sizeof(a) / sizeof(*(a)))
#define LoadPalette(...) ((void)0)
#define SetBgTilemapBuffer(...) ((void)0)
#define FillBgTilemapBufferRect_Palette0(...) ((void)0)
enum { CARD_TYPE_FRLG, MALE };
static u8 screen[1024][32];
static void LoadBgTiles(u32 bg, const void *src, u16 size, u16 at) { memcpy(screen[(bg == 3 ? 192 : 0) + at], src, size); }
"#;

/// With `FORGE_TEST_DECOMP`: the sign that Forge draws on the trainer card with the words of the world is not part of
/// the person's drawing of it. Each one can come and go without the other, in any order.
#[test]
fn the_sign_of_the_card_is_not_of_the_drawing() {
    let host = Host::Native;
    let folders = [(Game::Emerald, "graphics/trainer_card/"), (Game::Firered, "graphics/trainer_card/frlg/")];
    for (game, folder) in folders {
        let Some((root, dir)) = engine("world_sign", game) else { return };
        let first = everything(&dir);
        let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
        let theirs = SIDES.map(|id| open(id).sheet);
        let bytes = |name: &str| std::fs::read(dir.join(folder).join(name)).unwrap();
        let named = if game == Game::Emerald { "emerald" } else { "firered" };
        let project = json!({
            "root": root,
            "manifest": {"format": 1, "name": "Prueba", "game": named, "engine": {"repo": "", "tag": ""}},
        });
        let project: Project = serde_json::from_value(project).unwrap();
        let words = dir.join(crate::words::FILE);
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        let say = |on: bool| {
            let said = if on { r#"{"format": 1, "words": {"trainer": {"one": "Farolero"}}}"# } else { "{}" };
            std::fs::write(&words, said).unwrap();
            crate::words::draw_signs(&host, &project).unwrap();
        };
        let signs = || dir.join("forge/letreros.json").exists();

        // With its sign, the card is still the one of the game.
        say(true);
        let drawn = bytes("tiles.png");
        assert!(signs() && first[Path::new(&format!("{folder}tiles.png"))] != drawn);
        for (id, sheet) in SIDES.iter().zip(&theirs) {
            let now = open(id);
            assert!(!now.changed && now.sheet.poses == sheet.poses, "{id}");
        }
        // Drawn all over, the sign is not there any more; the card of the others has not been drawn, and it has its own.
        let front = |fill: u8| {
            let (mut sheet, mut points) = (theirs[0].clone(), theirs[0].points().unwrap());
            let some = if fill == 0 { 80 * 240..120 * 240 } else { 0..160 * 240 };
            points[0][some].iter_mut().for_each(|p| *p = fill + 1);
            sheet.put(&points);
            sheet
        };
        for fill in [0, 3] {
            let mine = front(fill);
            drawings::save(&host, &root, &film(SIDES[0]), &mine, false).unwrap();
            assert!(open(SIDES[0]).sheet.poses == mine.poses);
            say(true);
            assert!(open(SIDES[0]).sheet.poses == mine.poses);
            for (id, sheet) in SIDES.iter().zip(&theirs).skip(1) {
                assert!(open(id).sheet.poses == sheet.poses, "{id}");
            }
            assert!(signs(), "{fill}");
            // Without the words, the drawing stays.
            say(false);
            assert!(!signs() && open(SIDES[0]).sheet.poses == mine.poses);
            say(true);
            // And the other way round.
            drawings::give_back(&host, &root, &film(SIDES[0])).unwrap();
            assert!(!open(SIDES[0]).changed);
            say(true);
            assert!(signs() && bytes("tiles.png") == drawn, "{fill}");
            say(false);
            same_as(&dir, &first);
        }
        // Another program gives one of its files back: the others go with it.
        say(true);
        std::fs::write(dir.join(folder).join("tiles.png"), &first[Path::new(&format!("{folder}tiles.png"))]).unwrap();
        std::fs::write(dir.join(format!("{KEPT}/{folder}tiles.png")), b"").unwrap();
        say(false);
        same_as(&dir, &first);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// With `FORGE_TEST_DECOMP` and a compiler: the sides of the trainer card can be all of one's own, with many more
/// squares than the engine had for them, and nothing takes the place of what its code puts on top.
#[test]
fn a_whole_card_of_ones_own_fits() {
    let host = Host::Native;
    for (game, folder) in [(Game::Emerald, "graphics/trainer_card"), (Game::Firered, "graphics/trainer_card/frlg")] {
        let Some((root, dir)) = engine("world_card", game) else { return };
        let first = everything(&dir);
        let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
        let picture = || {
            let img = read_tiles(&std::fs::read(dir.join(folder).join("tiles.png")).unwrap(), "tiles.png").unwrap();
            let one = |n: usize| (0..64).map(|i| img.px[(n / 16 * 8 + i / 8) * 128 + n % 16 * 8 + i % 8]).collect();
            (0..img.h / 8 * 16).map(one).collect::<Vec<Vec<u8>>>()
        };
        let engines = picture();
        let mut mine: Vec<(&str, Sheet)> = Vec::new();
        for (side, id) in SIDES.into_iter().enumerate() {
            let mut sheet = open(id).sheet;
            let mut points = sheet.points().unwrap();
            // Three rows of squares, and no two alike: the number of each is written in it.
            for (i, p) in points[0][..240 * 24].iter_mut().enumerate() {
                let (n, bit) = (side * 90 + i / 240 / 8 * 30 + i % 240 / 8 + 1, i / 240 % 8 * 8 + i % 8);
                *p = if bit < 10 {
                    1 + (n >> bit & 1) as u8
                } else if bit < 24 {
                    3
                } else {
                    4
                };
            }
            sheet.put(&points);
            drawings::save(&host, &root, &film(id), &sheet, false).unwrap();
            mine.push((id, sheet));
            for (id, sheet) in &mine {
                assert!(open(id).sheet.poses == sheet.poses, "{id}");
            }
        }
        let now = picture();
        let (used, most) = open(SIDES[0]).film.unwrap().squares.unwrap();
        assert!(used > 360 && used <= most && now.len() > CARRIED * 2, "{used} {most} {}", now.len());
        // The stars and the words of the counters are put by the code, and what is empty has to stay empty.
        for n in [0, 140, 141, 143, 156, 157] {
            assert!(now[n] == engines[n], "{n}");
        }
        for side in ["front", "back", "bg", "front_link"] {
            let map = std::fs::read(dir.join(folder).join(format!("{side}.bin"))).unwrap();
            let mut all = map.chunks(2).map(|e| u16::from_le_bytes([e[0], e[1]]) as usize & 0x3FF);
            assert!(all.all(|n| !(192..352).contains(&n) && !(528..618).contains(&n) && n < now.len()), "{side}");
        }
        // Each square gets to its place, and the ones of the game are still where they were.
        let code = std::fs::read_to_string(dir.join(CARD)).unwrap();
        // Where the engine has its own: the medals, the party, the stickers and the person.
        for theirs in [
            ".baseTile = 192",
            "16 * i + 32",
            "LoadBgTiles(3, sData->stickerTiles, 1024, 128);",
            ".width = 9,\n        .height = 10,\n        .paletteNum = 8,\n        .baseBlock = 0x150,",
        ] {
            assert!(code.contains(theirs), "{theirs}");
        }
        let tiles = code.lines().find(|l| l.contains("u8 cardTiles[")).unwrap();
        let carry = function(&code, "static u8 SetCardBgsAndPals(void)");
        let said = compiled(
            &dir,
            "card",
            format!(
                "{TABLE}static struct {{ u8 bgPalLoadState, cardType; struct {{ u8 stars, gender; }} trainerCard; \
                 u8 badgeTiles[0x400];\n{tiles}\n}} data, *sData = &data;\n{carry}\n\
                 int main(void)\n{{\n    memset(data.badgeTiles, 0xEE, 0x400);\n    memset(screen, 0xEE, sizeof(screen));\n    \
                 for (u32 n = 0; n < sizeof(data.cardTiles) / 32; n++) for (u32 i = 0; i < 16; i++) \
                 ((u16 *)data.cardTiles)[n * 16 + i] = n;\n    \
                 while (!SetCardBgsAndPals());\n    \
                 for (u32 n = 0; n < 1024; n++) printf(\"%d \", ((u16 *)screen[n])[15]);\n}}\n"
            ),
        );
        let there: Vec<usize> = said.split_whitespace().map(|n| n.parse().unwrap()).collect();
        for (n, &at) in there.iter().enumerate() {
            let theirs = (192..352).contains(&n) || (528..618).contains(&n) || n >= now.len();
            assert_eq!(at, if theirs { 0xEEEE } else { n });
        }
        let kept = everything(&dir);
        drawings::sync(&host, &root).unwrap();
        assert!(everything(&dir) == kept);
        std::fs::remove_file(dir.join("card.c")).unwrap();
        std::fs::remove_file(dir.join("card")).unwrap();
        for id in SIDES {
            assert!(!drawings::give_back(&host, &root, &film(id)).unwrap().changed, "{id}");
        }
        same_as(&dir, &first);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// With `FORGE_TEST_DECOMP`: the balls that come before a battle have colours of their own, and the black that closes
/// the screen, with the other ways to come into a battle, keep the engine's.
#[test]
fn the_balls_before_a_battle_have_their_own_colours() {
    const LIST: &str = "graphics/field_effects/palettes/pokeball.pal";
    let host = Host::Native;
    for game in [Game::Emerald, Game::Firered] {
        let Some((root, dir)) = engine("world_before", game) else { return };
        let first = everything(&dir);
        let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
        let code = || std::fs::read_to_string(dir.join(BEFORE)).unwrap();
        let uses = |what: &str| code().lines().filter(|l| l.contains(what) && !l.starts_with("// ")).count();
        let engines = uses("LoadPalette(sFieldEffectPal_Pokeball,");
        assert_eq!((engines, uses("{sFieldEffectPal_Pokeball, FLDEFF_PAL_TAG_POKEBALL_TRAIL}")), (4, 1));

        // The two of them, one and then the other. The whole screen can be different squares.
        let rolls = painted(&open(ROLLS).sheet, &[0]);
        assert_eq!((rolls.width, rolls.height, rolls.poses.len()), (32, 32, 1));
        assert!(drawings::save(&host, &root, &film(ROLLS), &rolls, false).unwrap().sheet.same(&rolls));
        assert_eq!((uses("sForgePal_battle_ball"), uses("sForgePal_battle_big_ball")), (2, 0));
        assert!(code().contains("sPokeball_Gfx[] = INCGFX_U8(\"graphics/forge/battle_ball.png\", \".4bpp\");"));
        assert!(open(BIG).sheet.colours != rolls.colours);
        let mut big = open(BIG).sheet;
        assert_eq!((big.width, big.height, big.poses.len()), (240, 160, 1));
        big.colours[15] = [0, 248, 0];
        let mut points = big.points().unwrap();
        for (i, p) in points[0].iter_mut().enumerate() {
            let (n, bit) = (i / 240 / 8 * 30 + i % 240 / 8 + 1, i / 240 % 8 * 8 + i % 8);
            *p = if bit < 10 { 14 + (n >> bit & 1) as u8 } else { 1 + (bit / 32) as u8 };
        }
        big.put(&points);
        let now = drawings::save(&host, &root, &film(BIG), &big, false).unwrap();
        assert!(now.sheet.same(&big) && now.film.unwrap().squares == Some((601, 604)));
        assert!(open(ROLLS).sheet.same(&rolls));

        // The empty square is what is seen at the sides while it waves.
        let img = std::fs::read(dir.join("graphics/battle_transitions/big_pokeball.png")).unwrap();
        let img = read_tiles(&img, "big_pokeball.png").unwrap();
        assert!((0..64).all(|i| img.px[i / 8 * img.w + i % 8] == 0) && img.colours[15] == [0, 248, 0]);
        // And the engine takes to the screen all the list there is in it: more than sixteen would be too many.
        assert_eq!(img.colours.len(), 16);
        assert_eq!(uses("LoadPalette(sFieldEffectPal_Pokeball,"), engines - 1);
        let text = code();
        assert!(function(&text, "static bool8 BigPokeball_Init(struct Task *task)").contains(
            "    LoadPalette(sForgePal_battle_big_ball, BG_PLTT_ID(15), sizeof(sForgePal_battle_big_ball));\n"
        ));
        assert!(everything(&dir)[Path::new(LIST)] == first[Path::new(LIST)]);
        // Said before it is used.
        let place = |what: &str| text.find(what).unwrap();
        assert!(
            place("u16 sForgePal_battle_big_ball[]") < place("static bool8 BigPokeball_Init(struct Task *task)\n{")
        );

        let kept = everything(&dir);
        drawings::sync(&host, &root).unwrap();
        assert!(everything(&dir) == kept);
        assert!(!drawings::give_back(&host, &root, &film(ROLLS)).unwrap().changed && open(BIG).sheet.same(&big));
        assert!(!drawings::give_back(&host, &root, &film(BIG)).unwrap().changed);
        same_as(&dir, &first);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
