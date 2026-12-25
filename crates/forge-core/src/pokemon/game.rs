//! What the person changes of the Pokémon of the game: their name, their types, how strong they are, what they
//! learn, what they turn into, what the Pokédex says, how hard they are to catch…
//!
//! It is kept in `forge/pokemon_del_juego.json` and it is said again after the engine's table, field by field, in the
//! same file as the person's own Pokémon (see [`super::sync`]): the entries of the engine, with everything they
//! depend on, are never touched. Whoever asks for a Pokémon of the game gets it as the person left it.

use super::*;

/// The second one knows how they move.
pub const FORMAT: u32 = 2;
pub const FILE: &str = "forge/pokemon_del_juego.json";
/// Beginning of the name of the lists of moves of the person's for the Pokémon of the game.
const MOVES_OF: &str = "sForge_juego_moves_";
/// What the engine keeps of how hard it is to catch and of the experience it gives.
const MAX_CATCH: u32 = 255;
const MAX_EXP: u32 = 999;
const STATS: [&str; 6] = ["baseHP", "baseAttack", "baseDefense", "baseSpAttack", "baseSpDefense", "baseSpeed"];

/// What a Pokémon turns into.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Turn {
    pub species: String,
    /// `None`: in the way the game says, which is none of the ones Forge has a question for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<How>,
}

/// What the person has changed of a Pokémon. What is `None` is as in the game.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Change {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
    /// HP, Attack, Defence, Special Attack, Special Defence and Speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<[u32; 6]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<[String; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<Vec<Learned>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dex: Option<Dex>,
    /// Everything it turns into: what is not here is no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evolves: Option<Vec<Turn>>,
    /// From 1, the hardest one, to 255.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catch: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp: Option<u32>,
    /// How it moves when it comes out.
    #[serde(default, skip_serializing_if = "Motion::nothing")]
    pub motion: Motion,
    /// The other shapes of the same Pokémon, that change of name with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    pokemon: BTreeMap<String, Change>,
}

/// A Pokémon of the game as the game has it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Whole {
    pub name: String,
    /// What a game in English calls it, if it is another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english_en: Option<String>,
    #[serde(flatten)]
    pub model: Model,
    pub turns: Vec<Turn>,
    pub catch: u32,
    pub exp: u32,
}

/// What the person has changed of the game's, for the screen that lists it.
#[derive(Debug, Clone, Serialize, Default)]
pub struct View {
    pub available: bool,
    pub changed: BTreeMap<String, Change>,
    pub issues: Vec<Issue>,
}

fn load_from(f: &Files) -> Result<BTreeMap<String, Change>> {
    let saved: Saved = f.own(FILE)?.unwrap_or_default();
    if saved.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved.pokemon)
}

/// The Pokémon of the game the person has changed.
pub fn load(host: &Host, root: &str) -> Result<BTreeMap<String, Change>> {
    load_from(&files(host, root))
}

fn store(f: &Files, pokemon: BTreeMap<String, Change>) -> Result<()> {
    let format = if pokemon.values().all(|c| c.motion.nothing()) { 1 } else { FORMAT };
    f.write_json(FILE, &Saved { format, pokemon })
}

/// What each one with a name of the person's is called, and its other shapes with it.
fn named(all: &BTreeMap<String, Change>) -> BTreeMap<&str, &str> {
    let mut out = BTreeMap::new();
    for (id, change) in all {
        if let Some(name) = &change.name {
            out.extend(change.forms.iter().chain([id]).map(|id| (id.as_str(), name.as_str())));
        }
    }
    out
}

/// The names the person has given to Pokémon of the game.
pub(crate) fn rename(host: &Host, root: &str, species: &mut [Choice]) -> Result<()> {
    let all = load(host, root)?;
    let names = named(&all);
    for c in species.iter_mut() {
        if let Some(name) = names.get(c.id.as_str()) {
            // Which of its shapes it is goes on being said: `Raichu (Alola)`.
            let shaped = |was: &str| format!("{name}{}", was.find(" (").map_or("", |at| &was[at..]));
            let (now, now_en) = (shaped(&c.name), shaped(c.in_english()));
            c.renamed(now);
            c.name_en = Some(now_en).filter(|en| *en != c.name);
        }
    }
    Ok(())
}

/// What the person has changed, ready for whoever reads the entries of the engine.
#[derive(Default)]
pub(super) struct Changed {
    all: BTreeMap<String, Change>,
    /// The fields said again of each entry.
    pub(super) fields: Fits,
}

