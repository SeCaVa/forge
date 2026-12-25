//! The colours of a set of the person's graphics: a few lists of fifteen, and each tile of 8 × 8 points drawn with
//! one of them. So the work is to give every tile a list that has all it needs, with as few lists as there are.

use crate::cover;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Colours of a list the game can show: the first one of the sixteen is see-through.
pub(super) const COLOURS: usize = 15;
/// An image with more colours than this is a shading, and does not take every list there is left.
const MANY: usize = 60;

/// 5 bits a channel, as the game keeps it.
pub(super) type Colour = [u8; 3];
/// A tile of an image: the colour of each point, or nothing where it is see-through.
pub(super) type Points = Vec<Option<Colour>>;
/// The colours of a tile, in order.
pub(super) type Group = Vec<Colour>;
pub(super) type Lists = Vec<Vec<Colour>>;

pub(super) fn counted<'a>(px: impl IntoIterator<Item = &'a Option<Colour>>) -> BTreeMap<Colour, u32> {
    let mut count = BTreeMap::new();
    for c in px.into_iter().flatten() {
        *count.entry(*c).or_default() += 1;
    }
    count
}

/// How different two colours are to the eye, for choosing between them.
fn far(a: Colour, b: Colour) -> i64 {
    (0..3).map(|ch| (a[ch] as i64 - b[ch] as i64).pow(2)).sum()
}

fn has(list: &[Colour], group: &[Colour]) -> bool {
    group.iter().all(|c| list.contains(c))
}

/// The list a group of colours goes to: the one that needs the fewest new colours to have them all. If none has
/// room (and `exact` does not forbid it), the one where the colours left out have the closest ones.
fn home(lists: &mut Lists, most: usize, wanted: &BTreeMap<Colour, u32>, exact: bool) -> Option<usize> {
    let missing = |list: &[Colour]| -> Vec<(Colour, u32)> {
        wanted.iter().filter(|(c, _)| !list.contains(c)).map(|(c, n)| (*c, *n)).collect()
    };
    let fitting = (0..(lists.len() + 1).min(most))
        .map(|l| (l, missing(lists.get(l).map_or(&[], Vec::as_slice))))
        .filter(|(l, new)| lists.get(*l).map_or(0, Vec::len) + new.len() <= COLOURS)
        .min_by_key(|(l, new)| (new.len(), *l));
    if let Some((l, new)) = fitting {
        if l == lists.len() {
            lists.push(Vec::new());
        }
        lists[l].extend(new.into_iter().map(|(c, _)| c));
        return Some(l);
    }
    if exact {
        return None;
    }
    // No room: each list takes the colours it can, the most seen first, and
    // answers for the rest with its closest ones.
    let plan = |list: &[Colour]| -> (i64, Vec<Colour>) {
        let mut new = missing(list);
        new.sort_by_key(|&(c, n)| (Reverse(n), c));
        let room = COLOURS - list.len().min(COLOURS);
        let taken: Vec<Colour> = new.iter().take(room).map(|(c, _)| *c).collect();
        let cost = new
            .iter()
            .skip(room)
            .map(|&(c, n)| n as i64 * list.iter().chain(&taken).map(|&o| far(o, c)).min().unwrap_or(0))
            .sum();
        (cost, taken)
    };
    let (l, (_, taken)) =
        lists.iter().enumerate().map(|(l, list)| (l, plan(list))).min_by_key(|(l, (cost, _))| (*cost, *l))?;
    lists[l].extend(taken);
    Some(l)
}

/// The tiles with `most` colours at most in all, and as many as a list holds in each.
fn reduced(tiles: &[Points], most: usize) -> Vec<Points> {
    fn down_to(tiles: &mut [Points], most: usize) {
        let count = counted(tiles.iter().flatten());
        if count.len() <= most {
            return;
        }
        let kept = cover::merge(&count, most);
        let to: BTreeMap<Colour, Colour> = count.keys().map(|&c| (c, kept[cover::closest(&kept, c)])).collect();
        for c in tiles.iter_mut().flatten().flatten() {
            *c = to[c];
        }
    }
    let mut tiles = tiles.to_vec();
    down_to(&mut tiles, most);
    for px in &mut tiles {
        down_to(std::slice::from_mut(px), COLOURS);
    }
    tiles
}

