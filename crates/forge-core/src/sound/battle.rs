//! The music of the battles: against anybody of a kind, against one trainer of the person's, and on winning.
//!
//! The engine has one function that says which song a battle has. Forge leaves it as it is under another name, and puts
//! before it one that asks it and answers with the person's when there is one. The ones with a song of their own (the
//! rival, the legendary ones, the League…) keep it.

use super::files;
use super::own::START;
use crate::error::Result;
use crate::fsx as fs;
use crate::host::Host;
use crate::page::{without, Page};
use crate::scene::MapScenes;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const ASKED: &str = "src/pokemon.c";
const WON: &str = "src/battle_main.c";
const CAUGHT: &str = "src/battle_script_commands.c";

/// What sounds in each battle. What is not said is as in the game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Battle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wild: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trainer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leader: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wild_win: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trainer_win: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leader_win: Option<String>,
    /// Against one trainer of the project (`Map/person`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<String, String>,
}

impl Battle {
    fn all(&mut self) -> [&mut Option<String>; 6] {
        let Battle { wild, trainer, leader, wild_win, trainer_win, leader_win, .. } = self;
        [wild, trainer, leader, wild_win, trainer_win, leader_win]
    }

    /// Every song there is in it, and the trainer it is only for.
    pub(super) fn each(&self) -> impl Iterator<Item = (&String, Option<&String>)> {
        let Battle { wild, trainer, leader, wild_win, trainer_win, leader_win, people } = self;
        let all = [wild, trainer, leader, wild_win, trainer_win, leader_win].into_iter().flatten();
        all.map(|song| (song, None)).chain(people.iter().map(|(who, song)| (song, Some(who))))
    }

    /// Goes back to the game's wherever the song is not one of those that are good.
    pub(super) fn only(&mut self, good: impl Fn(&str) -> bool) {
        for song in self.all() {
            *song = song.take().filter(|s| good(s));
        }
        self.people.retain(|_, s| good(s));
    }

    /// Forgets the trainers that are no longer in the project: there would be nowhere to take their song off.
    pub(super) fn only_of(&mut self, people: &BTreeMap<String, MapScenes>) {
        if !self.people.is_empty() {
            let there: Vec<String> = crate::trainers::own(people).into_iter().map(|t| t.key).collect();
            self.people.retain(|who, _| there.contains(who));
        }
    }
}

/// The song each kind of battle has in the engine, in Hoenn and in Kanto.
const WILD: [&str; 2] = ["MUS_VS_WILD", "MUS_RG_VS_WILD"];
const TRAINER: [&str; 2] = ["MUS_VS_TRAINER", "MUS_RG_VS_TRAINER"];
const LEADER: [&str; 2] = ["MUS_VS_GYM_LEADER", "MUS_RG_VS_GYM_LEADER"];

const ASKS: &str = "u16 GetBattleBGM(void)";
const GAMES: &str = "static u16 ForgeMusicaDelJuego(void)";

/// The function that goes before the engine's. `people` are the trainers with a song of their own, by constant.
fn answers(battle: &Battle, people: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = [
        &format!("{GAMES};"),
        "",
        ASKS,
        "{",
        "    u16 song = ForgeMusicaDelJuego();",
        "",
        "    if (gBattleTypeFlags & (BATTLE_TYPE_LINK | BATTLE_TYPE_RECORDED_LINK))",
        "        return song;",
    ]
    .map(String::from)
    .into();
    let mut say = |line: &str| out.push(line.to_string());
    if !people.is_empty() {
        say("    if ((gBattleTypeFlags & BATTLE_TYPE_TRAINER)");
        say("     && !(gBattleTypeFlags & (BATTLE_TYPE_FRONTIER | BATTLE_TYPE_TRAINER_HILL | BATTLE_TYPE_EREADER_TRAINER)))");
        say("    {");
        say("        switch (TRAINER_BATTLE_PARAM.opponentA)");
        say("        {");
        for (who, song) in people {
            say(&format!("        case {who}:"));
            say(&format!("            return {song};"));
        }
        say("        }");
        say("    }");
    }
    for (kind, song) in [(WILD, &battle.wild), (TRAINER, &battle.trainer), (LEADER, &battle.leader)] {
        let Some(song) = song else { continue };
        say(&format!("    if (song == {} || song == {})", kind[0], kind[1]));
        say(&format!("        return {song};"));
    }
    say("    return song;");
    say("}");
    say("");
    say(GAMES);
    out
}

