//! What is bought, won, asked for and paid in the scenes: shops, badges, objects and money.
//!
//! Badges are the engine's own eight marks and nothing else: with the mark set, the trainer card shows the badge,
//! Pokémon obey, the moves that open the way work and everything that counts badges counts it.

use super::{badge_flag, one, Auto, Cond, Fighter, Gen, Give, Happens, Npc, Step, Trigger};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;

/// Objects one shop can have on its list.
const MAX_GOODS: usize = 40;
const BADGES: std::ops::RangeInclusive<u32> = 1..=8;
/// All the money the game lets the player have.
const MAX_MONEY: u32 = 999_999;
/// Where the badges of the player are counted, for every scene that asks how many there are.
const COUNT_BADGES: &str = "ForgeCuentaMedallas";

/// Something a shop sells. Its price is the game's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Good {
    pub item: String,
    /// Badges the player needs for it to be on the list.
    #[serde(default, skip_serializing_if = "always")]
    pub from: u32,
}

fn always(from: &u32) -> bool {
    *from == 0
}

/// What a trainer hands over the first time they lose: a badge, an object or both.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prize {
    /// From 1 to 8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<u32>,
    /// What is read while the game's tune for a badge plays.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub got: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default = "one")]
    pub amount: u32,
    /// What they say as they hand it over.
    #[serde(default)]
    pub words: String,
}

impl Npc {
    /// What the player wins by beating them, if anything.
    pub fn prize(&self) -> Option<&Prize> {
        match &self.does {
            Some(super::Does::Battle { prize, .. }) => prize.as_ref(),
            _ => None,
        }
    }
}

impl Auto {
    /// It happens once and never again. What stops the player asks every time.
    pub(crate) fn happens_once(&self) -> bool {
        !matches!(self.does, Some(Happens::Stop { .. })) && (self.once || self.when == Trigger::Arrive)
    }
}

/// Leaves in `VAR_RESULT` how many badges the player has.
pub(super) fn count_badges() -> String {
    let mut code = format!("{COUNT_BADGES}:\n\tsetvar VAR_RESULT, 0\n");
    for badge in BADGES {
        let _ = writeln!(code, "\tcall_if_set {}, {COUNT_BADGES}_Una", badge_flag(badge));
    }
    let _ = writeln!(code, "\treturn\n\n{COUNT_BADGES}_Una:\n\taddvar VAR_RESULT, 1\n\treturn\n");
    code
}

