//! The person's graphics from end to end on a little engine: groups, grounds, edges, what moves, and that with
//! nothing of theirs the engine is as it came.

use super::sheet::Sheet;
use super::tests::{fixture, png_of, squares};
use super::*;
use std::path::Path;

const HAS: &str = "enum {\n    MB_NORMAL,\n    MB_TALL_GRASS = 2,\n    MB_POND_WATER = 0x10,\n    MB_ICE = 0x20,\n    \
                   MB_JUMP_SOUTH = 0x3B,\n    MB_ANIMATED_DOOR = 0x69,\n    MB_COUNTER = 0x80,\n};\n";
const NONE: [u8; 4] = [0; 4];
const ANIMS: &str = "src/tileset_anims.c";

/// The little engine with more things to happen and with the file of what moves.
fn village(tag: &str) -> (Host, String) {
    let (h, r) = fixture(tag);
    std::fs::write(format!("{r}/{BEHAVIOURS}"), HAS).unwrap();
    std::fs::write(format!("{r}/data/event_scripts.s"), "\t.include \"data/maps/Aldea/scripts.inc\"\n").unwrap();
    std::fs::write(format!("{r}/{ANIMS}"), "void InitTilesetAnim_General(void)\n{\n}\n").unwrap();
    // As the engine writes it, so that putting back what it had is putting back the file.
    let c = Ctx { host: &h, root: &r };
    let layouts = serde_json::to_string_pretty(&c.json(LAYOUTS).unwrap()).unwrap() + "\n";
    std::fs::write(c.path(LAYOUTS), layouts).unwrap();
    let graphics = String::from_utf8(c.read(GRAPHICS).unwrap()).unwrap();
    std::fs::write(c.path(GRAPHICS), format!("{}\n", graphics.trim_end())).unwrap();
    (h, r)
}

/// Every file of a project but Forge's own, to see that nothing changed.
fn engine_of(root: &str) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                if !rel.starts_with("forge/") {
                    out.insert(rel, std::fs::read(&p).unwrap());
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(Path::new(root), Path::new(root), &mut out);
    out
}

/// That the engine is the one it was, saying which files are not.
#[track_caller]
fn same(root: &str, was: &BTreeMap<String, Vec<u8>>) {
    let now = engine_of(root);
    let names: BTreeSet<&String> = now.keys().chain(was.keys()).collect();
    let other: Vec<&String> = names.into_iter().filter(|n| now.get(*n) != was.get(*n)).collect();
    assert!(other.is_empty(), "{other:?}");
}

fn new(rows: &[&str], key: &str, look: Look) -> New {
    let look = Look { key: Some(key.into()), whole: true, ..look };
    New { image: png_of(&squares(rows)), name: key.into(), no_background: false, look }
}

fn does(all: &[&str]) -> Vec<Option<String>> {
    all.iter().map(|d| (!d.is_empty()).then(|| d.to_string())).collect()
}

fn step() -> Look {
    Look { walk: vec![1], ..Look::default() }
}

/// The map as letters: the colour of the middle of each square.
fn seen(png: &[u8]) -> Vec<String> {
    let pic = cover::read_picture(png).unwrap();
    let letter = |x: usize, y: usize| match pic.px[(y * 16 + 8) * pic.w + x * 16 + 8] {
        [0, 0, 0, _] => '-',
        [0, _, 0, _] => '.',
        [255, 0, 0, _] => 'r',
        [0, 0, 255, _] => 'b',
        [255, 255, 255, _] => 'w',
        other => panic!("{other:?}"),
    };
    (0..pic.h / 16).map(|y| (0..pic.w / 16).map(|x| letter(x, y)).collect()).collect()
}

fn map_of(h: &Host, r: &str) -> Vec<String> {
    seen(&map::render(h, r, "Aldea").unwrap().png)
}

/// A post one can see the ground around: only its middle is drawn.
fn post() -> Picture {
    let mut pic = squares(&["b"]);
    for (i, p) in pic.px.iter_mut().enumerate() {
        if !(4..12).contains(&(i % 16)) || !(4..12).contains(&(i / 16)) {
            *p = [0; 4];
        }
    }
    pic
}

/// The corner of a square of the map, where a post leaves its ground to be seen.
fn corner(h: &Host, r: &str, x: usize, y: usize) -> [u8; 4] {
    let pic = cover::read_picture(&map::render(h, r, "Aldea").unwrap().png).unwrap();
    pic.px[y * 16 * pic.w + x * 16]
}

#[test]
fn each_square_does_what_was_said() {
    let (h, r) = village("hace");
    let c = Ctx { host: &h, root: &r };
    adopt(&h, &r, "Aldea", None).unwrap();
    let look = |walk: &[u8], all: &[&str]| Look { walk: walk.to_vec(), does: does(all), ..Look::default() };
    let image = png_of(&squares(&["rbw", "wrb"]));
    let all = ["hierba_alta", "agua", "salta_abajo", "mostrador", "hielo", ""];
    let p = add(&h, &r, "Aldea", &image, "Parque", false, &look(&[], &all)).unwrap();
    // Said nothing of how one walks there, each thing has its own way; the water is one level down.
    let ways: Vec<i32> = p.blocks.iter().map(|b| b >> 10).collect();
    assert_eq!(ways, [3 << 2, 1 << 2, 1, 1, 3 << 2, 1]);
    let sheet = Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap();
    let does_of = |sheet: &Sheet, b: i32| sheet.ways[(b as usize & 0x3FF) - 512].0;
    assert_eq!(p.blocks.iter().map(|&b| does_of(&sheet, b)).collect::<Vec<_>>(), [2, 0x10, 0x3B, 0x80, 0x20, 0]);

    // Water one only looks at, and a ledge, which is a wall whatever is said.
    let id = p.id.unwrap();
    let changed = change(&h, &r, "Aldea", &id, &image, "Parque", false, &look(&[1, 0, 1, 1, 1, 1], &all)).unwrap();
    assert_eq!(changed.blocks.iter().map(|b| b >> 10).collect::<Vec<_>>(), [3 << 2, 1, 1, 1, 3 << 2, 3 << 2]);
    let mine = piece(&h, &r, "Aldea", &id).unwrap();
    assert_eq!((mine.walk, mine.does), (vec![1, 0, 0, 0, 1, 1], all.map(String::from).to_vec()));
    assert_eq!(add(&h, &r, "Aldea", &image, "x", false, &look(&[], &["volcán"; 6])).unwrap_err().code, "tiles_does");
    // The door can be said like the rest.
    let p = add(&h, &r, "Aldea", &png_of(&squares(&["w"])), "Puerta", false, &look(&[], &["puerta"])).unwrap();
    assert!(p.door);
    fs::remove_dir_all(r).unwrap();
}

#[test]
fn the_first_group_is_made_when_it_is_chosen() {
    let (h, r) = village("primero");
    let all = groups(&h, &r, Some("Aldea")).unwrap();
    assert_eq!((all.len(), all[0].pieces, all[0].using), (1, 0, false));
    assert_eq!(adopt(&h, &r, "Aldea", Some("ForgeOtro")).unwrap_err().code, "tiles_group_gone");
    adopt(&h, &r, "Aldea", Some(&all[0].id)).unwrap();
    assert!(state(&h, &r, "Aldea").unwrap().using);
    add(&h, &r, "Aldea", &png_of(&squares(&["b"])), "Flor", false, &Look::default()).unwrap();
    fs::remove_dir_all(r).unwrap();
}

