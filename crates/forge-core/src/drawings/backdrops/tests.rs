use super::*;
use crate::drawings::tests::everything;
use crate::drawings::{self, Subject};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A meadow with a lit ground for each of the two: its three lists are the sky, the grass and the lit ground.
fn meadow() -> (Vec<u8>, Vec<Colour>) {
    let mut px = Vec::new();
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            // Whole squares of one list, drawn with the numbers of that list.
            let (sx, sy) = (x / 8, y / 8);
            let lit = ((9..11).contains(&sy) && (18..27).contains(&sx)) || (sy == 13 && (3..10).contains(&sx));
            let list = if sy < 5 { 0 } else { 1 + lit as usize };
            px.push((list * 16 + 1 + (x + y * 2 + sx) % 15) as u8);
        }
    }
    let colours =
        (0..48).map(|i| [(i * 5) as u8, 255 - (i * 4) as u8, (i % 16 * 15) as u8].map(|v| v & 0xF8)).collect();
    (px, colours)
}

fn png((w, h): (usize, usize), px: Vec<u8>, colours: Vec<Colour>) -> Vec<u8> {
    crate::cover::write_indexed(&Indexed { w, h, px, colours }).unwrap()
}

#[test]
fn one_made_for_the_game_goes_as_it_is() {
    let (px, colours) = meadow();
    let given = bring(&png(SIZE, px.clone(), colours.clone())).unwrap();
    assert_eq!((given.sheet.points().unwrap()[0].clone(), given.sheet.colours), (px.clone(), colours.clone()));
    assert_eq!(given.notes, Notes::default());
    // With two lists in a square it is one more image, and it still ends up with one in each.
    let mut mixed = px;
    mixed[0] = 17;
    let made = bring(&png(SIZE, mixed, colours)).unwrap().sheet;
    let points = made.points().unwrap().swap_remove(0);
    assert!((0..SEEN.0 * SEEN.1).all(|n| {
        let square = square(&points, SIZE.0, n);
        square.iter().all(|&p| p != 0 && p / 16 == square[0] / 16)
    }));
}

#[test]
fn any_image_is_made_to_fit() {
    // Noise: more squares and more colours than there can be.
    let noise = |x: usize, y: usize| {
        let n = (x as u32).wrapping_mul(2654435761).wrapping_add((y as u32).wrapping_mul(40503)).wrapping_mul(97531);
        [(n >> 8) as u8, (n >> 14) as u8, (n >> 20) as u8, 255]
    };
    for (w, h) in [(240, 160), (240, 112), (640, 300), (100, 100)] {
        let px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| noise(x, y))).collect();
        let made = bring(&write_rgba(&px, w, h).unwrap()).unwrap();
        let (used, most) = measure(&made.sheet).unwrap();
        assert!(used <= most && most == MOST, "{w}×{h}: {used}");
    }
    // Of the whole screen, the part the box does not hide.
    let two = |_: usize, y: usize| if y < 112 { [0, 200, 0, 255] } else { [200, 0, 0, 255] };
    let px: Vec<u8> = (0..160).flat_map(|y| (0..240).flat_map(move |x| two(x, y))).collect();
    let made = bring(&write_rgba(&px, 240, 160).unwrap()).unwrap().sheet;
    let points = made.points().unwrap().swap_remove(0);
    assert!(points.iter().all(|&p| five(made.colours[p as usize]) == [0, 25, 0]));
}

