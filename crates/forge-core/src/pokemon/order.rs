//! The order of the Pokédex: who is in the one of the region, and which number each one has in it.
//!
//! As the game comes, the person's own Pokémon go after more than two hundred that may never come out in their game.
//! Here the person says who goes first: their list and then the game's, or nobody but the ones of their list. It is
//! kept in `forge/orden_pokedex.json`, and there is no such file while it is as in the game. The engine has a list for
//! each region that everything else is made out of (`include/constants/pokedex.h`): the one of the person's goes in
//! its place, after it, so that taking it away leaves the engine's as it came.
//!
//! What has been seen and caught is kept by the number of the National Pokédex, that is not touched here: a game
//! already begun goes on with any order.

use super::*;
use crate::project::Game;
use crate::scene::{Does, MapScenes, Step};
use std::collections::{hash_map::Entry, VecDeque};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/orden_pokedex.json";
/// Where the professor says how the Pokédex is going.
pub(super) const RATING: &str = "src/birch_pc.c";
/// The places of the game, in the order the project has them.
const GROUPS: &str = "data/maps/map_groups.json";
/// What the numbers of the National Pokédex begin with.
const NATIONAL: &str = "NATIONAL_DEX_";
/// The three of the bag, or of the table of the laboratory: `src/starter_choose.c`.
const STARTERS: [&str; 3] = ["SPECIES_TREECKO", "SPECIES_MUDKIP", "SPECIES_TORCHIC"];
const STARTERS_FRLG: [&str; 3] = ["SPECIES_BULBASAUR", "SPECIES_SQUIRTLE", "SPECIES_CHARMANDER"];
/// The Pokémon of the region some people of FireRed ask for: the helpers of its professor, and he himself for the
/// National Pokédex.
const ASKED_FRLG: [u32; 6] = [10, 20, 30, 40, 50, 60];
/// How many times a Pokémon can turn into another, at most.
const TURNS: usize = 8;

// ---------------------------------------------------------------- model

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The game's and, after them, the person's own.
    #[default]
    Game,
    /// The ones of the list and, after them, the rest of the game's.
    MineFirst,
    /// Nobody but the ones of the list.
    Only,
}

/// Who is in the Pokédex of the region, and in which order.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Order {
    #[serde(default)]
    pub format: u32,
    #[serde(default)]
    pub kind: Kind,
    /// The person's own Pokémon and the game's, by their constant. The person's that are not here go right after it.
    #[serde(default)]
    pub list: Vec<String>,
}

/// What Forge would put in each of the lists: the Pokémon in the order they are met.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Proposed {
    pub mine_first: Vec<String>,
    pub only: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct View {
    /// `false` when the engine does not keep its Pokédex the way Forge knows.
    pub available: bool,
    /// The one there is now, with everybody who is in the list: the person's that are nowhere in it too.
    pub order: Order,
    pub proposed: Proposed,
    /// The game's own list for the region.
    pub game: Vec<String>,
    /// Everybody of the game there is to choose from: one for each number, and not their other shapes.
    pub choices: Vec<String>,
    /// The game's that come out where the person has put them: wild, as a gift, in a fight.
    pub met: Vec<String>,
    /// How many of the ones in it some people of the game ask for.
    pub asked: Vec<u32>,
}

// ---------------------------------------------------------------- the project

/// The order of the project.
pub fn load(host: &Host, root: &str) -> Result<Order> {
    let order: Order = files(host, root).own(FILE)?.unwrap_or_default();
    if order.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(order)
}

/// Keeps the order the person wants. Returns it as it is kept.
pub fn save(host: &Host, root: &str, order: Order) -> Result<Order> {
    fs::together(host, root, || {
        let f = files(host, root);
        if order.kind == Kind::Game {
            f.retire(FILE)?;
            return Ok(Order::default());
        }
        if !can(&f, region(crate::project::game_of(host, root)))? {
            return Err(ForgeError::new("pokemon_engine", POKEDEX));
        }
        let own = super::load(host, root)?;
        let who = Who::read(&mut Reader::new(host, root)?, &own)?;
        if let Some(gone) = order.list.iter().find(|id| !who.numbers.contains_key(*id)) {
            return Err(ForgeError::new("pokemon_order_unknown", gone));
        }
        let order = Order { format: FORMAT, kind: order.kind, list: who.heads(&order.list) };
        // A Pokédex has to have somebody.
        if order.kind == Kind::Only && order.list.is_empty() && own.is_empty() {
            return Err(ForgeError::new("pokemon_order_empty", ""));
        }
        f.write_json(FILE, &order)?;
        Ok(order)
    })
}

