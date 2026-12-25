//! What the first chapters of the story leave behind once they are played: the marks and counters the scenes put, what
//! was given, who was beaten. It is worked out by playing the scenes of their places here, without the game: the
//! player says yes to everything, picks the first answer, wins every fight, and talks to everybody again until nobody
//! has anything new to say.

use crate::hooks::MAX_MONEY;
use crate::scene::{self, Auto, Cmp, Cond, Does, Give, Happens, Holds, MapScenes, Npc, Prize, Step, Thing, VarOp};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// How many times everybody is talked to again, at most: a story that goes on giving after so many goes in circles.
const ROUNDS: usize = 40;

/// A Pokémon a scene gives.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Gift {
    pub species: String,
    pub level: u32,
}

/// How the game is after some chapters.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Played {
    /// The author's marks and counters the scenes have touched.
    pub flags: BTreeMap<String, bool>,
    pub vars: BTreeMap<String, u16>,
    pub items: BTreeMap<String, u32>,
    pub mons: Vec<Gift>,
    pub badges: BTreeSet<u8>,
    /// Money won, or spent if it is less than nothing.
    pub money: i64,
    /// Trainers who have lost, by the engine's name.
    pub beaten: BTreeSet<String>,
    /// Forge's own marks: scenes that happened once, presents already given, people who left.
    pub marks: BTreeMap<String, bool>,
}

impl Played {
    /// The money the player has if they started with `start`.
    pub(super) fn purse(&self, start: u32) -> u32 {
        (i64::from(start) + self.money).clamp(0, i64::from(MAX_MONEY)) as u32
    }

    fn on(&self, mark: &str) -> bool {
        self.marks.get(mark) == Some(&true)
    }

    fn give(&mut self, item: &str, amount: u32) {
        let had = self.items.entry(item.to_string()).or_default();
        *had = (*had + amount).min(super::AMOUNT_MAX);
    }

    fn take(&mut self, item: &str, amount: u32) {
        if let Some(had) = self.items.get_mut(item) {
            *had = had.saturating_sub(amount);
        }
        self.items.retain(|_, had| *had > 0);
    }

    /// Whether something the player can check is so. The scenes ask the game the same way.
    fn holds(&self, cond: &Cond) -> bool {
        match cond {
            Cond::Flag { flag, set } => self.flags.get(flag.trim()).copied().unwrap_or(false) == *set,
            Cond::Var { var, cmp, value } => {
                let now = self.vars.get(var.trim()).copied().unwrap_or(0);
                match cmp {
                    Cmp::Eq => now == *value,
                    Cmp::Ne => now != *value,
                    Cmp::Lt => now < *value,
                    Cmp::Gt => now > *value,
                    Cmp::Le => now <= *value,
                    Cmp::Ge => now >= *value,
                }
            }
            Cond::Defeated { trainer } => self.beaten.contains(trainer),
            Cond::Badge { badge } => self.badges.iter().any(|b| u32::from(*b) == *badge),
            Cond::Badges { count } => self.badges.len() >= *count as usize,
            Cond::HasItem { item, amount } => self.items.get(item).is_some_and(|had| had >= amount),
            // What is missing is won fighting.
            Cond::Money { .. } => true,
        }
    }
}

/// One scene being played: how the game is and the turns it has taken.
struct Scene<'a> {
    map: &'a str,
    now: Played,
    way: String,
}