/// A post on the game's grass, on the person's sand and on tall grass: each with its own ground, and the squares made
/// for it go when nobody has them.
#[test]
fn a_thing_goes_on_any_ground() {
    let (h, r) = village("mezclas");
    adopt(&h, &r, "Aldea", None).unwrap();
    let all = [
        new(&["r"], "arena", step()),
        new(&["w"], "hierba", Look { does: does(&["hierba_alta"]), ..Look::default() }),
        New { image: png_of(&post()), ..new(&["b"], "poste", Look::default()) },
        New { image: png_of(&post()), ..new(&["b"], "copa", Look { walk: vec![2], ..Look::default() }) },
    ];
    let p = add_all(&h, &r, "Aldea", &all).unwrap();
    let [sand, grass, post, top] = [0, 1, 2, 3].map(|i| p[i].piece.blocks[0] as u16);
    let at = |x, block| Stroke { x, y: 0, block, under: None };
    paint(&h, &r, "Aldea", &[at(0, sand), at(1, grass)]).unwrap();
    let now = paint(&h, &r, "Aldea", &[at(0, post), at(1, top), at(2, post)]).unwrap();
    assert_eq!(map_of(&h, &r)[0], "bbb");
    let corners = [0, 1, 2].map(|x| corner(&h, &r, x, 0));
    assert_eq!(corners, [[255, 0, 0, 255], [255, 255, 255, 255], [0, 200, 0, 255]]);
    // The one on the floor it was made for is its own square; the others are new ones.
    assert_eq!(now[2], post);
    assert!(now[..2].iter().all(|b| ![sand, grass, post, top].contains(b)));
    // One passes behind the top as on the grass that is under it, with its Pokémon; the post stops all the same.
    let c = Ctx { host: &h, root: &r };
    let sheet = Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap();
    assert_eq!(sheet.ways[(now[1] & 0x3FF) as usize - 512], (2, does::NORMAL));
    assert_eq!((now[1] >> 10, now[0] >> 10), (3 << 2, 1));

    // The same again uses the same squares, and a thing over a thing takes its ground.
    let again = paint(&h, &r, "Aldea", &[at(0, top), at(0, post)]).unwrap();
    assert_eq!(again, now);
    let book = family::read_book(&c, "ForgeBasico").unwrap().unwrap();
    assert_eq!(book.mixes.len(), 2);
    // How one walks there can be changed square by square, as with the game's.
    let walked = paint(&h, &r, "Aldea", &[Stroke { under: Some(sand), ..at(0, post & 0x3FF | 3 << 12) }]).unwrap();
    assert_eq!(walked[0], now[0] & 0x3FF | 3 << 12);
    // The sand goes: what was on it stands on the floor of the map.
    remove(&h, &r, "Aldea", "arena").unwrap();
    assert_eq!(corner(&h, &r, 0, 0), [0, 200, 0, 255]);
    paint(&h, &r, "Aldea", &[at(0, grass), at(1, grass)]).unwrap();
    assert!(family::read_book(&c, "ForgeBasico").unwrap().unwrap().mixes.is_empty());
    fs::remove_dir_all(r).unwrap();
}

/// The game draws reflections right over the lowest of its layers: there is only water there, and the land is over it,
/// also around the edge of the water. A thing on the land has its ground there, and the game is told.
#[test]
fn reflections_are_only_in_the_water() {
    let (h, r) = village("reflejos");
    let c = Ctx { host: &h, root: &r };
    std::fs::write(c.path(BEHAVIOURS), HAS.replace("    MB_ICE", "    MB_REFLECTION_UNDER_BRIDGE = 0x18,\n    MB_ICE"))
        .unwrap();
    let game = "{\n    s16 one = 1;\n\n    for (i = 0; i < height; i++)\n}\n";
    std::fs::write(c.path("src/event_object_movement.c"), game).unwrap();
    let engine = engine_of(&r);
    adopt(&h, &r, "Aldea", None).unwrap();
    // Four rows of land over the water.
    let mut shore = squares(&["b"]);
    shore.px[..4 * 16].fill([0; 4]);
    let water = || Look { does: does(&["agua"]), ..Look::default() };
    let all = [
        new(&["r"], "arena", step()),
        new(&["b"], "charca", water()),
        New { image: png_of(&shore), ..new(&["b"], "orilla", water()) },
        New { image: png_of(&post()), ..new(&["b"], "poste", Look::default()) },
        New { image: png_of(&post()), ..new(&["b"], "copa", Look { walk: vec![2], ..Look::default() }) },
    ];
    let p = add_all(&h, &r, "Aldea", &all).unwrap();
    let [sand, pond, edge, post, top] = [0, 1, 2, 3, 4].map(|i| p[i].piece.blocks[0] as u16);
    let at = |x, y, block| Stroke { x, y, block, under: None };
    paint(&h, &r, "Aldea", &[0, 1].map(|x| at(x, 0, sand)).into_iter().chain([at(2, 0, edge)]).collect::<Vec<_>>())
        .unwrap();
    paint(&h, &r, "Aldea", &[at(0, 1, sand), at(1, 1, pond), at(2, 1, pond)]).unwrap();
    // The whole map, three squares wide.
    let on_land = paint(&h, &r, "Aldea", &[at(0, 0, post), at(1, 0, top), at(0, 1, edge)]).unwrap();
    let on_water = paint(&h, &r, "Aldea", &[at(1, 1, post), at(2, 1, top)]).unwrap();

    let dir = "data/tilesets/secondary/forge_basico";
    let sheet = || Sheet::read(&c, dir, map::EMERALD).unwrap();
    let square = |sheet: &Sheet, b: u16| {
        let n = (b & 0x3FF) as usize - 512;
        let (does, way) = sheet.ways[n];
        // What there is in each of the four corners of each half: `.` nothing, `r`, `b`, `v` the game's green.
        let ink = |e: u16| -> [char; 2] {
            let pixel = |y: usize| {
                let y = if e & 0x800 != 0 { 7 - y } else { y };
                match ((e & 0x3FF) as usize).checked_sub(512).map(|t| sheet.tiles[t][y * 8 + 4]) {
                    None if e & 0x3FF == 0 => '.',
                    None => 'v',
                    Some(0) => '.',
                    Some(_) if e >> 12 < 6 => 'v',
                    Some(n) => match sheet.colours[(e >> 12) as usize - 6][n as usize - 1] {
                        [31, 0, 0] => 'r',
                        _ => 'b',
                    },
                }
            };
            [pixel(0), pixel(7)]
        };
        let half = |at: usize| [0, 2].iter().flat_map(|q| ink(sheet.squares[n][at + q])).collect::<String>();
        (half(0), half(4), does, way)
    };
    let said = |b: u16| square(&sheet(), b);
    let is = |a: &str, b: &str, does: u16, way: u8| (a.to_string(), b.to_string(), does, way);
    use super::does::{COVERED, NORMAL, SPLIT};
    assert_eq!(said(sand), is("rrrr", "....", 0, NORMAL));
    assert_eq!(said(pond), is("bbbb", "....", 0x10, COVERED));
    assert_eq!(said(on_land[3]), is(".bbb", "r...", 0x10, COVERED));
    // On the ground of the game, with its own colours.
    assert_eq!(said(edge), is(".bbb", "v...", 0x10, COVERED));
    let e = sheet().squares[(edge & 0x3FF) as usize - 512][4];
    assert!(e >> 12 == 0 && sheet().tiles[(e & 0x3FF) as usize - 512][32..] == [0; 32]);
    assert_eq!((said(on_land[0]).2, said(on_land[0]).3), (0, COVERED));
    assert_eq!((said(on_land[1]).0, said(on_land[1]).3), ("rrrr".into(), NORMAL));
    // Over the water there is water to be seen in.
    assert_eq!((said(on_water[4]).0, said(on_water[4]).2, said(on_water[4]).3), ("bbbb".into(), 0x18, COVERED));
    assert_eq!((said(on_water[5]).2, said(on_water[5]).3), (0x10, SPLIT));
    // One sees the same as before.
    assert_eq!(corner(&h, &r, 0, 1), [255, 0, 0, 255]);
    assert_eq!(corner(&h, &r, 2, 0), [0, 200, 0, 255]);

    let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
    let asks = text("src/event_object_movement.c");
    assert!(asks.lines().count() == game.lines().count() && asks.contains("ForgeOwnLand(objEvent, width, height)"));
    let code = text("src/data/forge_tileset_anims.h");
    assert!(
        code.contains("if ((set != &gTileset_ForgeBasico) ||") && code.contains("            case MB_POND_WATER:\n")
    );

    // One an older Forge made is made again when the project is opened, and only then.
    let book = "forge/graficos/ForgeBasico.json";
    let (good, kept) = (engine_of(&r), text(book));
    let mut old: Value = serde_json::from_str(&kept).unwrap();
    old.as_object_mut().unwrap().remove("drawn").unwrap();
    std::fs::write(c.path(book), old.to_string()).unwrap();
    let ways = format!("{dir}/metatile_attributes.bin");
    std::fs::write(c.path(&ways), good[&ways].iter().map(|_| 0).collect::<Vec<u8>>()).unwrap();
    std::fs::write(c.path("src/event_object_movement.c"), game).unwrap();
    settled(&h, &r).unwrap();
    same(&r, &good);
    assert_eq!(text(book), kept);
    std::fs::write(c.path(&ways), "x").unwrap();
    settled(&h, &r).unwrap();
    assert_eq!(text(&ways), "x");

    give_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    fs::remove_dir_all(r).unwrap();
}

