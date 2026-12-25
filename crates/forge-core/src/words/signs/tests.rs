use super::super::{Kind, Word};
use super::*;
use crate::host::Host;
use std::path::{Path, PathBuf};

/// What the engine of the tests has in English in a Spanish game, that says none of the words: «CONDITION».
const UNSAID: u32 = 0xb58a_46da;
const GAMES: [Game; 2] = [Game::Emerald, Game::Firered];

fn engine() -> Option<(String, Base)> {
    let root = std::env::var("FORGE_TEST_DECOMP").ok()?;
    let spanish = std::fs::read_to_string(Path::new(&root).join("src/battle_main.c")).unwrap().contains("Montañero");
    Some((root, if spanish { Base::Castellano } else { Base::Ingles }))
}

fn words(all: &[(Kind, &str)]) -> Words {
    let word = |one: &str| Word { one: one.into(), many: Some(one.into()), ..Word::default() };
    Words { words: all.iter().map(|(kind, one)| (*kind, word(one))).collect(), ..Words::default() }
}

fn candela() -> Words {
    words(&[
        (Kind::Pokemon, "Lumen"),
        (Kind::Ball, "Lucerna"),
        (Kind::Pokedex, "Cuaderno"),
        (Kind::Trainer, "Farolero"),
        (Kind::Center, "Posada"),
        (Kind::Mart, "Tienda"),
        (Kind::Gym, "Faro"),
        (Kind::Pokenav, "Brújula"),
        (Kind::Bag, "Zurrón"),
        (Kind::Region, "Candela"),
    ])
}

/// All of them called the same.
fn same(one: &str) -> Words {
    let kinds = [Kind::Pokemon, Kind::Pokedex, Kind::Trainer, Kind::Center, Kind::Mart, Kind::Gym];
    words(&kinds.into_iter().chain([Kind::Pokenav, Kind::Region]).map(|kind| (kind, one)).collect::<Vec<_>>())
}

/// A name of the most letters there can be, one with nothing but wide ones, and one of a single letter.
const NAMES: [&str; 5] = ["Ñu", "Alférez de la Ciénaga", "Extraordinariamentes", "MWMWMWMWMWMWMWMWMWMW", "Ó"];

/// The pictures of the engine and what they are drawn with, in a folder of its own.
fn folder(root: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("forge-letreros-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("forge")).unwrap();
    let mut rels: BTreeSet<String> = SIGNS.iter().map(|s| s.png.to_string()).collect();
    rels.extend(SCREENS.iter().flat_map(|s| s.files).map(|rel| rel.to_string()));
    rels.extend(["src/fonts.c", "charmap.txt"].map(str::to_string));
    rels.extend(SIGNS.iter().filter_map(|s| if let Hues::List(rel) = s.hues { Some(rel.to_string()) } else { None }));
    for file in ["normal", "narrow", "narrower", "small", "small_narrower"] {
        rels.insert(format!("graphics/fonts/latin_{file}.png"));
    }
    for rel in rels {
        std::fs::create_dir_all(dir.join(&rel).parent().unwrap()).unwrap();
        std::fs::copy(Path::new(root).join(&rel), dir.join(&rel)).unwrap();
    }
    dir
}

/// Every file of a folder.
fn all(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut ways = vec![dir.to_path_buf()];
    while let Some(way) = ways.pop() {
        for entry in std::fs::read_dir(way).unwrap().flatten() {
            if entry.path().is_dir() {
                ways.push(entry.path());
            } else {
                let rel = entry.path().strip_prefix(dir).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(entry.path()).unwrap());
            }
        }
    }
    out
}

/// What is in the folder but for what Forge keeps for itself.
fn game_of(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    all(dir).into_iter().filter(|(rel, _)| !rel.starts_with("forge/")).collect()
}

fn apply(f: &Files, words: &Words, base: Base, game: Game) {
    fs::together(f.host, f.root, || {
        lift(f, None)?;
        put(f, words, base, game)
    })
    .unwrap();
}

#[test]
fn every_sign_of_the_engine_is_known() {
    let Some((root, base)) = engine() else { return };
    let f = Files::new(&Host::Native, &root, "words_file");
    let mut strange = Vec::new();
    for sign in SIGNS {
        let files = now(&f, sign.png).unwrap().unwrap();
        let sum = seen(&Board::read(&files, sign.png).unwrap().panel(&sign.at).unwrap(), sign).unwrap().sum;
        let says = if base == Base::Castellano { sign.es } else { sign.en };
        if !says.is_empty() && !sign.known.contains(&sum) && (base != Base::Castellano || sum != UNSAID) {
            strange.push(format!("{} {sum:#010x}", sign.id));
        }
    }
    assert!(strange.is_empty(), "{strange:?}");
}