/// Gives a list of colours to each tile, adding to `lists` what they need, `most` lists at most. With `exact`,
/// only if every colour has a place.
fn listed(lists: &mut Lists, most: usize, tiles: &[Points], exact: bool) -> Option<Vec<usize>> {
    // An image of few colours goes whole to one list.
    let all = counted(tiles.iter().flatten());
    if let Some(l) = (all.len() <= COLOURS).then(|| home(lists, most, &all, true)).flatten() {
        return Some(vec![l; tiles.len()]);
    }
    let keys: Vec<Group> = tiles.iter().map(|px| counted(px).into_keys().collect()).collect();
    let mut groups: BTreeMap<&Group, BTreeMap<Colour, u32>> = BTreeMap::new();
    for (px, key) in tiles.iter().zip(&keys) {
        let group = groups.entry(key).or_default();
        for (c, n) in counted(px) {
            *group.entry(c).or_default() += n;
        }
    }
    let mut order: Vec<&Group> = groups.keys().copied().filter(|g| !g.is_empty()).collect();
    order.sort_by_key(|g| (Reverse(g.len()), *g));
    let mut list_of: HashMap<&Group, usize> = HashMap::new();
    for group in order {
        list_of.insert(group, home(lists, most, &groups[group], exact)?);
    }
    Some(keys.iter().map(|key| list_of.get(key).copied().unwrap_or(0)).collect())
}

/// Lists with a place for every group, if there is a way to have them in `most`. It is the packing of a suitcase:
/// the biggest first, each where it adds the least, and what found no place goes first the next time.
fn packed(groups: &BTreeSet<Group>, most: usize) -> Option<Lists> {
    const TRIES: usize = 60;
    let mut order: Vec<&Group> = groups.iter().filter(|g| !g.is_empty()).collect();
    if order.iter().any(|g| g.len() > COLOURS) {
        return None;
    }
    order.sort_by_key(|g| (Reverse(g.len()), *g));
    // A group that is part of another one goes where it goes.
    let mut whole: Vec<&Group> = Vec::new();
    for g in order {
        if !whole.iter().any(|w| has(w, g)) {
            whole.push(g);
        }
    }
    for _ in 0..TRIES {
        let mut lists: Lists = Vec::new();
        let mut left = Vec::new();
        for (n, g) in whole.iter().enumerate() {
            let new = |list: &Vec<Colour>| g.iter().filter(|c| !list.contains(c)).count();
            let place = lists
                .iter()
                .enumerate()
                .map(|(l, list)| (new(list), Reverse(list.len()), l))
                .filter(|(new, Reverse(had), _)| new + had <= COLOURS)
                // One that shares nothing with it opens a new list while there are.
                .filter(|(new, ..)| *new < g.len() || lists.len() == most)
                .min();
            match place {
                Some((.., l)) => {
                    let add: Vec<Colour> = g.iter().filter(|c| !lists[l].contains(c)).copied().collect();
                    lists[l].extend(add);
                }
                None if lists.len() < most => lists.push(g.to_vec()),
                None => left.push(n),
            }
        }
        if left.is_empty() {
            return Some(lists);
        }
        // To the front, the last one first: two that take turns would never end otherwise.
        for (done, n) in left.into_iter().enumerate() {
            let g = whole.remove(n);
            whole.insert(if done % 2 == 0 { 0 } else { done / 2 }, g);
        }
    }
    None
}

