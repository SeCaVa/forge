//! Which wild Pokémon come out in each place: in the grass or on the floor of a cave, in the water, fishing and
//! when a rock is smashed.
//!
//! The person's choices live in `forge/salvajes.json`, and say only what they have changed: what they leave alone
//! stays as the game has it. They reach the engine's own list (`src/data/wild_encounters.json`, the one Porymap
//! edits too) before every build ([`sync`]). What was there first is kept, so that a place can always go back to
//! it.
//!
//! The engine does not know of percentages: each list has a fixed number of places, some of them more likely than
//! others, and a Pokémon is as common as the places it has. Forge asks how common each one is and shares the
//! places out ([`deal`]).

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::GameData;
use crate::host::Host;
use crate::map::{self, Ctx};
use crate::project::Game;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/salvajes.json";
/// What the engine had where the person has changed it.
const BEFORE: &str = "forge/salvajes_original.json";
const ENGINE: &str = "src/data/wild_encounters.json";
/// The engine works the odds of a fight out as `rate * 16 / 2880`: with this one there is always one.
pub const MAX_RATE: u8 = 180;
const MAX_LEVEL: u8 = 100;
/// How much of the places each word asks for: from «muy raro» (1) to «muy común» (5).
const WEIGHTS: [u32; 5] = [1, 4, 10, 20, 40];

// ---------------------------------------------------------------- model

/// The ways of coming across a wild Pokémon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Walking: in the grass, on the floor of a cave…
    Land,
    Water,
    Fishing,
    Rocks,
}

const KINDS: [Kind; 4] = [Kind::Land, Kind::Water, Kind::Fishing, Kind::Rocks];

impl Kind {
    /// What the engine's list calls it.
    fn field(self) -> &'static str {
        match self {
            Kind::Land => "land_mons",
            Kind::Water => "water_mons",
            Kind::Fishing => "fishing_mons",
            Kind::Rocks => "rock_smash_mons",
        }
    }
}

/// A Pokémon that comes out somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// Species constant, e.g. `SPECIES_TORCHIC`.
    pub species: String,
    pub min: u8,
    pub max: u8,
    /// How common it is, next to the others: from 1 (very rare) to 5 (very common).
    pub common: u8,
}

/// Who comes out in one way in one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Zone {
    /// How often: `rate / 180` of the steps, or of the rocks. Fishing does not use it.
    pub rate: u8,
    /// One list; fishing has three, for the old rod, the good one and the super one. All of them empty: nobody.
    pub lists: Vec<Vec<Row>>,
}

impl Zone {
    fn nobody(&self) -> bool {
        self.lists.iter().all(Vec::is_empty)
    }
}

/// What the person has changed: by the name of the map and the way of coming across them.
type Places = BTreeMap<String, BTreeMap<Kind, Zone>>;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    maps: Places,
}

/// What the engine had in a place before Forge wrote there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    /// The place was in the engine's list.
    there: bool,
    /// The fields it had, in order.
    order: Vec<String>,
    /// The ones Forge has changed. `None`: it had none.
    fields: BTreeMap<String, Option<Value>>,
}

/// Something of the person's the game cannot be made with. `code` is a key under `wild.issue.*`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub map: String,
    pub kind: Kind,
    pub code: &'static str,
    pub detail: String,
}

/// One way of coming across wild Pokémon in a place, for the screen.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Seen {
    pub kind: Kind,
    /// How many tiles (or rocks) of the map it can happen on.
    pub spots: usize,
    /// They walk on the floor of a cave, of a building or of a desert, and not in grass.
    pub floor: bool,
    /// How likely each place of each list is.
    pub rates: Vec<Vec<u32>>,
    /// As the game has it, and out of every hundred, how many times each one comes out.
    pub game: Zone,
    pub game_shares: Vec<Vec<u32>>,
    /// As the person has it, if they have changed it.
    pub own: Option<Zone>,
    pub own_shares: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct View {
    /// Why it cannot be changed from here, if it cannot: a key under `wild.closed.*`.
    pub closed: Option<&'static str>,
    pub kinds: Vec<Seen>,
}

// ---------------------------------------------------------------- files

fn bad(rel: &str, e: impl std::fmt::Display) -> ForgeError {
    ForgeError::new("wild_file", format!("{rel}: {e}"))
}

/// `None` only if the file is not there: one that cannot be read is an error.
fn maybe(host: &Host, root: &str, rel: &str) -> Result<Option<Vec<u8>>> {
    match fs::read(host.file(root, rel)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if fs::absent(&e) => Ok(None),
        Err(e) => Err(bad(rel, e)),
    }
}

fn read<T: Default + for<'a> Deserialize<'a>>(host: &Host, root: &str, rel: &str) -> Result<T> {
    match maybe(host, root, rel)? {
        Some(bytes) => serde_json::from_slice(&bytes).map_err(|e| bad(rel, e)),
        None => Ok(T::default()),
    }
}