impl Changed {
    pub(super) fn read(host: &Host, root: &str) -> Result<Changed> {
        let all = load(host, root)?;
        // The text of the Pokédex goes in lines as wide as the game's letters say.
        let font = match all.values().any(|c| c.dex.is_some()) {
            true => Some(Font::load(host, root)?),
            false => None,
        };
        let said = all.iter().map(|(id, change)| (id.clone(), change.fields(id, font.as_ref())));
        let mut fields: Fits = said.filter(|(_, said)| !said.is_empty()).collect();
        for (id, name) in named(&all) {
            fields.entry(id.to_string()).or_default().insert("speciesName".into(), name_of(name));
        }
        Ok(Changed { all, fields })
    }

    /// The moves of a list, if it is one of the person's for a Pokémon of the game.
    pub(super) fn learnset(&self, name: &str) -> Option<Vec<Learned>> {
        self.all.get(&format!("SPECIES_{}", name.strip_prefix(MOVES_OF)?))?.moves.clone()
    }

    /// How the person has them move.
    pub(super) fn motion(&self, species: &str) -> Option<&Motion> {
        self.all.get(species).map(|c| &c.motion)
    }

    pub(super) fn motions(&self) -> Vec<(String, Motion)> {
        let chosen = self.all.iter().filter(|(_, c)| !c.motion.nothing());
        chosen.map(|(id, c)| (id.clone(), c.motion.clone())).collect()
    }

    /// The code of those lists.
    pub(super) fn code(&self) -> String {
        let lists = self.all.iter().filter_map(|(id, c)| Some(learnset_code(&moves_of(id), c.moves.as_ref()?)));
        lists.collect()
    }

    /// What the person makes the Pokédex say of each one.
    pub(super) fn texts(&self) -> Vec<(String, String)> {
        self.all.iter().filter_map(|(id, c)| Some((id.clone(), c.dex.as_ref()?.text.clone()))).collect()
    }

    /// Whether anybody turns into something else than in the game.
    pub(super) fn turns(&self) -> bool {
        self.all.values().any(|c| c.evolves.is_some())
    }

    /// What it turns into needs what the engine said, for the ways Forge has no question for.
    pub(super) fn finish(&mut self, defs: &Defs, stones: &[String], entry: impl Fn(&str) -> Option<Vec<Part>>) {
        for (id, change) in &self.all {
            let Some(turns) = &change.evolves else { continue };
            let entry = entry(id).unwrap_or_default();
            let before = turns_of(entry.iter().find(|p| p.name == "evolutions").map_or("", |p| p.value()));
            let own_way = |t: &Turn| {
                let same = |(into, said): &&(String, &str)| *into == t.species && !is_note(said);
                let all = before.iter().filter(same).filter(|(_, said)| how_of(defs, stones, said).is_none());
                all.map(|(_, said)| list_of(said)).collect::<Vec<_>>()
            };
            let one = |t: &Turn| match &t.how {
                Some(how) => vec![evolution(how, &t.species)],
                None => own_way(t),
            };
            // What the engine notes there that is not turning into anything stays.
            let notes = before.iter().filter(|(_, said)| is_note(said)).map(|(_, said)| list_of(said));
            let all: Vec<String> = turns.iter().flat_map(one).chain(notes).collect();
            let value = if all.is_empty() { "NULL".to_string() } else { format!("EVOLUTION({})", all.join(", ")) };
            self.fields.entry(id.clone()).or_default().insert("evolutions".into(), value);
        }
    }
}

/// One that goes in another place in the lists the Pokédex is sorted by.
pub(super) struct Moved {
    /// `NATIONAL_DEX_*`: the one the Pokédex knows it by, that is the same for all its shapes.
    pub number: String,
    pub name: Option<String>,
    /// How tall and heavy it is.
    pub size: Option<(u32, u32)>,
}

/// The ones that are called something else or have another size. The Pokédex sorts each number by the first shape
/// that has it: what the others are like does not count there.
pub(super) fn moved(r: &mut Reader) -> Result<Vec<Moved>> {
    let changed = &r.changed.all;
    if changed.values().all(|c| c.name.is_none() && c.dex.is_none()) {
        return Ok(Vec::new());
    }
    let all = r.everyone()?;
    let (names, changed) = (named(&r.changed.all), &r.changed.all);
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for (id, entry) in &all {
        let Some(number) = entry.iter().find(|p| p.name == "natDexNum").map(|p| p.value()) else { continue };
        if !seen.insert(number) {
            continue;
        }
        let name = names.get(id.as_str()).map(|n| names::id_of(n, "", |_| false));
        let size = changed.get(id).and_then(|c| c.dex.as_ref()).map(|d| (d.height, d.weight));
        if name.is_some() || size.is_some() {
            out.push(Moved { number: number.to_string(), name, size });
        }
    }
    Ok(out)
}

