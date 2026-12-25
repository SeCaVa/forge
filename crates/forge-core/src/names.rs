//! What the things of the engine are called on screen.
//!
//! The engine only has a constant for its people, portraits, songs and sounds, and for the forms of a Pokémon:
//! their names in Spanish are Forge's own (`data/nombres_es.json`, written by hand). The kinds of trainer and the
//! Pokémon that do have a name keep it, and a game in English shows the one of the Spanish version, as its items
//! do (`data/motor_es.json`, made by `tools/nombres_es/motor.py`).
//!
//! For Forge in English everything goes with its name in English too, whatever the language of the game: the
//! engine's and, for what has none there, the ones of `data/nombres_en.json`, written by hand as well.

use crate::gamedata::{pretty, Both, Choice};
use crate::project::Base;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub(crate) type Table = HashMap<String, String>;

/// Names by the constant of each thing, without what all of its kind begin with.
#[derive(Deserialize, Default)]
pub(crate) struct Names {
    #[serde(rename = "formas")]
    pub forms: Table,
    #[serde(rename = "gente")]
    pub people: Table,
    #[serde(rename = "retratos")]
    pub portraits: Table,
    #[serde(rename = "musica")]
    pub music: Table,
    #[serde(rename = "sonidos")]
    pub sounds: Table,
    /// Where and when somebody of the engine battles.
    #[serde(rename = "combates")]
    pub battles: Table,
    /// The types of the Pokémon, whole.
    #[serde(rename = "tipos")]
    pub types: Table,
}

pub(crate) fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../data/nombres_es.json")).unwrap_or_default())
}

/// The same in English.
pub(crate) fn in_english() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../data/nombres_en.json")).unwrap_or_default())
}

/// By their constant: the engine's name in English and the one in Spanish.
type Pairs = HashMap<String, [String; 2]>;

/// `TRAINER_CLASS_…`, `SPECIES_…`, `MOVE_…`: no two kinds of thing begin alike, so one list holds them all.
fn engine() -> &'static Pairs {
    static NAMES: OnceLock<Pairs> = OnceLock::new();
    NAMES.get_or_init(|| {
        let kinds: HashMap<String, Pairs> =
            serde_json::from_str(include_str!("../data/motor_es.json")).unwrap_or_default();
        kinds.into_values().flatten().collect()
    })
}

/// The names of an item in the English engine and in the Spanish one.
pub(crate) fn item(id: &str) -> Option<&'static [String; 2]> {
    static NAMES: OnceLock<Pairs> = OnceLock::new();
    let all = NAMES.get_or_init(|| serde_json::from_str(include_str!("../data/objetos_en.json")).unwrap_or_default());
    all.get(id)
}

/// A kind of trainer, a Pokémon, a move or an ability of a game of `base` with its names, unless the person has given
/// it one of their own. A game in English shows the Spanish one.
pub(crate) fn named(c: Choice, base: Base) -> Choice {
    match engine().get(&c.id) {
        Some([english, spanish]) if base == Base::Ingles && *english == c.name => Choice {
            name_en: Some(titled(english)),
            id: c.id,
            name: spanish.clone(),
            english: Some(c.name),
            english_en: None,
        },
        Some([english, spanish]) if base == Base::Castellano && *spanish == c.name && titled(english) != c.name => {
            Choice { name_en: Some(titled(english)), english_en: Some(spanish.clone()), ..c }
        }
        _ => c,
    }
}

/// What several of something with a name in English are called: `Badge of Honor` → `Badges of Honor`.
pub(crate) fn several_in_english(name: &str) -> String {
    let mut words: Vec<String> = name.split(' ').map(str::to_string).collect();
    let end =
        words.iter().position(|w| ["of", "for", "from", "to", "with"].contains(&w.as_str())).unwrap_or(words.len());
    let Some(word) = end.checked_sub(1).and_then(|at| words.get_mut(at)) else { return name.to_string() };
    let lower = word.to_lowercase();
    let mut last = lower.chars().rev();
    match (last.next(), last.next()) {
        (Some('s' | 'x' | 'z'), _) | (Some('h'), Some('c' | 's')) => word.push_str("es"),
        (Some('y'), Some(before)) if !"aeiou".contains(before) => {
            word.pop();
            word.push_str("ies");
        }
        (Some(c), _) if c.is_alphabetic() => word.push('s'),
        _ => {}
    }
    words.join(" ")
}