/// One of the person's is no more: `left` are the ones there still are.
pub(super) fn forget(host: &Host, root: &str, gone: &str, left: usize) -> Result<()> {
    let mut order = load(host, root)?;
    let before = order.list.len();
    order.list.retain(|id| id != gone);
    if order.kind == Kind::Only && order.list.is_empty() && left == 0 {
        // It was the last one: there is nothing left to put in order.
        return files(host, root).retire(FILE);
    }
    if order.list.len() < before {
        files(host, root).write_json(FILE, &order)?;
    }
    Ok(())
}

fn region(game: Game) -> &'static str {
    match game {
        Game::Emerald => "HOENN",
        Game::Firered => "KANTO",
    }
}

/// Every place an order is written in is there.
fn can(f: &Files, region: &'static str) -> Result<bool> {
    let _kept = fs::warm(f.host, f.root, &[POKEDEX, RATING]);
    let text = |rel| Ok::<_, ForgeError>(f.maybe(rel)?.and_then(|bytes| String::from_utf8(bytes).ok()));
    let (Some(dex), Some(rating)) = (text(POKEDEX)?, text(RATING)?) else { return Ok(false) };
    let nobody = Listed { region, first: Vec::new(), rest: true };
    let rating = without(&rating, START);
    let rated = [Game::Emerald, Game::Firered].iter().all(|game| in_rating(&rating, Some(*game)).is_ok());
    Ok(rated && in_pokedex(&pristine(&dex), &[], Some(&nobody)).is_ok())
}

// ---------------------------------------------------------------- who is who

/// What has to be known of every Pokémon to put them in order.
struct Who {
    /// The one the Pokédex knows each one by, that is the same for all its shapes: `TREECKO`.
    numbers: HashMap<String, String>,
    /// The first Pokémon with each number.
    first: HashMap<String, String>,
    /// The game's, one for each number.
    choices: Vec<String>,
    /// What each one turns into. The person's go before the game's.
    turns: HashMap<String, Vec<String>>,
    types: HashMap<String, Vec<String>>,
}

impl Who {
    fn read(r: &mut Reader, own: &[Monster]) -> Result<Who> {
        let mut out = Who {
            numbers: HashMap::new(),
            first: HashMap::new(),
            choices: Vec::new(),
            turns: HashMap::new(),
            types: HashMap::new(),
        };
        for (id, entry) in r.everyone()? {
            let entry = match r.changed.fields.get(&id) {
                Some(fields) => said_again(entry, fields),
                None => entry,
            };
            let value = |field: &str| entry.iter().find(|p| p.name == field).map_or("", |p| p.value());
            let number = value("natDexNum").strip_prefix(NATIONAL).filter(|n| *n != "NONE" && n.chars().all(is_word));
            let Some(number) = number else { continue };
            if !out.first.contains_key(number) {
                out.first.insert(number.to_string(), id.clone());
                out.choices.push(id.clone());
            }
            out.numbers.insert(id.clone(), number.to_string());
            out.types.insert(id.clone(), listed(&r.defs, value("types")));
            out.turns.insert(id, game::turned_into(r.defs.chosen(value("evolutions"))));
        }
        let mut turns: HashMap<String, Vec<String>> = HashMap::new();
        for m in own {
            let (id, number) = (constant(&m.id), format!("FORGE_{}", m.id));
            out.types.insert(id.clone(), m.types.clone().or(out.types.get(&m.base).cloned()).unwrap_or_default());
            out.numbers.insert(id.clone(), number.clone());
            out.first.insert(number, id.clone());
            turns.entry(id.clone()).or_default().extend(m.evolves.iter().map(|e| e.species.clone()));
            if let Some(from) = &m.from {
                turns.entry(from.species.clone()).or_default().push(id);
            }
        }
        for (id, mut into) in turns {
            into.append(&mut out.turns.remove(&id).unwrap_or_default());
            out.turns.insert(id, into);
        }
        Ok(out)
    }