/// An unchanged file keeps its date, and `make` does not do again what comes out of it.
fn write(host: &Host, root: &str, rel: &str, what: &impl Serialize) -> Result<()> {
    let text = serde_json::to_string_pretty(what)? + "\n";
    if maybe(host, root, rel)?.as_deref() == Some(text.as_bytes()) {
        return Ok(());
    }
    let path = host.file(root, rel);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| bad(rel, e))?;
    }
    fs::write(path, text).map_err(|e| bad(rel, e))
}

fn load(host: &Host, root: &str) -> Result<Places> {
    Ok(read::<Saved>(host, root, FILE)?.maps)
}

fn store(host: &Host, root: &str, maps: Places) -> Result<()> {
    write(host, root, FILE, &Saved { format: FORMAT, maps })
}

// ---------------------------------------------------------------- sharing the places out

/// Shares places out among those who come out: `rates` is how likely each place is and `weights` how much of them
/// each one asks for. Says who has each place. All of them get one at least while there are enough.
fn deal(weights: &[u32], rates: &[u32]) -> Vec<usize> {
    let mut out = vec![0; rates.len()];
    if weights.is_empty() {
        return out;
    }
    let of = |list: &[u32]| i64::from(list.iter().sum::<u32>().max(1));
    let (asked, whole) = (of(weights), of(rates));
    // What each one still has to get, times `asked`.
    let mut left: Vec<i64> = weights.iter().map(|&w| i64::from(w) * whole).collect();
    let mut without: Vec<bool> = vec![true; weights.len()];
    let mut order: Vec<usize> = (0..rates.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(rates[i]));
    for (n, &place) in order.iter().enumerate() {
        // The last places are for those who have none yet.
        let hurry = without.iter().filter(|w| **w).count() >= order.len() - n;
        let who = (0..weights.len())
            .filter(|&i| !hurry || without[i])
            .max_by_key(|&i| (left[i], std::cmp::Reverse(i)))
            .unwrap_or(0);
        out[place] = who;
        without[who] = false;
        left[who] -= i64::from(rates[place]) * asked;
    }
    out
}

/// Out of every hundred, how many times each one comes out.
fn percent(owners: &[usize], rates: &[u32], n: usize) -> Vec<u32> {
    let whole = rates.iter().sum::<u32>().max(1);
    let has = |who| owners.iter().zip(rates).filter(|(o, _)| **o == who).map(|(_, r)| *r).sum::<u32>();
    (0..n).map(|who| (has(who) * 100 + whole / 2) / whole).collect()
}

fn weight(common: u8) -> u32 {
    WEIGHTS[usize::from(common.clamp(1, 5)) - 1]
}

/// How often each one would come out, out of every hundred, being this common, in a list whose places are this likely.
pub fn shares(rates: &[u32], common: &[u8]) -> Vec<u32> {
    let weights: Vec<u32> = common.iter().map(|&c| weight(c)).collect();
    percent(&deal(&weights, rates), rates, common.len())
}

/// The words that come closest to what the game has.
fn words(target: &[u32], rates: &[u32]) -> Vec<u8> {
    let first = |&share: &u32| match share {
        30.. => 5,
        15.. => 4,
        7.. => 3,
        3.. => 2,
        _ => 1,
    };
    let mut out: Vec<u8> = target.iter().map(first).collect();
    let off = |words: &[u8]| shares(rates, words).iter().zip(target).map(|(a, b)| a.abs_diff(*b)).sum::<u32>();
    let mut best = off(&out);
    // One word at a time and, as the places are few and changing one moves the others, two at a time.
    loop {
        let was = best;
        for i in 0..out.len() {
            for j in i..out.len() {
                for (a, b) in (1..=5).flat_map(|a| (1..=5).map(move |b| (a, b))) {
                    let old = (out[i], out[j]);
                    (out[i], out[j]) = (a, b);
                    match off(&out) {
                        now if now < best => best = now,
                        _ => (out[i], out[j]) = old,
                    }
                }
            }
        }
        if best == was || best == 0 {
            return out;
        }
    }
}

// ---------------------------------------------------------------- the engine's list

/// The places of a list of the engine: where each one is among all of the field, and how likely it is.
type Slots = Vec<(usize, u32)>;

/// The engine's list of the wild Pokémon of each map.
struct Book {
    all: Value,
    /// Which of its groups is the one of the maps.
    group: usize,
    game: Game,
}

impl Book {
    /// `None`: the engine does not keep them the way Forge knows.
    fn open(host: &Host, root: &str, game: Game) -> Result<Option<Book>> {
        let Some(bytes) = maybe(host, root, ENGINE)? else { return Ok(None) };
        let all: Value = serde_json::from_slice(&bytes).map_err(|e| bad(ENGINE, e))?;
        let groups = all["wild_encounter_groups"].as_array();
        let group = groups.and_then(|g| g.iter().position(|g| g["for_maps"] == true && g["encounters"].is_array()));
        let Some(group) = group else { return Ok(None) };
        let book = Book { all, group, game };
        Ok(KINDS.iter().all(|&k| book.slots(k).is_some()).then_some(book))
    }