/// `BUG CATCHER` → `Bug Catcher`: what the engine in English shouts, the way it is read. What it does not stays.
pub(crate) fn titled(name: &str) -> String {
    if name.chars().any(|c| c.is_lowercase() && c != 'é') {
        return name.to_string();
    }
    let word = |(n, w): (usize, &str)| match w {
        "PKMN" => w.to_string(),
        "OF" | "AND" if n > 0 => w.to_lowercase(),
        _ => {
            // `S.S.` has two that begin, and `DIGLETT'S` only one.
            let mut inside = false;
            let letter = |c: char| {
                let shown = if inside { c.to_lowercase().next() } else { Some(c) };
                inside = c.is_alphabetic() || c == '\'';
                shown.unwrap_or(c)
            };
            w.chars().map(letter).collect()
        }
    };
    name.split(' ').enumerate().map(word).collect::<Vec<_>>().join(" ")
}

/// `OBJ_EVENT_GFX_OLD_MAN` → «Anciano» and `Old man`, with its English words to look for it by. What the project has
/// added goes by the words of its constant.
pub(crate) fn told(of: fn(&Names) -> &Table, id: &str, prefix: &str) -> Choice {
    let key = id.strip_prefix(prefix).unwrap_or(id);
    // `_FRLG`: how the other game of the engine has something both of them have.
    let plain = key.strip_suffix("_FRLG").unwrap_or(key);
    let words = pretty(plain, "");
    let called = |all: &'static Names| of(all).get(key).or_else(|| of(all).get(plain));
    match called(names()) {
        Some(name) => Choice {
            id: id.to_string(),
            name: name.clone(),
            name_en: called(in_english()).filter(|en| *en != name).cloned(),
            english: Some(words).filter(|words| words != name),
            english_en: None,
        },
        None => Choice { id: id.to_string(), name: words, ..Default::default() },
    }
}

/// Leaves no two of a list with the same name, in either language. The second one is another game's, from the region
/// of `other`, or whatever that says in each of them.
pub(crate) fn tell_apart<'a>(list: impl Iterator<Item = Both<'a>>, other: [&str; 2]) {
    let mut seen: [HashSet<String>; 2] = Default::default();
    for (es, en) in list {
        let now = [es.clone(), en.take().unwrap_or_else(|| es.clone())];
        let [name, name_en] = [0, 1].map(|n| {
            let (name, other, seen) = (&now[n], other[n], &mut seen[n]);
            let others = (2..).map(|n| format!("{name} {n}"));
            let mut all = [name.clone(), format!("{name} ({other})")].into_iter().chain(others);
            let free = all.find(|n| !seen.contains(n)).unwrap_or_else(|| name.clone());
            seen.insert(free.clone());
            free
        });
        *en = Some(name_en).filter(|en| *en != name);
        *es = name;
    }
}

/// The names of the game's things, as Forge says them in each language.
pub(crate) struct Taken<'a>([HashSet<&'a str>; 2]);

impl<'a> FromIterator<&'a Choice> for Taken<'a> {
    fn from_iter<T: IntoIterator<Item = &'a Choice>>(list: T) -> Self {
        list.into_iter().map(|c| [c.name.as_str(), c.in_english()]).collect()
    }
}

impl<'a> FromIterator<[&'a str; 2]> for Taken<'a> {
    fn from_iter<T: IntoIterator<Item = [&'a str; 2]>>(list: T) -> Self {
        let (es, en) = list.into_iter().map(|[es, en]| (es, en)).unzip();
        Taken([es, en])
    }
}

