//! The game's own scripts, as far as Forge has to understand them: where each label is, what somebody says when
//! their script runs and who else says the same.
//!
//! A script is followed the way the engine runs it: jumps, calls and answers. Any command of the engine's may carry a
//! text, so what is looked at is not a list of commands but what the names in them are: the name of a text is
//! something that is said, the name of a script somewhere to go on.

use crate::error::Result;
use crate::fsx as fs;
use crate::gamedata::read_text;
use crate::host::Host;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Where the scripts that are not of one map are.
const COMMON: &str = "data/event_scripts.s";
const FOLDERS: [&str; 2] = ["data/scripts", "data/text"];
const MAPS: &str = "data/maps";
/// How far a script is followed, in lines: the ones of the machines that link consoles go on for ever.
const FAR: usize = 4000;

/// One file, line by line.
pub(super) struct Source {
    pub rel: String,
    /// The map it is of, if it is of one.
    pub map: Option<String>,
    pub text: String,
    /// Where each line begins, and where the last one ends.
    lines: Vec<usize>,
}

impl Source {
    fn new(rel: String, text: String) -> Source {
        let map = rel.strip_prefix("data/maps/").and_then(|r| r.split('/').next()).map(str::to_string);
        let mut lines = vec![0];
        lines.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        lines.push(text.len());
        Source { rel, map, text, lines }
    }

    /// The line `n`, without its end.
    pub fn line(&self, n: usize) -> Option<&str> {
        let (from, to) = (*self.lines.get(n)?, *self.lines.get(n + 1)?);
        Some(self.text[from..to].trim_end_matches(['\n', '\r']))
    }

    fn len(&self) -> usize {
        self.lines.len() - 1
    }

    /// The text under the label of the line `n`: where its lines are and what they say (see [`words::string_at`]).
    pub fn string(&self, n: usize) -> Option<(std::ops::Range<usize>, String)> {
        super::words::string_at(&self.text, *self.lines.get(n + 1)?)
    }
}

/// The name a line gives to what comes after it.
pub(super) fn label_of(line: &str) -> Option<&str> {
    let end = line.find(':')?;
    let name = &line[..end];
    let ok = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    ok.then_some(name)
}

/// What a line says without its note, if it is a line of a script: a command and what goes with it.
pub(super) fn command(line: &str) -> Option<(&str, Vec<&str>)> {
    let line = line.split('@').next().unwrap_or_default().trim();
    if line.is_empty() || line.starts_with(['.', '#', '/']) || label_of(line).is_some() {
        return None;
    }
    let (name, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let args = rest.trim();
    Some((name, if args.is_empty() { Vec::new() } else { args.split(',').map(str::trim).collect() }))
}

/// Every label of the project's scripts and texts.
pub(super) struct Scripts {
    pub files: Vec<Source>,
    labels: HashMap<String, (usize, usize)>,
    texts: HashSet<String>,
    maps: HashSet<String>,
}

/// When something is said.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    /// Before a battle starts.
    Challenge,
    /// On losing the battle.
    Lose,
    /// On winning it.
    Win,
    /// The battle is for two Pokémon and the player has only one.
    Alone,
    /// Right after the battle.
    Beaten,
    /// Spoken to again, once beaten.
    After,
    /// The same, when they want to battle again.
    Rematch,
    /// The player answers yes, or no.
    Yes,
    No,
    /// After choosing something from a list.
    Choice,
    /// The player is a boy, or a girl.
    Boy,
    Girl,
    /// There is no room for what is given.
    NoRoom,
    /// The player has a thing, or does not. `item`: its constant.
    Has {
        item: String,
    },
    Lacks {
        item: String,
    },
    /// They already gave what they had to give.
    Given,
    /// The player has a medal. `n`: which one, from 1.
    Badge {
        n: u32,
    },
    /// The player has beaten the league.
    Champion,
    /// Going by which Pokémon the player started with.
    Starter,
    /// Going by what has happened in the story.
    Story,
    /// By chance.
    Chance,
}

/// Something that is said, and when. `when`: from the outside in; empty, always.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Said {
    pub label: String,
    pub when: Vec<When>,
}

/// What running a script does.
#[derive(Debug, Default)]
pub(super) struct Told {
    pub said: Vec<Said>,
    /// The trainers there is a battle with, and when.
    pub fights: Vec<Said>,
    /// Something moves or comes and goes that is not the player.
    pub acts: bool,
    /// Whom: the names the scripts have for them.
    pub moved: Vec<String>,
    /// The things that are given or found.
    pub gives: Vec<String>,
}