    fn of_maps(&self) -> &Value {
        &self.all["wild_encounter_groups"][self.group]
    }

    /// The places of each list of a way of coming across them.
    fn slots(&self, kind: Kind) -> Option<Vec<Slots>> {
        let field = self.of_maps()["fields"].as_array()?.iter().find(|f| f["type"] == kind.field())?;
        let rates: Vec<u32> =
            field["encounter_rates"].as_array()?.iter().map(|r| r.as_u64().unwrap_or(0) as u32).collect();
        if kind != Kind::Fishing {
            return (!rates.is_empty()).then(|| vec![rates.into_iter().enumerate().collect()]);
        }
        let rod = |name: &str| -> Option<Slots> {
            let places = field["groups"][name].as_array()?.iter();
            let slots: Slots = places
                .map(|i| i.as_u64().and_then(|i| Some((i as usize, *rates.get(i as usize)?))))
                .collect::<Option<_>>()?;
            (!slots.is_empty()).then_some(slots)
        };
        ["old_rod", "good_rod", "super_rod"].into_iter().map(rod).collect()
    }

    /// Whether an entry is of the project's game: the file has those of the three.
    fn mine(&self, entry: &Value) -> bool {
        let label = entry["base_label"].as_str().unwrap_or_default();
        match self.game {
            Game::Emerald => !label.contains("FireRed") && !label.contains("LeafGreen"),
            Game::Firered => label.contains("FireRed"),
        }
    }

    /// Where the entries of a map (`MAP_*`) are.
    fn find(&self, map: &str) -> Vec<usize> {
        let all = self.of_maps()["encounters"].as_array().into_iter().flatten().enumerate();
        all.filter(|(_, e)| e["map"] == map && self.mine(e)).map(|(i, _)| i).collect()
    }

    fn entries(&mut self) -> &mut Vec<Value> {
        self.all["wild_encounter_groups"][self.group]["encounters"].as_array_mut().expect("looked at when opened")
    }

    /// The entry of a map: a new one at the end if it has none.
    fn entry(&mut self, map: &str) -> &mut Map<String, Value> {
        let at = self.find(map).first().copied().unwrap_or_else(|| {
            // The engine's tools look for the names of the games and of the times of the day in the label: a
            // map's constant, all in capitals, can have none of them.
            let game = if self.game == Game::Firered { "_FireRed" } else { "" };
            let entry = json!({ "map": map, "base_label": format!("gForge_{map}{game}") });
            self.entries().push(entry);
            self.entries().len() - 1
        });
        self.entries()[at].as_object_mut().expect("it has a map")
    }

    /// Leaves a place as it was before Forge wrote there.
    fn undo(&mut self, map: &str, before: &Before) {
        let Some(&at) = self.find(map).first() else { return };
        let entry = self.entries()[at].as_object_mut().expect("it has a map");
        for (field, was) in &before.fields {
            match was {
                Some(was) => _ = entry.insert(field.clone(), was.clone()),
                None => _ = entry.shift_remove(field),
            }
        }
        let same: HashSet<&String> = entry.keys().collect();
        if same.len() == before.order.len() && before.order.iter().all(|k| same.contains(k)) {
            *entry = before.order.iter().filter_map(|k| Some((k.clone(), entry.get(k)?.clone()))).collect();
        }
        if !before.there && !KINDS.iter().any(|k| entry.contains_key(k.field())) {
            self.entries().remove(at);
        }
    }

    /// Who the game has in a place, and how many times out of every hundred each one comes out.
    fn zone(&self, map: &str, kind: Kind) -> (Zone, Vec<Vec<u32>>) {
        let slots = self.slots(kind).unwrap_or_default();
        let entry = self.find(map).first().map(|&at| &self.of_maps()["encounters"][at][kind.field()]);
        let Some(entry) = entry.filter(|e| e.is_object()) else {
            return (Zone { rate: 0, lists: vec![Vec::new(); slots.len()] }, vec![Vec::new(); slots.len()]);
        };
        let small = |v: &Value, or: u8| v.as_u64().map_or(or, |n| n.min(255) as u8);
        let mut lists = Vec::new();
        let mut shares = Vec::new();
        for slots in &slots {
            let mut rows: Vec<Row> = Vec::new();
            let mut owners = Vec::new();
            let rates: Vec<u32> = slots.iter().map(|s| s.1).collect();
            for (at, _) in slots {
                let mon = &entry["mons"][*at];
                let species = mon["species"].as_str().unwrap_or("SPECIES_NONE");
                // What the engine's tool takes them to be when they are not said.
                let (a, b) = (small(&mon["min_level"], 2), small(&mon["max_level"], MAX_LEVEL));
                let (min, max) = (a.min(b), a.max(b));
                let who = rows.iter().position(|r| r.species == species).unwrap_or_else(|| {
                    rows.push(Row { species: species.to_string(), min, max, common: 1 });
                    rows.len() - 1
                });
                rows[who].min = rows[who].min.min(min);
                rows[who].max = rows[who].max.max(max);
                owners.push(who);
            }
            let share = percent(&owners, &rates, rows.len());
            for (row, word) in rows.iter_mut().zip(words(&share, &rates)) {
                row.common = word;
            }
            let mut both: Vec<(Row, u32)> = rows.into_iter().zip(share).collect();
            both.sort_by_key(|(_, share)| std::cmp::Reverse(*share));
            let (rows, share) = both.into_iter().unzip();
            lists.push(rows);
            shares.push(share);
        }
        (Zone { rate: small(&entry["encounter_rate"], 0), lists }, shares)
    }

