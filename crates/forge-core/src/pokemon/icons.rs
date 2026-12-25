//! The colours of the small ones of the menus.
//!
//! In the game each of them is painted with one of six lists of colours, and all six are there at once. They were made
//! for the game's own Pokémon: anybody else painted with them looks dull. So up to three of the lists, the ones the
//! fewest of the game's have, are made for the person's, and whoever of the game's had one of those goes on with the
//! list that looks the most like it: the ones made for the person's keep for them all the room that is to spare.
//! Nothing is done while the game's lists are good enough.

use super::*;
use crate::cover::{closest, merge};
use crate::pokeart::{dressed, points_of, Colour, Points, COLOURS};

/// The lists that can be made for the person's, the one the fewest of the game's have first.
const GIVEN: [usize; 3] = [4, 5, 3];
/// How far from its colour a point of a small one can be, on average, before another list is made: the square of the
/// distance, in colours of the game.
const FAR: u64 = 5;
/// How much further than that the person's can go so that the game's look better in their list: it cannot be told.
const SLACK: u64 = 1;
/// How many times more the person's are given weight, four times more each, before leaving their list as it was.
const HEAVIER: usize = 6;
/// Ways of sharing them out that are tried, and how many times each is made better.
const TRIES: usize = 6;
const ROUNDS: usize = 8;
/// What the entries call the small ones and the list each is painted with.
const SMALL_ONES: [(&str, &str); 2] = [("iconSprite", "iconPalIndex"), ("iconSpriteFemale", "iconPalIndexFemale")];
/// Where the game's are, painted again.
const AGAIN: &str = "graphics/pokemon/forge/_iconos";

/// How many points have each colour.
type Count = BTreeMap<Colour, u32>;

/// The six lists as this game has them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Shared {
    pub lists: Vec<Vec<[u8; 3]>>,
    /// Which of them are the person's.
    pub given: Vec<usize>,
}

/// How far these points are from the colours of a list.
fn off(count: &Count, list: &[Colour]) -> u64 {
    let far = |a: Colour, b: Colour| (0..3).map(|k| (a[k].abs_diff(b[k]) as u64).pow(2)).sum::<u64>();
    count.iter().map(|(c, n)| list.get(closest(list, *c)).map_or(0, |o| far(*o, *c)) * *n as u64).sum()
}

/// The list these small ones would have if it were only for them.
fn made_for(all: &[&Count]) -> Vec<Colour> {
    let mut count = Count::new();
    for (c, n) in all.iter().flat_map(|one| one.iter()) {
        *count.entry(*c).or_default() += n;
    }
    let mut best = merge(&count, COLOURS);
    let mut least = off(&count, &best);
    for _ in 0..ROUNDS {
        // Each colour becomes the middle of the points that take it.
        let mut takes: BTreeMap<usize, Vec<(Colour, u64)>> = BTreeMap::new();
        for (c, n) in &count {
            takes.entry(closest(&best, *c)).or_default().push((*c, *n as u64));
        }
        let middle = |points: Vec<(Colour, u64)>| {
            let n: u64 = points.iter().map(|(_, n)| n).sum();
            [0, 1, 2].map(|k| ((points.iter().map(|(c, n)| c[k] as u64 * n).sum::<u64>() + n / 2) / n) as u8)
        };
        let mut next: Vec<Colour> = takes.into_values().map(middle).collect();
        next.sort_unstable();
        next.dedup();
        // The places left are for whoever is worst off.
        while next.len() < COLOURS {
            let worst = |(c, n): &(&Colour, &u32)| off(&Count::from([(**c, **n)]), &next);
            let Some((c, _)) = count.iter().max_by_key(worst).filter(|one| worst(one) > 0) else { break };
            next.push(*c);
            next.sort_unstable();
        }
        let now = off(&count, &next);
        if now >= least {
            break;
        }
        (best, least) = (next, now);
    }
    best
}