/// A shore drawn in one with the sea: what does not have the colours of the open sea goes over the reflections.
#[test]
fn the_sand_of_a_shore_is_over_the_reflections() {
    let (h, r) = village("playa");
    let c = Ctx { host: &h, root: &r };
    adopt(&h, &r, "Aldea", None).unwrap();
    // Three squares by three, with sand half a tile wide all around; in the second pose the foam has moved.
    let mut pic = squares(&["bbbbbb", "bbbbbb", "bbbbbb"]);
    for (i, p) in pic.px.iter_mut().enumerate() {
        let (x, y) = (i % 96 % 48, i / 96);
        if x < 4 || y < 4 || x >= 44 || y >= 44 {
            *p = [255, 0, 0, 255];
        } else if x == 4 && y == 6 + i % 96 / 48 {
            *p = [255; 4];
        }
    }
    let sea = |key: &str, terrain: Option<Terrain>| {
        let look = Look { does: vec![Some("agua".into()); 9], poses: Some(2), terrain, ..Look::default() };
        New { image: png_of(&pic), ..new(&["b"], key, look) }
    };
    let edges: Terrain = ["no", "n", "ne", "o", "c", "e", "so", "s", "se"]
        .iter()
        .enumerate()
        .map(|(n, part)| (part.to_string(), [n % 3, n / 3]))
        .collect();
    let made = add_all(&h, &r, "Aldea", &[sea("mar", Some(edges)), sea("laguna", None)]).unwrap();
    let sheet = Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap();
    for piece in &made {
        for (cell, &block) in piece.piece.blocks.iter().enumerate() {
            let n = (block as usize & 0x3FF) - 512;
            assert_eq!(sheet.ways[n], (0x10, does::COVERED));
            let over: Vec<u16> = sheet.squares[n][4..].to_vec();
            assert_eq!(over.iter().all(|e| e & 0x3FF == 0), cell == 4, "{cell}: {over:?}");
        }
        // The one above in the middle: its two tiles above have sand in the four rows on top, and that is all.
        let top = sheet.squares[(piece.piece.blocks[1] as usize & 0x3FF) - 512];
        assert!(top[4] & 0x3FF != 0 && top[6] & 0x3FF == 0);
        let tile = &sheet.tiles[(top[4] as usize & 0x3FF) - 512];
        let sand = if top[4] & 0x800 != 0 { 32..64 } else { 0..32 };
        assert!(tile.iter().enumerate().all(|(i, &ink)| (ink != 0) == sand.contains(&i)));
    }
    fs::remove_dir_all(r).unwrap();
}

/// Two groups with nothing of the game's and a part in common, for two maps next to each other.
#[test]
fn a_map_with_nothing_of_the_games() {
    let (h, r) = village("todo");
    let c = Ctx { host: &h, root: &r };
    let engine = engine_of(&r);
    let town = create_group(&h, &r, Some("Aldea"), "Villa", true, None).unwrap();
    assert_eq!(create_group(&h, &r, Some("Aldea"), "Villa", true, None).unwrap_err().code, "tiles_group_twice");
    let wood = create_group(&h, &r, None, "Bosque", true, Some(&town)).unwrap();
    assert_eq!((town.as_str(), wood.as_str()), ("ForgeMio1", "ForgeMio2"));
    // With no map drawn with them, the engine does not know.
    same(&r, &engine);

    // The ground comes last, and what was there before stands on it.
    let group = format!("@{town}");
    let common = |look: Look| Look { common: Some(true), ..look };
    let edges: Terrain = [("c", [1, 1]), ("no", [0, 0]), ("n", [1, 0]), ("ne", [2, 0]), ("o", [0, 1]), ("e", [2, 1])]
        .into_iter()
        .chain([("so", [0, 2]), ("s", [1, 2]), ("se", [2, 2])])
        .map(|(part, at)| (part.to_string(), at))
        .collect();
    let all = [
        New { image: png_of(&post()), ..new(&["b"], "poste", common(Look::default())) },
        new(&["r"], "tierra", common(step())),
        new(&["bbb", "bwb", "bbb"], "estanque", Look { terrain: Some(edges), walk: vec![1; 9], ..Look::default() }),
        new(&["ww", "ww"], "roca", Look::default()),
    ];
    let p = add_all(&h, &r, &group, &all).unwrap();
    assert!(p[0].piece.blocks[0] < 0x800 && p[2].piece.blocks[0] & 0x3FF > 512);
    same(&r, &engine);

    adopt(&h, &r, "Aldea", Some(&town)).unwrap();
    let st = state(&h, &r, "Aldea").unwrap();
    assert_eq!((st.using, st.whole, st.title.as_deref(), st.pieces, st.back), (true, true, Some("Villa"), 4, Some(0)));
    // It is left with its first ground, and nothing of what the game had.
    assert_eq!(map_of(&h, &r), ["rrr", "rrr"]);
    let plan: Plan = serde_json::from_value(json!({
        "relleno": "tierra",
        "terrenos": [{"terreno": "estanque", "rects": [[-1, -1, 3, 3]]}],
        "encima": [[null, null, "poste"], [null, null, null]],
        "borde": {"pieza": "roca", "suelo": "tierra"},
    }))
    .unwrap();
    let painted = paint_map(&h, &r, "Aldea", &plan).unwrap();
    assert!(painted.cells == 5 && painted.full.len() == 2);
    // The pond goes on out of the map: there its edge is only on the inside.
    assert_eq!(map_of(&h, &r), ["wbb", "wbr"]);
    assert_eq!(corner(&h, &r, 2, 0), [255, 0, 0, 255]);
    let around = border(&h, &r, "Aldea").unwrap();
    assert!(around.mine && (around.width, around.height, around.side) == (2, 2, 2));
    assert_eq!(seen(&around.png), ["wwww"; 4]);
    border_back(&h, &r, "Aldea").unwrap();
    assert_eq!(seen(&border(&h, &r, "Aldea").unwrap().png), ["rrrr"; 4]);

    // The painter gets the ones of the group and the ones it shares.
    let palette = map::palette(&h, &r, "Aldea").unwrap();
    let names: Vec<&str> = palette.pieces.iter().filter_map(|p| p.mine.as_deref()).collect();
    assert_eq!(names, ["roca", "estanque", "tierra", "poste"]);
    let told = palette.told.unwrap();
    assert_eq!((told.things.len(), told.edged.len(), told.edged[0].parts.len()), (1, 1, 9));
    assert!(told.grounds.contains(&(p[1].piece.blocks[0] as u16)) && told.over.is_some());

    // The engine is told of the two sets, each in its seat.
    let headers = String::from_utf8(c.read(HEADERS).unwrap()).unwrap();
    for (set, second) in [("ForgeBase1", "FALSE"), ("ForgeMio1", "TRUE")] {
        let text = &headers[headers.find(&format!("gTileset_{set} =")).unwrap()..];
        assert!(
            text.starts_with(&format!("gTileset_{set} =\n{{\n    .isCompressed = TRUE,\n    .isSecondary = {second},"))
        );
    }
    assert!(!headers.contains("ForgeMio2"));
    let shared =
        Sheet::read(&c, "data/tilesets/primary/forge_base_1", Limits { tiles: 0, metatiles: 0, pals: 0 }).unwrap();
    assert_eq!((shared.tiles[0], shared.squares[0]), ([0; 64], [0; 8]));

    // The other group sees what they share, and a thing of the first one stays in the first.
    adopt(&h, &r, "Aldea", Some(&wood)).unwrap();
    let names: Vec<_> = map::palette(&h, &r, "Aldea").unwrap().pieces.into_iter().filter_map(|p| p.mine).collect();
    assert_eq!(names, ["tierra", "poste"]);
    let all = groups(&h, &r, Some("Aldea")).unwrap();
    let ids: Vec<(&str, bool, usize)> = all.iter().map(|g| (g.id.as_str(), g.using, g.common)).collect();
    assert_eq!(ids[..2], [("ForgeMio2", true, 2), ("ForgeMio1", false, 2)]);
    assert_eq!(all[0].with, ["ForgeMio1"]);
    assert_eq!(remove_group(&h, &r, &wood).unwrap_err().code, "tiles_group_used");

    // Back to the game's, everything of the engine is as it came.
    give_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    for group in [&wood, &town] {
        remove_group(&h, &r, group).unwrap();
    }
    assert!(groups(&h, &r, None).unwrap().is_empty() && !fs::exists(c.path("forge/graficos/ForgeBase1.json")));
    fs::remove_dir_all(r).unwrap();
}