impl Gen<'_> {
    /// Jumps to `other` when `cond` is not so, and goes on when it is.
    pub(super) fn unless(&mut self, at: &str, cond: &Cond, other: &str) {
        match cond {
            Cond::Flag { flag, set } => {
                let f = self.flag(at, flag);
                let jump = if *set { "goto_if_unset" } else { "goto_if_set" };
                self.line(format!("{jump} {f}, {other}"));
            }
            Cond::Var { var, cmp, value } => {
                let v = self.var(at, var);
                // Jump when the comparison fails.
                let jump = match cmp {
                    super::Cmp::Eq => "goto_if_ne",
                    super::Cmp::Ne => "goto_if_eq",
                    super::Cmp::Lt => "goto_if_ge",
                    super::Cmp::Gt => "goto_if_le",
                    super::Cmp::Le => "goto_if_gt",
                    super::Cmp::Ge => "goto_if_lt",
                };
                self.line(format!("{jump} {v}, {value}, {other}"));
            }
            Cond::Defeated { trainer } => {
                self.trainer(at, trainer);
                self.line(format!("goto_if_not_defeated {trainer}, {other}"));
            }
            Cond::Badge { badge } => {
                self.badge(at, *badge);
                self.line(format!("goto_if_unset {}, {other}", badge_flag(*badge)));
            }
            Cond::Badges { count } => {
                self.badge(at, *count);
                self.count();
                self.line(format!("goto_if_lt VAR_RESULT, {}, {other}", count.clamp(&1, &8)));
            }
            Cond::HasItem { item, amount } => {
                let amount = self.object(at, item, *amount);
                self.line(format!("checkitem {item}, {amount}"));
                self.line(format!("goto_if_eq VAR_RESULT, FALSE, {other}"));
            }
            Cond::Money { amount } => {
                let amount = self.sum(at, *amount);
                self.line(format!("checkmoney {amount}"));
                self.line(format!("goto_if_eq VAR_RESULT, FALSE, {other}"));
            }
        }
    }

    pub(super) fn badge(&mut self, at: &str, badge: u32) {
        if !BADGES.contains(&badge) {
            self.issue(at, "badge_range", badge.to_string());
        }
    }

    fn count(&mut self) {
        self.counts = true;
        self.line(format!("call {COUNT_BADGES}"));
    }

    /// Checks an object and how many of it, and gives that many as the game can take it.
    fn object(&mut self, at: &str, item: &str, amount: u32) -> u32 {
        self.known(at, |d| &d.items, item, "item_unknown");
        if !(1..=99).contains(&amount) {
            self.issue(at, "amount_range", amount.to_string());
        }
        amount.clamp(1, 99)
    }

    fn sum(&mut self, at: &str, amount: u32) -> u32 {
        if !(1..=MAX_MONEY).contains(&amount) {
            self.issue(at, "money_range", amount.to_string());
        }
        amount.clamp(1, MAX_MONEY)
    }

    /// Opens a shop. The game asks whether there is anything else and leaves its words on screen at the end.
    pub(super) fn shop(&mut self, at: &str, goods: &[Good]) {
        if goods.is_empty() {
            self.issue(at, "shop_empty", "");
        }
        if goods.len() > MAX_GOODS {
            self.issue(at, "shop_many", format!("{}/{MAX_GOODS}", goods.len()));
        }
        let mut seen = HashSet::new();
        for good in goods {
            self.known(at, |d| &d.items, &good.item, "item_unknown");
            if !seen.insert(&good.item) {
                self.issue(at, "shop_twice", good.item.clone());
            }
            if good.from > 0 {
                self.badge(at, good.from);
            }
        }
        // Before the first badge there would be nothing to sell.
        if goods.first().is_some() && goods.iter().all(|g| g.from > 0) {
            self.issue(at, "shop_nothing_first", "");
        }
        let steps: BTreeSet<u32> = goods.iter().map(|g| g.from).filter(|&n| n > 0).collect();
        if steps.is_empty() {
            let list = self.list(goods, 0);
            self.line(format!("pokemart {list}"));
        } else {
            // The game knows one list for each time a shop opens: there is one for each number of badges that
            // brings something new, and the longest the player has earned opens.
            self.count();
            let targets: Vec<(u32, String)> = steps.into_iter().rev().map(|n| (n, self.label("L"))).collect();
            let end = self.label("L");
            for (n, label) in &targets {
                self.line(format!("goto_if_ge VAR_RESULT, {n}, {label}"));
            }
            let list = self.list(goods, 0);
            self.line(format!("pokemart {list}"));
            self.line(format!("goto {end}"));
            for (n, label) in &targets {
                let _ = writeln!(self.code, "{label}:");
                let list = self.list(goods, *n);
                self.line(format!("pokemart {list}"));
                self.line(format!("goto {end}"));
            }
            let _ = writeln!(self.code, "{end}:");
        }
        self.message_open = true;
    }

    /// The list of what is sold with so many badges, the way the game keeps the ones of its shops.
    fn list(&mut self, goods: &[Good], badges: u32) -> String {
        let label = self.label("V");
        let _ = writeln!(self.data, "\t.align 2\n{label}::");
        for good in goods.iter().filter(|g| g.from <= badges) {
            let _ = writeln!(self.data, "\t.2byte {}", good.item);
        }
        let _ = writeln!(self.data, "\t.2byte ITEM_NONE\n");
        label
    }

    /// The player gets a badge, the way the game's leaders give theirs.
    pub(super) fn give_badge(&mut self, at: &str, badge: u32, text: &str) {
        if !text.trim().is_empty() {
            let t = self.text(at, text, None);
            self.line(format!("message {t}"));
            self.line("waitmessage");
            self.message_open = true;
        }
        self.line("playfanfare MUS_OBTAIN_BADGE");
        self.line("waitfanfare");
        self.line(format!("setflag {}", badge_flag(badge)));
    }

    pub(super) fn take_item(&mut self, at: &str, item: &str, amount: u32) {
        let amount = self.object(at, item, amount);
        self.line(format!("removeitem {item}, {amount}"));
    }

    pub(super) fn money(&mut self, at: &str, op: Give, amount: u32) {
        let amount = self.sum(at, amount);
        self.line(format!("{} {amount}", if op == Give::Give { "addmoney" } else { "removemoney" }));
    }

    pub(super) fn set_home(&mut self) {
        self.home = true;
        self.line(format!("callnative {}", super::HOME_NATIVE));
    }

    /// Someone who challenges the player, in the engine's own way for a trainer: it stops the player, shows
    /// `intro`, fights and remembers it. The lines after the order are read when they are already beaten; what
    /// is won is handed over right after the fight.
    pub(super) fn battle(
        &mut self,
        npc: &Npc,
        (fighter, sight): (&Fighter, u32),
        [intro, defeat, after]: [&String; 3],
        prize: Option<&Prize>,
    ) {
        for (code, detail) in crate::trainers::problems(fighter, self.cx.font, &self.cx.data.species, self.cx.kit) {
            self.issue("fighter", code, detail);
        }
        if sight > crate::trainers::MAX_SIGHT {
            self.issue("sight", "sight_range", sight.to_string());
        }
        let trainer = crate::trainers::constant(self.map, &npc.id);
        let (intro, defeat, after) =
            (self.text("intro", intro, None), self.text("defeat", defeat, None), self.text("after", after, None));
        let Some(prize) = prize else {
            self.line(format!("trainerbattle_single {trainer}, {intro}, {defeat}"));
            self.line(format!("msgbox {after}, MSGBOX_AUTOCLOSE"));
            self.line("end");
            self.code.push('\n');
            return;
        };
        if prize.badge.is_none() && prize.item.is_none() {
            self.issue("prize", "prize_empty", "");
        }
        let (won, hand_over) = (self.label("L"), self.label("L"));
        // Whoever gives a badge has no music of their own before the fight, like the game's leaders.
        let quiet = if prize.badge.is_some() { ", NO_MUSIC" } else { "" };
        self.line(format!("trainerbattle_single {trainer}, {intro}, {defeat}, {won}{quiet}"));
        // Beaten, but the player left without the prize: the bag was full, or there was none when they won.
        if let Some(badge) = prize.badge {
            self.line(format!("goto_if_unset {}, {won}", badge_flag(badge)));
        }
        let given = prize.item.as_ref().map(|item| (item, self.flag("", &super::given_flag_name(self.map, &npc.id))));
        if let Some((_, given)) = &given {
            self.line(format!("goto_if_unset {given}, {hand_over}"));
        }
        self.line(format!("msgbox {after}, MSGBOX_AUTOCLOSE"));
        self.line("end");
        let _ = writeln!(self.code, "\n{won}:");
        self.say("prize.words", &prize.words);
        if let Some(badge) = prize.badge {
            if prize.got.trim().is_empty() {
                self.issue("prize.got", "text_empty", "");
            }
            self.badge("prize", badge);
            self.give_badge("prize.got", badge, &prize.got);
        }
        if let Some((item, given)) = given {
            let _ = writeln!(self.code, "{hand_over}:");
            self.step(&Step::GiveItem { item: item.clone(), amount: prize.amount }, "prize.item");
            // The engine's own words when the bag has no room; the player can come back for it.
            self.line("goto_if_eq VAR_RESULT, FALSE, Common_EventScript_ShowBagIsFull");
            self.line(format!("setflag {given}"));
        }
        self.line(format!("msgbox {after}, MSGBOX_DEFAULT"));
        self.message_open = true;
        self.end_cleanup();
        self.line("release");
        self.line("end");
        self.code.push('\n');
    }

    /// Someone in the way: until `needs` is so they only say `before`; then they say `after` and are not seen
    /// again.
    pub(super) fn guard(&mut self, id: &str, (needs, take): (&Cond, bool), before: &str, after: &str) {
        let not_yet = self.label("L");
        self.unless("needs", needs, &not_yet);
        self.say("after", after);
        self.close_message();
        match needs {
            Cond::HasItem { item, amount } if take => {
                self.line(format!("removeitem {item}, {}", amount.clamp(&1, &99)))
            }
            Cond::Money { amount } if take => self.line(format!("removemoney {}", amount.clamp(&1, &MAX_MONEY))),
            _ => {}
        }
        self.line("fadescreen FADE_TO_BLACK");
        self.step(&Step::Hide { npc: id.to_string() }, "");
        self.line("fadescreen FADE_FROM_BLACK");
        self.line("release");
        self.line("end");
        let _ = writeln!(self.code, "{not_yet}:");
        self.say("before", before);
    }

    /// Whoever steps here without what is needed is told so and goes back the way they came.
    pub(super) fn stop(&mut self, auto: &Auto, needs: &Cond, text: &str) {
        if auto.when == Trigger::Arrive {
            self.issue("", "stop_needs_tiles", "");
        }
        let (not_yet, end) = (self.label("L"), self.label("L"));
        self.unless("needs", needs, &not_yet);
        self.line(format!("goto {end}"));
        let _ = writeln!(self.code, "{not_yet}:");
        self.say("text", text);
        self.close_message();
        self.line("specialvar VAR_RESULT, GetPlayerFacingDirection");
        // Which way the player came, and the step that undoes it.
        let ways = [("DIR_NORTH", "down"), ("DIR_WEST", "right"), ("DIR_EAST", "left")];
        let targets: Vec<String> = ways.iter().map(|_| self.label("L")).collect();
        for ((facing, _), label) in ways.iter().zip(&targets) {
            self.line(format!("goto_if_eq VAR_RESULT, {facing}, {label}"));
        }
        self.movement("LOCALID_PLAYER", &["walk_up".to_string()]);
        for ((_, back), label) in ways.iter().zip(&targets) {
            self.line(format!("goto {end}"));
            let _ = writeln!(self.code, "{label}:");
            self.movement("LOCALID_PLAYER", &[format!("walk_{back}")]);
        }
        let _ = writeln!(self.code, "{end}:");
    }
}