fn name_of(name: &str) -> String {
    format!("_(\"{}\")", crate::scene::escape(name))
}

fn moves_of(species: &str) -> String {
    format!("{MOVES_OF}{}", species.trim_start_matches("SPECIES_"))
}

/// What the engine says each one turns into, with the words it says it with.
fn turns_of(evolutions: &str) -> Vec<(String, &str)> {
    let inside = evolutions.strip_prefix("EVOLUTION(").and_then(|b| b.strip_suffix(')')).unwrap_or("");
    let into =
        |said: &str| args(said.trim().strip_prefix('{')?.strip_suffix('}')?).get(2).map(|s| s.trim().to_string());
    args(inside).into_iter().filter_map(|said| Some((into(said)?, said))).collect()
}

/// Who the engine says it turns into.
pub(super) fn turned_into(evolutions: &str) -> Vec<String> {
    turns_of(evolutions).into_iter().filter(|(_, said)| !is_note(said)).map(|(into, _)| into).collect()
}

/// The shapes an egg cannot turn into are in the same list.
fn is_note(said: &str) -> bool {
    said.contains("EVO_NONE")
}

/// How the engine says that something turns into another, if there is a question for it. It also lists things that
/// are for a Pokémon to carry, and in its bag they do nothing: they are in the game's own ways.
fn how_of(defs: &Defs, stones: &[String], said: &str) -> Option<How> {
    let said = list_of(said);
    let all: Vec<&str> = args(said.strip_prefix('{')?.strip_suffix('}')?).into_iter().map(str::trim).collect();
    let friend = "CONDITIONS({IF_MIN_FRIENDSHIP, FRIENDSHIP_EVO_THRESHOLD})";
    let number = |n: usize| all.get(n).and_then(|v| defs.number(v)).and_then(|n| u32::try_from(n).ok());
    match (all.first().copied()?, all.len()) {
        ("EVO_LEVEL", 3) => Some(How::Level { level: number(1).filter(|n| *n > 0)? }),
        ("EVO_LEVEL", 4) if number(1) == Some(0) && all[3] == friend => Some(How::Friendship),
        ("EVO_ITEM", 3) if stones.iter().any(|s| s == all[1]) => Some(How::Item { item: all[1].to_string() }),
        ("EVO_TRADE", 3) => Some(How::Trade),
        _ => None,
    }
}

impl Reader<'_> {
    /// A Pokémon of the game with everything that can be changed of it.
    fn whole(&mut self, species: &str) -> Result<Whole> {
        let model = self.model(species)?;
        let entry = self.entry(species)?;
        let value = |field: &str| entry.iter().find(|p| p.name == field).map_or("", |p| p.value());
        let evolutions = self.defs.chosen(value("evolutions")).to_string();
        let stones = self.stones()?;
        let mut turns: Vec<Turn> = Vec::new();
        for (species, said) in turns_of(&evolutions).into_iter().filter(|(_, said)| !is_note(said)) {
            let turn = Turn { how: how_of(&self.defs, &stones, said), species };
            // The several ways of its own there may be to turn into one are together, and go together.
            if turn.how.is_some() || !turns.contains(&turn) {
                turns.push(turn);
            }
        }
        Ok(Whole {
            name: said(value("speciesName")),
            english: None,
            name_en: None,
            english_en: None,
            turns,
            catch: self.number(&entry, "catchRate").unwrap_or(0),
            exp: self.number(&entry, "expYield").unwrap_or(0),
            model,
        })
    }
}

/// A Pokémon of the game as the game has it, whatever the person has changed.
pub fn original(host: &Host, root: &str, species: &str) -> Result<Whole> {
    let whole = Reader::unchanged(host, root)?.whole(species)?;
    let c = Choice { id: species.into(), name: whole.name, ..Default::default() };
    let Choice { name, english, name_en, english_en, .. } = names::named(c, crate::project::base_of(host, root));
    Ok(Whole { name, english, name_en, english_en, ..whole })
}