    /// Each of those by the first of its shapes, and once. The ones that are no more are left out.
    fn heads(&self, list: &[String]) -> Vec<String> {
        let mut seen = HashSet::new();
        let numbers = list.iter().filter_map(|id| self.numbers.get(id)).filter(|n| seen.insert(*n));
        numbers.filter_map(|n| self.first.get(n).cloned()).collect()
    }

    /// The first ones of a Pokédex: the ones that are grass, then the ones that are water, fire, and the rest.
    fn rank(&self, id: &str) -> usize {
        let of = |kind: &String| ["TYPE_GRASS", "TYPE_WATER", "TYPE_FIRE"].iter().position(|t| t == kind);
        self.types.get(id).into_iter().flatten().find_map(of).unwrap_or(3)
    }

    /// Everybody of a list, and after them the ones of the person's that are not in it.
    fn whole(&self, list: &[String], own: &[Monster]) -> Vec<String> {
        self.heads(&list.iter().cloned().chain(usual(own)).collect::<Vec<_>>())
    }
}

/// The person's own in the order they have always gone.
fn usual(own: &[Monster]) -> Vec<String> {
    let mut sorted: Vec<&Monster> = own.iter().collect();
    sorted.sort_by_key(|m| m.slot);
    sorted.iter().map(|m| constant(&m.id)).collect()
}

// ---------------------------------------------------------------- the engine's list

/// One of the engine's list, and the setting it is there with, if it is not always.
type Listing = (Option<String>, String);

/// `F(NINCADA) HOENN_DEX_IF(P_GALARIAN_FORMS, F(OBSTAGOON))` → each one. `None` if it says anything else.
fn listings(text: &str) -> Option<Vec<Listing>> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let (word, after) = rest.split_at(rest.find(|c| !is_word(c))?);
        let after = after.trim_start();
        let end = closes(after).filter(|_| after.starts_with('('))?;
        let inside = args(&after[1..end - 1]);
        match inside.as_slice() {
            [name] if word == "F" && name.chars().all(is_word) => out.push((None, name.to_string())),
            [needs, more @ ..] if word.ends_with("_DEX_IF") => {
                for (also, name) in listings(&more.join(" "))? {
                    out.push((also.is_none().then(|| Some(needs.to_string()))?, name));
                }
            }
            _ => return None,
        }
        rest = after[end..].trim_start();
    }
    Some(out)
}

fn list_name(region: &str) -> String {
    format!("FOREACH_SPECIES_IN_{region}_DEX_ORDER")
}

/// The list of a region in the engine, and its last line.
fn engine_list(page: &Page, region: &str) -> Result<(usize, Vec<Listing>)> {
    let head = format!("#define {}(F)", list_name(region));
    let start = page.find(0, |l| l.starts_with(&head))?;
    let last = page.find(start, |l| !l.ends_with('\\'))?;
    let lines: Vec<&str> = page.lines[start..=last].iter().map(|l| l.trim().trim_end_matches('\\')).collect();
    let text = crate::cpre::plain(&lines.join(" "));
    let all = text.trim_start().strip_prefix(&head).and_then(listings);
    Ok((last, all.filter(|all| !all.is_empty()).ok_or_else(|| ForgeError::new("pokemon_engine", POKEDEX))?))
}

/// The list a region is going to have.
pub(super) struct Listed {
    pub(super) region: &'static str,
    /// The numbers of the ones that go first.
    first: Vec<String>,
    /// The game's that are not among them go after them.
    rest: bool,
}