#[cfg(test)]
mod tests {
    use crate::scene::tests::{alone, challenger, guided, made, on, problems};
    use serde_json::json;

    fn script(does: serde_json::Value) -> String {
        let (g, _) = made(&guided(does), 2, 0);
        assert_eq!(g.issues, vec![]);
        g.script
    }

    #[test]
    fn a_shop_sells_its_list_and_the_list_grows_with_the_badges() {
        let goods = json!([{ "item": "ITEM_POTION" }, { "item": "ITEM_BALL" }]);
        let s = script(json!({ "kind": "shop", "goods": goods, "before": "ab", "after": "ba" }));
        // The words stay while the shop is open, as in the game's own; and the end closes them.
        assert!(s.contains("Forge_Town_ana::\n\tlock\n\tfaceplayer\n\tmessage Forge_Town_ana_T1\n\twaitmessage\n\tpokemart Forge_Town_ana_V2\n\tmsgbox Forge_Town_ana_T3, MSGBOX_DEFAULT\n\tclosemessage\n\trelease\n\tend\n"), "{s}");
        assert!(
            s.contains(
                "\t.align 2\nForge_Town_ana_V2::\n\t.2byte ITEM_POTION\n\t.2byte ITEM_BALL\n\t.2byte ITEM_NONE\n"
            ),
            "{s}"
        );
        assert!(!s.contains("ForgeCuentaMedallas"), "{s}");

        // Something new with two badges and with five: three lists, and the one of the most badges goes first.
        let goods =
            json!([{ "item": "ITEM_BALL", "from": 5 }, { "item": "ITEM_POTION" }, { "item": "ITEM_KEY", "from": 2 }]);
        let s = script(json!({ "kind": "shop", "goods": goods, "before": "ab", "after": "ba" }));
        assert!(s.contains("\tcall ForgeCuentaMedallas\n\tgoto_if_ge VAR_RESULT, 5, Forge_Town_ana_L2\n\tgoto_if_ge VAR_RESULT, 2, Forge_Town_ana_L3\n\tpokemart Forge_Town_ana_V5\n\tgoto Forge_Town_ana_L4\nForge_Town_ana_L2:\n\tpokemart Forge_Town_ana_V6\n\tgoto Forge_Town_ana_L4\nForge_Town_ana_L3:\n\tpokemart Forge_Town_ana_V7\n\tgoto Forge_Town_ana_L4\nForge_Town_ana_L4:\n"), "{s}");
        for list in [
            "V5::\n\t.2byte ITEM_POTION\n\t.2byte ITEM_NONE\n",
            "V6::\n\t.2byte ITEM_BALL\n\t.2byte ITEM_POTION\n\t.2byte ITEM_KEY\n\t.2byte ITEM_NONE\n",
            "V7::\n\t.2byte ITEM_POTION\n\t.2byte ITEM_KEY\n\t.2byte ITEM_NONE\n",
        ] {
            assert!(s.contains(&format!("\t.align 2\nForge_Town_ana_{list}")), "{list}\n{s}");
        }
        // The badges are counted in one place, all eight of them.
        assert_eq!(
            s.matches("ForgeCuentaMedallas:\n\tsetvar VAR_RESULT, 0\n\tcall_if_set FLAG_BADGE01_GET, ").count(),
            1
        );
        assert_eq!(s.matches("\tcall_if_set FLAG_BADGE0").count(), 8, "{s}");
    }