    /// Writes who comes out in a place the way the engine has it. `None`: nobody.
    fn written(&self, kind: Kind, zone: &Zone) -> Option<Value> {
        if zone.nobody() {
            return None;
        }
        let slots = self.slots(kind)?;
        let lists = filled(&zone.lists, slots.len());
        let mut mons = vec![Value::Null; slots.iter().flatten().map(|s| s.0 + 1).max().unwrap_or(0)];
        for (slots, rows) in slots.iter().zip(&lists) {
            let weights: Vec<u32> = rows.iter().map(|r| weight(r.common)).collect();
            let rates: Vec<u32> = slots.iter().map(|s| s.1).collect();
            for ((at, _), who) in slots.iter().zip(deal(&weights, &rates)) {
                let r = &rows[who];
                mons[*at] = json!({ "min_level": r.min, "max_level": r.max, "species": r.species });
            }
        }
        Some(json!({ "encounter_rate": zone.rate, "mons": mons }))
    }
}

/// The game cannot have a rod nobody bites with where others do: the ones of the rod before, or of the next one,
/// bite with it too.
fn filled(lists: &[Vec<Row>], n: usize) -> Vec<Vec<Row>> {
    let list = |i: usize| lists.get(i).filter(|l| !l.is_empty());
    (0..n)
        .map(|i| (0..=i).rev().find_map(list).or_else(|| (i..n).find_map(list)).cloned().unwrap_or_default())
        .collect()
}

/// How often each one of a zone of the person's comes out, out of every hundred.
fn shares_of(zone: &Zone, rates: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let of = |(rows, rates): (&Vec<Row>, &Vec<u32>)| shares(rates, &rows.iter().map(|r| r.common).collect::<Vec<_>>());
    zone.lists.iter().zip(rates).map(of).collect()
}

// ---------------------------------------------------------------- what the screen asks for

/// Who comes out in a map, in every way there is, as the game has it and as the person does.
pub fn view(host: &Host, root: &str, map: &str) -> Result<View> {
    let c = Ctx { host, root };
    let (m, layout, blocks) = map::load_blocks(&c, map)?;
    let id = m["id"].as_str().unwrap_or_default();
    let closed = |why| Ok(View { closed: Some(why), ..Default::default() });
    let Some(mut book) = Book::open(host, root, crate::project::game_of(host, root))? else { return closed("engine") };
    if book.find(id).len() > 1 {
        return closed("several");
    }
    let before: BTreeMap<String, Before> = read(host, root, BEFORE)?;
    if let Some(before) = before.get(id) {
        book.undo(id, before);
    }
    let own = load(host, root)?.remove(map).unwrap_or_default();
    let tiles = map::wild_tiles(&c, &layout, &blocks)?;
    let rocks = m["object_events"].as_array().into_iter().flatten().filter(|e| e["script"] == "EventScript_RockSmash");
    let rocks = rocks.count();
    let kinds = KINDS.into_iter().map(|kind| {
        let rates: Vec<Vec<u32>> =
            book.slots(kind).unwrap_or_default().iter().map(|l| l.iter().map(|s| s.1).collect()).collect();
        let (game, game_shares) = book.zone(id, kind);
        let own = own.get(&kind).cloned();
        let spots = match kind {
            Kind::Land => tiles.grass + tiles.floor,
            Kind::Water => tiles.water,
            Kind::Fishing => tiles.fishing,
            Kind::Rocks => rocks,
        };
        let own_shares = own.as_ref().map(|z| shares_of(z, &rates)).unwrap_or_default();
        Seen { kind, spots, floor: tiles.floor > tiles.grass, rates, game, game_shares, own, own_shares }
    });
    Ok(View { closed: None, kinds: kinds.collect() })
}