impl Listed {
    /// Puts it in the place of the engine's: right after it, and before anything is made out of it.
    pub(super) fn put(&self, page: &mut Page) -> Result<()> {
        let region = self.region;
        let (last, engine) = engine_list(page, region)?;
        let mut all: Vec<String> = self.first.iter().map(|name| format!("F({name})")).collect();
        for (needs, name) in engine.iter().filter(|(_, name)| self.rest && !self.first.contains(name)) {
            all.push(match needs {
                Some(needs) => format!("{region}_DEX_IF({needs}, F({name}))"),
                None => format!("F({name})"),
            });
        }
        let name = list_name(region);
        let mut block = vec![format!("#undef {name}"), format!("#define {name}(F) \\")];
        let end = all.len();
        let line = |(n, one): (usize, String)| format!("    {one}{}", if n + 1 < end { " \\" } else { "" });
        block.extend(all.into_iter().enumerate().map(line));
        page.put(last + 1, &block);
        // Older engines count them by the last one of theirs, that may be another now, or there only with a setting.
        let count = format!("#define {region}_DEX_COUNT ");
        if let Ok(at) = page.find(last + 1, |l| l.starts_with(&count)) {
            let block = [
                "#define FORGE_UNO_MAS(name) + 1".to_string(),
                format!("#undef {region}_DEX_COUNT"),
                format!("{count}(1 {name}(FORGE_UNO_MAS))"),
            ];
            page.put(at + 1, &block);
        }
        Ok(())
    }
}

/// The list the order of the project asks for. `None`: the engine's, with the person's own at its end.
pub(super) fn asked(r: &mut Reader, own: &[Monster]) -> Result<Option<Listed>> {
    let (host, root) = (r.files.host, r.files.root);
    let order = load(host, root)?;
    if order.kind == Kind::Game {
        return Ok(None);
    }
    let who = Who::read(r, own)?;
    let first: Vec<String> = who.whole(&order.list, own).iter().filter_map(|id| who.numbers.get(id).cloned()).collect();
    let region = region(crate::project::game_of(host, root));
    // Nobody to put anywhere: the game's go as they came.
    Ok((!first.is_empty()).then_some(Listed { region, first, rest: order.kind == Kind::MineFirst }))
}

/// What the professor says of a Pokédex with nobody but the ones of the person's: his engine thinks of the game's. In
/// Emerald it shares it out among the ones that count, that may be none; in FireRed it does not end under 150.
fn in_rating(text: &str, game: Option<Game>) -> Result<String> {
    let mut page = page(RATING, text);
    let Some(game) = game else { return Ok(page.text()) };
    let (before, block) = match game {
        Game::Emerald => (
            "return sBirchDexRatingTexts[",
            [
                "    // Con solo singulares, que no cuentan, ya está completa.",
                "    if (maxDex == 0)",
                "        return gBirchDexRatingText_DexCompleted;",
            ]
            .as_slice(),
        ),
        Game::Firered => (
            "if (count > 0 && GetSetPokedexFlag(NATIONAL_DEX_MEW",
            [
                "    // Está completa cuando están todos los que hay en ella, sean los que sean.",
                "    if (HasAllKantoMons())",
                "    {",
                "        gSpecialVar_Result = TRUE;",
                "        return PokedexRating_Text_Complete;",
                "    }",
            ]
            .as_slice(),
        ),
    };
    let mut put = |before: &str, block: &[&str]| -> Result<()> {
        let at = page.find(0, |l| l.starts_with(before))?;
        page.put(at, &block.iter().map(|l| l.to_string()).collect::<Vec<_>>());
        Ok(())
    };
    // 1.17.1 asks for the singular ones by a number that is not the one of the Pokédex, and never finds the person's:
    // they would count as caught without being among the ones that count.
    let asked = "if (GetSetPokedexFlag(j, FLAG_GET_CAUGHT))";
    if game == Game::Emerald && text.contains(asked) {
        put(asked, &["            j = gSpeciesInfo[j].natDexNum;"])?;
    }
    put(before, block)?;
    Ok(page.text())
}

/// Leaves what the professor says as the order of the project needs it.
pub(super) fn sync_rating(f: &Files, order: Option<&Listed>) -> Result<()> {
    let game = order.filter(|o| !o.rest).map(|_| crate::project::game_of(f.host, f.root));
    match f.maybe(RATING)?.map(String::from_utf8) {
        Some(Ok(now)) => f.write(RATING, in_rating(&without(&now, START), game)?.as_bytes()),
        // An engine without the file has nothing of Forge's to take back.
        _ if game.is_none() => Ok(()),
        _ => Err(ForgeError::new("pokemon_engine", RATING)),
    }
}

// ---------------------------------------------------------------- what is proposed