/// Through a group that goes with the game's basic set and then through one that has nothing of the game's: it goes
/// back all the same, also with what the first versions wrote down of it.
#[test]
fn a_map_goes_back_from_whatever_group_it_is_in() {
    let (h, r) = village("vueltas");
    let c = Ctx { host: &h, root: &r };
    let engine = engine_of(&r);
    let town = create_group(&h, &r, Some("Aldea"), "Villa", true, None).unwrap();
    add_all(&h, &r, &format!("@{town}"), &[new(&["r"], "tierra", step())]).unwrap();
    // What the first versions wrote down of a map that kept its basic set.
    let older = || {
        let note = c.path("forge/original/data/layouts/Aldea/map.bin.json");
        let mut had: Value = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        let of = had.as_object_mut().unwrap();
        assert!(of.shift_remove("primary_tileset").is_some() && of.shift_remove("filled").is_some());
        of["floor"] = json!(0x3001);
        std::fs::write(&note, had.to_string()).unwrap();
    };
    for old in [None, Some(0), Some(1)] {
        for way in [&[town.as_str()][..], &[town.as_str(), "ForgeBasico"]] {
            adopt(&h, &r, "Aldea", None).unwrap();
            for (n, group) in way.iter().enumerate() {
                if old == Some(n) {
                    older();
                }
                adopt(&h, &r, "Aldea", Some(group)).unwrap();
                let st = state(&h, &r, "Aldea").unwrap();
                assert_eq!((st.whole, st.back), (*group == town, Some(0)), "{old:?} {group}");
            }
            if old == Some(way.len()) {
                older();
                // Nor is everything taken for painted.
                assert!(way.len() > 1 || state(&h, &r, "Aldea").unwrap().back == Some(0));
            }
            give_back(&h, &r, "Aldea").unwrap();
            same(&r, &engine);
        }
    }

    // A wider map goes back with the game's own floor on what is new, not with a number of the person's.
    adopt(&h, &r, "Aldea", Some(&town)).unwrap();
    crate::mapedit::resize(&h, &r, "Aldea", &crate::mapedit::Resize { up: 0, down: 0, left: 1, right: 0 }).unwrap();
    give_back(&h, &r, "Aldea").unwrap();
    let wide = [0x3001, 0x3001, 0x3001, 0x0600, 0x3001, 0x3001, 0x0600, 0x3001];
    assert_eq!(map::render(&h, &r, "Aldea").unwrap().blocks, wide);
    fs::remove_dir_all(r).unwrap();
}

/// A Forge of before gave a map back with the person's basic set still in it. It is put right by itself, and that set
/// is not taken away while a map has it.
#[test]
fn a_map_left_half_way_back_goes_the_rest() {
    let (h, r) = village("medias");
    let c = Ctx { host: &h, root: &r };
    let engine = engine_of(&r);
    let town = create_group(&h, &r, Some("Aldea"), "Villa", true, None).unwrap();
    let broken = || {
        adopt(&h, &r, "Aldea", Some(&town)).unwrap();
        for rel in ["data/layouts/Aldea/map.bin", "data/layouts/Aldea/border.bin"] {
            std::fs::write(c.path(rel), &engine[rel]).unwrap();
        }
        let layouts = String::from_utf8(engine[LAYOUTS].clone()).unwrap();
        std::fs::write(c.path(LAYOUTS), layouts.replace("gTileset_Basico", "gTileset_ForgeBase1")).unwrap();
    };
    // Nobody knows what it had.
    broken();
    assert_eq!(remove_group(&h, &r, &town).unwrap_err().code, "tiles_group_used");
    std::fs::write(c.path(LAYOUTS), &engine[LAYOUTS]).unwrap();
    adopt(&h, &r, "Aldea", None).unwrap();
    give_back(&h, &r, "Aldea").unwrap();
    for how in 0..4 {
        broken();
        match how {
            0 => settled(&h, &r).unwrap(),
            2 => {
                // Its set is not even in the engine any more: the map does not open, until the project does.
                std::fs::write(c.path(HEADERS), &engine[HEADERS]).unwrap();
                assert_eq!(map::render(&h, &r, "Aldea").unwrap_err().code, "map_tileset_unknown");
                let manifest = serde_json::from_value(json!({
                    "format": 1, "name": "x", "game": "emerald", "engine": { "repo": "x", "tag": "x" }
                }));
                crate::project::presented(&h, crate::project::Project::new(r.clone(), manifest.unwrap()));
                map::render(&h, &r, "Aldea").unwrap();
            }
            1 => {
                adopt(&h, &r, "Aldea", None).unwrap();
                assert_eq!(state(&h, &r, "Aldea").unwrap().back, Some(0));
                give_back(&h, &r, "Aldea").unwrap();
            }
            _ => remove_group(&h, &r, &town).unwrap(),
        }
        same(&r, &engine);
    }
    // That Forge let the group be taken away as well, and nothing said any more that its files were there. With
    // nothing of Forge's left, only another map tells which set it was.
    let mut layouts: Value = serde_json::from_slice(&engine[LAYOUTS]).unwrap();
    let mut other = layouts["layouts"][0].clone();
    (other["id"], other["name"]) = (json!("LAYOUT_BOSQUE"), json!("Bosque_Layout"));
    layouts["layouts"].as_array_mut().unwrap().push(other);
    let text = |layouts: &Value| (serde_json::to_string_pretty(layouts).unwrap() + "\n").into_bytes();
    let mut engine = engine;
    engine.insert(LAYOUTS.into(), text(&layouts));
    layouts["layouts"][0]["primary_tileset"] = json!("gTileset_ForgeBase1");
    std::fs::write(c.path(LAYOUTS), text(&layouts)).unwrap();
    std::fs::create_dir_all(c.path("data/tilesets/primary/forge_base_1/palettes")).unwrap();
    for name in ["tiles.png", "metatiles.bin", "palettes/00.pal"] {
        std::fs::write(c.path(&format!("data/tilesets/primary/forge_base_1/{name}")), "x").unwrap();
    }
    for rel in [KEPT, ORIGINAL] {
        std::fs::remove_dir_all(c.path(rel)).unwrap();
    }
    // Cut short anywhere, all of it is done or nothing is.
    let half = fs::cuts::files(Path::new(&r));
    let writes = fs::cuts::everywhere(|| fs::cuts::copy(&half, &format!("{r}-corte")), |r| settled(&h, r));
    assert!(writes > 4, "{writes}");
    settled(&h, &r).unwrap();
    same(&r, &engine);
    fs::remove_dir_all(r).unwrap();
}