impl Change {
    pub fn nothing(&self) -> bool {
        *self == Change::default()
    }

    /// Without what is the same as in the game.
    fn tidied(mut self, of: &Whole) -> Change {
        self.forms.clear();
        self.name = self.name.map(|n| n.trim().to_string());
        self.name = self.name.filter(|n| n != of.english.as_ref().unwrap_or(&of.name));
        for t in self.types.iter_mut() {
            t.dedup();
        }
        self.types = self.types.filter(|t| *t != of.model.types);
        self.stats = self.stats.filter(|s| *s != of.model.stats);
        self.abilities = self.abilities.filter(|a| *a != of.model.abilities);
        self.moves = self.moves.filter(|m| *m != of.model.moves);
        self.dex = self.dex.filter(|d| *d != of.model.dex);
        self.evolves = self.evolves.filter(|e| *e != of.turns);
        self.catch = self.catch.filter(|c| *c != of.catch);
        self.exp = self.exp.filter(|e| *e != of.exp);
        self
    }

    /// Everything it says of the entry of `id` but its name, that is its other shapes' too (see [`named`]), and what
    /// it turns into (see [`Changed::finish`]).
    fn fields(&self, id: &str, font: Option<&Font>) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let mut put = |field: &str, value: String| _ = out.insert(field.to_string(), value);
        if let Some(types) = &self.types {
            put("types", format!("MON_TYPES({})", types.join(", ")));
        }
        for (field, n) in STATS.iter().zip(self.stats.iter().flatten()) {
            put(field, n.to_string());
        }
        if let Some(abilities) = &self.abilities {
            put("abilities", format!("{{ {} }}", abilities.join(", ")));
        }
        if self.moves.is_some() {
            put("levelUpLearnset", moves_of(id));
        }
        if let Some(dex) = &self.dex {
            put("categoryName", name_of(&dex.category));
            put("height", dex.height.to_string());
            put("weight", dex.weight.to_string());
            let lines = font.map(|f| dex_lines(f, &dex.text)).unwrap_or_default();
            put("description", crate::entries::text_of(&lines));
        }
        if let Some(catch) = self.catch {
            put("catchRate", catch.to_string());
        }
        if let Some(exp) = self.exp {
            put("expYield", exp.to_string());
        }
        out
    }

    /// The same as one of the person's own: what can be wrong with it is the same.
    fn monster(&self, id: &str) -> Monster {
        let turns = self.evolves.iter().flatten();
        let turns = turns.filter_map(|t| Some(Evolution { species: t.species.clone(), how: t.how.clone()? }));
        Monster {
            id: String::new(),
            slot: 0,
            name: self.name.clone().unwrap_or_else(|| "A".to_string()),
            base: id.to_string(),
            look: Look::Same,
            hand: Hand::default(),
            types: self.types.clone(),
            stats: self.stats,
            abilities: self.abilities.clone(),
            moves: self.moves.clone(),
            dex: self.dex.clone(),
            evolves: turns.collect(),
            from: None,
            motion: Motion::default(),
        }
    }

    /// What the person has to change of it: a key under `pokemon.issue.*` and what it is about. `came`: what the
    /// Pokédex says of it in the game.
    fn problems(&self, id: &str, known: &Known, came: impl FnOnce() -> Option<Dex>) -> Vec<(&'static str, String)> {
        let mut out = known.wrong(&self.monster(id), came);
        // Even the ones whose entry is made with a macro can move another way.
        if known.species.contains(id) && (Change { motion: Motion::default(), ..self.clone() }).nothing() {
            out.retain(|(code, _)| *code != "base");
        }
        if self.evolves.iter().flatten().any(|t| t.species == id) {
            out.push(("evolves_itself", String::new()));
        }
        if self.catch.is_some_and(|n| !(1..=MAX_CATCH).contains(&n)) {
            out.push(("catch", MAX_CATCH.to_string()));
        }
        if self.exp.is_some_and(|n| !(1..=MAX_EXP).contains(&n)) {
            out.push(("exp", MAX_EXP.to_string()));
        }
        out
    }
}