/// What the last question a script asked was about: what is done with the answer says when.
#[derive(Clone, PartialEq)]
enum Asked {
    Nothing,
    YesNo,
    List,
    Look,
    Room,
    Item(String),
    Chance,
    /// Whether somebody already beaten wants to battle again.
    Again,
}

/// What the names a battle is written with are, one for each: a trainer, what they say, what is done after.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Skip,
    Trainer,
    Intro,
    Lose,
    Win,
    Alone,
    Then,
}

/// The parts of each way of writing a battle.
fn battle(name: &str) -> Option<&'static [Part]> {
    use Part::*;
    Some(match name {
        "trainerbattle_single" => &[Trainer, Intro, Lose, Then],
        "trainerbattle_double" => &[Trainer, Intro, Lose, Alone, Then],
        "trainerbattle_rematch" => &[Trainer, Intro, Lose],
        "trainerbattle_rematch_double" => &[Trainer, Intro, Lose, Alone],
        "trainerbattle_no_intro" => &[Trainer, Lose],
        "trainerbattle_two_trainers" => &[Trainer, Lose, Trainer, Lose],
        "trainerbattle_earlyrival" => &[Trainer, Skip, Lose, Win],
        "trainerbattle_lavaridge" => &[Skip, Trainer, Intro, Lose, Then],
        "trainerbattle" => &[Skip, Trainer, Intro, Lose, Then, Skip, Trainer, Intro, Lose, Then, Win, Alone],
        "setmultitrainerbattle" | "multi_2_vs_2" | "multi_fixed_2_vs_2" | "multi_2_vs_1" | "multi_fixed_2_vs_1" => {
            &[Trainer, Lose, Trainer, Lose]
        }
        _ => return None,
    })
}

/// Somewhere a script goes on, for later.
struct Later {
    label: String,
    when: Vec<When>,
    asked: Asked,
}

struct Walk<'a> {
    s: &'a Scripts,
    seen: HashSet<(usize, usize)>,
    later: std::collections::VecDeque<Later>,
    told: Told,
    left: usize,
}

/// `when` with one more circumstance, the nearest at the end. What is said twice is said once.
fn and(when: &[When], more: Option<When>) -> Vec<When> {
    let mut out = when.to_vec();
    if let Some(more) = more {
        // «Going by the story» says less than anything else that is known.
        if more == When::Story && !when.is_empty() {
            return out;
        }
        // An answer takes the place of the one before it, and a rematch comes always after being beaten.
        let kind = std::mem::discriminant(&more);
        out.retain(|w| {
            *w != When::Story
                && std::mem::discriminant(w) != kind
                && !matches!((&more, w), (When::Yes, When::No) | (When::No, When::Yes))
                && !matches!((&more, w), (When::Rematch, When::After))
        });
        out.push(more);
    }
    out
}