/// What a sign says, reading its points letter by letter: the text of these that is there, with nothing more.
fn read(kit: &mut Kit, sign: &Sign, panel: &Panel, texts: &[String]) -> Option<String> {
    let [left, top, right, bottom] = sign.room;
    let ink: BTreeSet<(usize, isize)> = (left..right)
        .flat_map(|x| (top..bottom).map(move |y| (x, y)))
        .filter(|(x, y)| sign.style.rows.contains(&low(panel.px[y * panel.w + x])))
        .map(|(x, y)| (x, y as isize - sign.top as isize))
        .collect();
    let from = ink.iter().map(|p| p.0).min()?;
    for text in texts {
        for letters in sign.style.letters {
            // Each letter where the ones before it end, and there is no other point but the ones of the letters.
            let mut left = ink.clone();
            let mut whole = true;
            let Some(down) = kit.write(letters, text).unwrap().map(|w| sign.lower(&w).unwrap_or(0)) else { continue };
            for n in 1..=text.chars().count() {
                let some: String = text.chars().take(n).collect();
                let Some(written) = kit.write(letters, &some).unwrap() else { break };
                for (x, y, _) in written.dots.iter().filter(|d| d.2 == Dot::Ink) {
                    left.remove(&(x + from, y + down));
                    // An accent can be over the place of the sign, and nothing else.
                    whole &= ink.contains(&(x + from, y + down)) || sign.top as isize + y < top as isize && *y < 0;
                }
            }
            if whole && left.is_empty() {
                return Some(text.clone());
            }
        }
    }
    None
}