/// Keeps who the person wants in one way in a map. `None`: as the game has it.
pub fn save(host: &Host, root: &str, map: &str, kind: Kind, zone: Option<Zone>) -> Result<()> {
    fs::together(host, root, || {
        let mut all = load(host, root)?;
        let place = all.entry(map.to_string()).or_default();
        match zone {
            Some(mut zone) => {
                zone.rate = zone.rate.clamp(1, MAX_RATE);
                for r in zone.lists.iter_mut().flatten() {
                    let (a, b) = (r.min.clamp(1, MAX_LEVEL), r.max.clamp(1, MAX_LEVEL));
                    (r.min, r.max, r.common) = (a.min(b), a.max(b), r.common.clamp(1, 5));
                }
                place.insert(kind, zone);
            }
            None => _ = place.remove(&kind),
        }
        all.retain(|_, kinds| !kinds.is_empty());
        store(host, root, all)
    })
}

/// Of a map that has been taken away.
pub(crate) fn forget_map(host: &Host, root: &str, map: &str) -> Result<()> {
    fs::together(host, root, || {
        let mut all = load(host, root)?;
        match all.remove(map) {
            Some(_) => store(host, root, all),
            None => Ok(()),
        }
    })
}

/// In how many places the person has one of these come out.
pub fn uses(host: &Host, root: &str) -> Result<BTreeMap<String, usize>> {
    let mut out = BTreeMap::new();
    for kinds in load(host, root)?.values() {
        let here: HashSet<&String> =
            kinds.values().flat_map(|z| z.lists.iter().flatten()).map(|r| &r.species).collect();
        for species in here {
            *out.entry(species.clone()).or_default() += 1;
        }
    }
    Ok(out)
}

/// Who the person has come out in each map: first the ones that are met walking, then in the water, fishing and in the
/// rocks, and each time the most common first.
pub(crate) fn met(host: &Host, root: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let here = |kinds: BTreeMap<Kind, Zone>| {
        let mut out: Vec<String> = Vec::new();
        for list in kinds.into_values().flat_map(|zone| zone.lists) {
            let mut rows: Vec<Row> = list;
            rows.sort_by_key(|r| std::cmp::Reverse(r.common));
            out.extend(rows.into_iter().map(|r| r.species));
        }
        out
    };
    Ok(load(host, root)?.into_iter().map(|(map, kinds)| (map, here(kinds))).collect())
}

/// Takes a Pokémon that is no more out of every place. Part of the change that takes it away.
pub(crate) fn forget(host: &Host, root: &str, species: &str) -> Result<()> {
    let mut all = load(host, root)?;
    let mut rows = all.values_mut().flat_map(BTreeMap::values_mut).flat_map(|z| &mut z.lists);
    if !rows.any(|l| l.iter().any(|r| r.species == species)) {
        return Ok(());
    }
    for zone in all.values_mut().flat_map(BTreeMap::values_mut) {
        zone.lists.iter_mut().for_each(|l| l.retain(|r| r.species != species));
    }
    store(host, root, all)
}

/// What stops the game from being made with the wild Pokémon the person has chosen.
pub fn check(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let all = load(host, root)?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let known: HashSet<&str> = data.species.iter().map(|c| c.id.as_str()).collect();
    let Some(book) = Book::open(host, root, crate::project::game_of(host, root))? else {
        return Err(ForgeError::new("wild_engine", ""));
    };
    let mut out = Vec::new();
    for (map, kinds) in &all {
        for (&kind, zone) in kinds {
            let mut issue = |code, detail| out.push(Issue { map: map.clone(), kind, code, detail });
            let gone: std::collections::BTreeSet<&str> =
                zone.lists.iter().flatten().map(|r| r.species.as_str()).filter(|s| !known.contains(s)).collect();
            gone.into_iter().for_each(|s| issue("species", s.to_string()));
            let slots = book.slots(kind).unwrap_or_default();
            if zone.lists.len() > slots.len() || zone.lists.iter().zip(&slots).any(|(l, s)| l.len() > s.len()) {
                issue("many", String::new());
            }
        }
    }
    Ok(out)
}