/// Puts other songs in place of the engine's wherever a file plays them. One of them can be the engine's of another:
/// what has just been put is not looked at again (see [`Page::find`]).
fn swapped(page: &mut Page, songs: &[(&str, &Option<String>)]) -> Result<()> {
    for (was, song) in songs {
        let Some(song) = song else { continue };
        let plays = |l: &str| {
            l.starts_with(&format!("PlayBGM({was});"))
                || (l.contains("PlayFanfareOrBGM(") && l.contains(&format!(" {was},")))
        };
        let mut at = page.find(0, plays)?;
        loop {
            let line = page.lines[at].replace(was, song);
            page.swap(at, &[line]);
            // The mark, the new one, the old one and the other mark.
            let Ok(next) = page.find(at + 4, plays) else { break };
            at = next;
        }
    }
    Ok(())
}

/// Puts the person's songs in the battles, or the engine's back. `trainers` has the constant of each of the person's.
pub(super) fn sync(host: &Host, root: &str, battle: &Battle, trainers: &BTreeMap<String, String>) -> Result<()> {
    let f = files(host, root);
    let _kept = fs::warm(host, root, &[ASKED, WON, CAUGHT]);
    let page = |rel: &'static str| -> Result<Page> {
        Ok(Page::new(rel, &without(&f.text(rel)?, START), START, "sound_engine"))
    };
    let people: Vec<(String, String)> =
        battle.people.iter().filter_map(|(who, song)| Some((trainers.get(who)?.clone(), song.clone()))).collect();
    let mut asked = page(ASKED)?;
    if !people.is_empty() || battle.wild.is_some() || battle.trainer.is_some() || battle.leader.is_some() {
        let at = asked.find(0, |l| l == ASKS)?;
        asked.swap(at, &answers(battle, &people));
    }
    f.write(ASKED, asked.text().as_bytes())?;
    let mut won = page(WON)?;
    swapped(&mut won, &[("MUS_VICTORY_TRAINER", &battle.trainer_win), ("MUS_VICTORY_GYM_LEADER", &battle.leader_win)])?;
    if battle.leader_win.is_some() || battle.trainer_win.is_some() {
        // The leaders of Kanto are not of the same kind as Hoenn's, and on losing they sound like anybody. With a song
        // for everybody else and none for them, they keep the one they had.
        let last = won.find(0, |l| l == "PlayBGM(MUS_VICTORY_LEAGUE);")?;
        let at = won.find(last, |l| l == "case TRAINER_CLASS_LEADER:")?;
        let kept = ["            PlayBGM(MUS_VICTORY_TRAINER);", "            break;"];
        let kept = kept.iter().filter(|_| battle.leader_win.is_none());
        let lines = ["        case TRAINER_CLASS_LEADER_FRLG:"].iter().chain(kept);
        won.put(at, &lines.map(|l| l.to_string()).collect::<Vec<_>>());
    }
    f.write(WON, won.text().as_bytes())?;
    let mut caught = page(CAUGHT)?;
    swapped(&mut caught, &[("MUS_VICTORY_WILD", &battle.wild_win), ("MUS_VICTORY_TRAINER", &battle.trainer_win)])?;
    f.write(CAUGHT, caught.text().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    #[test]
    fn the_battles_sound_as_the_person_wants_and_go_back() {
        let Some(t) = Bench::new("battle", &[ASKED, WON, CAUGHT]) else { return };
        let who: BTreeMap<String, String> = [("Pueblo/ana".to_string(), "TRAINER_FORGE_PUEBLO_ANA".to_string())].into();
        let song = |s: &str| Some(s.to_string());
        let put = |b: &Battle| sync(&t.host, &t.root, b, &who).unwrap();
        put(&Battle::default());
        assert!(t.changed().is_empty());

        // One that is not there any more asks for nothing.
        put(&Battle { people: [("Pueblo/luis".into(), "MUS_CYCLING".into())].into(), ..Battle::default() });
        assert!(t.changed().is_empty());

        let mut all = Battle {
            wild: song("MUS_FORGE_1"),
            trainer: song("MUS_FORGE_2"),
            leader: song("MUS_RG_VS_LEGEND"),
            wild_win: song("MUS_FORGE_3"),
            trainer_win: song("MUS_FORGE_4"),
            leader_win: song("MUS_FORGE_5"),
            people: [("Pueblo/ana".into(), "MUS_CYCLING".into())].into(),
        };
        put(&all);
        assert_eq!(t.changed(), [WON, CAUGHT, ASKED]);
        let text = t.text(ASKED);
        assert!(text.contains("        case TRAINER_FORGE_PUEBLO_ANA:\n            return MUS_CYCLING;\n"));
        assert!(text.contains("    if (song == MUS_VS_WILD || song == MUS_RG_VS_WILD)\n        return MUS_FORGE_1;\n"));
        // whoever has the engine's function gets it whole, under the other name
        let own = text.split(GAMES).nth(2).unwrap();
        assert!(own.starts_with(&format!("\n// original: {ASKS}\n{}\n{{\n", crate::page::END)));
        // each song in all the places it is played, and nowhere what was there
        let without =
            |rel: &str| t.text(rel).lines().filter(|l| !l.starts_with("// original")).collect::<Vec<_>>().join("\n");
        let (won, caught) = (without(WON), without(CAUGHT));
        for (text, was, now, times) in [
            (&won, "MUS_VICTORY_TRAINER", "PlayBGM(MUS_FORGE_4);", 2),
            (&won, "MUS_VICTORY_GYM_LEADER", "PlayBGM(MUS_FORGE_5);", 2),
            (&caught, "MUS_VICTORY_WILD", "PlayBGM(MUS_FORGE_3);", 1),
            (&caught, "MUS_VICTORY_TRAINER", "B_COMM_TO_CONTROLLER, MUS_FORGE_4, TRUE);", 1),
        ] {
            assert!(!text.contains(was) && text.matches(now).count() == times, "{was}");
        }
        let both = "        case TRAINER_CLASS_LEADER_FRLG:\n// SeCaVa Forge <<<\n        case TRAINER_CLASS_LEADER:\n";
        assert_eq!(won.matches(both).count(), 1);
        put(&all);
        assert_eq!(t.text(ASKED), text);

        // a song that is no longer there takes nothing else with it
        assert_eq!(all.each().count(), 7);
        all.only(|s| s == "MUS_FORGE_3");
        assert_eq!(all, Battle { wild_win: song("MUS_FORGE_3"), ..Battle::default() });
        put(&all);
        assert_eq!(t.changed(), [CAUGHT]);
        put(&Battle::default());
        assert!(t.changed().is_empty());
    }

    /// The song of some can be the one that the game has for others.
    #[test]
    fn a_song_that_is_another_ones_is_put_once_and_goes_back() {
        let Some(t) = Bench::new("battle_same", &[ASKED, WON, CAUGHT]) else { return };
        let song = |s: &str| Some(s.to_string());
        let put = |b: &Battle| sync(&t.host, &t.root, b, &BTreeMap::new()).unwrap();
        let plays = |rel: &str| -> Vec<String> {
            let text = t.text(rel);
            let lines = text.lines().map(str::trim).filter(|l| !l.starts_with("//"));
            lines.filter(|l| l.contains("BGM(") && l.contains("MUS_")).map(String::from).collect()
        };
        // (the file, what is asked for, what it was, what each of its lines says now)
        let one = Battle {
            trainer_win: song("MUS_VICTORY_GYM_LEADER"),
            leader_win: song("MUS_FORGE_1"),
            ..Battle::default()
        };
        let other =
            Battle { wild_win: song("MUS_VICTORY_TRAINER"), trainer_win: song("MUS_CYCLING"), ..Battle::default() };
        let swap = [
            (&one, [("MUS_VICTORY_GYM_LEADER", "MUS_FORGE_1"), ("MUS_VICTORY_TRAINER", "MUS_VICTORY_GYM_LEADER")]),
            (&other, [("MUS_VICTORY_TRAINER", "MUS_CYCLING"), ("MUS_VICTORY_WILD", "MUS_VICTORY_TRAINER")]),
        ];
        let first = [WON, CAUGHT].map(plays);
        for (battle, songs) in swap {
            put(battle);
            for (rel, first) in [WON, CAUGHT].into_iter().zip(&first) {
                let now = |line: &String| {
                    let to = songs.iter().find(|(was, _)| line.contains(was));
                    to.map_or(line.clone(), |(was, now)| line.replace(was, now))
                };
                let kept = battle.leader_win.is_none() && rel == WON;
                let mut there = plays(rel);
                if kept {
                    // the leaders of Kanto, that nobody has given another
                    let at = there.iter().position(|l| l == "PlayBGM(MUS_VICTORY_TRAINER);").unwrap();
                    there.remove(at);
                }
                assert_eq!(there, first.iter().map(now).collect::<Vec<_>>(), "{rel}");
            }
            let before = [WON, CAUGHT].map(|rel| t.text(rel));
            put(battle);
            assert!(before == [WON, CAUGHT].map(|rel| t.text(rel)));
            put(&Battle::default());
            assert!(t.changed().is_empty(), "{:?}", t.changed());
        }
    }

    /// A project that the old way of putting them left with half a block.
    #[test]
    fn what_was_left_half_done_goes_back_too() {
        let Some(t) = Bench::new("battle_half", &[ASKED, WON, CAUGHT]) else { return };
        let none = BTreeMap::new();
        let end = crate::page::END;
        let line = |song: &str| format!("            PlayBGM({song});\n");
        let was = line("MUS_VICTORY_TRAINER");
        let nested = format!(
            "{START}\n{START}\n{}// original: {}{end}\n// original: {was}{end}\n",
            line("MUS_CYCLING"),
            line("MUS_VICTORY_GYM_LEADER"),
        );
        let loose = format!("{}// original: {was}{end}\n", line("MUS_VICTORY_GYM_LEADER"));
        // Before the music, the kinds of trainer look at the same file each time the game is prepared.
        let prepared = |battle: &Battle| {
            crate::classes::sync(&t.host, &t.root).unwrap();
            sync(&t.host, &t.root, battle, &none).unwrap();
        };
        for broken in [nested, loose] {
            let text = t.text(WON).replace(&was, &broken);
            assert_eq!(text.matches(&broken).count(), 2);
            let file = std::path::Path::new(&t.root).join(WON);
            std::fs::write(&file, &text).unwrap();
            let battle = Battle { trainer_win: Some("MUS_SURF".into()), ..Battle::default() };
            prepared(&battle);
            assert_eq!(t.text(WON).matches("PlayBGM(MUS_SURF);").count(), 2);
            std::fs::write(&file, &text).unwrap();
            prepared(&Battle::default());
            assert!(t.changed().is_empty(), "{:?}", t.changed());
        }
    }

    /// Nobody has given another song to the leaders, and that is what is said of them: they sound as they did.
    #[test]
    fn the_leaders_of_kanto_keep_theirs_when_only_the_trainers_change() {
        let Some(t) = Bench::new("battle_kanto", &[ASKED, WON, CAUGHT]) else { return };
        let battle = Battle { trainer_win: Some("MUS_CYCLING".into()), ..Battle::default() };
        sync(&t.host, &t.root, &battle, &BTreeMap::new()).unwrap();
        let text = t.text(WON);
        let kind =
            "        case TRAINER_CLASS_LEADER_FRLG:\n            PlayBGM(MUS_VICTORY_TRAINER);\n            break;\n";
        assert_eq!(text.matches(kind).count(), 1);
        // in the list of who sounds like what, before the leaders of Hoenn and after the League
        let (before, after) = text.split_once(kind).unwrap();
        assert!(before.contains("PlayBGM(MUS_VICTORY_LEAGUE);"));
        assert!(after.starts_with(&format!("{}\n        case TRAINER_CLASS_LEADER:\n", crate::page::END)));
        assert_eq!(text.matches("PlayBGM(MUS_CYCLING);").count(), 2);
    }
}