impl Walk<'_> {
    fn say(&mut self, label: &str, when: Vec<When>) {
        if !self.told.said.iter().any(|s| s.label == label) {
            self.told.said.push(Said { label: label.to_string(), when });
        }
    }

    fn put_off(&mut self, label: &str, when: Vec<When>, asked: Asked) {
        self.later.push_back(Later { label: label.to_string(), when, asked });
    }

    /// Follows a script to its end. What is behind a condition is left for later, so that what is always said comes
    /// first.
    fn run(&mut self, label: &str, mut when: Vec<When>, asked: &mut Asked) {
        let s = self.s;
        let Some(&(mut file, mut line)) = s.labels.get(label) else { return };
        let mut switch = None::<String>;
        loop {
            line += 1;
            let Some(text) = s.files[file].line(line) else { return };
            let trimmed = text.trim_start();
            if trimmed.starts_with('.') {
                // Data: a list, a text. `.set` and the like are for the compiler.
                if [".2byte", ".byte", ".4byte", ".string"].iter().any(|d| trimmed.starts_with(d)) {
                    return;
                }
                continue;
            }
            let Some((name, args)) = command(text) else { continue };
            if !self.seen.insert((file, line)) || self.left == 0 {
                return;
            }
            self.left -= 1;
            let last = args.last().copied().unwrap_or_default();
            if let Some(parts) = battle(name) {
                self.fight(name, parts, &args, &mut when, asked);
                continue;
            }
            match name {
                "end"
                | "return"
                | "step_end"
                | "killscript"
                | "returnram"
                | "gotopostbattlescript"
                | "gotobeatenscript" => return,
                "goto" => {
                    let Some(&next) = s.labels.get(last) else { return };
                    (file, line) = next;
                }
                "call" => self.run(last, when.clone(), asked),
                "switch" => switch = args.first().map(|v| v.to_string()),
                "case" => {
                    let on = self.by_case(switch.as_deref(), args.first().copied().unwrap_or_default(), asked);
                    self.put_off(last, and(&when, on), Asked::Nothing);
                }
                _ if name.starts_with("goto_if") || name.starts_with("vgoto_if") || name.starts_with("call_if") => {
                    let (there, here) = self.by_condition(name, &args, asked);
                    let then = and(&when, there);
                    if name.starts_with("call_if") {
                        self.run(last, then, &mut asked.clone());
                    } else {
                        self.put_off(last, then, asked.clone());
                        when = and(&when, here);
                    }
                }
                "msgbox" => {
                    self.anything(&args[..1.min(args.len())], &when);
                    if last == "MSGBOX_YESNO" {
                        *asked = Asked::YesNo;
                    }
                }
                "yesnobox" => *asked = Asked::YesNo,
                "checkplayergender" => *asked = Asked::Look,
                "random" => *asked = Asked::Chance,
                "checkitem" => *asked = Asked::Item(args.first().map(|a| a.to_string()).unwrap_or_default()),
                "specialvar" | "special" | "getpartysize" | "checkmoney" | "checkcoins" | "checkfieldmove" => {
                    if args.first().is_none_or(|v| name != "specialvar" || *v == "VAR_RESULT") {
                        *asked = if last.contains("Rematch") { Asked::Again } else { Asked::Nothing };
                    }
                }
                _ if name.starts_with("multichoice") || name.starts_with("dynmulti") => {
                    self.anything(&args, &when);
                    *asked = Asked::List;
                }
                "applymovement" | "addobject" | "removeobject" => {
                    let who = args.first().copied().unwrap_or_default();
                    if who != "LOCALID_PLAYER" && !who.starts_with("OBJ_EVENT_ID") {
                        self.told.acts = true;
                        self.told.moved.push(who.to_string());
                    }
                }
                // What a shop sells is a list, not somewhere to go on.
                "pokemart" | "pokemartdecoration" | "pokemartdecoration2" => {}
                _ => {
                    let gift = ["giveitem", "giveitem_msg", "finditem", "additem", "givedecoration", "givemon"];
                    if gift.contains(&name) || name.starts_with("check") && name.ends_with("space") {
                        *asked = Asked::Room;
                        let thing = args.iter().find(|a| a.starts_with("ITEM_"));
                        if let Some(thing) = thing.filter(|_| name != "checkitemspace") {
                            self.told.gives.push(thing.to_string());
                        }
                    }
                    self.anything(&args, &when);
                }
            }
        }
    }

    /// The names in a command Forge has nothing special to do with.
    fn anything(&mut self, args: &[&str], when: &[When]) {
        for arg in args {
            if self.s.is_text(arg) {
                self.say(arg, when.to_vec());
            } else if self.s.labels.contains_key(*arg) {
                self.put_off(arg, when.to_vec(), Asked::Nothing);
            }
        }
    }

    fn fight(&mut self, name: &str, parts: &[Part], args: &[&str], when: &mut Vec<When>, asked: &mut Asked) {
        let again = name.contains("rematch");
        let base = if again { and(when, Some(When::Rematch)) } else { when.clone() };
        // With nobody to talk to first, what follows is what happens on having beaten them.
        let follows = !name.contains("no_intro") && !name.contains("earlyrival") && !name.contains("two_trainers");
        for (part, arg) in parts.iter().zip(args) {
            let on = match part {
                Part::Skip => continue,
                Part::Trainer => {
                    if arg.starts_with("TRAINER_") && *arg != "TRAINER_NONE" {
                        self.told.fights.push(Said { label: arg.to_string(), when: base.clone() });
                    }
                    continue;
                }
                Part::Intro => When::Challenge,
                Part::Lose => When::Lose,
                Part::Win => When::Win,
                Part::Alone => When::Alone,
                Part::Then => {
                    if self.s.labels.contains_key(*arg) {
                        self.run(arg, and(&base, Some(When::Beaten)), &mut Asked::Nothing);
                    }
                    continue;
                }
            };
            if self.s.is_text(arg) {
                self.say(arg, and(&base, Some(on)));
            }
        }
        *when = and(when, Some(if follows { When::After } else { When::Beaten }));
        *asked = Asked::Nothing;
    }

    fn by_case(&self, of: Option<&str>, value: &str, asked: &Asked) -> Option<When> {
        match of {
            // Which way the player looks says nothing to anybody.
            Some("VAR_FACING") => None,
            Some("VAR_STARTER_MON" | "PLAYER_STARTER_NUM") => Some(When::Starter),
            Some("VAR_RESULT") => match asked {
                Asked::Nothing => Some(When::Story),
                Asked::List => Some(When::Choice),
                _ => self.answer(asked, value, true).0,
            },
            _ => Some(When::Story),
        }
    }

    /// When a jump is taken, and what is known of what comes after it when it is not.
    fn by_condition(&self, name: &str, args: &[&str], asked: &Asked) -> (Option<When>, Option<When>) {
        let what = args.first().copied().unwrap_or_default();
        if name.contains("defeated") {
            return (Some(if name.contains("not") { When::Story } else { When::After }), None);
        }
        if name.ends_with("_set") || name.ends_with("_unset") {
            let set = name.ends_with("_set");
            let on = if let Some(n) = what.strip_prefix("FLAG_BADGE").and_then(|r| r.get(..2)?.parse().ok()) {
                When::Badge { n }
            } else if what == "FLAG_SYS_GAME_CLEAR" {
                When::Champion
            } else if what.starts_with("FLAG_RECEIVED_") || what.starts_with("FLAG_GOT_") {
                When::Given
            } else {
                When::Story
            };
            return if set { (Some(on), None) } else { (None, Some(on).filter(|w| *w != When::Story)) };
        }
        if what != "VAR_RESULT" {
            let starter = what == "VAR_STARTER_MON" || what == "PLAYER_STARTER_NUM";
            let nothing = what == "VAR_FACING";
            return (Some(if starter { When::Starter } else { When::Story }).filter(|_| !nothing), None);
        }
        let value = args.get(1).copied().unwrap_or_default();
        match name.rsplit('_').next() {
            Some("eq") => self.answer(asked, value, true),
            Some("ne") => self.answer(asked, value, false),
            _ if *asked == Asked::Nothing => (Some(When::Story), None),
            _ => (None, None),
        }
    }

    /// What an answer means and what the other one does. `is`: it is that one, or any but that one.
    fn answer(&self, asked: &Asked, value: &str, is: bool) -> (Option<When>, Option<When>) {
        let yes = !matches!(value, "NO" | "FALSE" | "0" | "MALE") == is;
        let either = |a: When, b: When| if yes { (Some(a), Some(b)) } else { (Some(b), Some(a)) };
        match asked {
            Asked::YesNo if value == "MULTI_B_PRESSED" => (Some(When::No), None),
            Asked::YesNo => either(When::Yes, When::No),
            Asked::Look => either(When::Girl, When::Boy),
            Asked::Room if yes => (None, Some(When::NoRoom)),
            Asked::Room => (Some(When::NoRoom), None),
            Asked::Item(item) => either(When::Has { item: item.clone() }, When::Lacks { item: item.clone() }),
            Asked::List => (Some(When::Choice), None),
            Asked::Chance => (Some(When::Chance), None),
            Asked::Again if yes => (Some(When::Rematch), None),
            Asked::Again => (None, Some(When::Rematch)),
            Asked::Nothing => (Some(When::Story), None),
        }
    }
}