/// What goes around a map is given back too when it is asked for with the person's graphics on.
#[test]
fn the_border_of_the_game_comes_back_with_the_map() {
    let (h, r) = village("borde");
    let engine = engine_of(&r);
    let square = |block: u16| Around { cells: Some(vec![vec![What::Block(block)]]), ..Around::default() };
    let mine = || border(&h, &r, "Aldea").unwrap().mine;
    set_border(&h, &r, "Aldea", &square(0x3001)).unwrap();
    assert!(mine());
    adopt(&h, &r, "Aldea", None).unwrap();
    border_back(&h, &r, "Aldea").unwrap();
    assert!(!mine());
    give_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    assert!(!mine());
    // Without asking for it, the map goes back with the one the person had put, and to the game's from there.
    set_border(&h, &r, "Aldea", &square(0x3001)).unwrap();
    adopt(&h, &r, "Aldea", None).unwrap();
    give_back(&h, &r, "Aldea").unwrap();
    assert!(mine() && border(&h, &r, "Aldea").unwrap().blocks == [0x3001; 4]);
    border_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    fs::remove_dir_all(r).unwrap();
}

/// A map that took a group with nothing in it has nothing on it, until the first ground comes: it covers all of it, and
/// that is nothing the person has painted.
#[test]
fn the_first_ground_covers_an_empty_map() {
    let (h, r) = village("vacio");
    let engine = engine_of(&r);
    let group = create_group(&h, &r, Some("Aldea"), "Nuevo", true, None).unwrap();
    adopt(&h, &r, "Aldea", Some(&group)).unwrap();
    add_all(&h, &r, "Aldea", &[new(&["b"], "roca", Look::default())]).unwrap();
    assert_eq!(map_of(&h, &r), ["---", "---"]);
    let p = add_all(&h, &r, "Aldea", &[new(&["r"], "tierra", step()), new(&["w"], "nieve", step())]).unwrap();
    assert_eq!(map_of(&h, &r), ["rrr", "rrr"]);
    assert_eq!(seen(&border(&h, &r, "Aldea").unwrap().png), ["rrrr"; 4]);
    assert_eq!(state(&h, &r, "Aldea").unwrap().back, Some(0));
    let snow = p[1].piece.blocks[0] as u16;
    paint(&h, &r, "Aldea", &[Stroke { x: 1, y: 0, block: snow, under: None }]).unwrap();
    assert_eq!((map_of(&h, &r), state(&h, &r, "Aldea").unwrap().back), (vec!["rwr".into(), "rrr".into()], Some(1)));
    give_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    fs::remove_dir_all(r).unwrap();
}

/// A group with nothing of the game's has more room, and what does not fit in one of its halves goes to the other.
#[test]
fn a_whole_group_has_twice_the_room() {
    let (h, r) = village("doble");
    create_group(&h, &r, Some("Aldea"), "Mío", true, None).unwrap();
    // Each of them has 400 tiles that are like no other.
    let busy = |seed: usize| {
        let px = (0..160 * 160)
            .map(|i| {
                let (x, y) = (i % 160, i / 160);
                let tile = seed * 1000 + y / 8 * 20 + x / 8 + 1;
                let dot = match y % 8 {
                    0 | 1 => tile >> (y % 8 * 8 + x % 8) & 1 == 1,
                    2 => x % 8 < 3,
                    _ => false,
                };
                if dot {
                    [248, 0, 0, 255]
                } else {
                    [0, 0, 248, 255]
                }
            })
            .collect();
        png_of(&Picture { w: 160, h: 160, px })
    };
    let one = |seed: usize| {
        let look = Look::default();
        add(&h, &r, "@ForgeMio1", &busy(seed), &format!("Muro {seed}"), false, &look)
    };
    assert!(!one(0).unwrap().local && one(1).unwrap().local);
    let full = groups(&h, &r, None).unwrap()[0].full;
    assert!(full >= 78, "{full}");
    assert_eq!(one(2).unwrap_err().code, "tiles_full");
    let seen = preview(&h, &r, "@ForgeMio1", &busy(2), false, None, &Look::default()).unwrap();
    assert_eq!((seen.fits, seen.alone), (false, false));
    fs::remove_dir_all(r).unwrap();
}

/// A house as people draw them: 6 × 6 squares and forty colours, more than two of the game's lists, with the sky to be
/// seen through its corners. It is seen point by point as it was drawn, and what is not house is the ground.
#[test]
fn a_big_house_of_forty_colours_has_no_stains() {
    let (h, r) = village("casona");
    adopt(&h, &r, "Aldea", None).unwrap();
    let colour = |n: usize| [(n * 40 % 256) as u8 & 0xF8, (n * 88 % 256) as u8 & 0xF8, (n / 4 * 24) as u8 & 0xF8, 255];
    let px: Vec<[u8; 4]> = (0..96 * 96)
        .map(|i| (i % 96, i / 96))
        .map(|(x, y)| match (x, y) {
            // The sides of the roof go in as it goes up.
            (_, 0..=39) if x + y / 2 < 20 || 95 - x + y / 2 < 20 => NONE,
            (_, 0..=39) => colour((x / 3 + y) % 14),
            // Two windows and a door over a wall that gets darker, none of them on the lines of the squares.
            (13..=26 | 69..=82, 50..=63) => colour(24 + (x + y) % 8),
            (43..=54, 70..) => colour(32 + (x / 2 + y / 3) % 8),
            _ => colour(14 + (y - 40) / 8 + (x + y) % 4),
        })
        .collect();
    let all: BTreeSet<[u8; 4]> = px.iter().copied().filter(|c| *c != NONE).collect();
    assert_eq!(all.len(), 40);
    let image = png_of(&Picture { w: 96, h: 96, px: px.clone() });
    let house = preview(&h, &r, "Aldea", &image, false, None, &Look::default()).unwrap();
    assert_eq!((house.width, house.height, house.approx, house.off, house.fits), (6, 6, 0, false, true));
    let shown = cover::read_picture(&house.png).unwrap();
    for (i, (was, now)) in px.iter().zip(&shown.px).enumerate() {
        let (x, y) = (i % 96, i / 96);
        let ground = *was == NONE;
        let same = if ground {
            !all.contains(now) || now[3] == 0
        } else {
            super::image::game_colour(was) == super::image::game_colour(now)
        };
        assert!(same, "{x},{y}: {was:?} {now:?}");
    }
    fs::remove_dir_all(r).unwrap();
}

/// A ground of one colour is no background: there would be nothing left.
#[test]
fn a_plain_ground_is_not_taken_for_a_background() {
    let (h, r) = village("liso");
    adopt(&h, &r, "Aldea", None).unwrap();
    let asked = |rows: &[&str]| {
        preview(&h, &r, "Aldea", &png_of(&squares(rows)), false, None, &Look::default()).unwrap().background
    };
    assert_eq!((asked(&["r"]), asked(&["rrr", "rbr", "rrr"])), (false, true));
    fs::remove_dir_all(r).unwrap();
}