/// Writes them to the engine's list, and leaves what the person no longer changes as it was. A project where they
/// have changed nothing is not touched at all.
pub fn sync(host: &Host, root: &str, game: Game) -> Result<()> {
    let own = load(host, root)?;
    let mut before: BTreeMap<String, Before> = read(host, root, BEFORE)?;
    if own.is_empty() && before.is_empty() {
        return Ok(());
    }
    let mut book = Book::open(host, root, game)?.ok_or_else(|| ForgeError::new("wild_engine", ""))?;
    let first = book.all.clone();
    let several = |book: &Book, map: &str| book.find(map).len() > 1;
    // Everything as it was…
    let there: Vec<String> = before.keys().cloned().collect();
    for map in there {
        if several(&book, &map) {
            continue;
        }
        if let Some(b) = before.remove(&map) {
            book.undo(&map, &b);
        }
    }
    // …and then as the person wants it.
    let c = Ctx { host, root };
    for (name, kinds) in &own {
        let m = match fs::read(c.path(&map::map_rel(name))) {
            Ok(text) => serde_json::from_slice::<Value>(&text).map_err(|e| bad(name, e))?,
            // A map that is no longer in the project has nobody.
            Err(e) if fs::absent(&e) => continue,
            Err(e) => return Err(bad(name, e)),
        };
        let Some(id) = m["id"].as_str().filter(|_| game.has(&m)) else { continue };
        if several(&book, id) {
            continue; // someone has given it more than one list since: they are theirs
        }
        let was = book.find(id).first().map(|&at| book.of_maps()["encounters"][at].clone());
        let mut kept = Before { there: was.is_some(), ..Default::default() };
        if let Some(was) = was.as_ref().and_then(Value::as_object) {
            kept.order = was.keys().cloned().collect();
        }
        for (&kind, zone) in kinds {
            let field = kind.field();
            let now = book.written(kind, zone);
            kept.fields.insert(field.to_string(), was.as_ref().and_then(|w| w.get(field)).cloned());
            match now {
                Some(now) => _ = book.entry(id).insert(field.to_string(), now),
                None if was.is_some() => _ = book.entry(id).shift_remove(field),
                None => {}
            }
        }
        before.insert(id.to_string(), kept);
    }
    if book.all != first {
        write(host, root, ENGINE, &book.all)?;
    }
    write(host, root, BEFORE, &before)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAND: [u32; 12] = [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1];
    const WATER: [u32; 5] = [60, 30, 5, 4, 1];

    #[test]
    fn shares_the_places_out() {
        assert_eq!(shares(&LAND, &[3]), [100]);
        assert_eq!(shares(&LAND, &[5, 5]), [50, 50]);
        assert_eq!(shares(&LAND, &[4, 4, 3, 3, 3, 3, 2, 2, 2, 2, 1, 1]), LAND);
        assert_eq!(shares(&LAND, &[5, 1]), [98, 2]);
        // the engine's places in the water are few and very unequal
        assert_eq!(shares(&WATER, &[5, 5]), [60, 40]);
        assert_eq!(shares(&WATER, &[1, 1, 1, 1, 1]), WATER);
        assert_eq!(shares(&LAND, &[]), [0u32; 0]);
        for rates in [&LAND[..], &WATER, &[70, 30], &[60, 20, 20], &[40, 40, 15, 4, 1]] {
            for n in 1..=rates.len() {
                for (low, high) in [(1, 5), (2, 3), (4, 4)] {
                    let common: Vec<u8> = (0..n).map(|i| if i % 2 == 0 { high } else { low }).collect();
                    let got = shares(rates, &common);
                    assert!(
                        got.iter().all(|&s| s > 0) && got.iter().sum::<u32>() == 100,
                        "{rates:?} {common:?} {got:?}"
                    );
                }
            }
        }
        // more than there is room for: nobody breaks, and the last ones do not come out
        assert_eq!(shares(&[70, 30], &[5, 4, 1]).len(), 3);
    }

    #[test]
    fn finds_the_words_for_what_the_game_has() {
        assert_eq!(shares(&LAND, &words(&[45, 45, 10], &LAND)), [45, 44, 11]);
        assert_eq!(shares(&LAND, &words(&[100], &LAND)), [100]);
        assert_eq!(shares(&WATER, &words(&[90, 9, 1], &WATER)), [90, 9, 1]);
    }

    #[test]
    fn a_rod_nobody_bites_with_takes_after_the_others() {
        let row = |s: &str| Row { species: s.into(), min: 5, max: 5, common: 3 };
        let (a, b) = (vec![row("A")], vec![row("B")]);
        assert_eq!(filled(&[a.clone(), vec![], b.clone()], 3), [a.clone(), a.clone(), b.clone()]);
        assert_eq!(filled(&[vec![], vec![], b.clone()], 3), [b.clone(), b.clone(), b.clone()]);
        assert_eq!(filled(&[a.clone()], 3), [a.clone(), a.clone(), a]);
    }

    fn engine() -> Option<String> {
        std::env::var("FORGE_TEST_DECOMP").ok()
    }

    /// The parts of the real engine this module reads and writes, as a project of `game`.
    fn project(game: Game, maps: &[&str]) -> Option<(Host, String)> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let from = std::path::PathBuf::from(engine()?);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = std::env::temp_dir().join(format!("forge-salvajes-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        let mut rels = vec![ENGINE.to_string()];
        rels.extend(maps.iter().map(|m| map::map_rel(m)));
        for rel in rels {
            std::fs::create_dir_all(to.join(&rel).parent().unwrap()).unwrap();
            std::fs::copy(from.join(&rel), to.join(&rel)).unwrap();
        }
        let manifest = json!({ "format": 1, "name": "Prueba", "game": game, "engine": { "repo": "", "tag": "" } });
        std::fs::create_dir_all(to.join("forge")).unwrap();
        std::fs::write(to.join("forge/proyecto.json"), manifest.to_string()).unwrap();
        Some((Host::Native, to.to_string_lossy().to_string()))
    }

    fn text(root: &str, rel: &str) -> String {
        std::fs::read_to_string(format!("{root}/{rel}")).unwrap_or_default()
    }

    fn row(species: &str, min: u8, max: u8, common: u8) -> Row {
        Row { species: species.into(), min, max, common }
    }

    /// The words Forge starts from say nearly what the game has, everywhere in the two games.
    #[test]
    fn reads_the_real_places() {
        let Some(root) = engine() else { return };
        for game in [Game::Emerald, Game::Firered] {
            let book = Book::open(&Host::Native, &root, game).unwrap().unwrap();
            let maps: HashSet<String> = (book.of_maps()["encounters"].as_array().unwrap().iter())
                .filter(|e| book.mine(e))
                .map(|e| e["map"].as_str().unwrap().to_string())
                .collect();
            assert!(maps.len() > 110, "{}", maps.len());
            let mut far = (0, String::new());
            let several = maps.iter().filter(|m| book.find(m).len() > 1).count();
            assert_eq!(several, 1, "solo la Cueva Cambiante tiene varias listas");
            for (map, kind) in maps.iter().flat_map(|m| KINDS.map(|k| (m, k))) {
                let (zone, real) = book.zone(map, kind);
                let slots = book.slots(kind).unwrap();
                for ((rows, real), slots) in zone.lists.iter().zip(&real).zip(&slots) {
                    let rates: Vec<u32> = slots.iter().map(|s| s.1).collect();
                    let mine = shares(&rates, &rows.iter().map(|r| r.common).collect::<Vec<_>>());
                    let off = mine.iter().zip(real).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                    if off > far.0 {
                        far = (off, format!("{map} {kind:?} {real:?} {mine:?}"));
                    }
                    assert!(rows.iter().all(|r| r.min >= 1 && r.min <= r.max && r.max <= 100), "{map} {rows:?}");
                }
            }
            println!("{game:?}: lo más lejos, {far:?}");
            assert!(far.0 <= 7, "{far:?}");
        }
    }

    /// What the person changes reaches the engine's list, and what they leave as it was goes back byte for byte.
    #[test]
    fn writes_the_real_places_and_gives_them_back() {
        for (game, route, town) in
            [(Game::Emerald, "Route102", "OldaleTown"), (Game::Firered, "Route22_Frlg", "PewterCity_Frlg")]
        {
            let Some((host, root)) = project(game, &[route, town]) else { return };
            let first = text(&root, ENGINE);
            // Nothing of the person's: nothing is written, not even a file of Forge's own.
            sync(&host, &root, game).unwrap();
            assert!(!std::path::Path::new(&format!("{root}/{BEFORE}")).exists());

            let land =
                Zone { rate: 30, lists: vec![vec![row("SPECIES_MEW", 9, 3, 5), row("SPECIES_FORGE_A", 4, 6, 1)]] };
            save(&host, &root, route, Kind::Land, Some(land)).unwrap();
            save(&host, &root, route, Kind::Water, Some(Zone { rate: 4, lists: vec![vec![]] })).unwrap();
            let rods = vec![vec![], vec![row("SPECIES_ABRA", 5, 5, 3)], vec![]];
            save(&host, &root, town, Kind::Fishing, Some(Zone { rate: 200, lists: rods })).unwrap();
            assert_eq!(text(&root, ENGINE), first, "hasta que se hace el juego no se toca");
            assert_eq!(uses(&host, &root).unwrap()["SPECIES_FORGE_A"], 1);
            sync(&host, &root, game).unwrap();

            let id = |map: &str| {
                let m: Value = serde_json::from_str(&text(&root, &map::map_rel(map))).unwrap();
                m["id"].as_str().unwrap().to_string()
            };
            let book = Book::open(&host, &root, game).unwrap().unwrap();
            let entry = |map: &str| {
                let at = book.find(&id(map));
                assert_eq!(at.len(), 1, "{map}");
                book.of_maps()["encounters"][at[0]].clone()
            };
            let e = entry(route);
            assert_eq!(e["land_mons"]["encounter_rate"], 30);
            let mons = e["land_mons"]["mons"].as_array().unwrap();
            assert_eq!(mons.len(), 12);
            assert_eq!(mons[0], json!({ "min_level": 3, "max_level": 9, "species": "SPECIES_MEW" }));
            assert!(mons.iter().any(|m| m["species"] == "SPECIES_FORGE_A"));
            assert!(e.get("water_mons").is_none() && e.get("fishing_mons").is_some(), "{e}");
            let e = entry(town);
            assert_eq!(e["fishing_mons"]["encounter_rate"], 180);
            assert_eq!(
                e["fishing_mons"]["mons"].as_array().unwrap().iter().filter(|m| m["species"] == "SPECIES_ABRA").count(),
                10
            );
            let label = e["base_label"].as_str().unwrap();
            assert_eq!(
                label,
                if game == Game::Firered { "gForge_MAP_PEWTER_CITY_FireRed" } else { "gForge_MAP_OLDALE_TOWN" }
            );
            for word in ["Morning", "Day", "Evening", "Night"] {
                assert!(!label.contains(word));
            }
            // The rest of the file is as it was.
            let was: Value = serde_json::from_str(&first).unwrap();
            let old = was["wild_encounter_groups"][0]["encounters"].as_array().unwrap();
            let new = book.of_maps()["encounters"].as_array().unwrap();
            assert_eq!((new.len(), new.iter().zip(old).filter(|(a, b)| a != b).count()), (old.len() + 1, 1));

            // Twice is the same as once, and the game's own is still known.
            let second = text(&root, ENGINE);
            sync(&host, &root, game).unwrap();
            assert_eq!(text(&root, ENGINE), second);

            // Somebody changes with Porymap what Forge has not touched: it stays.
            let mut all: Value = serde_json::from_str(&second).unwrap();
            let at = book.find(&id(route))[0];
            all["wild_encounter_groups"][0]["encounters"][at]["fishing_mons"]["encounter_rate"] = json!(77);
            std::fs::write(format!("{root}/{ENGINE}"), serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
            sync(&host, &root, game).unwrap();
            let book = Book::open(&host, &root, game).unwrap().unwrap();
            assert_eq!(book.of_maps()["encounters"][at]["fishing_mons"]["encounter_rate"], 77);
            std::fs::write(format!("{root}/{ENGINE}"), &second).unwrap();

            // One of the person's Pokémon is taken away, and then everything goes back to how the game has it.
            forget(&host, &root, "SPECIES_FORGE_A").unwrap();
            assert!(!uses(&host, &root).unwrap().contains_key("SPECIES_FORGE_A"));
            for (map, kind) in [(route, Kind::Land), (route, Kind::Water), (town, Kind::Fishing)] {
                save(&host, &root, map, kind, None).unwrap();
            }
            sync(&host, &root, game).unwrap();
            assert_eq!(text(&root, ENGINE), first);
            std::fs::remove_dir_all(&root).unwrap();
        }
    }

    #[test]
    fn tells_what_cannot_be() {
        let Some((host, root)) = project(Game::Emerald, &["Route102"]) else { return };
        let data = GameData {
            species: vec![crate::gamedata::Choice {
                id: "SPECIES_MEW".into(),
                name: "Mew".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(check(&host, &root, &data).unwrap(), []);
        let zone = |lists| Some(Zone { rate: 20, lists });
        save(&host, &root, "Route102", Kind::Land, zone(vec![vec![row("SPECIES_MEW", 5, 5, 3)]])).unwrap();
        assert_eq!(check(&host, &root, &data).unwrap(), []);
        save(&host, &root, "Route102", Kind::Land, zone(vec![vec![row("SPECIES_ZZ", 5, 5, 3)]])).unwrap();
        save(&host, &root, "Route102", Kind::Water, zone(vec![vec![row("SPECIES_MEW", 5, 5, 3); 6]])).unwrap();
        let said: Vec<_> =
            check(&host, &root, &data).unwrap().into_iter().map(|i| (i.kind, i.code, i.detail)).collect();
        assert_eq!(said, [(Kind::Land, "species", "SPECIES_ZZ".to_string()), (Kind::Water, "many", String::new())]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The screen's view of real places, with what the person has changed on top.
    #[test]
    fn shows_the_real_places() {
        let Some(root) = engine() else { return };
        let host = Host::Native;
        let v = view(&host, &root, "Route102").unwrap();
        assert_eq!(v.closed, None);
        let of = |v: &View, kind| v.kinds.iter().find(|k| k.kind == kind).unwrap().clone();
        let land = of(&v, Kind::Land);
        assert!(land.spots > 20 && !land.floor && land.own.is_none(), "{land:?}");
        assert_eq!(land.game.rate, 20);
        assert_eq!(land.game_shares[0].iter().sum::<u32>(), 100);
        assert_eq!((of(&v, Kind::Fishing).game.lists.len(), of(&v, Kind::Rocks).spots), (3, 0));
        assert!(of(&view(&host, &root, "GraniteCave_1F").unwrap(), Kind::Land).floor);
        assert!(of(&view(&host, &root, "RusturfTunnel").unwrap(), Kind::Rocks).spots > 0);
        assert_eq!(view(&host, &root, "AlteringCave").unwrap().closed, Some("several"));
    }
}