/// The lists of a set for all its groups. The ones it had are kept as they are while they are enough; if not, all is
/// put in order again. `None` if there is no way to have every colour.
pub(super) fn arranged(had: &Lists, most: usize, groups: &BTreeSet<Group>) -> Option<Lists> {
    // Of what there was, only what is still used.
    let mut lists: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); had.len()];
    let mut new = Vec::new();
    for g in groups.iter().filter(|g| !g.is_empty()) {
        match had.iter().position(|list| has(list, g)) {
            Some(l) => lists[l].extend((0..had[l].len()).filter(|&i| g.contains(&had[l][i]))),
            None => new.push(g),
        }
    }
    let mut lists: Lists =
        had.iter().zip(&lists).map(|(list, used)| used.iter().map(|&i| list[i]).collect::<Vec<Colour>>()).collect();
    lists.retain(|list| !list.is_empty());
    new.sort_by_key(|g| (Reverse(g.len()), *g));
    let mut more = lists.clone();
    let fits = more.len() <= most
        && new.iter().all(|g| home(&mut more, most, &g.iter().map(|&c| (c, 1)).collect(), true).is_some());
    if fits {
        return Some(more);
    }
    packed(groups, most)
}

/// The list where a group is whole, or else the one where its colours have the closest ones.
pub(super) fn list_of(lists: &Lists, group: &[Colour]) -> usize {
    if let Some(l) = lists.iter().position(|list| has(list, group)) {
        return l;
    }
    let cost = |list: &Vec<Colour>| -> i64 {
        group.iter().map(|&c| list.iter().map(|&o| far(o, c)).min().unwrap_or(i64::from(u16::MAX))).sum()
    };
    (0..lists.len()).min_by_key(|&l| (cost(&lists[l]), l)).unwrap_or(0)
}

/// The lists as they are with the tiles that have no way to be exact: each takes what it can, and the closest ones
/// answer for the rest.
pub(super) fn forced(had: &Lists, most: usize, tiles: &[Points]) -> Lists {
    let mut lists = had.clone();
    listed(&mut lists, most, tiles, false);
    lists
}

/// An image drawn with colours there is room for.
pub(super) struct Seen {
    pub tiles: Vec<Points>,
    /// Lists that have them all.
    pub lists: Lists,
}