    #[test]
    fn whoever_is_beaten_hands_over_the_prize_once() {
        let mut leader = challenger(0);
        leader["prize"] = json!({ "badge": 2, "got": "ab ba", "item": "ITEM_POTION", "amount": 3, "words": "ba ab" });
        let s = script(leader.clone());
        let won = "\tmsgbox Forge_Town_ana_T6, MSGBOX_DEFAULT\n\tmessage Forge_Town_ana_T7\n\twaitmessage\n\tplayfanfare MUS_OBTAIN_BADGE\n\twaitfanfare\n\tsetflag FLAG_BADGE02_GET\n";
        assert!(s.contains(&format!("Forge_Town_ana::\n\ttrainerbattle_single TRAINER_FORGE_TOWN_ANA, Forge_Town_ana_T1, Forge_Town_ana_T2, Forge_Town_ana_L4, NO_MUSIC\n\tgoto_if_unset FLAG_BADGE02_GET, Forge_Town_ana_L4\n\tgoto_if_unset FLAG_UNUSED_0x020, Forge_Town_ana_L5\n\tmsgbox Forge_Town_ana_T3, MSGBOX_AUTOCLOSE\n\tend\n\nForge_Town_ana_L4:\n{won}Forge_Town_ana_L5:\n\tclosemessage\n\tgiveitem ITEM_POTION, 3\n\tgoto_if_eq VAR_RESULT, FALSE, Common_EventScript_ShowBagIsFull\n\tsetflag FLAG_UNUSED_0x020\n\tmsgbox Forge_Town_ana_T3, MSGBOX_DEFAULT\n\tclosemessage\n\trelease\n\tend\n")), "{s}");

        // Only the badge: nothing to remember but the badge itself.
        leader["prize"] = json!({ "badge": 8, "got": "ab", "words": "ba" });
        let (g, names) = made(&guided(leader.clone()), 1, 0);
        assert_eq!((g.issues, names.flags.len()), (vec![], 0));
        assert!(g.script.contains("\tgoto_if_unset FLAG_BADGE08_GET, ") && !g.script.contains("giveitem"));
        // Only an object: a trainer like the others, with their music.
        leader["prize"] = json!({ "item": "ITEM_POTION", "words": "ba" });
        let s = script(leader);
        assert!(!s.contains("NO_MUSIC") && !s.contains("BADGE") && s.contains("\tgiveitem ITEM_POTION, 1\n"), "{s}");
    }