/// The best way found of having `n` lists for them besides the ones left of the game's.
fn grouped(all: &[Count], left: &[Vec<Colour>], n: usize) -> Vec<Vec<Colour>> {
    let alone: Vec<Vec<Colour>> = all.iter().map(|one| made_for(&[one])).collect();
    let mut best: Option<(u64, Vec<Vec<Colour>>)> = None;
    for first in 0..all.len().min(TRIES) {
        // Each one starts from the one that is worst off with the ones before.
        let mut lists = vec![alone[first * all.len() / all.len().min(TRIES)].clone()];
        while lists.len() < n {
            let worst = (0..all.len()).max_by_key(|&i| lists.iter().map(|l| off(&all[i], l)).min());
            lists.push(alone[worst.unwrap_or(0)].clone());
        }
        for _ in 0..ROUNDS {
            let theirs =
                |one: &Count| (0..n + left.len()).min_by_key(|&i| off(one, lists.iter().chain(left).nth(i).unwrap()));
            let homes: Vec<usize> = all.iter().map(|one| theirs(one).unwrap_or(0)).collect();
            let total = |lists: &[Vec<Colour>]| -> u64 {
                all.iter().map(|one| lists.iter().chain(left).map(|l| off(one, l)).min().unwrap_or(0)).sum()
            };
            let next: Vec<Vec<Colour>> = (0..n)
                .map(|i| {
                    let who: Vec<&Count> =
                        all.iter().zip(&homes).filter(|(_, h)| **h == i).map(|(one, _)| one).collect();
                    if who.is_empty() {
                        lists[i].clone()
                    } else {
                        made_for(&who)
                    }
                })
                .collect();
            let (was, now) = (total(&lists), total(&next));
            if best.as_ref().is_none_or(|(least, _)| was.min(now) < *least) {
                best = Some(if now < was { (now, next.clone()) } else { (was, lists.clone()) });
            }
            if now >= was {
                break;
            }
            lists = next;
        }
    }
    best.map_or_else(Vec::new, |(_, lists)| lists)
}

fn counted(px: &Points) -> Count {
    let mut count = Count::new();
    px.iter().flatten().for_each(|c| *count.entry(*c).or_default() += 1);
    count
}

fn plain(list: &[[u8; 3]]) -> Vec<Colour> {
    list.iter().skip(1).map(|c| c.map(|v| v >> 3)).collect()
}

/// A list as the game has it, with `first` for what cannot be seen.
fn full(first: [u8; 3], list: &[Colour]) -> Vec<[u8; 3]> {
    let mut colours = vec![first];
    colours.extend(list.iter().map(|c| c.map(|v| v << 3)));
    colours.resize(COLOURS + 1, [0; 3]);
    colours
}

/// Makes the lists of the person's good for whoever of the game's had them too, as far as the person's do not lose by
/// it. `had`: the game's and the list each of them had.
fn kinder(shared: &mut Shared, all: &[Points], had: &[(usize, Count)]) {
    let counts: Vec<Count> = all.iter().map(counted).filter(|c| !c.is_empty()).collect();
    let lists: Vec<Vec<Colour>> = shared.lists.iter().map(|l| plain(l)).collect();
    let best = |one: &Count| (0..lists.len()).min_by_key(|&i| off(one, &lists[i])).unwrap_or(0);
    for &at in &shared.given {
        let mine: Vec<(&Count, u64)> =
            counts.iter().filter(|c| best(c) == at).map(|c| (c, off(c, &lists[at]) + total(c) * SLACK)).collect();
        let theirs: Vec<&Count> = had.iter().filter(|(list, _)| *list == at).map(|(_, c)| c).collect();
        // The more the person's weigh, the less is left for the others: the first that does them no harm is it.
        let found = (0..HEAVIER).find_map(|n| {
            let heavy: Vec<Count> =
                mine.iter().map(|(c, _)| c.iter().map(|(c, n_of)| (*c, n_of << (2 * n))).collect()).collect();
            let list = made_for(&heavy.iter().chain(theirs.iter().copied()).collect::<Vec<_>>());
            mine.iter().all(|(c, most)| off(c, &list) <= *most).then_some(list)
        });
        if let Some(list) = found.filter(|_| !theirs.is_empty()) {
            shared.lists[at] = full(shared.lists[at][0], &list);
        }
    }
}

fn total(count: &Count) -> u64 {
    count.values().map(|n| *n as u64).sum()
}

/// The six lists of a game with these small ones besides its own.
pub(super) fn share(all: &[Points], game: &[Vec<[u8; 3]>]) -> Shared {
    let counts: Vec<Count> = all.iter().map(counted).filter(|c| !c.is_empty()).collect();
    let mut out = Shared { lists: game.to_vec(), given: Vec::new() };
    let ways = GIVEN.iter().filter(|&&n| n < game.len()).count().min(counts.len());
    for n in 0..=ways {
        if n > 0 {
            out.given = GIVEN[..n].to_vec();
            let left: Vec<Vec<Colour>> =
                game.iter().enumerate().filter(|(i, _)| !out.given.contains(i)).map(|(_, l)| plain(l)).collect();
            for (at, list) in out.given.iter().zip(grouped(&counts, &left, n)) {
                out.lists[*at] = full(game[*at].first().copied().unwrap_or_default(), &list);
            }
        }
        let lists: Vec<Vec<Colour>> = out.lists.iter().map(|l| plain(l)).collect();
        let good = |one: &Count| lists.iter().any(|l| off(one, l) <= FAR * total(one));
        if counts.iter().all(good) {
            break;
        }
    }
    out
}