/// The tiles of an image that comes to a set with these lists, `most` at most: as they are if there is a way, or with
/// the colours that look more like theirs. `groups`: what the set already has.
pub(super) fn settled(had: &Lists, most: usize, groups: &BTreeSet<Group>, tiles: &[Points]) -> Seen {
    let with = |tiles: &[Points]| -> BTreeSet<Group> {
        groups.iter().cloned().chain(tiles.iter().map(|px| counted(px).into_keys().collect())).collect()
    };
    let all = counted(tiles.iter().flatten()).len();
    // One image does not take every list there is left: with a soft shading it would, and there would be no colours
    // for the next one.
    let own = if all > MANY { had.len() + most.saturating_sub(had.len()).div_ceil(3) } else { most };
    // Few enough for a list: together, so that the next one finds the others empty.
    let together = || {
        let whole: Group = counted(tiles.iter().flatten()).into_keys().collect();
        let mut lists = had.clone();
        (whole.len() <= COLOURS && home(&mut lists, own, &whole.iter().map(|&c| (c, 1)).collect(), true).is_some())
            .then_some(lists)
    };
    if let Some(lists) = together().or_else(|| arranged(had, own, &with(tiles))) {
        return Seen { tiles: tiles.to_vec(), lists };
    }
    let room = (own * COLOURS).saturating_sub(had.iter().map(Vec::len).sum::<usize>());
    let placed = |tiles: &[Points], exact: bool| {
        let mut lists = had.clone();
        listed(&mut lists, own, tiles, exact).map(|list_of| (list_of, lists))
    };
    let unlike = |(list_of, lists): &(Vec<usize>, Lists)| -> i64 {
        let tile = |(px, &l): (&Points, &usize)| -> i64 {
            let list = lists.get(l).map_or(&[][..], Vec::as_slice);
            px.iter().flatten().map(|&c| list.iter().map(|&o| far(o, c)).min().unwrap_or(0)).sum()
        };
        tiles.iter().zip(list_of).map(tile).sum()
    };
    // The most colours that have a place each, or the closest ones the lists have: what looks more like the image.
    let few = reduced(tiles, room.max(1));
    let fitting = (1..=room / 5).rev().find_map(|n| placed(&reduced(&few, n * 5), true));
    let whole = reduced(tiles, usize::MAX);
    let best = [fitting, placed(&whole, false)].into_iter().flatten().min_by_key(unlike);
    let (list_of, lists) = best.unwrap_or_default();
    let shown = |(px, &l): (&Points, &usize)| -> Points {
        let list = lists.get(l).map_or(&[][..], Vec::as_slice);
        let near = |c: Colour| if list.is_empty() { c } else { list[cover::closest(list, c)] };
        px.iter().map(|c| c.map(near)).collect()
    };
    Seen { tiles: tiles.iter().zip(&list_of).map(shown).collect(), lists }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(colours: impl IntoIterator<Item = u8>) -> Group {
        colours.into_iter().map(|n| [n % 32, n / 32, 0]).collect()
    }

    fn holds(lists: &Lists, groups: &BTreeSet<Group>, most: usize) {
        assert!(lists.len() <= most && lists.iter().all(|l| l.len() <= COLOURS), "{lists:?}");
        assert!(groups.iter().all(|g| lists.iter().any(|l| has(l, g))));
    }

    /// Forty colours in tiles of nine, one step apart: each has to find the ones that are next to it.
    #[test]
    fn many_colours_find_their_lists() {
        let groups: BTreeSet<Group> = (0..32u8).map(|n| group(n..n + 9)).collect();
        // Each list of fifteen has seven of them, whole.
        holds(&arranged(&Vec::new(), 5, &groups).unwrap(), &groups, 5);
        assert!(arranged(&Vec::new(), 3, &groups).is_none());
        // What was in order stays as it was when something small comes.
        let had: Lists = vec![group(0..10), group(20..30)];
        let groups = BTreeSet::from([group(0..10), group(20..29), group([5, 40])]);
        let now = arranged(&had, 7, &groups).unwrap();
        assert_eq!((now.len(), &now[1]), (2, &group(20..29)));
        assert!(now[0].starts_with(&group(0..10)) && now[0].len() == 11);
    }

    #[test]
    fn colours_go_to_the_list_that_has_them() {
        let colour = |n: u8| [n, n, n];
        let wanted = |from: u8, to: u8| -> BTreeMap<Colour, u32> { (from..to).map(|n| (colour(n), 1)).collect() };
        let mut lists = vec![(0..10).map(colour).collect::<Vec<_>>()];
        // Three it has and two it has room for.
        assert_eq!(home(&mut lists, 7, &wanted(7, 12), false), Some(0));
        assert_eq!(lists[0].len(), 12);
        // Ten new ones do not fit there: a new list.
        assert_eq!(home(&mut lists, 7, &wanted(20, 30), false), Some(1));
        assert_eq!((lists.len(), lists[1].len()), (2, 10));
        // With no list left, the one that loses least takes what it can: the
        // second has room for five of the eight and close colours for the rest.
        assert_eq!(home(&mut lists, 2, &wanted(12, 20), true), None);
        assert_eq!(home(&mut lists, 2, &wanted(12, 20), false), Some(1));
        assert_eq!((lists[0].len(), lists[1].len()), (12, 15));
    }

    #[test]
    fn what_has_no_place_takes_the_closest() {
        let full: Lists = vec![group(0..15), group(15..30)];
        let tiles = vec![vec![Some([31, 31, 31]); 64], vec![Some([1, 0, 0]); 64]];
        let seen = settled(&full, 2, &full.iter().cloned().collect(), &tiles);
        assert_eq!(seen.tiles[0][0], Some([29, 0, 0]));
        assert_eq!(seen.tiles[1], tiles[1]);
    }
}