/// The other shapes of a Pokémon that are called the same.
fn forms(r: &mut Reader, species: &str) -> Result<Vec<String>> {
    let all = r.everyone()?;
    let value = |entry: &[Part], field: &str| entry.iter().find(|p| p.name == field).map(|p| p.value().to_string());
    let of = |entry: &[Part]| (value(entry, "natDexNum"), value(entry, "speciesName").map(|n| said(&n)));
    let Some((_, entry)) = all.iter().find(|(id, _)| id == species) else { return Ok(Vec::new()) };
    let mine = of(entry);
    Ok(all.iter().filter(|(id, entry)| id != species && of(entry) == mine).map(|(id, _)| id.clone()).collect())
}

/// Changes a Pokémon of the game. With nothing said of it, it is as it came. Returns what was kept.
pub fn change(host: &Host, root: &str, species: &str, change: Change) -> Result<Change> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut all = load_from(&f)?;
        let renamed = change.name.is_some();
        let was = original(host, root, species)?;
        let mut change = change.tidied(&was);
        // How it moves has a screen of its own.
        if !change.motion.nothing() {
            change.motion = all.get(species).map(|c| c.motion.clone()).unwrap_or_default();
        }
        let known = Known::load(host, root, &super::load(host, root)?, None)?;
        if let Some((code, detail)) = change.problems(species, &known, || Some(was.model.dex)).into_iter().next() {
            return Err(ForgeError::new("pokemon_invalid", format!("{code} {detail}")));
        }
        if renamed {
            // All its shapes are called the same: the name that counts is the last one given to any of them, even if it
            // is the game's own.
            let forms = forms(&mut Reader::unchanged(host, root)?, species)?;
            for (_, other) in all.iter_mut().filter(|(id, _)| forms.contains(id)) {
                (other.name, other.forms) = (None, Vec::new());
            }
            all.retain(|_, c| !c.nothing());
            if change.name.is_some() {
                change.forms = forms;
            }
        }
        if change.nothing() {
            all.remove(species);
        } else {
            all.insert(species.to_string(), change.clone());
        }
        store(&f, all)?;
        Ok(change)
    })
}

/// Has one of the game's move like that.
pub(super) fn set_motion(host: &Host, root: &str, species: &str, motion: Motion) -> Result<()> {
    let f = files(host, root);
    let mut all = load_from(&f)?;
    all.entry(species.to_string()).or_default().motion = motion;
    all.retain(|_, c| !c.nothing());
    store(&f, all)
}

/// What stops the game from being made with what the person has changed.
pub(super) fn check(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let all = load(host, root)?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let kit = kit(host, root)?;
    if !kit.available {
        return Err(ForgeError::new("pokemon_engine", ""));
    }
    let known = Known::of(data, kit, Font::load(host, root)?, super::load(host, root)?.iter())?;
    let called = |id: &str| match data.species.iter().find(|c| c.id == id) {
        Some(c) => (c.name.clone(), c.name_en.clone()),
        None => (id.to_string(), None),
    };
    let issues = |(id, change): (&String, &Change)| {
        let issue = |(code, detail)| {
            let (name, name_en) = called(id);
            Issue { id: id.clone(), name, name_en, code, detail }
        };
        change.problems(id, &known, || came(host, root, id)).into_iter().map(issue).collect::<Vec<_>>()
    };
    Ok(all.iter().flat_map(issues).collect())
}

pub fn view(host: &Host, root: &str) -> Result<View> {
    if !available(host, root)? {
        return Ok(View::default());
    }
    let changed = load(host, root)?;
    let issues = match changed.is_empty() {
        true => Vec::new(),
        false => check(host, root, &crate::gamedata::load(host, root)?)?,
    };
    Ok(View { available: true, changed, issues })
}

/// Changes what is kept of each one, if there is anything to change.
fn mend(host: &Host, root: &str, change: impl Fn(&mut Change)) -> Result<()> {
    let f = files(host, root);
    let before = load_from(&f)?;
    let mut after = before.clone();
    after.values_mut().for_each(change);
    if after != before {
        after.retain(|_, c| !c.nothing());
        store(&f, after)?;
    }
    Ok(())
}

/// Nobody learns this move any more.
pub(super) fn forget_move(host: &Host, root: &str, gone: &str) -> Result<()> {
    mend(host, root, |c| c.moves.iter_mut().for_each(|moves| moves.retain(|l| l.id != gone)))
}

/// Nobody turns into this Pokémon any more.
pub(super) fn forget(host: &Host, root: &str, gone: &str) -> Result<()> {
    mend(host, root, |c| c.evolves.iter_mut().for_each(|turns| turns.retain(|t| t.species != gone)))
}

#[cfg(test)]
mod tests;