/// The game's Pokémon whose list is the person's now, painted with another one.
#[derive(Default)]
pub(super) struct Again {
    /// What their entries say again.
    pub fits: Fits,
    pub code: String,
    files: BTreeSet<String>,
}

impl Reader<'_> {
    /// The six lists as the game made for this project has them.
    pub(super) fn shared(&mut self) -> Result<&Shared> {
        if self.shared.is_none() {
            let mut all = Vec::new();
            for m in load(self.files.host, self.files.root)? {
                // One that is like another in this too has the list of that one.
                if m.look == Look::Same && !m.hand.battle && m.hand.icon.is_none() {
                    continue;
                }
                // One that cannot be drawn is told somewhere else.
                all.extend(self.last(&m).map(|d| d.icon));
            }
            let game = self.icon_lists()?;
            let mut shared = share(&all, &game);
            if !shared.given.is_empty() {
                let had = self.had(&shared.given, &game)?;
                kinder(&mut shared, &all, &had);
            }
            self.shared = Some(shared);
        }
        Ok(self.shared.get_or_insert_default())
    }

    /// The small ones the game came with in these lists, each drawing once.
    fn had(&mut self, given: &[usize], game: &[Vec<[u8; 3]>]) -> Result<Vec<(usize, Count)>> {
        let mut seen = BTreeSet::new();
        for (_, entry) in self.everyone()? {
            for (field, of) in SMALL_ONES {
                let list = self.number(&entry, of).unwrap_or(0) as usize;
                if let Some(part) = entry.iter().find(|p| p.name == field).filter(|_| given.contains(&list)) {
                    seen.insert((list, part.value().to_string()));
                }
            }
        }
        let mut out = Vec::new();
        for (list, symbol) in seen {
            // What is not there is not told here: the game cannot be made without it.
            let Ok(source) = self.declared(&symbol).map(|d| d.source) else { continue };
            if let Ok(picture) = self.files.original(&source).and_then(|b| read_indexed(&b, &source)) {
                out.push((list, counted(&points_of(&picture, &game[list]))));
            }
        }
        Ok(out)
    }

    /// Paints with the list that is left the game's that had one of those.
    pub(super) fn again(&mut self) -> Result<Again> {
        let mut out = Again::default();
        let Shared { lists, given } = self.shared()?.clone();
        if given.is_empty() {
            return Ok(out);
        }
        let game = self.icon_lists()?;
        let mut done: BTreeMap<(String, usize), (String, usize)> = BTreeMap::new();
        for (id, entry) in self.everyone()? {
            let entry = match self.fits.get(&id) {
                Some(fields) => said_again(entry, fields),
                None => entry,
            };
            for ((field, of), tail) in SMALL_ONES.into_iter().zip(["", "_F"]) {
                let list = self.number(&entry, of).unwrap_or(0) as usize;
                let Some(part) = entry.iter().find(|p| p.name == field).filter(|_| given.contains(&list)) else {
                    continue;
                };
                let key = (part.value().to_string(), list);
                if !done.contains_key(&key) {
                    // What is not there is not told here: the game cannot be made without it.
                    let Ok(source) = self.declared(&key.0).map(|d| d.source) else { continue };
                    let Ok(picture) = self.files.bytes(&source).and_then(|b| read_indexed(&b, &source)) else {
                        continue;
                    };
                    let icon = dressed(&points_of(&picture, &game[list]), &lists);
                    let name = format!("{}{tail}", &id["SPECIES_".len()..]);
                    let rel = format!("{AGAIN}/{}.png", name.to_lowercase());
                    self.files.write(&rel, &pokeart::write_sprite(&icon.picture)?)?;
                    let new = format!("sForge_{field}__{name}");
                    out.code.push_str(&self.declaration(&key.0, &new, &rel)?);
                    out.files.insert(rel);
                    done.insert(key.clone(), (new, icon.list));
                }
                let (symbol, list) = &done[&key];
                let fields = out.fits.entry(id.clone()).or_default();
                fields.insert(field.to_string(), symbol.clone());
                fields.insert(of.to_string(), list.to_string());
            }
        }
        Ok(out)
    }
}