/// The Pokémon of the person's game, in the order they come out.
#[derive(Default)]
struct Met {
    /// The ones the player begins with.
    starters: Vec<String>,
    wild: Vec<String>,
    /// Given later on, and fought with.
    others: Vec<String>,
}

/// The places of the game in the order they are gone through: the ones of the story, and the rest as the project has
/// them. The one it begins in goes before all of them, unless the story says when it is gone through.
fn places(host: &Host, root: &str, start: Option<&str>) -> Result<Vec<String>> {
    let story: Vec<String> = crate::story::load(host, root)?.chapters.into_iter().flat_map(|c| c.places).collect();
    let start = start.filter(|map| !story.iter().any(|one| one == map)).map(str::to_string);
    let groups: serde_json::Value = files(host, root).own(GROUPS)?.unwrap_or_default();
    let all = crate::map::in_order(&groups).into_iter().map(|(_, map)| map.to_string());
    let mut out: Vec<String> = start.into_iter().chain(story).chain(all).collect();
    let mut seen = HashSet::new();
    out.retain(|map| seen.insert(map.clone()));
    Ok(out)
}

/// The ones that are given in a place, and the ones there is a fight with. `theirs`: the ones the person has put in the
/// teams of the game's trainers.
fn in_place(map: &MapScenes, theirs: &BTreeMap<String, Vec<String>>) -> (Vec<String>, Vec<String>) {
    let (mut given, mut wild, mut teams) = (Vec::new(), Vec::new(), Vec::new());
    // Of whoever does something of the short list, the blocks are not played.
    let autos = map.autos.iter().filter(|a| a.does.is_none()).map(|a| &a.scene);
    let people = map.npcs.iter().filter(|n| n.does.is_none()).map(|n| &n.scene);
    let things = map.things.iter().filter(|t| t.does.is_none()).map(|t| &t.scene);
    let mut played = |steps: &Vec<Step>, given: &mut Vec<String>, teams: &mut Vec<String>| {
        crate::scene::each_step(steps, &mut |step| match step {
            Step::GivePokemon { species, .. } => given.push(species.clone()),
            Step::WildBattle { species, .. } => wild.push(species.clone()),
            Step::TrainerBattle { trainer, .. } => teams.extend(theirs.get(trainer).into_iter().flatten().cloned()),
            _ => {}
        });
    };
    autos.for_each(|steps| played(steps, &mut given, &mut teams));
    for does in map.npcs.iter().filter_map(|n| n.does.as_ref()) {
        match does {
            Does::Pokemon { species, .. } => given.push(species.clone()),
            Does::Battle { fighter, .. } => teams.extend(fighter.team.iter().map(|m| m.species.clone())),
            _ => {}
        }
    }
    people.chain(things).for_each(|steps| played(steps, &mut given, &mut teams));
    wild.append(&mut teams);
    (given, wild)
}

fn met(host: &Host, root: &str, game: Game) -> Result<Met> {
    let start = crate::newgame::load(host, root)?;
    let mut out = Met::default();
    let begins = start.start.as_ref().map(|s| s.map.as_str());
    let mut begun = false;
    if let Some(first) = &start.first_mon {
        out.starters.push(first.species.clone());
        begun = true;
    }
    if begins.is_none() {
        // The beginning is the game's own, with its three.
        let three = if game == Game::Firered { STARTERS_FRLG } else { STARTERS };
        out.starters.extend(three.map(str::to_string));
        begun = true;
    }
    let (scenes, mut wild) = (crate::scene::people(host, root)?, crate::wild::met(host, root)?);
    let theirs = crate::base::in_teams(host, root)?;
    for map in places(host, root, begins)? {
        out.wild.append(&mut wild.remove(&map).unwrap_or_default());
        let Some(here) = scenes.get(&map) else { continue };
        let (mut given, mut fought) = in_place(here, &theirs);
        // The ones of the first place where any is given are the ones to begin with.
        if !given.is_empty() && (!begun || (begins == Some(&map) && start.first_mon.is_some())) {
            out.starters.append(&mut given);
            begun = true;
        }
        out.others.append(&mut given);
        out.others.append(&mut fought);
    }
    // Where the rest of the game's trainers are is not known here.
    out.others.extend(theirs.into_values().flatten());
    Ok(out)
}