/// A flag of three poses: its first pose is in the set, the others wait in their own pictures, and the game is told
/// how to change them. When it goes, nothing of it is left.
#[test]
fn what_moves_is_told_to_the_game() {
    let (h, r) = village("mueve");
    let c = Ctx { host: &h, root: &r };
    adopt(&h, &r, "Aldea", None).unwrap();
    add(&h, &r, "Aldea", &png_of(&squares(&["w"])), "Pared", false, &Look::default()).unwrap();
    let engine = engine_of(&r);
    let look = Look { poses: Some(3), every: Some(11), ..Look::default() };
    let image = png_of(&squares(&["rbw"]));
    let seen = preview(&h, &r, "Aldea", &image, false, None, &look).unwrap();
    assert_eq!((seen.width, super::proofs::seen(&seen.strip.unwrap())), (1, vec!["rbw".to_string()]));
    let flag = add(&h, &r, "Aldea", &image, "Bandera", false, &look).unwrap();
    paint(&h, &r, "Aldea", &[Stroke { x: 1, y: 0, block: flag.blocks[0] as u16, under: None }]).unwrap();

    let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
    let start = String::from_utf8(engine[ANIMS].clone()).unwrap();
    let include =
        "// SeCaVa Forge >>> gráficos propios\n#include \"data/forge_tileset_anims.h\"\n// SeCaVa Forge <<<\n";
    assert_eq!(text(ANIMS), format!("{start}{include}"));
    let code = text("src/data/forge_tileset_anims.h");
    // One tile: the four of the flag are the same. After the empty one and the wall.
    assert!(code.contains("TILE_OFFSET_4BPP(514)), 1 * TILE_SIZE_4BPP);"), "{code}");
    assert!(code.contains("sSecondaryTilesetAnimCounterMax = 30;"), "{code}");
    assert!(
        text(HEADERS).contains("void InitTilesetAnim_ForgeBasico(void);\nconst struct Tileset gTileset_ForgeBasico")
    );
    assert!(text(HEADERS).contains("    .callback = InitTilesetAnim_ForgeBasico,\n"));
    let dir = "data/tilesets/secondary/forge_basico";
    let tiles = |rel: &str| map::read_tiles(&c, &format!("{dir}/{rel}")).unwrap();
    assert_eq!(tiles("anim/0_0.png")[0], tiles("tiles.png")[2]);
    let poses = [0, 1, 2].map(|p| tiles(&format!("anim/0_{p}.png"))[0][0]);
    assert!(poses.iter().collect::<BTreeSet<_>>().len() == 3 && !poses.contains(&0));
    let told = map::palette(&h, &r, "Aldea").unwrap().told.unwrap();
    assert_eq!((told.moving[0].every, told.moving[0].poses, told.moving[0].ids.len()), (10, 3, 1));
    assert_eq!(super::proofs::seen(&told.moving[0].png), ["rbw"]);
    let mine = piece(&h, &r, "Aldea", flag.id.as_ref().unwrap()).unwrap();
    assert_eq!((mine.poses, mine.every), (3, 10));

    remove(&h, &r, "Aldea", flag.id.as_ref().unwrap()).unwrap();
    same(&r, &engine);
    let two = png_of(&squares(&["rb"]));
    let look = Look { poses: Some(3), ..Look::default() };
    assert_eq!(add(&h, &r, "Aldea", &two, "x", false, &look).unwrap_err().code, "tiles_strip");
    fs::remove_dir_all(r).unwrap();
}

/// A television of the person's is not changed for one of the game's houses.
#[test]
fn a_television_stays_as_it_is_drawn() {
    let (h, r) = village("tele");
    let c = Ctx { host: &h, root: &r };
    std::fs::write(c.path(BEHAVIOURS), HAS.replace("    MB_COUNTER", "    MB_TELEVISION = 0x86,\n    MB_COUNTER"))
        .unwrap();
    let tv = "    if (MapGridGetMetatileBehaviorAt(x, y) == MB_TELEVISION)\n";
    std::fs::write(c.path("src/tv.c"), tv).unwrap();
    adopt(&h, &r, "Aldea", None).unwrap();
    let engine = engine_of(&r);
    let look = Look { does: does(&["tele"]), ..Look::default() };
    let p = add(&h, &r, "Aldea", &png_of(&squares(&["b"])), "Tele", false, &look).unwrap();
    let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
    assert_eq!(text("src/tv.c").lines().count(), 1);
    assert!(text("src/tv.c").contains("&& !({ bool32 ForgeOwnTv(s32, s32); ForgeOwnTv(x, y); }))\n"));
    assert!(text("src/data/forge_tileset_anims.h").contains("return set == &gTileset_ForgeBasico;"));
    // A television that cannot be told apart is not made.
    remove(&h, &r, "Aldea", &p.id.unwrap()).unwrap();
    same(&r, &engine);
    std::fs::write(c.path("src/tv.c"), "").unwrap();
    let e = add(&h, &r, "Aldea", &png_of(&squares(&["b"])), "Tele", false, &look).unwrap_err();
    assert_eq!((e.code, e.detail.as_str()), ("tiles_engine_other", "src/tv.c"));
    fs::remove_dir_all(r).unwrap();
}

/// Nor is a PC, when it is turned on and off. An engine that asks in another way is left as it is.
#[test]
fn a_computer_stays_as_it_is_drawn() {
    let (h, r) = village("ordenador");
    let c = Ctx { host: &h, root: &r };
    std::fs::write(
        c.path(BEHAVIOURS),
        HAS.replace("    MB_COUNTER", "    MB_PC = 0x83,\n    MB_TELEVISION = 0x86,\n    MB_COUNTER"),
    )
    .unwrap();
    let (tv, pc) = (
        "    if (MapGridGetMetatileBehaviorAt(x, y) == MB_TELEVISION)\n",
        "    return (MetatileBehavior_IsPC(GetAttributeByMetatileIdAndMapLayout(tileId, METATILE_ATTRIBUTE_BEHAVIOR, FALSE)));\n",
    );
    std::fs::write(c.path("src/tv.c"), tv).unwrap();
    std::fs::write(c.path("src/field_specials.c"), pc).unwrap();
    adopt(&h, &r, "Aldea", None).unwrap();
    let engine = engine_of(&r);
    let put = |what: &str| {
        let look = Look { does: does(&[what]), ..Look::default() };
        add(&h, &r, "Aldea", &png_of(&squares(&["b"])), what, false, &look).unwrap().id.unwrap()
    };
    let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
    let code = "src/data/forge_tileset_anims.h";
    let computer = put("pc");
    assert!(text("src/field_specials.c").contains("&& !({ bool32 ForgeOwnPc(u32); ForgeOwnPc(tileId); }));\n"));
    assert_eq!((text("src/field_specials.c").lines().count(), text("src/tv.c")), (1, tv.to_string()));
    assert!(text(code).contains("return set == &gTileset_ForgeBasico;") && !text(code).contains("ForgeOwnTv"));
    // With a television too, the set is told once.
    let tele = put("tele");
    assert_eq!(text(code).matches("extern const struct Tileset gTileset_ForgeBasico;").count(), 1);
    assert!(
        text(code).contains("bool32 ForgeOwnPc(u32 tile)\n{")
            && text(code).contains("bool32 ForgeOwnTv(s32 x, s32 y)\n{")
    );
    remove(&h, &r, "Aldea", &computer).unwrap();
    assert_eq!(text("src/field_specials.c"), pc);
    remove(&h, &r, "Aldea", &tele).unwrap();
    same(&r, &engine);
    std::fs::write(c.path("src/field_specials.c"), "// otra cosa\n").unwrap();
    put("pc");
    assert_eq!(text("src/field_specials.c"), "// otra cosa\n");
    assert!(!c.read(code).is_ok_and(|had| !had.is_empty()));
    fs::remove_dir_all(r).unwrap();
}