/// The person's own, that go before the game's in every list: one that is called as one of the game says whose it is,
/// in the language where both read the same.
pub(crate) fn tell_own<'a>(own: impl Iterator<Item = Both<'a>>, taken: &Taken) {
    let own = own.map(|(es, en)| {
        let Taken([in_es, in_en]) = taken;
        let twice = [in_es.contains(es.as_str()), in_en.contains(en.as_deref().unwrap_or(es))];
        if twice != [false; 2] {
            let mine = en.take().unwrap_or_else(|| es.clone());
            *en = Some(if twice[1] { format!("{mine} (yours)") } else { mine });
            if twice[0] {
                es.push_str(" (tuyo)");
            }
        }
        (es, en)
    });
    tell_apart(own, ["tuyo", "yours"]);
}

/// A letter without what it has on top, in lower case.
fn plain(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    }
}

/// `Pájaro Azul` → `PAJARO_AZUL`: letters the engine takes in a name, and one nobody has. `nameless` is what somebody
/// is called whose name has none of them.
pub(crate) fn id_of(name: &str, nameless: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut id = String::new();
    for c in name.trim().chars() {
        let plain = plain(c);
        if plain.is_ascii_alphanumeric() {
            id.push(plain.to_ascii_uppercase());
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    let id = match id.trim_end_matches('_') {
        "" => nameless,
        id => id,
    };
    let more = (2..).map(|n| format!("{id}_{n}"));
    std::iter::once(id.to_string()).chain(more).find(|id| !taken(id)).unwrap_or_default()
}

/// `Mr. Mime` → `MR_MIME`, as its constant has it.
pub(crate) fn as_constant(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '♀' => out.push_str("_F"),
            '♂' => out.push_str("_M"),
            '.' | '\'' | '’' => {}
            c if plain(c).is_ascii_alphanumeric() => out.push(plain(c).to_ascii_uppercase()),
            _ => out.push('_'),
        }
    }
    out.split('_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_")
}

/// Which form of `name` a Pokémon is: `SPECIES_RATICATE_ALOLA_TOTEM` of Raticate → `Alola, dominante`.
fn form(forms: &Table, id: &str, name: &str) -> Option<String> {
    let key = id.strip_prefix("SPECIES_").unwrap_or(id);
    // Said of one Pokémon only: the Ice of Calyrex is not that of Arceus.
    if let Some(own) = forms.get(key) {
        return Some(own.clone());
    }
    let mut rest: Vec<&str> = key.strip_prefix(&as_constant(name))?.strip_prefix('_')?.split('_').collect();
    let mut said = Vec::new();
    while !rest.is_empty() {
        let (n, word) = begins(forms, &rest).unwrap_or_else(|| (1, pretty(rest[0], "").to_lowercase()));
        said.push(word);
        rest.drain(..n);
    }
    Some(said.join(", "))
}

/// What the first of these words are called together, and how many of them it takes: the longest that has a name,
/// `RUBY_CREAM` before `RUBY`.
fn begins(table: &Table, words: &[&str]) -> Option<(usize, String)> {
    (1..=words.len()).rev().find_map(|n| Some((n, table.get(&words[..n].join("_"))?.clone())))
}

/// Which of its battles somebody is there for, by their constant without `TRAINER_`: `GRUNT_AQUA_HIDEOUT_3` →
/// `Guarida Aqua 3`. None if there is anything in it that has no name.
pub(crate) fn battle(all: &Names, key: &str) -> Option<String> {
    let table = &all.battles;
    let words: Vec<&str> = key.split('_').collect();
    // First comes who they are, that is already said.
    let start = (1..words.len()).find(|&i| begins(table, &words[i..]).is_some())?;
    let mut rest = &words[start..];
    let mut said = String::new();
    while !rest.is_empty() {
        if let Some((n, word)) = begins(table, rest) {
            said.push_str(if said.is_empty() { "" } else { ", " });
            said.push_str(&word);
            rest = &rest[n..];
        } else if rest.len() == 1 && rest[0].bytes().all(|b| b.is_ascii_digit()) {
            said.push(' ');
            said.push_str(rest[0]);
            rest = &[];
        } else {
            return None;
        }
    }
    Some(said)
}

/// The Pokémon that share a name are told apart by their form: `Raichu` and `Raichu (Alola)`.
pub(crate) fn tell_forms(species: &mut [Choice]) {
    let mut times: HashMap<String, usize> = HashMap::new();
    for c in species.iter() {
        *times.entry(c.name.clone()).or_default() += 1;
    }
    for c in species.iter_mut().filter(|c| times[&c.name] > 1) {
        let named = |all: &Names, name: &str| match form(&all.forms, &c.id, name) {
            Some(form) => format!("{name} ({form})"),
            None => name.to_string(),
        };
        let (name, name_en) = (named(names(), &c.name), named(in_english(), c.in_english()));
        c.name_en = Some(name_en).filter(|en| *en != name);
        c.name = name;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str, name: &str) -> Choice {
        Choice { id: id.into(), name: name.into(), ..Default::default() }
    }

    #[test]
    fn things_without_a_name_get_one() {
        let man = told(|n| &n.people, "OBJ_EVENT_GFX_OLD_MAN", "OBJ_EVENT_GFX_");
        assert_eq!(
            (man.name.as_str(), man.in_english(), man.english.as_deref()),
            ("Anciano", "Old man", Some("Old man"))
        );
        // the other game's reads the same, and one of the project's own goes by its words
        assert_eq!(told(|n| &n.people, "OBJ_EVENT_GFX_NURSE_FRLG", "OBJ_EVENT_GFX_").name, "Enfermera");
        let own = told(|n| &n.people, "OBJ_EVENT_GFX_MY_HERO", "OBJ_EVENT_GFX_");
        assert_eq!((own.name.as_str(), own.english), ("My hero", None));
        let all = [
            ("Enfermera", "Nurse"),
            ("Enfermera", "Nurse"),
            ("Enfermera", "Nurse"),
            ("Rey", "King"),
            ("Monarca", "King"),
        ];
        let mut list = all.map(|(es, en)| (es.to_string(), Some(en.to_string())));
        let mut apart = |other| {
            tell_apart(list.iter_mut().map(|(es, en)| (es, en)), other);
            list.clone().map(|(es, en)| format!("{es} | {}", en.unwrap_or_default()))
        };
        let read = ["Enfermera | Nurse", "Enfermera (Kanto) | Nurse (Kanto)", "Enfermera 2 | Nurse 2", "Rey | King"];
        let told = apart(["Kanto"; 2]);
        assert_eq!(told.each_ref().map(String::as_str), [read[0], read[1], read[2], read[3], "Monarca | King (Kanto)"]);
        // Forge in English says it in English of the person's own too.
        let mut own = ["Rey", "King", "Mew", "Zoe", "Zoe"].map(|name| (name.to_string(), None));
        let taken = [["Rey", "King"], ["Mew", "Mew"]].into_iter().collect();
        tell_own(own.iter_mut().map(|(es, en)| (es, en)), &taken);
        let told = own.map(|(es, en)| (es, en.unwrap_or_default()));
        let read = [
            ("Rey (tuyo)", "Rey"),
            ("King", "King (yours)"),
            ("Mew (tuyo)", "Mew (yours)"),
            ("Zoe", ""),
            ("Zoe (tuyo)", "Zoe (yours)"),
        ];
        assert_eq!(told, read.map(|(es, en)| (es.to_string(), en.to_string())));
    }

    #[test]
    fn battles_say_where_they_are() {
        assert_eq!(battle(names(), "GRUNT_AQUA_HIDEOUT_3").as_deref(), Some("Guarida Aqua 3"));
        assert_eq!(battle(names(), "MAY_ROUTE_103_MUDKIP").as_deref(), Some("Ruta 103, si eliges a Mudkip"));
        assert_eq!(
            battle(names(), "RIVAL_ROUTE22_LATE_SQUIRTLE").as_deref(),
            Some("Ruta 22, segunda vez, con Squirtle")
        );
        assert_eq!(battle(in_english(), "GRUNT_AQUA_HIDEOUT_3").as_deref(), Some("Aqua Hideout 3"));
        // of the project: half in Spanish would say less than its own words
        assert_eq!(battle(names(), "GRUNT_AQUA_HIDEOUT_ROOF"), None);
        assert_eq!(battle(names(), "GRUNT_CAVE_1"), None);
        assert_eq!(battle(names(), "MUSEUM"), None);
    }

    #[test]
    fn forms_are_told_apart() {
        let mut list = vec![
            choice("SPECIES_RATICATE", "Raticate"),
            choice("SPECIES_RATICATE_ALOLA_TOTEM", "Raticate"),
            choice("SPECIES_MR_MIME", "Mr. Mime"),
            choice("SPECIES_MR_MIME_GALAR", "Mr. Mime"),
            choice("SPECIES_ALCREMIE_BERRY_RUBY_CREAM", "Alcremie"),
            choice("SPECIES_ALCREMIE_BERRY_SALTED_CREAM", "Alcremie"),
            choice("SPECIES_CALYREX_ICE", "Calyrex"),
            choice("SPECIES_CALYREX", "Calyrex"),
            choice("SPECIES_NIDORAN_F", "Nidoran♀"),
            // one the project has made, and one that is alone with its name
            choice("SPECIES_CALYREX_NEON", "Calyrex"),
            choice("SPECIES_TREECKO_MEGA", "Treecko"),
        ];
        tell_forms(&mut list);
        let read: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            read,
            [
                "Raticate",
                "Raticate (Alola, dominante)",
                "Mr. Mime",
                "Mr. Mime (Galar)",
                "Alcremie (fruto, crema rosa)",
                "Alcremie (fruto, crema salada)",
                "Calyrex (jinete glacial)",
                "Calyrex",
                "Nidoran♀",
                "Calyrex (neon)",
                "Treecko",
            ]
        );
        assert_eq!(
            [1, 6, 9].map(|n| list[n].in_english()),
            ["Raticate (Alola, totem)", "Calyrex (ice rider)", "Calyrex (neon)"]
        );
    }

    #[test]
    fn names_the_person_has_changed_are_kept() {
        let hiker = named(choice("TRAINER_CLASS_HIKER", "HIKER"), Base::Ingles);
        assert_eq!((hiker.name.as_str(), hiker.english.as_deref()), ("Montañero", Some("HIKER")));
        assert_eq!((hiker.in_english(), hiker.english_en.as_deref()), ("Hiker", None));
        let own = |base| named(choice("TRAINER_CLASS_HIKER", "Senderista"), base);
        assert_eq!(
            [own(Base::Ingles), own(Base::Castellano)].map(|c| (c.name, c.name_en)),
            [("Senderista".into(), None), ("Senderista".into(), None)]
        );
        assert_eq!(named(choice("SPECIES_GREAT_TUSK", "Great Tusk"), Base::Ingles).name, "Colmilargo");
        // A game in Spanish: Forge in English says what the game calls it.
        let mut hiker = named(choice("TRAINER_CLASS_HIKER", "Montañero"), Base::Castellano);
        assert_eq!(
            (hiker.name.as_str(), hiker.in_english(), hiker.english_en.as_deref()),
            ("Montañero", "Hiker", Some("Montañero"))
        );
        // With another name of the person's, both go on being there to look for it by.
        hiker.renamed("Senderista".into());
        assert_eq!(
            (hiker.in_english(), hiker.english.as_deref(), hiker.english_en.as_deref()),
            ("Senderista", Some("Montañero"), Some("Hiker"))
        );
    }

    #[test]
    fn several_in_english_end_as_they_should() {
        let all = [("Box", "Boxes"), ("Sun Berry", "Sun Berries"), ("Old Key", "Old Keys"), ("Lunch", "Lunches")];
        for (one, many) in
            all.into_iter().chain([("Jar of Honey", "Jars of Honey"), ("Potion 2", "Potion 2"), ("", "")])
        {
            assert_eq!(several_in_english(one), many);
        }
    }

    #[test]
    fn what_is_shouted_is_read_in_a_normal_voice() {
        let all = [("BUG CATCHER", "Bug Catcher"), ("S.S. ANNE", "S.S. Anne"), ("DIGLETT'S CAVE", "Diglett's Cave")];
        let more = [("PKMN RANGER", "PKMN Ranger"), ("TOWER OF RUIN", "Tower of Ruin"), ("Great Tusk", "Great Tusk")];
        for (name, read) in all.into_iter().chain(more) {
            assert_eq!(titled(name), read);
        }
    }
}