/// Every screen that a picture is seen in: the picture itself, or what each of its screens shows.
fn seen_in(files: &Bytes, png: &'static str) -> BTreeMap<&'static str, (usize, Vec<u8>)> {
    let board = Board::read(files, png).unwrap();
    if board.screens.is_empty() {
        return [(png, (board.picture.img.w, board.picture.img.px))].into();
    }
    let across = if png.contains("pokenav") { 32 } else { 30 };
    let mut out = BTreeMap::new();
    for (rel, places) in &board.screens {
        let mut px = vec![0; places.len() * SIDE * SIDE];
        for (i, place) in places.iter().enumerate() {
            let n = usize::from(place & 0x3FF);
            if n >= board.picture.squares() {
                continue;
            }
            let first = i / across * SIDE * across * SIDE + i % across * SIDE;
            for (y, row) in turned(&board.picture.square(n), *place).chunks(SIDE).enumerate() {
                px[first + y * across * SIDE..][..SIDE].copy_from_slice(row);
            }
        }
        out.insert(*rel, (across * SIDE, px));
    }
    out
}

/// The points of a screen where a sign can have letters.
fn places_of(sign: &Sign, screen: &str, w: usize) -> Vec<usize> {
    let [left, top, right, bottom] = sign.room;
    let mut out = Vec::new();
    let mut add = |x0: usize, y0: usize, a: usize, b: usize| {
        for y in (0..SIDE).filter(|y| (top..bottom).contains(&(b * SIDE + y))) {
            for x in (0..SIDE).filter(|x| (left..right).contains(&(a * SIDE + x))) {
                out.push((y0 + y) * w + x0 + x);
            }
        }
    };
    match sign.at {
        At::Squares(said) => {
            for (b, row) in numbers(said).into_iter().enumerate() {
                for (a, n) in row.into_iter().enumerate() {
                    add(n % (w / SIDE) * SIDE, n / (w / SIDE) * SIDE, a, b);
                }
            }
        }
        At::Screens { files, size, .. } => {
            for (_, x, y) in files.iter().filter(|(rel, _, _)| *rel == screen) {
                for (a, b) in (0..size.1).flat_map(|b| (0..size.0).map(move |a| (a, b))) {
                    add((x + a) * SIDE, (y + b) * SIDE, a, b);
                }
            }
        }
    }
    out
}

/// With any words, every sign says its own, whole and inside its place, and nothing else of the pictures changes.
#[test]
fn every_sign_says_the_words_and_nothing_else_changes() {
    let Some((root, base)) = engine() else { return };
    let host = Host::Native;
    let f = Files::new(&host, &root, "words_file");
    let mut kit = Kit::new(f);
    let mut said: BTreeMap<&str, String> = BTreeMap::new();
    for (words, game) in std::iter::once(candela())
        .chain(NAMES.map(same))
        .chain([Kind::Pokemon, Kind::Pokedex, Kind::Trainer].map(|kind| words(&[(kind, "Lumen")])))
        .flat_map(|words| GAMES.map(|game| (words.clone(), game)))
    {
        for (png, signs) in wanted(&words, base, game) {
            let files = now(&f, png).unwrap().unwrap();
            let (new, sums) = drawn(&mut kit, png, &files, &signs).unwrap();
            let (old_board, board) = (Board::read(&files, png).unwrap(), Board::read(&new, png).unwrap());
            for (sign, texts) in &signs {
                let was = seen(&old_board.panel(&sign.at).unwrap(), sign).unwrap();
                assert_eq!(sums.contains_key(sign.id), sign.known.contains(&was.sum), "{} {texts:?}", sign.id);
                let panel = board.panel(&sign.at).unwrap();
                if !sums.contains_key(sign.id) {
                    continue;
                }
                assert_eq!(seen(&panel, sign).map_or(0, |s| s.sum), sums[sign.id], "{}", sign.id);
                if sign.style.letters.is_empty() {
                    assert!(seen(&panel, sign).is_none(), "{}", sign.id);
                    continue;
                }
                let read = read(&mut kit, sign, &panel, texts);
                let read = read.unwrap_or_else(|| panic!("{} no dice nada de {texts:?}", sign.id));
                if words == candela() {
                    said.insert(sign.id, read);
                }
            }
            // Where there is something else, it is of a sign that has been drawn.
            let mine: Vec<&Sign> = signs.iter().map(|s| s.0).filter(|s| sums.contains_key(s.id)).collect();
            for (screen, (w, px)) in seen_in(&new, png) {
                let old = &seen_in(&files, png)[screen].1;
                let places: BTreeSet<usize> = mine.iter().flat_map(|s| places_of(s, screen, w)).collect();
                let out = (0..px.len()).find(|i| px[*i] != old[*i] && !places.contains(i));
                assert_eq!(out.map(|i| (i % w, i / w)), None, "{png} {screen}");
            }
            // The squares that the code uses by their number, and the ones it does not even read, are the same.
            if let Some(screens) = screens_of(png) {
                let every = 0..old_board.picture.squares();
                for n in every.filter(|n| screens.taken.contains(n) || *n >= screens.most) {
                    assert_eq!(old_board.picture.square(n), board.picture.square(n), "{png} {n}");
                }
            }
            // And of the file, only the part with the points.
            let parts = |png: &[u8]| {
                let first = png.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
                (png[..first].to_vec(), png[png.len() - 12..].to_vec())
            };
            assert_eq!(parts(&files[png]), parts(&new[png]), "{png}");
        }
    }
    let expected: &[(&str, &str)] = if base == Base::Castellano {
        &[
            ("dex_title", "CUADERNO"),
            ("dex_back", "VER EL CUADERNO"),
            ("dex_close", "CERRAR CUADERNO"),
            ("pc_data", "INFO LUMEN"),
            ("pc_party", "EQUIPO LUMEN"),
            ("dex_region", "CANDELA"),
            ("dex_region_frlg", "CANDELA"),
            ("gym_board", "FAR"),
        ]
    } else {
        &[
            ("dex_title", "CUADERNO"),
            ("dex_back", "BACK TO CUADERNO"),
            ("dex_close", "CLOSE CUADERNO"),
            ("pc_data", "LUMEN DATA"),
            ("pc_party", "PARTY LUMEN"),
            ("dex_region", "CANDELA"),
            ("dex_region_frlg", "CANDELA"),
            ("gym_board", "FAR"),
        ]
    };
    println!("{said:#?}");
    for (id, text) in expected {
        assert_eq!(said[id], *text, "{id}");
    }
}

/// The smaller name of the PokéNav goes away only if the bigger one says something else: «POKéNAVEGADOR» does not say
/// how the Pokémon are called, and «POKéMON NAVIGATOR» does.
#[test]
fn the_names_of_the_navigator_change_together() {
    for (base, both) in [(Base::Castellano, false), (Base::Ingles, true)] {
        for (kind, changes) in [(Kind::Pokemon, both), (Kind::Pokenav, true)] {
            let wanted = wanted(&words(&[(kind, "Lumen")]), base, Game::Emerald);
            let ids: Vec<&str> = wanted.values().flatten().map(|(sign, _)| sign.id).collect();
            assert!(["nav_name", "nav_title"].iter().all(|id| ids.contains(id) == changes), "{kind:?} {ids:?}");
        }
    }
}

/// Drawn, drawn again, drawn with others, taken off: twice is once, and the engine is left as it was.
#[test]
fn the_pictures_come_back() {
    let Some((root, base)) = engine() else { return };
    let dir = folder(&root, "vuelta");
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let f = Files::new(&host, &here, "words_file");
    let was = all(&dir);
    let date = |rel: &str| std::fs::metadata(dir.join(rel)).unwrap().modified().unwrap();
    for game in GAMES {
        apply(&f, &Words::default(), base, game);
        // Words that no picture says.
        apply(&f, &words(&[(Kind::Ball, "Lucerna"), (Kind::Bag, "Zurrón")]), base, game);
        assert_eq!(game_of(&dir), was, "sin palabras no se escribe nada");
        // The copy of a file that has been given back is empty.
        let own = all(&dir).into_iter().filter(|(rel, bytes)| rel.starts_with("forge/") && !bytes.is_empty());
        assert_eq!(own.count(), 0);

        apply(&f, &candela(), base, game);
        let first = all(&dir);
        let changed: Vec<&String> = was.keys().filter(|rel| first[*rel] != was[*rel]).collect();
        assert!(changed.len() > 6, "{changed:?}");
        let dates: Vec<_> = first.keys().map(|rel| date(rel)).collect();
        apply(&f, &candela(), base, game);
        assert_eq!(all(&dir), first);
        assert_eq!(first.keys().map(|rel| date(rel)).collect::<Vec<_>>(), dates, "la segunda vez no escribe nada");

        apply(&f, &same("Ñu"), base, game);
        assert_ne!(game_of(&dir), was);
        apply(&f, &candela(), base, game);
        assert_eq!(game_of(&dir), first.into_iter().filter(|(rel, _)| !rel.starts_with("forge/")).collect());
        apply(&f, &Words::default(), base, game);
        assert_eq!(game_of(&dir), was, "el motor vuelve como estaba");
        assert!(!dir.join(FILE).exists());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The picture with other points where a sign is, as if somebody had drawn there.
fn painted(files: &Bytes, sign: &Sign, texts: &str, kit: &mut Kit) -> Vec<u8> {
    let mut board = Board::read(files, sign.png).unwrap();
    let panel = board.panel(&sign.at).unwrap();
    let was = seen(&panel, sign).unwrap();
    let new = sign.write(kit, &panel, &was, &[texts.to_string()]).unwrap().unwrap();
    assert!(board.set(&sign.at, &new));
    board.written(files, sign.png).unwrap().remove(sign.png).unwrap()
}

#[test]
fn what_the_person_has_drawn_stays() {
    let Some((root, base)) = engine() else { return };
    let dir = folder(&root, "suyo");
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let f = Files::new(&host, &here, "words_file");
    let mut kit = Kit::new(f);
    let sign = |id: &str| SIGNS.iter().find(|s| s.id == id).unwrap();
    let says = |id: &str| {
        let files = now(&f, sign(id).png).unwrap().unwrap();
        seen(&Board::read(&files, sign(id).png).unwrap().panel(&sign(id).at).unwrap(), sign(id)).unwrap().sum
    };
    let (data, party) = (sign("pc_data"), sign("pc_party"));
    let png = data.png;
    let was = f.bytes(png).unwrap();
    let game_party = says("pc_party");
    let mine = painted(&now(&f, png).unwrap().unwrap(), data, "MIS COSAS", &mut kit);

    // With one of their own before the words: that one stays, and the others say the words.
    fs::together(&host, &here, || f.put(png, Some(&mine))).unwrap();
    let own = says("pc_data");
    apply(&f, &candela(), base, Game::Emerald);
    assert_eq!(says("pc_data"), own);
    let forge_party = says("pc_party");
    assert_ne!(forge_party, game_party);
    // Its original was kept already, and it is still the one of the game.
    assert_eq!(f.kept(png).unwrap().unwrap(), was);
    let shown = look(&f, &candela(), base, Game::Emerald).unwrap();
    assert!(shown.len() > 5 && shown.iter().all(|s| s.before != s.after));
    apply(&f, &Words::default(), base, Game::Emerald);
    assert_eq!(f.bytes(png).unwrap(), mine);
    assert_eq!(f.kept(png).unwrap().unwrap(), was);
    assert_eq!(f.own_bytes(&format!("{APART}/{png}")).unwrap(), None);
    fs::together(&host, &here, || f.put(png, None)).unwrap();
    assert_eq!(f.bytes(png).unwrap(), was);

    // With the words already there, over what Forge has drawn.
    apply(&f, &candela(), base, Game::Emerald);
    let mine = painted(&now(&f, png).unwrap().unwrap(), data, "MIS COSAS", &mut kit);
    std::fs::write(dir.join(png), &mine).unwrap();
    let own = says("pc_data");
    apply(&f, &candela(), base, Game::Emerald);
    assert_eq!((says("pc_data"), says("pc_party")), (own, forge_party));
    apply(&f, &same("Ñu"), base, Game::Emerald);
    assert_eq!(says("pc_data"), own);
    assert!(![forge_party, game_party].contains(&says("pc_party")));
    apply(&f, &Words::default(), base, Game::Emerald);
    assert_eq!((says("pc_data"), says("pc_party")), (own, game_party));
    // The rest of the picture is the one of the game.
    let (now_px, was_px) = (Picture::read(&f.bytes(png).unwrap(), png), Picture::read(&was, png));
    let (now_px, was_px) = (now_px.unwrap().img, was_px.unwrap().img);
    let places = places_of(data, png, was_px.w);
    assert!((0..was_px.px.len()).all(|i| now_px.px[i] == was_px.px[i] || places.contains(&i)));
    assert!(places_of(party, png, was_px.w).iter().all(|i| now_px.px[*i] == was_px.px[*i]));

    // A point of the card, whose squares go where its screens say: those are the ones of the game again.
    for (game, card) in [(Game::Emerald, SCREENS[0].png), (Game::Firered, SCREENS[1].png)] {
        let was = now(&f, card).unwrap().unwrap();
        apply(&f, &candela(), base, game);
        let drawn = f.bytes(card).unwrap();
        let mut one = Picture::read(&drawn, card).unwrap();
        one.img.px[2 * one.img.w + 100] ^= 1;
        std::fs::write(dir.join(card), one.written(&drawn).unwrap()).unwrap();
        for words in [candela(), same("Ñu"), Words::default()] {
            apply(&f, &words, base, game);
        }
        let back = now(&f, card).unwrap().unwrap();
        let other: Vec<_> = was.keys().filter(|rel| back[*rel] != was[*rel]).collect();
        assert_eq!(other, [&card]);
        let [mut was, back] = [&was, &back].map(|files| Picture::read(&files[card], card).unwrap().img.px);
        was[2 * one.img.w + 100] ^= 1;
        assert!(was == back);
    }

    // A file that is not a picture of the game any more is left alone.
    std::fs::write(dir.join(png), &was).unwrap();
    std::fs::write(dir.join("graphics/pokedex/menu.png"), b"otra cosa").unwrap();
    apply(&f, &candela(), base, Game::Emerald);
    assert_eq!(std::fs::read(dir.join("graphics/pokedex/menu.png")).unwrap(), b"otra cosa");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// To look at them: everything as it would be left, in the folder that is said.
#[test]
fn volcar() {
    let (Some((root, base)), Ok(out)) = (engine(), std::env::var("LETREROS_A")) else { return };
    let host = Host::Native;
    let f = Files::new(&host, &root, "words_file");
    let mut kit = Kit::new(f);
    for (name, words) in
        [("candela", candela()), ("largo", same(NAMES[1])), ("ancho", same(NAMES[2])), ("corto", same("Ñu"))]
    {
        for game in GAMES {
            for (png, signs) in wanted(&words, base, game) {
                let files = now(&f, png).unwrap().unwrap();
                for (rel, bytes) in drawn(&mut kit, png, &files, &signs).unwrap().0 {
                    let to = Path::new(&out).join(name).join(rel);
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::fs::write(to, bytes).unwrap();
                }
            }
        }
    }
}