    #[test]
    fn someone_in_the_way_lets_the_player_through_for_good() {
        let s =
            script(json!({ "kind": "guard", "needs": { "type": "badge", "badge": 1 }, "before": "ab", "after": "ba" }));
        assert!(s.contains("\tfaceplayer\n\tgoto_if_unset FLAG_BADGE01_GET, Forge_Town_ana_L1\n\tmsgbox Forge_Town_ana_T2, MSGBOX_DEFAULT\n\tclosemessage\n\tfadescreen FADE_TO_BLACK\n\tremoveobject LOCALID_FORGE_TOWN_ANA\n\tsetflag FLAG_UNUSED_0x020\n\tfadescreen FADE_FROM_BLACK\n\trelease\n\tend\nForge_Town_ana_L1:\n\tmsgbox Forge_Town_ana_T3, MSGBOX_DEFAULT\n\tclosemessage\n\trelease\n\tend\n"), "{s}");
        // They are not put on the map again: their mark is on their line of it.
        let object = json!({ "type": "has_item", "item": "ITEM_POTION", "amount": 2 });
        let all = guided(json!({ "kind": "guard", "needs": object, "take": true, "before": "ab", "after": "ba" }));
        let (g, names) = made(&all, 2, 0);
        assert_eq!(g.objects["Town"][0]["flag"], "FLAG_UNUSED_0x020");
        assert_eq!(names.flags["@oculto:Town/ana"], "FLAG_UNUSED_0x020");
        assert!(g.script.contains("\tcheckitem ITEM_POTION, 2\n\tgoto_if_eq VAR_RESULT, FALSE, Forge_Town_ana_L1\n"));
        assert!(g.script.contains("\tclosemessage\n\tremoveitem ITEM_POTION, 2\n\tfadescreen FADE_TO_BLACK\n"));
        // Paying, and only showing the money.
        let pay = |take: bool| json!({ "kind": "guard", "needs": { "type": "money", "amount": 500 }, "take": take, "before": "ab", "after": "ba" });
        let (paid, shown) = (script(pay(true)), script(pay(false)));
        assert!(paid.contains("\tcheckmoney 500\n") && paid.contains("\tremovemoney 500\n"), "{paid}");
        assert!(shown.contains("\tcheckmoney 500\n") && !shown.contains("removemoney"), "{shown}");
    }