/// What goes past when the battle begins goes on from the edges of the screen, and has nobody's ground.
#[test]
fn what_comes_in_goes_on_from_the_edges() {
    let (px, colours) = meadow();
    let built = wall(looks(&px, &colours)).build().unwrap();
    let all = whole(&built.entries, &px, &colours);
    assert_eq!(all.len(), 64 * 32);
    let list = |x: usize, y: usize| all[y * 64 + x] >> 12;
    for y in 0..32 {
        for x in 0..64 {
            let lit = list(x, y) == 4;
            assert!(
                !lit || ((9..11).contains(&y) && (18..27).contains(&x)) || (y >= 13 && y < 30 && (3..10).contains(&x)),
                "{x},{y}"
            );
        }
    }
    // The row under the last one is that one upside down, and the one over the first one, the same.
    assert_eq!(all[14 * 64], all[13 * 64] ^ FLIP_DOWN);
    assert_eq!(all[31 * 64], all[0] ^ FLIP_DOWN);
    let bytes = in_blocks(&all);
    assert_eq!(bytes.len(), 4096);
    assert_eq!(u16::from_le_bytes([bytes[2048], bytes[2049]]), all[32]);

    // A picture with a line at each edge finds it again where the strip begins.
    let mut px = vec![1u8; SIZE.0 * SIZE.1];
    for y in 0..SIZE.1 {
        // Column 16 is where the square 2 begins: it is the only one like the edge.
        (px[y * 240 + 239], px[y * 240 + 16]) = (2, 2);
        (px[y * 240], px[y * 240 + 20 * 8 + 7]) = (3, 3);
    }
    let mut colours = vec![[0u8; 3]; 48];
    (colours[1], colours[2], colours[3]) = ([80; 3], [160; 3], [240; 3]);
    let above = strip(&px, &colours, 0..ABOVE, FREE_LEFT, 239, 1);
    assert_eq!(
        [above(0), above(1), above(10), above(11), above(12)],
        [(2, false), (3, false), (12, false), (12, true), (11, true)]
    );
    let below = strip(&px, &colours, MINE..SEEN.1, FREE_RIGHT, 0, -1);
    assert_eq!([below(0), below(1), below(2), below(3)], [(20, false), (19, false), (19, true), (20, true)]);
}

/// A piece of the engine with what this touches.
fn toy() -> &'static str {
    "#include \"global.h\"\n#include \"battle_bg.h\"\n\nstatic u8 GetBattleEnvironmentOverride(void)\n{\n    return 0;\n}\n\n\
     static void LoadBattleEnvironmentGfx(u16 environment)\n{\n    if (environment)\n        environment = 0;\n}\n\n\
     static void LoadBattleEnvironmentEntryGfx(u16 environment)\n{\n    if (environment)\n        environment = 0;\n}\n\n\
     bool8 LoadChosenBattleElement(u8 caseId)\n{\n    switch (caseId)\n    {\n    case 3:\n        \
     DecompressDataWithHeaderVram(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].background.tileset, (void *)(BG_CHAR_ADDR(2)));\n        break;\n    case 4:\n        \
     DecompressDataWithHeaderVram(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].background.tilemap, (void *)(BG_SCREEN_ADDR(26)));\n        break;\n    case 5:\n        \
     LoadPalette(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].palette, BG_PLTT_ID(2), 3 * PLTT_SIZE_4BPP);\n        break;\n    }\n    return FALSE;\n}\n"
}

fn project(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("forge-fondos-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (rel, text) in [
        (ENGINE, toy()),
        ("data/maps/Bosque/map.json", "{\"id\": \"MAP_BOSQUE\"}"),
        ("data/maps/Playa/map.json", "{\"id\": \"MAP_PLAYA\"}"),
    ] {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::write(dir.join(rel), text).unwrap();
    }
    let root = dir.to_string_lossy().into_owned();
    (dir, root)
}

fn on(ground: Option<Ground>, map: Option<&str>) -> Spot {
    Spot { map: map.map(str::to_string), ground }
}