/// The list while it is being made.
struct Line<'a> {
    who: &'a Who,
    /// Who turns into each one, for the ones that can be had that way from somebody who is in the game.
    before: HashMap<&'a str, &'a str>,
    out: Vec<String>,
    gone: HashSet<String>,
}

impl Line<'_> {
    /// A Pokémon with the ones of its family, from the first of them the player can have.
    fn family(&mut self, id: &str) {
        let mut first = id;
        for _ in 0..TURNS {
            match self.before.get(first) {
                Some(before) => first = before,
                None => break,
            }
        }
        let first = first.to_string();
        self.walk(&first);
        self.walk(id);
    }

    fn walk(&mut self, id: &str) {
        let who = self.who;
        if !who.numbers.contains_key(id) || !self.gone.insert(id.to_string()) {
            return;
        }
        self.out.push(id.to_string());
        who.turns.get(id).into_iter().flatten().for_each(|next| self.walk(next));
    }
}

/// Everybody in the order of the adventure. The person's that come out nowhere are the last ones.
fn adventure(met: &Met, own: &[Monster], who: &Who) -> Vec<String> {
    let mine = usual(own);
    let mut there: VecDeque<&String> = met.starters.iter().chain(&met.wild).chain(&met.others).chain(&mine).collect();
    let mut before: HashMap<&str, &str> = HashMap::new();
    while let Some(id) = there.pop_front() {
        for next in who.turns.get(id).into_iter().flatten() {
            if let Entry::Vacant(place) = before.entry(next) {
                place.insert(id);
                there.push_back(next);
            }
        }
    }
    let mut line = Line { who, before, out: Vec::new(), gone: HashSet::new() };
    let mut starters: Vec<&String> = met.starters.iter().collect();
    starters.sort_by_key(|id| who.rank(id));
    let all = starters.into_iter().chain(&met.wild).chain(&met.others).chain(&mine);
    all.for_each(|id| line.family(id));
    who.heads(&line.out)
}

/// The order there is, and what there is to make another with.
pub fn view(host: &Host, root: &str) -> Result<View> {
    let of_the_person = [super::FILE, crate::story::FILE, crate::newgame::FILE, crate::wild::FILE, crate::base::FILE];
    let _kept = fs::warm(host, root, &[&[POKEDEX, RATING, FILE, GROUPS], &of_the_person[..]].concat());
    let game = crate::project::game_of(host, root);
    let f = files(host, root);
    let order = load(host, root)?;
    if !can(&f, region(game))? {
        return Ok(View { order, ..Default::default() });
    }
    let own = super::load(host, root)?;
    let mut r = Reader::new(host, root)?;
    let who = Who::read(&mut r, &own)?;
    let met = met(host, root, game)?;
    let is_own = |id: &String| id.starts_with(&constant(""));
    let list = if order.kind == Kind::Game { Vec::new() } else { who.whole(&order.list, &own) };
    let only = adventure(&met, &own, &who);
    let mine_first = only.iter().filter(|id| is_own(id)).cloned().collect();
    let dex = pristine(&f.text(POKEDEX)?);
    let (_, engine) = engine_list(&page(POKEDEX, &dex), region(game))?;
    // The ones that are there with a setting are, if it is on and so is the one of all of them.
    let on = |setting: &str| r.defs.number(setting).is_some_and(|n| n != 0);
    let some = on("P_NEW_EVOS_IN_REGIONAL_DEX");
    let there = engine.iter().filter(|(needs, _)| needs.as_ref().is_none_or(|needs| some && on(needs)));
    let found: Vec<String> = met.starters.iter().chain(&met.wild).chain(&met.others).cloned().collect();
    Ok(View {
        available: true,
        order: Order { list, ..order },
        proposed: Proposed { mine_first, only },
        game: there.filter_map(|(_, name)| who.first.get(name).cloned()).collect(),
        met: who.heads(&found).into_iter().filter(|id| !is_own(id)).collect(),
        asked: if game == Game::Firered { ASKED_FRLG.to_vec() } else { Vec::new() },
        choices: who.choices,
    })
}

#[cfg(test)]
mod tests;