impl Scripts {
    pub fn load(host: &Host, root: &str) -> Result<Scripts> {
        let mut rels = vec![COMMON.to_string()];
        for dir in FOLDERS {
            let names = fs::names(host.file(root, dir)).unwrap_or_default();
            rels.extend(names.iter().filter(|n| n.ends_with(".inc")).map(|n| format!("{dir}/{n}")));
        }
        let maps = fs::names(host.file(root, MAPS))?;
        rels.extend(maps.iter().filter(|n| !n.contains('.')).map(|n| format!("{MAPS}/{n}/scripts.inc")));
        // A thousand files: all of them in one go.
        let _kept = fs::warm(host, root, &rels);
        let mut files = Vec::new();
        for rel in rels {
            match fs::read(host.file(root, &rel)) {
                Ok(bytes) => {
                    let text = String::from_utf8(bytes)
                        .map_err(|_| crate::error::ForgeError::new("base_file", rel.clone()))?;
                    files.push(Source::new(rel, text));
                }
                // Some maps have the scripts of another, and none of their own.
                Err(e) if fs::absent(&e) && rel != COMMON => {}
                Err(_) => {
                    read_text(host, root, &rel)?;
                }
            }
        }
        Ok(Scripts::of(files))
    }

    pub fn of(files: Vec<Source>) -> Scripts {
        let (mut labels, mut texts) = (HashMap::new(), HashSet::new());
        for (f, file) in files.iter().enumerate() {
            let mut open: Vec<&str> = Vec::new();
            for n in 0..file.len() {
                let line = file.line(n).unwrap_or_default();
                if let Some(label) = label_of(line) {
                    labels.entry(label.to_string()).or_insert((f, n));
                    open.push(label);
                    continue;
                }
                let t = line.trim_start();
                if t.is_empty() || t.starts_with('@') || t.starts_with(".align") {
                    continue;
                }
                if t.starts_with(".string") {
                    texts.extend(open.iter().map(|l| l.to_string()));
                }
                open.clear();
            }
        }
        let maps = files.iter().filter_map(|f| f.map.clone()).collect();
        Scripts { files, labels, texts, maps }
    }