impl Scene<'_> {
    /// Plays the steps in order; `false` when one of them ends the scene. No arm for «any other»: a new kind of step
    /// has to say here what it leaves behind.
    fn steps(&mut self, steps: &[Step]) -> bool {
        steps.iter().all(|step| self.step(step))
    }

    fn step(&mut self, step: &Step) -> bool {
        match step {
            Step::Ask { yes, .. } => return self.steps(yes),
            Step::Choose { options, .. } => return options.first().is_none_or(|o| self.steps(&o.steps)),
            Step::If { cond, then, otherwise } => {
                let so = self.now.holds(cond);
                self.way.push(if so { '+' } else { '-' });
                return self.steps(if so { then } else { otherwise });
            }
            Step::Show { npc } => self.mark(scene::hide_flag_name(self.map, npc), false),
            Step::Hide { npc } => self.mark(scene::hide_flag_name(self.map, npc), true),
            Step::GiveItem { item, amount } => self.now.give(item, *amount),
            Step::GivePokemon { species, level } => {
                self.now.mons.push(Gift { species: species.clone(), level: *level });
            }
            Step::TrainerBattle { trainer, .. } => {
                self.now.beaten.insert(trainer.clone());
            }
            Step::SetFlag { flag, value } => {
                self.now.flags.insert(flag.trim().to_string(), *value);
            }
            Step::SetVar { var, op, value } => {
                let now = self.now.vars.entry(var.trim().to_string()).or_default();
                *now = if *op == VarOp::Set { *value } else { now.wrapping_add(*value) };
            }
            Step::GiveBadge { badge, .. } => self.badge(*badge),
            Step::TakeItem { item, amount } => self.now.take(item, *amount),
            Step::Money { op, amount } => {
                self.now.money += if *op == Give::Give { i64::from(*amount) } else { -i64::from(*amount) };
            }
            // The engine starts afresh in the other map: nothing after it happens.
            Step::Warp { .. } | Step::End => return false,
            Step::Say { .. }
            | Step::Move { .. }
            | Step::Emote { .. }
            | Step::Wait { .. }
            | Step::Fade { .. }
            | Step::Shake { .. }
            | Step::Music { .. }
            | Step::Sound { .. }
            // One that ends the game leaves the story where it is.
            | Step::Movie { .. }
            | Step::Heal
            | Step::WildBattle { .. }
            | Step::ChooseLook { .. }
            | Step::NameHero
            | Step::Shop { .. }
            | Step::SetHome => {}
        }
        true
    }

    fn mark(&mut self, name: String, on: bool) {
        self.now.marks.insert(name, on);
    }

    fn badge(&mut self, badge: u32) {
        self.now.badges.extend(u8::try_from(badge));
    }

    /// What somebody hands over on losing.
    fn prize(&mut self, prize: &Prize, given: String) {
        prize.badge.into_iter().for_each(|badge| self.badge(badge));
        if let Some(item) = prize.item.as_ref().filter(|_| !self.now.on(&given)) {
            self.now.give(item, prize.amount);
            self.mark(given, true);
        }
    }

    /// What is looked at or picked up. What is hidden stays where it is: not everybody finds it.
    fn thing(&mut self, thing: &Thing) {
        match &thing.does {
            None => {
                self.steps(&thing.scene);
            }
            Some(Holds::Item { item, amount, hidden: false, .. }) => {
                self.now.give(item, *amount);
                self.mark(scene::taken_flag_name(self.map, &thing.id), true);
            }
            Some(Holds::Item { .. } | Holds::Sign { .. } | Holds::Pc) => {}
        }
    }

    fn person(&mut self, npc: &Npc) {
        let given = scene::given_flag_name(self.map, &npc.id);
        match &npc.does {
            None => {
                self.steps(&npc.scene);
            }
            Some(Does::Say { .. } | Does::Heal { .. } | Does::Shop { .. }) => {}
            Some(Does::Item { .. } | Does::Pokemon { .. }) if self.now.on(&given) => {}
            Some(Does::Item { item, amount, .. }) => {
                self.now.give(item, *amount);
                self.mark(given, true);
            }
            Some(Does::Pokemon { species, level, .. }) => {
                self.now.mons.push(Gift { species: species.clone(), level: *level });
                self.mark(given, true);
            }
            Some(Does::Battle { prize, .. }) => {
                self.now.beaten.insert(crate::trainers::constant(self.map, &npc.id));
                prize.iter().for_each(|prize| self.prize(prize, given.clone()));
            }
            Some(Does::Guard { needs, take, .. }) => {
                let so = self.now.holds(needs);
                self.way.push(if so { '+' } else { '-' });
                if so {
                    match needs {
                        Cond::HasItem { item, amount } if *take => self.now.take(item, *amount),
                        Cond::Money { amount } if *take => self.now.money -= i64::from(*amount),
                        _ => {}
                    }
                    self.mark(scene::hide_flag_name(self.map, &npc.id), true);
                }
            }
        }
    }

    fn auto(&mut self, auto: &Auto) {
        if auto.happens_once() {
            self.mark(scene::seen_flag_name(self.map, &auto.id), true);
        }
        match &auto.does {
            None => {
                self.steps(&auto.scene);
            }
            Some(Happens::Tell { .. } | Happens::Hero { .. } | Happens::Stop { .. }) => {}
        }
    }
}

/// How the game is after each chapter, with the ones before it played too. `chapters` are the places of each one.
pub(super) fn each(all: &BTreeMap<String, MapScenes>, chapters: &[&[String]]) -> Vec<Played> {
    let mut now = Played::default();
    // The ways each scene has already gone: one that would go again the way it did has nothing new to give.
    let mut gone: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for n in 1..=chapters.len() {
        // The places of the chapter first; then the ones of before, where something may be waiting for it.
        let places: Vec<&String> = chapters[..n].iter().rev().copied().flatten().collect();
        for _ in 0..ROUNDS {
            if !places.iter().fold(false, |new, map| visit(all, map, &mut now, &mut gone) || new) {
                break;
            }
        }
        out.push(now.clone());
    }
    out
}

/// Everything that can happen in a place: what starts by itself and then everybody. `true` if anything did.
fn visit(all: &BTreeMap<String, MapScenes>, map: &str, now: &mut Played, gone: &mut HashSet<(String, String)>) -> bool {
    let Some(scenes) = all.get(map) else { return false };
    let mut new = false;
    let mut play = |now: &mut Played, label: String, run: &dyn Fn(&mut Scene)| {
        let mut scene = Scene { map, now: now.clone(), way: String::new() };
        run(&mut scene);
        if gone.insert((label, scene.way)) {
            *now = scene.now;
            new = true;
        }
    };
    for auto in &scenes.autos {
        if !now.on(&scene::seen_flag_name(map, &auto.id)) {
            play(now, scene::auto_label(map, &auto.id), &|s| s.auto(auto));
        }
    }
    for npc in &scenes.npcs {
        // Somebody who is not there cannot be talked to.
        if !now.on(&scene::hide_flag_name(map, &npc.id)) {
            play(now, scene::script_label(map, &npc.id), &|s| s.person(npc));
        }
    }
    for thing in &scenes.things {
        if !now.on(&scene::taken_flag_name(map, &thing.id)) {
            play(now, scene::thing_label(map, &thing.id), &|s| s.thing(thing));
        }
    }
    new
}

/// The scenes of a map made block by block.
pub(super) fn blocks(scenes: &MapScenes) -> impl Iterator<Item = &[Step]> {
    scenes.scenes().map(Vec::as_slice)
}

pub(super) fn each_step(steps: &[Step], f: &mut impl FnMut(&Step)) {
    for step in steps {
        f(step);
        match step {
            Step::Ask { yes, no, .. } => [yes, no].into_iter().for_each(|s| each_step(s, f)),
            Step::Choose { options, .. } => options.iter().for_each(|o| each_step(&o.steps, f)),
            Step::If { then, otherwise, .. } => [then, otherwise].into_iter().for_each(|s| each_step(s, f)),
            _ => {}
        }
    }
}