    #[test]
    fn a_way_that_is_closed_sends_the_player_back_every_time() {
        let stop = json!({ "kind": "stop", "needs": { "type": "badges", "count": 3 }, "text": "ab" });
        // Even if it says that it happens once: it would let the player through the second time.
        let all = alone(json!([{ "id": "paso", "when": on(&[(5, 7)]), "does": stop }]));
        let (g, names) = made(&all, 1, 0);
        assert_eq!((g.issues.clone(), names.flags.len()), (vec![], 0));
        let s = &g.script;
        assert!(s.contains("ForgeSola_Town_paso::\n\tlockall\n\tcall ForgeCuentaMedallas\n\tgoto_if_lt VAR_RESULT, 3, ForgeSola_Town_paso_L1\n\tgoto ForgeSola_Town_paso_L2\nForgeSola_Town_paso_L1:\n\tmsgbox "), "{s}");
        // Whoever comes going up goes back down, and so on.
        for (facing, step) in [("DIR_NORTH", "walk_down"), ("DIR_WEST", "walk_right"), ("DIR_EAST", "walk_left")] {
            let label = s.split(&format!("goto_if_eq VAR_RESULT, {facing}, ")).nth(1).unwrap().lines().next().unwrap();
            let there = s.split(&format!("\n{label}:\n\tapplymovement LOCALID_PLAYER, ")).nth(1).unwrap();
            let moves = there.lines().next().unwrap();
            assert!(s.contains(&format!("{moves}:\n\t{step}\n\tstep_end\n")), "{facing}: {s}");
        }
        assert!(s.contains("\n\t.2byte 0\n\t.2byte 5, 7\n"), "{s}");
        // On arriving there is no way back.
        let all = alone(json!([{ "id": "paso", "when": { "kind": "arrive" }, "does": stop }]));
        assert_eq!(problems(&made(&all, 1, 0).0), [("stop_needs_tiles", None)]);
    }