#[test]
fn they_come_and_go() {
    let (dir, root) = project("vuelta");
    let host = Host::Native;
    let before = everything(&dir);
    let (px, colours) = meadow();
    let sheet = bring(&png(SIZE, px, colours)).unwrap().sheet;
    let new = |name: &str, spots: Vec<Spot>| Backdrop { name: name.into(), spots, ..Backdrop::default() };
    assert_eq!(save(&host, &root, new("Prado", vec![]), None).unwrap_err().code, "backdrop_empty");
    assert_eq!(save(&host, &root, new("", vec![]), Some(&sheet)).unwrap_err().code, "drawing_name_empty");
    let nowhere = new("Prado", vec![on(None, Some("Nada"))]);
    assert_eq!(save(&host, &root, nowhere, Some(&sheet)).unwrap_err().code, "backdrop_place");
    assert_eq!(everything(&dir), before);

    let one = save(&host, &root, new("Prado", vec![on(Some(Ground::Grass), None)]), Some(&sheet)).unwrap();
    assert_eq!(one.id, "FONDO_PRADO");
    let again = drawings::open(&host, &root, &Subject::Backdrop { id: one.id.clone() }).unwrap();
    assert_eq!(again.sheet, sheet);
    assert_eq!(again.film.unwrap().squares, Some(measure(&sheet).unwrap()));

    // What cannot be read is not «anywhere».
    assert!(serde_json::from_str::<Spot>(r#"{"terreno": "grass"}"#).is_err());

    // The same place goes from one to the other, and the most exact one is asked for first.
    let spots = vec![on(Some(Ground::Grass), None), on(None, Some("Bosque")), on(Some(Ground::Elite), Some("Playa"))];
    let two = save(&host, &root, new("Prado", spots), Some(&sheet)).unwrap();
    assert_eq!(two.id, "FONDO_PRADO_2");
    assert!(view(&host, &root).unwrap().backdrops[0].spots.is_empty());
    let code = std::fs::read_to_string(dir.join(CODE)).unwrap();
    let list: Vec<&str> = code.lines().filter(|l| l.ends_with(", 1 },")).map(str::trim).collect();
    let elite = ["DRAKE", "GLACIA", "PHOEBE", "SIDNEY"].map(|g| format!("{{ MAP_PLAYA, BATTLE_ENVIRONMENT_{g}, 1 }},"));
    assert_eq!(list[..4], elite);
    assert_eq!(list[4..], ["{ MAP_BOSQUE, EN_TODOS, 1 },", "{ EN_TODOS, BATTLE_ENVIRONMENT_GRASS, 1 },"]);

    // Drawn again, or called something else.
    let mut other = sheet.clone();
    other.colours[1] = [8, 16, 24];
    let subject = Subject::Backdrop { id: two.id.clone() };
    assert_eq!(drawings::save(&host, &root, &subject, &other, false).unwrap().sheet, other);
    save(&host, &root, Backdrop { name: "Claro".into(), ..two.clone() }, None).unwrap();
    assert_eq!(drawings::open(&host, &root, &subject).unwrap().sheet, other);
    assert!(drawings::pictures(&host, &root, &[subject]).unwrap()[0].is_some());

    let kept = everything(&dir);
    sync(&host, &root).unwrap();
    assert_eq!(everything(&dir), kept, "preparar otra vez no cambia nada");
    remove(&host, &root, &two.id).unwrap();
    // The one that comes out nowhere leaves the engine alone.
    assert_eq!(std::fs::read_to_string(dir.join(ENGINE)).unwrap(), toy());
    remove(&host, &root, &one.id).unwrap();
    assert_eq!(everything(&dir), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// «Fondo cueva» and «Cueva» are two, each with its drawing.
#[test]
fn one_called_fondo_is_not_another_one() {
    let (dir, root) = project("nombres");
    let host = Host::Native;
    let before = everything(&dir);
    let (px, colours) = meadow();
    let first = bring(&png(SIZE, px, colours)).unwrap().sheet;
    let mut second = first.clone();
    second.colours[1] = [8, 16, 24];
    let new = |name: &str, ground: Ground| Backdrop {
        name: name.into(),
        spots: vec![on(Some(ground), None)],
        ..Backdrop::default()
    };
    let drawn = |id: &str| drawings::open(&host, &root, &Subject::Backdrop { id: id.into() }).unwrap().sheet;
    let code = || std::fs::read_to_string(dir.join(CODE)).unwrap();
    let folders = |name: &str| dir.join("graphics/battle_environment/forge").join(name);
    let both = || {
        let one = save(&host, &root, new("Fondo cueva", Ground::Cave), Some(&first)).unwrap();
        let two = save(&host, &root, new("Cueva", Ground::Grass), Some(&second)).unwrap();
        assert_eq!([one.id.as_str(), two.id.as_str()], ["FONDO_FONDO_CUEVA", "FONDO_CUEVA"]);
    };
    both();
    assert_eq!([drawn("FONDO_FONDO_CUEVA"), drawn("FONDO_CUEVA")], [first.clone(), second.clone()]);
    assert_eq!(code().matches("forge/cueva/").count(), 3);
    remove(&host, &root, "FONDO_CUEVA").unwrap();
    assert_eq!(drawn("FONDO_FONDO_CUEVA"), first);

    // The first versions kept both in the same folder. Alone there, it is taken to its own.
    let old = || std::fs::rename(folders("fondo_cueva"), folders("cueva")).unwrap();
    old();
    assert_eq!(drawn("FONDO_FONDO_CUEVA"), first);
    // Cut short anywhere, its drawing is in one of the two places.
    let was = fs::cuts::files(&dir);
    let writes = fs::cuts::everywhere(|| fs::cuts::copy(&was, &format!("{root}-corte")), |r| sync(&host, r));
    assert!(writes > 4, "{writes}");
    sync(&host, &root).unwrap();
    assert!(folders("fondo_cueva").exists() && !folders("cueva/tiles.png").exists());
    old();
    save(&host, &root, new("Cueva", Ground::Grass), Some(&second)).unwrap();
    assert_eq!([drawn("FONDO_FONDO_CUEVA"), drawn("FONDO_CUEVA")], [first.clone(), second.clone()]);
    // With the other one's drawing over it, each has it, and one can go without the other.
    std::fs::remove_dir_all(folders("fondo_cueva")).unwrap();
    remove(&host, &root, "FONDO_CUEVA").unwrap();
    assert_eq!(drawn("FONDO_FONDO_CUEVA"), second);
    // The other one went and took it away: the game can be made, and it is drawn again.
    std::fs::remove_dir_all(folders("fondo_cueva")).unwrap();
    sync(&host, &root).unwrap();
    assert!(!dir.join(CODE).exists() && std::fs::read_to_string(dir.join(ENGINE)).unwrap() == toy());
    let mut one = view(&host, &root).unwrap().backdrops.remove(0);
    one.spots.clear();
    save(&host, &root, one, None).unwrap();
    let blank = drawn("FONDO_FONDO_CUEVA");
    assert_eq!(blank, start(&host, &root, None).unwrap().sheet);
    drawings::save(&host, &root, &Subject::Backdrop { id: "FONDO_FONDO_CUEVA".into() }, &first, false).unwrap();
    assert_eq!(drawn("FONDO_FONDO_CUEVA"), first);
    remove(&host, &root, "FONDO_FONDO_CUEVA").unwrap();
    assert_eq!(everything(&dir), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: the grounds are the ones of the engine, its own are read, and what is put in it goes.
#[test]
fn the_real_engine_has_where_to_put_them() {
    let Ok(engine) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let host = Host::Native;
    let f = files(&host, &engine);
    assert!(view(&host, &engine).unwrap().available);
    let text = f.text(ENGINE).unwrap();
    let new = patched(&text).unwrap();
    assert_eq!(new.matches(START).count(), 6);
    assert_eq!(page::without(&new, START), text);
    let list = f.text("include/constants/battle.h").unwrap();
    for ground in GROUNDS {
        for g in ground.engine() {
            assert!(list.contains(&format!("    BATTLE_ENVIRONMENT_{g},")), "{g}");
        }
        let o = start(&host, &engine, Some(ground)).unwrap();
        assert!(o.sheet.points().unwrap()[0].iter().filter(|p| **p == 0).count() < 200, "{ground:?}");
        if let Ok(to) = std::env::var("FORGE_FOTOS") {
            let png = drawings::export(&o.sheet).unwrap();
            std::fs::write(Path::new(&to).join(format!("fondo_{ground:?}.png")), png).unwrap();
        }
        // What the game has can be kept as one of the person's.
        let (used, most) = measure(&o.sheet).unwrap();
        assert!(used <= most);
    }
    // The memory it is put in, and the lists it paints with.
    let bg = f.text("src/battle_bg.c").unwrap();
    for says in ["(void *)(BG_CHAR_ADDR(2))", "(void *)(BG_SCREEN_ADDR(26))", "BG_PLTT_ID(2), 3 * PLTT_SIZE_4BPP"] {
        assert!(bg.contains(says), "{says}");
    }
    let there = |m: &str| f.maybe(&crate::map::map_rel(m)).unwrap().is_some();
    assert!(["PetalburgWoods", "ViridianForest_Frlg"].into_iter().all(there));
}

/// With `FORGE_ARTE`, a folder of images already made for the game: they go in as they are, and the whole wall is left
/// in `FORGE_FOTOS` to be looked at.
#[test]
fn the_ones_of_a_real_game_go_in_as_they_are() {
    let Ok(from) = std::env::var("FORGE_ARTE") else { return };
    let mut seen = 0;
    for file in std::fs::read_dir(from).unwrap().map(|e| e.unwrap().path()) {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("combate_") || !name.ends_with(".png") {
            continue;
        }
        seen += 1;
        let image = std::fs::read(&file).unwrap();
        let given = read_indexed(&image, "").unwrap();
        let made = bring(&image).unwrap();
        assert_eq!(made.sheet.points().unwrap()[0], given.px, "{name}");
        let (used, most) = measure(&made.sheet).unwrap();
        println!("{name}: {used} de {most}");
        let Ok(to) = std::env::var("FORGE_FOTOS") else { continue };
        let (dir, root) = project(&format!("arte-{seen}"));
        let spots = vec![on(Some(Ground::Grass), None)];
        let host = Host::Native;
        let one = Backdrop { name: "Uno".into(), spots, ..Backdrop::default() };
        let one = save(&host, &root, one, Some(&made.sheet)).unwrap();
        for rel in own(&one.id) {
            std::fs::copy(dir.join(&rel), Path::new(&to).join(format!("{name}.{}", rel.rsplit('/').next().unwrap())))
                .unwrap();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    assert!(seen > 0);
}

/// With the real compiler and a toy of the engine's headers: what Forge writes is good C, and it chooses well.
#[test]
fn the_code_finds_the_right_one() {
    let dir = std::env::temp_dir().join(format!("forge-fondos-c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for rel in ["battle.h", "bg.h", "decompress.h", "gpu_regs.h", "palette.h", "constants/battle.h", "constants/maps.h"]
    {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::write(dir.join(rel), "").unwrap();
    }
    let global = "#include <stdio.h>\ntypedef unsigned int u32; typedef unsigned short u16; typedef unsigned char u8; typedef int bool32;\n\
        #define TRUE 1\n#define FALSE 0\n#define ARRAY_COUNT(a) (sizeof(a) / sizeof(a[0]))\n#define INCGFX_U32(a, b) { 1 }\n#define INCGFX_U16(a, b) { 1 }\n\
        #define BG_CHAR_ADDR(n) 0\n#define BG_SCREEN_ADDR(n) 0\n#define BG_SCREEN_SIZE 1\n#define TILE_SIZE_4BPP 1\n#define PLTT_SIZE_4BPP 1\n#define BG_PLTT_ID(n) 0\n\
        #define CpuFill32(a, b, c) ((void)(b), hechos |= 8)\n#define LoadPalette(a, b, c) ((void)(a), hechos |= 4)\n#define DecompressDataWithHeaderVram(a, b) ((void)(a), (void)(b), hechos++)\n\
        static int hechos;\nstruct S { struct { u8 mapGroup, mapNum; } location; };\nstatic struct S save; static struct S *gSaveBlock1Ptr = &save;\n\
        enum { BATTLE_ENVIRONMENT_GRASS, BATTLE_ENVIRONMENT_CAVE, BATTLE_ENVIRONMENT_FRONTIER, BATTLE_ENVIRONMENT_COUNT };\n#define MAP_BOSQUE (3 | (1 << 8))\n#define MAP_PLAYA 5\n";
    std::fs::write(dir.join("global.h"), global).unwrap();
    let (project, root) = project("codigo");
    let host = Host::Native;
    let f = files(&host, &root);
    let one = |n: &str, spots| Backdrop { id: format!("FONDO_{n}"), name: n.into(), spots };
    let saved = Saved {
        format: 1,
        backdrops: vec![
            one("A", vec![on(Some(Ground::Grass), None), on(None, Some("Playa"))]),
            one("B", vec![on(None, Some("Bosque"))]),
            one("C", vec![on(Some(Ground::Cave), Some("Bosque"))]),
            one("D", vec![on(None, None)]),
        ],
    };
    let main = "\nint main(void)\n{\n    u32 m, e;\n    for (m = 0; m < 3; m++) for (e = 0; e < BATTLE_ENVIRONMENT_COUNT; e++) { const struct ForgeFondo *f; save.location.mapGroup = m == 1; save.location.mapNum = m == 1 ? 3 : m == 2 ? 5 : 9;\n\
        f = Buscar(e); printf(\"%c\", f ? 'A' + (int)(f - sFondos) : '-'); }\n    save.location.mapNum = 9; hechos = 0; printf(\" %d\", ForgeFondo(1, 7)); printf(\"%d\", hechos); printf(\" %d\", ForgeFondo(0, 3)); printf(\"%d\", hechos); printf(\" %d\", ForgeFondoEntrada(1)); printf(\"%d\", ForgeFondoEntrada(0)); return 0;\n}\n";
    std::fs::write(dir.join("fondos.c"), code(&f, &saved.backdrops.iter().collect::<Vec<_>>()).unwrap() + main)
        .unwrap();
    let mut gcc = Command::new("gcc");
    gcc.args(["-std=gnu17", "-Wall", "-Werror", "-Wno-main", "-I"]).arg(&dir).arg(dir.join("fondos.c"));
    let said = gcc.arg("-o").arg(dir.join("fondos")).output().unwrap();
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    let out = Command::new(dir.join("fondos")).output().unwrap();
    // Anywhere: only on the grass. In the wood, its own and another one in its caves. On the beach, always the same.
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "AD-BC-AA- 16 18 11");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&project).unwrap();
}