/// Leaves the lists of the engine as this game needs them, and takes away the drawings nobody has any more.
pub(super) fn write(f: &Files, shared: &Shared, again: &Again) -> Result<()> {
    for (n, rel) in icon_files().iter().enumerate() {
        let own = shared.given.contains(&n).then(|| write_colours(&shared.lists[n]));
        f.put(rel, own.as_deref())?;
    }
    for name in fs::names(f.path(AGAIN)).unwrap_or_default() {
        let rel = format!("{AGAIN}/{name}");
        if name.ends_with(".png") && !again.files.contains(&rel) {
            f.retire(&rel)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{engine, own};
    use super::*;
    use crate::drawings::{self, Subject};
    use crate::pokeart::tests::image;

    /// A list of the game's that goes from black to a colour.
    fn towards(c: [u8; 3]) -> Vec<[u8; 3]> {
        (0..16u32).map(|n| c.map(|v| ((v as u32 * n / 15) as u8) & 0xF8)).collect()
    }

    /// A small one with all the colours from black to one of them.
    fn small(c: [u8; 3]) -> Points {
        let list = towards(c);
        (0..2048).map(|n| (n % 3 != 0).then(|| list[1 + n % 15].map(|v| v >> 3))).collect()
    }

    fn away(px: &Points, list: &[[u8; 3]]) -> u64 {
        let mut count = Count::new();
        px.iter().flatten().for_each(|c| *count.entry(*c).or_default() += 1);
        let list: Vec<Colour> = list[1..].iter().map(|c| c.map(|v| v >> 3)).collect();
        off(&count, &list) / count.values().map(|n| *n as u64).sum::<u64>()
    }

    #[test]
    fn no_more_lists_are_made_than_are_needed() {
        let game: Vec<Vec<[u8; 3]>> =
            [[248, 0, 0], [0, 248, 0], [0, 0, 248], [248, 248, 0], [0, 248, 248], [248, 0, 248]].map(towards).to_vec();
        let of = |all: &[Points]| share(all, &game);
        assert_eq!(of(&[]), Shared { lists: game.clone(), given: vec![] });
        let (green, pink, grey) = (small([0, 248, 0]), small([248, 120, 160]), small([248, 248, 248]));
        assert_eq!(of(&[green.clone(), vec![None; 2048]]).given, [0; 0]);
        // One nobody of the game's is like, and then two that are not like each other.
        let one = of(&[green.clone(), pink.clone()]);
        assert_eq!(one.given, [4]);
        assert!(one.lists[4] != game[4] && one.lists[4].len() == 16 && one.lists[4][0] == game[4][0]);
        assert_eq!((away(&pink, &one.lists[4]), one.lists[..4] == game[..4], &one.lists[5]), (0, true, &game[5]));
        // One list can be good for more than one, and for all of them it is not.
        let odd = [pink.clone(), grey.clone(), small([120, 248, 160]), small([248, 160, 40])];
        let two = of(&odd);
        assert!(two.given.starts_with(&[4, 5]), "{:?}", two.given);
        assert!(two.given.len() == 3 || odd.iter().all(|px| two.lists.iter().any(|l| away(px, l) <= FAR)));
        // There are three at most, however many there are.
        let many = [[248, 120, 160], [248, 248, 248], [120, 248, 160], [248, 160, 40], [120, 80, 248], [160, 200, 80]];
        let many: Vec<Points> = many.map(small).to_vec();
        let three = of(&many);
        assert_eq!(three.given, [4, 5, 3]);
        assert_eq!(three, of(&many), "always the same ones");
    }

    /// Whoever had the list that is the person's now looks more like it did, and the person's do not lose by it.
    #[test]
    fn what_is_left_of_a_list_is_for_the_ones_that_had_it() {
        let game: Vec<Vec<[u8; 3]>> =
            [[248, 0, 0], [0, 248, 0], [0, 0, 248], [248, 248, 0], [0, 248, 248], [248, 0, 248]].map(towards).to_vec();
        // Five colours, and there is room for fifteen.
        let mine: Points = small([248, 120, 160]).iter().map(|c| c.map(|c| c.map(|v| v / 6 * 6))).collect();
        let was = share(std::slice::from_ref(&mine), &game);
        assert_eq!(was.given, [4]);
        let theirs = small([0, 248, 248]);
        let mut now = was.clone();
        kinder(&mut now, std::slice::from_ref(&mine), &[(4, counted(&theirs)), (5, counted(&small([9, 9, 9])))]);
        let least = |px: &Points, s: &Shared| s.lists.iter().map(|l| away(px, l)).min().unwrap();
        assert!(least(&theirs, &now) * 2 < least(&theirs, &was), "{} {}", least(&theirs, &now), least(&theirs, &was));
        assert!(away(&mine, &now.lists[4]) <= away(&mine, &was.lists[4]) + SLACK);
        assert!(now.lists[4].len() == 16 && now.lists[4][0] == game[4][0]);
        assert_eq!((&now.lists[..4], &now.lists[5], &now.given), (&was.lists[..4], &was.lists[5], &was.given));
        // With nobody to be kind to, it stays as it was.
        let mut same = was.clone();
        kinder(&mut same, &[mine], &[]);
        assert_eq!(same, was);
    }

    /// Every file of a folder, with what it has inside.
    fn all(dir: &std::path::Path, out: &mut BTreeMap<std::path::PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            match path.is_dir() {
                true => all(&path, out),
                false => {
                    out.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
    }

    /// With `FORGE_TEST_DECOMP`: the small ones of the person's have their colours, whoever of the game's lent them its
    /// list looks as it did, and without them everything is as it came.
    #[test]
    fn the_small_ones_have_their_colours() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        // The small ones of the whole game.
        let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").unwrap());
        fn icons(from: &std::path::Path, to: &std::path::Path) {
            for e in std::fs::read_dir(from).unwrap() {
                let path = e.unwrap().path();
                let to = to.join(path.file_name().unwrap());
                if path.is_dir() {
                    icons(&path, &to);
                } else if path.file_name().unwrap().to_string_lossy().starts_with("icon") && !to.exists() {
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::fs::copy(&path, &to).unwrap();
                }
            }
        }
        icons(&from.join("graphics/pokemon"), &dir.join("graphics/pokemon"));
        let everything = || {
            sync(&host, &root).unwrap();
            let mut out = BTreeMap::new();
            ["graphics/pokemon", "src/data", "include/constants"].iter().for_each(|d| all(&dir.join(d), &mut out));
            out
        };
        let first = everything();
        let mut r = Reader::new(&host, &root).unwrap();
        let game = r.icon_lists().unwrap();
        assert_eq!(r.shared().unwrap(), &Shared { lists: game.clone(), given: vec![] });
        // Who has each of the lists that can be given, and how it looks.
        let table = r.everyone().unwrap();
        let had = |r: &Reader, n: usize| -> Vec<String> {
            let of = |(_, e): &&(String, Vec<Part>)| {
                r.number(e, "iconPalIndex") == Some(n as u32) && e.iter().any(|p| p.name == "iconSprite")
            };
            table.iter().filter(of).map(|(id, _)| id.clone()).collect()
        };
        let four = had(&r, 4);
        assert!(!four.is_empty() && four.len() < had(&r, 0).len(), "{four:?}");

        // A creature with stripes from dark to light of a colour.
        let creature = |c: [u32; 3]| {
            image(96, 96, move |x, y| match (8..88).contains(&x) && (8..88).contains(&y) {
                true => {
                    let n = ((x - 8) / 6 % 12 + 3) as u32;
                    let [r, g, b] = c.map(|v| (v * n / 15) as u8);
                    [r, g, b, 255]
                }
                false => [0, 0, 0, 0],
            })
        };
        let mine = |name: &str, base: &str, front: Option<Vec<u8>>| {
            let mut m = own("", 0, base);
            (m.name, m.look) =
                (name.into(), if front.is_some() { Look::Own { shiny: 120, back: false } } else { Look::Same });
            save(&host, &root, m, front.as_deref(), None).unwrap()
        };
        let same = mine("Igual", &four[0], None);
        assert!(!everything().iter().any(|(path, now)| {
            path.starts_with(dir.join("graphics/pokemon")) && first.get(path).is_some_and(|was| was != now)
        }));
        let odd = mine("Raro", "SPECIES_TREECKO", Some(creature([120, 40, 250])));
        let now = everything();
        let mut r = Reader::new(&host, &root).unwrap();
        let shared = r.shared().unwrap().clone();
        assert_eq!(shared.given[0], 4);
        let changed: Vec<String> = first
            .iter()
            .filter(|(path, was)| now[*path] != **was && path.starts_with(dir.join("graphics")))
            .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let mut lent: Vec<String> = shared.given.iter().map(|n| format!("pal{n}.pal")).collect();
        lent.sort();
        assert_eq!(changed, lent, "nobody else's drawing is touched");
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let (said, code) = (text(TABLE), text(CODE));
        let value = |id: &str, field: &str| -> String {
            // Its own entry, or what is said again of one of the game's.
            if let Some(entry) = body_of(&said, id) {
                if let Some(p) = parts(entry).iter().rfind(|p| p.name == field) {
                    return p.value().to_string();
                }
            }
            let line = format!("    [{id}].{field} = ");
            said.lines().find_map(|l| l.strip_prefix(&line)).unwrap_or_else(|| panic!("{id} {field}")).replace(',', "")
        };
        let list = |rel: &str| read_colours(&std::fs::read(dir.join(rel)).unwrap(), rel).unwrap();
        let own_list: usize = value(&constant(&odd.id), "iconPalIndex").parse().unwrap();
        assert!(shared.given.contains(&own_list), "{own_list}");
        assert_eq!(list(&icon_files()[own_list]), shared.lists[own_list]);
        // Its colours are there: all of the drawing, or next to it.
        let raw = r.last(&load(&host, &root).unwrap()[1]).unwrap().icon;
        assert!(away(&raw, &shared.lists[own_list]) <= FAR);
        assert!(game.iter().all(|l| away(&raw, l) > FAR));
        // Whoever had it goes with another one, in a drawing of its own.
        for n in &shared.given {
            for id in had(&r, *n) {
                let to: usize = value(&id, "iconPalIndex").parse().unwrap();
                let symbol = value(&id, "iconSprite");
                assert!(!shared.given.contains(&to) || to == own_list, "{id} {to}");
                let line =
                    code.lines().find(|l| l.contains(&format!("{symbol}[]"))).unwrap_or_else(|| panic!("{symbol}"));
                let rel = line.split('"').nth(1).unwrap();
                let again = read_indexed(&std::fs::read(dir.join(rel)).unwrap(), rel).unwrap();
                let entry = &table.iter().find(|(one, _)| *one == id).unwrap().1;
                let was = entry.iter().find(|p| p.name == "iconSprite").unwrap().value().to_string();
                let was = r.declared(&was).unwrap().source;
                let was = points_of(&read_indexed(&std::fs::read(dir.join(&was)).unwrap(), &was).unwrap(), &game[*n]);
                assert_eq!(again.colours, shared.lists[to]);
                // What cannot be seen through is still so, and the rest is hardly another colour.
                assert!(again.px.iter().zip(&was).all(|(now, was)| (*now == 0) == was.is_none()), "{id}");
                assert!(away(&was, &shared.lists[to]) < 40, "{id} {}", away(&was, &shared.lists[to]));
            }
        }
        // The one that is like one of those is like it still.
        for field in ["iconSprite", "iconPalIndex"] {
            assert_eq!(value(&constant(&same.id), field), value(&four[0], field));
        }
        // Nothing is written twice, and everything goes back.
        let times = |now: &BTreeMap<std::path::PathBuf, Vec<u8>>| -> Vec<_> {
            now.keys().map(|path| std::fs::metadata(path).unwrap().modified().unwrap()).collect()
        };
        let when = times(&now);
        assert!(everything() == now && times(&now) == when);

        // Drawn by hand, it has the colours it is painted with, and the list is another one.
        let me = Subject::Pokemon { id: constant(&odd.id), which: drawings::Which::Icon };
        let mut sheet = drawings::open(&host, &root, &me).unwrap().sheet;
        assert!(sheet.list.is_none() && sheet.colours.len() == 16);
        sheet.colours = towards([248, 160, 40]);
        let saved = drawings::save(&host, &root, &me, &sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == sheet && saved.lists.is_empty());
        assert_ne!(everything()[&dir.join(&icon_files()[4])], now[&dir.join(&icon_files()[4])]);
        assert!(!drawings::give_back(&host, &root, &me).unwrap().changed);
        assert!(everything() == now);

        for m in [&same, &odd] {
            remove(&host, &root, &m.id).unwrap();
        }
        // Its own drawings stay in the project, as whatever the person gives does.
        let mut last = everything();
        last.retain(|path, _| !path.starts_with(dir.join(MADE).join("raro")));
        assert!(last == first, "{:?}", last.keys().filter(|path| !first.contains_key(*path)).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