/// A set as the first versions of Forge left it: its pieces keep their numbers, their floor and their answers, and
/// going back leaves the engine as it came.
#[test]
fn a_set_of_the_first_versions_goes_on() {
    let (h, r) = village("antes");
    let c = Ctx { host: &h, root: &r };
    let engine = engine_of(&r);
    adopt(&h, &r, "Aldea", None).unwrap();
    // What it wrote: each set by itself in the lists, and a book without the answers.
    let dir = "data/tilesets/secondary/forge_basico";
    let red = 0x6000 | 513;
    let sheet = Sheet {
        tiles: vec![[0; 64], [2; 64]],
        colours: vec![vec![[0, 0, 31], [31, 0, 0]]],
        squares: vec![[1, 1, 1, 1, 0, 0, 0, 0], [1, 1, 1, 1, red, red, red, red], [1, 1, 1, 1, red, red, red, red]],
        ways: vec![(0, 1), (0, 2), (0x69, 1)],
    };
    sheet.write(&c, dir, Seat::place(map::EMERALD, true), false).unwrap();
    for rel in [GRAPHICS, METATILES, HEADERS] {
        let now = String::from_utf8(c.read(rel).unwrap()).unwrap();
        let old = now
            .replace("// SeCaVa Forge >>> gráficos propios\n", "\n// Gráficos propios, añadidos con SeCaVa Forge.\n")
            .replace("// SeCaVa Forge <<<\n", "");
        std::fs::write(c.path(rel), old).unwrap();
    }
    let image = png_of(&squares(&["r", "r"]));
    std::fs::create_dir_all(c.path("forge/graficos/ForgeBasico")).unwrap();
    std::fs::write(c.path("forge/graficos/ForgeBasico/01.png"), &image).unwrap();
    let blocks = [513 | 3 << 12, 514 | 1 << 10];
    let book = json!({"format": 1, "pieces": [{"name": "Torre", "width": 1, "height": 2, "blocks": blocks, "door": true,
        "image": "forge/graficos/ForgeBasico/01.png"}], "free": []});
    std::fs::write(c.path("forge/graficos/ForgeBasico.json"), book.to_string()).unwrap();

    let had = piece(&h, &r, "Aldea", "Torre").unwrap();
    assert_eq!((had.walk, had.door, had.no_background), (vec![2, 0], Some(1), false));
    let wall = add(&h, &r, "Aldea", &png_of(&squares(&["b"])), "Pared", false, &Look::default()).unwrap();
    assert_eq!(wall.blocks, [515 | 1 << 10]);
    let book = family::read_book(&c, "ForgeBasico").unwrap().unwrap();
    assert_eq!((book.format, book.floor, book.pieces[0].floor), (FORMAT, 0x3001, 0x3001));
    assert_eq!(book.pieces[0].blocks, blocks);
    assert!(book.pieces[0].shown.is_none());
    let text = String::from_utf8(c.read(HEADERS).unwrap()).unwrap();
    assert_eq!(text.matches("struct Tileset gTileset_ForgeBasico").count(), 1);
    give_back(&h, &r, "Aldea").unwrap();
    same(&r, &engine);
    fs::remove_dir_all(r).unwrap();
}

/// A window on a wall, a wall that is only of the group and one that is shared with the same name.
#[test]
fn a_thing_goes_on_a_wall_too() {
    let (h, r) = village("pared");
    let town = create_group(&h, &r, None, "Villa", true, None).unwrap();
    let wood = create_group(&h, &r, None, "Bosque", true, Some(&town)).unwrap();
    let common = |look: Look| Look { common: Some(true), ..look };
    let first = [new(&["r"], "suelo", common(step())), new(&["r"], "pared", common(Look::default()))];
    add_all(&h, &r, &format!("@{town}"), &first).unwrap();
    let window = New { image: png_of(&post()), ..new(&["b"], "ventana", Look::default()) };
    let second = [new(&["w"], "pared", Look::default()), window];
    let at = format!("@{wood}");
    let made = add_all(&h, &r, &at, &second).unwrap();
    // The one of the group has the name before the one it shares, which has another for it.
    adopt(&h, &r, "Aldea", Some(&wood)).unwrap();
    let plan: Plan = serde_json::from_value(json!({
        "relleno": "suelo",
        "suelo": [["pared", "comun:pared", null], [null, null, null]],
        "encima": [["ventana", ["ventana", 0, 0], "ventana"], [null, null, null]],
        "paso": [[null, 1, null], [null, null, 0]],
    }))
    .unwrap();
    paint_map(&h, &r, "Aldea", &plan).unwrap();
    let corners = [0, 1, 2].map(|x| corner(&h, &r, x, 0));
    assert_eq!(corners, [[255, 255, 255, 255], [255, 0, 0, 255], [255, 0, 0, 255]]);
    let c = Ctx { host: &h, root: &r };
    let ways: Vec<u16> = Place::of(&c, "Aldea").unwrap().blocks.iter().map(|b| b >> 10).collect();
    assert_eq!(ways, [1, 3 << 2, 1, 3 << 2, 3 << 2, 1]);
    // Once more they are the ones there are, also the one that is shared.
    let again = add_all(&h, &r, &at, &second).unwrap();
    assert_eq!(again[1].piece.blocks, made[1].piece.blocks);
    let shared = add_all(&h, &r, &at, &first[1..]).unwrap();
    assert!((shared[0].piece.blocks[0] & 0x3FF) < 512);
    let all = groups(&h, &r, None).unwrap();
    assert_eq!(all.iter().map(|g| (g.pieces, g.common)).collect::<BTreeSet<_>>(), [(0, 2), (2, 2)].into());
    let other = [new(&["b"], "pared", Look::default())];
    assert_eq!(add_all(&h, &r, &at, &other).unwrap_err().code, "tiles_key_twice");
    fs::remove_dir_all(r).unwrap();
}

/// A path one can see the ground through, all around: a post on its edge has the edge under it, and the ground under
/// the edge. If there is no room for that, the ground alone.
#[test]
fn a_thing_goes_on_an_edge() {
    let (h, r) = village("orilla");
    let c = Ctx { host: &h, root: &r };
    let group = create_group(&h, &r, None, "Villa", true, None).unwrap();
    let mut path = squares(&["www", "www", "www"]);
    for (i, p) in path.px.iter_mut().enumerate() {
        if !(4..44).contains(&(i % 48)) || !(4..44).contains(&(i / 48)) {
            *p = [0; 4];
        }
    }
    // Only the right half of the post, to see the edge beside it.
    let mut small = post();
    for (i, p) in small.px.iter_mut().enumerate() {
        if i % 16 < 8 {
            *p = [0; 4];
        }
    }
    let names = ["no", "n", "ne", "o", "c", "e", "so", "s", "se"];
    let edges: Terrain = names.iter().enumerate().map(|(n, part)| (part.to_string(), [n % 3, n / 3])).collect();
    let look = Look { terrain: Some(edges), walk: vec![1; 9], ..Look::default() };
    let all = [
        new(&["r"], "tierra", step()),
        New { image: png_of(&path), ..new(&["w"], "camino", look) },
        New { image: png_of(&small), ..new(&["b"], "poste", Look::default()) },
    ];
    let p = add_all(&h, &r, &format!("@{group}"), &all).unwrap();
    adopt(&h, &r, "Aldea", Some(&group)).unwrap();
    let plan = |over: Value| -> Plan {
        let path = json!([{"terreno": "camino", "rects": [[0, 1, 3, 1]]}]);
        serde_json::from_value(json!({"relleno": "tierra", "terrenos": path, "encima": over})).unwrap()
    };
    paint_map(&h, &r, "Aldea", &plan(json!([[null, null, null], [null, "poste", ["camino", 1, 1]]]))).unwrap();
    let look = |x: usize, y: usize, dx: usize, dy: usize| {
        let pic = cover::read_picture(&map::render(&h, &r, "Aldea").unwrap().png).unwrap();
        pic.px[(y * 16 + dy) * pic.w + x * 16 + dx]
    };
    let (red, white, blue) = ([255, 0, 0, 255], [255, 255, 255, 255], [0, 0, 255, 255]);
    let post_there = || [(0, 0), (0, 6), (10, 8)].map(|(dx, dy)| look(1, 1, dx, dy));
    assert_eq!(post_there(), [red, white, blue]);
    // The middle has taken the place of the edge that was there.
    assert_eq!(look(2, 1, 0, 0), white);
    // The painter knows that it stays there, and which are plain ground.
    let told = map::palette(&h, &r, "Aldea").unwrap().told.unwrap();
    let [ground, edge, post] = [(0, 0), (1, 1), (2, 0)].map(|(n, cell)| p[n].piece.blocks[cell] as u16);
    assert!(told.grounds.contains(&edge) && !told.grounds.contains(&post));
    assert!(told.flat.contains(&(ground & 0x3FF)) && !told.flat.contains(&(edge & 0x3FF)));
    assert!(told.mixes.contains(&[Place::of(&c, "Aldea").unwrap().blocks[4] & 0x3FF, edge, post & 0x3FF]));

    // The ground of the edge changes, and it is seen past it too.
    let other = png_of(&squares(&["b"]));
    change(&h, &r, "Aldea", p[0].piece.id.as_ref().unwrap(), &other, "tierra", false, &step()).unwrap();
    assert_eq!(post_there(), [blue, white, blue]);

    // With no room for it, what is under the post is what is under the edge.
    let mut b = bench(&c, "Aldea").unwrap();
    let s = b.s;
    assert_eq!(b.family.stays_under(s, edge), Some(edge));
    b.family.plain = true;
    assert_eq!(b.family.stays_under(s, edge).map(|u| u & 0x3FF), Some(ground & 0x3FF));
    fs::remove_dir_all(r).unwrap();
}