    #[test]
    fn a_place_to_wake_up_in_asks_for_forges_own_code() {
        let heal = |home: bool| guided(json!({ "kind": "heal", "home": home, "before": "ab", "after": "ba" }));
        let (g, _) = made(&heal(true), 0, 0);
        assert!(g.asks.home && g.script.contains("\tspecial HealPlayerParty\n\tcallnative ForgeAquiVuelves\n"));
        let (g, _) = made(&heal(false), 0, 0);
        assert!(!g.asks.home && !g.script.contains("ForgeAquiVuelves"));
        assert!(crate::hooks::tests::scenes_code().contains("void ForgeAquiVuelves(struct ScriptContext *ctx)\n"));
        // What was saved before there was a choice reads as before, and is written the same.
        let old = r#"{"kind":"heal","before":"ab","after":"ba"}"#;
        let does: super::super::Does = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&does).unwrap(), old);
    }

    #[test]
    fn the_blocks_of_buying_and_paying() {
        let all = alone(json!([{ "id": "todo", "when": on(&[(1, 1)]), "once": false, "scene": [
            { "type": "say", "text": "ab" }, { "type": "shop", "goods": [{ "item": "ITEM_POTION" }] },
            { "type": "give_badge", "badge": 1, "text": "ba" }, { "type": "give_badge", "badge": 2 },
            { "type": "take_item", "item": "ITEM_KEY" }, { "type": "money", "op": "give", "amount": 100 },
            { "type": "money", "op": "take", "amount": 50 }, { "type": "set_home" }
        ] }]));
        let (g, _) = made(&all, 0, 0);
        assert_eq!(g.issues, vec![]);
        // The shop opens over what was just said.
        assert!(g.script.contains("T1, MSGBOX_DEFAULT\n\tpokemart ForgeSola_Town_todo_V2\n\tmessage ForgeSola_Town_todo_T3\n\twaitmessage\n\tplayfanfare MUS_OBTAIN_BADGE\n\twaitfanfare\n\tsetflag FLAG_BADGE01_GET\n\tplayfanfare MUS_OBTAIN_BADGE\n\twaitfanfare\n\tsetflag FLAG_BADGE02_GET\n\tclosemessage\n\tremoveitem ITEM_KEY, 1\n\taddmoney 100\n\tremovemoney 50\n\tcallnative ForgeAquiVuelves\n\treleaseall\n"), "{}", g.script);
        assert!(g.asks.home);
    }

    #[test]
    fn problems_of_shops_and_prizes_say_where_they_are() {
        let found = |does: serde_json::Value| {
            let (g, _) = made(&guided(does), 2, 0);
            g.issues.into_iter().map(|i| (i.code, i.step.unwrap_or_default(), i.detail)).collect::<Vec<_>>()
        };
        let shop =
            |goods: serde_json::Value| found(json!({ "kind": "shop", "goods": goods, "before": "ab", "after": "ab" }));
        let at = |code: &'static str, step: &str, detail: &str| (code, step.to_string(), detail.to_string());
        assert_eq!(shop(json!([])), [at("shop_empty", "goods", "")]);
        assert_eq!(shop(json!([{ "item": "ITEM_NOPE" }])), [at("item_unknown", "goods", "ITEM_NOPE")]);
        assert_eq!(
            shop(json!([{ "item": "ITEM_POTION" }, { "item": "ITEM_POTION", "from": 9 }])),
            [at("shop_twice", "goods", "ITEM_POTION"), at("badge_range", "goods", "9")]
        );
        assert_eq!(shop(json!([{ "item": "ITEM_POTION", "from": 1 }])), [at("shop_nothing_first", "goods", "")]);

        let prize = |prize: serde_json::Value| {
            let mut leader = challenger(0);
            leader["prize"] = prize;
            found(leader)
        };
        assert_eq!(prize(json!({ "words": "ab" })), [at("prize_empty", "prize", "")]);
        assert_eq!(
            prize(json!({ "words": "", "badge": 0, "got": "" })),
            [at("text_empty", "prize.words", ""), at("text_empty", "prize.got", ""), at("badge_range", "prize", "0")]
        );
        assert_eq!(
            prize(json!({ "words": "ab", "item": "ITEM_NOPE", "amount": 100 })),
            [at("item_unknown", "prize.item", "ITEM_NOPE"), at("amount_range", "prize.item", "100")]
        );
        assert_eq!(
            found(json!({ "kind": "guard", "needs": { "type": "money", "amount": 0 }, "before": "ab", "after": "" })),
            [at("money_range", "needs", "0"), at("text_empty", "after", "")]
        );

        // Two people who give the same badge: it can be meant, so it is told and nothing else.
        let mut leader = challenger(0);
        leader["prize"] = json!({ "badge": 1, "got": "ab", "words": "ab" });
        let mut all = guided(leader);
        let mut other = all["Town"].npcs[0].clone();
        (other.id, other.name, other.x) = ("leo".into(), None, 9);
        all.get_mut("Town").unwrap().npcs.push(other);
        let (g, _) = made(&all, 2, 0);
        let told: Vec<_> = g.issues.iter().map(|i| (i.code, i.npc.as_deref(), i.detail.as_str(), i.stops)).collect();
        assert_eq!(told, [("badge_twice", Some("leo"), "Ana B.", false)]);
    }
}