    pub fn is_text(&self, label: &str) -> bool {
        self.texts.contains(label)
    }

    /// The file a label is in and its line there.
    pub fn place(&self, label: &str) -> Option<(&Source, usize)> {
        let &(f, n) = self.labels.get(label)?;
        Some((&self.files[f], n))
    }

    /// The map a script is of: the one its file is of or, in the ones that are for all, the one its name begins with.
    pub fn map_of(&self, label: &str) -> Option<&str> {
        let (file, _) = self.place(label)?;
        if let Some(map) = &file.map {
            return Some(map);
        }
        let map = &label[..label.find("_EventScript_").or(label.find("_Text_"))?];
        // The maps of FireRed have something after their name that their scripts do not.
        let known = |m: &str| self.maps.get(m).map(String::as_str);
        known(map).or_else(|| known(&format!("{map}_Frlg")))
    }

    /// The names in the file of a map.
    pub fn own_labels(&self, map: &str) -> impl Iterator<Item = &str> {
        let file = self.files.iter().find(|f| f.map.as_deref() == Some(map));
        file.into_iter().flat_map(|f| f.text.lines().filter_map(label_of))
    }

    /// The scenes that start on arriving at a map.
    pub fn arrivals(&self, map: &str) -> Vec<super::people::Arrival> {
        let file = self.files.iter().find(|f| f.map.as_deref() == Some(map));
        file.map(|f| super::people::arrivals(&f.text)).unwrap_or_default()
    }

    /// What running that script says and does.
    pub fn follow(&self, label: &str) -> Told {
        let told = Told::default();
        let mut walk = Walk { s: self, seen: HashSet::new(), later: Default::default(), told, left: FAR };
        walk.run(label, Vec::new(), &mut Asked::Nothing);
        while let Some(next) = walk.later.pop_front() {
            walk.run(&next.label, next.when, &mut next.asked.clone());
        }
        walk.told
    }

    /// Where the scripts name something: for each name, the labels whose lines have it, with the command.
    pub fn named(&self) -> Named<'_> {
        let mut by: HashMap<&str, Vec<Use>> = HashMap::new();
        for (f, file) in self.files.iter().enumerate() {
            let mut inside = "";
            // What follows a label with no jump in the middle is still part of it.
            let mut open = false;
            for n in 0..file.len() {
                let line = file.line(n).unwrap_or_default();
                if let Some(label) = label_of(line) {
                    if open {
                        by.entry(label).or_default().push(Use { file: f, line: n, inside, command: "goto" });
                    }
                    (inside, open) = (label, true);
                    continue;
                }
                let Some((name, args)) = command(line) else {
                    open &= !line.trim_start().starts_with('.');
                    continue;
                };
                open = !matches!(name, "end" | "return" | "goto" | "step_end");
                for arg in args.iter().filter(|a| a.len() > 3 && !a.as_bytes()[0].is_ascii_digit()) {
                    by.entry(arg).or_default().push(Use { file: f, line: n, inside, command: name });
                }
            }
        }
        Named { scripts: self, by }
    }
}

/// A line of a script that names something.
#[derive(Clone, Copy)]
pub(super) struct Use<'a> {
    pub file: usize,
    pub line: usize,
    /// The label that line is under.
    pub inside: &'a str,
    pub command: &'a str,
}

/// Where each thing is named (see [`Scripts::named`]).
pub(super) struct Named<'a> {
    scripts: &'a Scripts,
    by: HashMap<&'a str, Vec<Use<'a>>>,
}

impl<'a> Named<'a> {
    pub fn uses(&self, name: &str) -> &[Use<'a>] {
        self.by.get(name).map_or(&[], Vec::as_slice)
    }

    /// Every label a text can be reached from.
    pub fn reached(&self, text: &str) -> BTreeSet<&'a str> {
        let mut out = BTreeSet::new();
        let mut next: Vec<&str> = self.uses(text).iter().map(|u| u.inside).collect();
        while let Some(label) = next.pop() {
            let Some((label, _)) = self.scripts.labels.get_key_value(label) else { continue };
            if out.insert(label.as_str()) {
                next.extend(self.uses(label).iter().map(|u| u.inside));
            }
        }
        out
    }
}