/// A map from nothing, with its size and what goes around it, and the same again when it is there: nothing changes,
/// but what is said to.
#[test]
fn a_whole_map_in_one_order() {
    let (h, r) = village("entero");
    let c = Ctx { host: &h, root: &r };
    let group = create_group(&h, &r, None, "Villa", true, None).unwrap();
    let pieces = [new(&["r"], "tierra", step()), new(&["b"], "muro", Look::default())];
    add_all(&h, &r, &format!("@{group}"), &pieces).unwrap();
    let whole = |width: usize| -> WholeMap {
        serde_json::from_value(json!({
            "nombre": "Nueva", "titulo": "Nueva villa", "ancho": width, "alto": 2, "grupo": group, "como": "Aldea",
            "relleno": "tierra", "piezas": [["muro", width - 1, 0]], "borde": {"pieza": "muro"},
        }))
        .unwrap()
    };
    let painted = place_map(&h, &r, &whole(4)).unwrap();
    assert!(painted.made);
    let look = || seen(&map::render(&h, &r, "Nueva").unwrap().png);
    assert_eq!(look(), ["rrrb", "rrrr"]);
    assert_eq!(seen(&border(&h, &r, "Nueva").unwrap().png), ["bbbb"; 4]);
    let had = engine_of(&r);
    let painted = place_map(&h, &r, &whole(4)).unwrap();
    assert_eq!((painted.made, painted.cells), (false, 0));
    same(&r, &had);
    place_map(&h, &r, &whole(6)).unwrap();
    assert_eq!(look(), ["rrrrrb", "rrrrrr"]);
    // Said nothing of its ground, the rest goes on what there is.
    let more: Plan = serde_json::from_value(json!({"piezas": [["muro", 0, 1]]})).unwrap();
    assert_eq!(paint_map(&h, &r, "Nueva", &more).unwrap().cells, 1);
    assert_eq!(look(), ["rrrrrb", "brrrrr"]);

    // With nothing in common, the game cannot go from one to the other: it is told.
    crate::mapedit::connect(&h, &r, "Aldea", "up", "Nueva", 0).unwrap();
    let told = crate::mapedit::check_map(&h, &r, "Aldea").unwrap();
    assert_eq!(told.iter().map(|i| (i.code, i.stops)).collect::<Vec<_>>(), [("connection_other_basics", false)]);
    adopt(&h, &r, "Aldea", Some(&group)).unwrap();
    assert!(crate::mapedit::check_map(&h, &r, "Aldea").unwrap().is_empty());
    // A plan of another size is not painted, and nothing of it stays.
    let had = engine_of(&r);
    let wrong = WholeMap { plan: serde_json::from_value(json!({"suelo": [["tierra"]]})).unwrap(), ..whole(5) };
    assert_eq!(place_map(&h, &r, &wrong).unwrap_err().code, "tiles_rows");
    same(&r, &had);
    let _ = c;
    fs::remove_dir_all(r).unwrap();
}

/// With `FORGE_TEST_DECOMP`: on the real engine, in both games, a group with everything a square can do and something
/// that moves, on a map of the game's. The map given back, there is nothing of it left.
#[test]
fn the_real_engines_take_them() {
    let Some((h, r, from)) = super::tests::real_copy("todo") else { return };
    let c = Ctx { host: &h, root: &r };
    for file in [ANIMS, "src/tv.c", "src/field_specials.c"] {
        std::fs::copy(from.join(file), c.path(file)).unwrap();
    }
    std::fs::create_dir_all(c.path("forge")).unwrap();
    for (game, name) in [("emerald", "LittlerootTown"), ("firered", "PalletTown_Frlg")] {
        let manifest = format!(r#"{{"format":1,"name":"P","game":"{game}","engine":{{"repo":"","tag":""}}}}"#);
        std::fs::write(c.path(crate::project::MANIFEST), manifest).unwrap();
        let engine = engine_of(&r);
        let town = create_group(&h, &r, Some(name), "Villa", true, None).unwrap();
        let all = happens(crate::project::game_of(&h, &r));
        // One square for each, in rows of eight, each of a colour of its own.
        let (w, tall) = (8, all.len().div_ceil(8));
        let mut pic = squares(&vec!["rbrbrbrb"; tall]);
        for (i, p) in pic.px.iter_mut().enumerate() {
            let at = i / 16 % 8 + i / (16 * 128) * 8;
            *p = [at as u8 * 6 + 8, 100, 40, 255];
        }
        let does = (0..w * tall).map(|i| all.get(i).map(|h| h.id.to_string())).collect();
        let pieces = [
            new(&["r"], "suelo", step()),
            New { image: png_of(&pic), ..new(&["r"], "todo", Look { does, ..Look::default() }) },
            new(&["rb"], "bandera", Look { poses: Some(2), ..Look::default() }),
            new(&["w"], "puerta", Look { does: super::proofs::does(&["puerta"]), ..Look::default() }),
        ];
        let made = add_all(&h, &r, &format!("@{town}"), &pieces).unwrap();
        adopt(&h, &r, name, Some(&town)).unwrap();
        let plan: Plan = serde_json::from_value(json!({
            "relleno": "suelo", "piezas": [["todo", 1, 1], ["bandera", 0, 0], ["puerta", 0, 1]],
            "borde": {"pieza": "bandera"},
        }))
        .unwrap();
        paint_map(&h, &r, name, &plan).unwrap();
        // What the game reads says of each square what was said of it.
        let palette = map::palette(&h, &r, name).unwrap();
        assert!(palette.told.is_some() && palette.pieces.len() == 4);
        let sets = Sets::load(&c, &Place::of(&c, name).unwrap().layout).unwrap();
        let told = map::parse_behaviors(&String::from_utf8_lossy(&c.read(BEHAVIOURS).unwrap()));
        for (what, &block) in all.iter().zip(&made[1].piece.blocks) {
            let id = block as usize & 0x3FF;
            let is = sets.primary.behaviors.get(id).copied().unwrap_or(0xFFFF);
            assert_eq!(is, super::does::behaviour(&told, what.id), "{game}: {}", what.id);
            assert_eq!((block >> 10) & 3 == 0, what.walk == 1, "{game}: {}", what.id);
        }
        let tv = std::fs::read_to_string(c.path("src/tv.c")).unwrap();
        assert!(
            tv.contains("ForgeOwnTv(x, y)")
                && tv.lines().count() == engine["src/tv.c"].split(|b| *b == b'\n').count() - 1
        );
        let pc = std::fs::read_to_string(c.path("src/field_specials.c")).unwrap();
        assert_eq!(pc.matches("ForgeOwnPc(tileId)").count(), 1);
        give_back(&h, &r, name).unwrap();
        remove_group(&h, &r, &town).unwrap();
        same(&r, &engine);
    }
    fs::remove_dir_all(r).unwrap();
}
