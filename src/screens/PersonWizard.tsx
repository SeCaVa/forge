import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type MapView, type NewDrawn, type Project, type Room, type TrainerMaterial } from "../lib/api";
import { doesToSteps, personId, personName, type Dir, type Does, type Issue, type Member, type Movement, type Npc, type Prize, type Skill, type Step as SceneStep } from "../scene/model";
import BadgePick from "../components/BadgePick";
import ErrorBox from "../components/ErrorBox";
import GoodsField, { goodsOk } from "../components/GoodsField";
import NeedsField, { canTake, condOf, needsOf } from "../components/NeedsField";
import Picker from "../components/Picker";
import TalkField from "../components/TalkField";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import { useTextCheck, type Told } from "../components/useChecked";
import { useRead } from "../components/useRead";
import ClassWizard from "./ClassWizard";
import { CLASS_LETTERS } from "../lib/classes";
import type { PartId } from "../lib/guide";
import { enterPicks, finder, oncePerName } from "../lib/search";
import { excerpt } from "../lib/format";
import { goodsLine, needsText, prizeText } from "../lib/things";
import { ground } from "../lib/tiles";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import { issueText } from "../lib/issues";
import { tGame } from "../lib/tongue";

/** What happens when you talk to the person: one of the usual things, or a scene made block by block. */
export type PersonKind = Does["kind"] | "blocks";

export type Step = "spot" | "look" | "name" | "stance" | "does" | "gift" | "fighterLook" | "fighterName" | "team" | "words" | "when" | "skill" | Deal | "summary";
/** What is asked of whoever sells, stands in the way, hands over a prize or heals. */
type Deal = "goods" | "needs" | "home" | "prize" | "badge" | "prizeItem" | "prizeWords";
/** What a trainer hands over the first time they lose. */
type PrizeKind = "none" | "badge" | "item" | "both";

const KINDS: { kind: PersonKind; icon: string }[] = [
  { kind: "say", icon: "💬" },
  { kind: "item", icon: "🎁" },
  { kind: "pokemon", icon: "🐾" },
  { kind: "heal", icon: "💗" },
  { kind: "battle", icon: "⚔️" },
  { kind: "shop", icon: "🛒" },
  { kind: "guard", icon: "🚧" },
  { kind: "blocks", icon: "🧩" },
];
const NAME_MAX = 30;
const TRAINER_NAME_MAX = 10;
const TEAM_MAX = 6;
const TEXTS_MAX = 5;
/** What is said of a kind of person. The words of the ones that came last are kept apart. */
/** The part of the guide that tells about each thing somebody can do. */
const KIND_GUIDE: Record<PersonKind, PartId> = { say: "talk", item: "gifts", pokemon: "gifts", heal: "gifts", shop: "shop", guard: "guard", battle: "trainer", blocks: "scenes" };
const kindText = (kind: PersonKind, help = "") => t(`${kind === "shop" || kind === "guard" ? "cosas.person" : "personWizard"}.does.${kind}${help}`);
/** Letters the file of trainers reads as something else. */
const NOT_IN_TRAINER_NAMES = /[\\/*#={}'"@()|:;]/;

interface Props {
  project: Project;
  data: GameData;
  /** Pictures of the people of the map, by sprite. */
  pictures: Record<string, string>;
  /** The place where the person stands. */
  map: string;
  /** Everyone already placed, by map. */
  people: Record<string, Npc[]>;
  /** How many trainers of the author's fit in the game. */
  trainerRoom: number;
  /** How much more the game can remember. */
  room?: Room;
  /** The marks the author's scenes put. */
  marks?: string[];
  /** Someone of that place who is being changed instead of added. */
  editing?: Npc;
  /** A tile chosen beforehand, by clicking on the map. */
  at?: { x: number; y: number };
  /** Something the check found wrong in the person being changed: the wizard opens where it is mended. */
  fix?: Issue;
  onClose: () => void;
  /** Told when someone is saved, with what the check of the scenes found; the wizard stays open on its last screen. */
  onSaved: (map: string, npc: Npc, issues: Issue[]) => void;
  /** The person wants to go on block by block. */
  onBlocks: (map: string, npc: string) => void;
  /** To draw somebody new without leaving: `made` is told who. Nothing if this project takes nobody new. */
  onDraw?: (make: NewDrawn, made: (id: string) => void) => void;
  /** The ones there is no room for more of. */
  full?: Record<NewDrawn, boolean>;
}

interface TeamRow {
  species: string;
  level: string;
}

function levelOk(text: string): boolean {
  return /^\d+$/.test(text.trim()) && Number(text) >= 1 && Number(text) <= 100;
}

/** The step where a problem of someone made step by step is mended. `null`: nowhere in particular. */
export function stepOfIssue(issue: Pick<Issue, "step" | "code">): Step | null {
  const where = issue.step ?? "";
  if (where === "fighter") {
    if (issue.code === "fighter_pic_unknown") return "fighterLook";
    return issue.code.startsWith("fighter_name_") || issue.code === "fighter_class_unknown" ? "fighterName" : "team";
  }
  if (where === "sight") return "when";
  if (where === "prize") return issue.code === "badge_range" ? "badge" : "prize";
  if (where === "goods" || where === "needs") return where;
  if (where === "prize.item") return "prizeItem";
  if (where.startsWith("prize.")) return "prizeWords";
  if (where === "item" || where === "species" || where === "level") return "gift";
  if (/^texts(\.\d+)?$/.test(where) || ["before", "after", "intro", "defeat"].includes(where)) return "words";
  return null;
}

/** What someone does, in a few words: for the list of people and for the last screen. */
export function doesLine(npc: Npc, data: GameData | null): string {
  const d = npc.does;
  const named = (list: "items" | "species", id: string) => data?.[list].find((c) => c.id === id)?.name ?? id;
  if (!d) return npc.scene.length > 0 ? t("person.line.blocks", { n: npc.scene.length }) : t("person.line.nothing");
  switch (d.kind) {
    case "say": {
      const first = d.texts[0]?.replace(/\s+/g, " ").trim() ?? "";
      const cut = excerpt(first);
      return d.texts.length > 1 ? t("person.line.sayMore", { text: cut, n: d.texts.length - 1 }) : t("person.line.say", { text: cut });
    }
    case "item":
      return t(d.amount === 1 ? "person.line.item" : "person.line.items", { n: d.amount, name: named("items", d.item) });
    case "pokemon":
      return t("person.line.pokemon", { name: named("species", d.species), level: d.level });
    case "heal":
      return d.home ? t("cosas.person.line.home", { what: t("person.line.heal") }) : t("person.line.heal");
    case "battle": {
      const what = t(d.sight > 0 ? "person.line.battleSight" : "person.line.battleTalk", { name: d.fighter.name, n: d.fighter.team.length });
      return d.prize ? t("cosas.person.line.prize", { what, prize: prizeText(d.prize, data) }) : what;
    }
    case "shop":
      return t("cosas.person.line.shop", { goods: goodsLine(d.goods, data) });
    case "guard":
      return t("cosas.person.line.guard", { needs: needsText(d.needs, data) });
  }
}

/** «Añadir a alguien»: where they stand, what they look like and what happens when you talk to them. */
export default function PersonWizard({ project, data, pictures, map, people, trainerRoom, room, marks = [], editing: had, at: given, fix, onClose, onSaved, onBlocks, onDraw, full }: Props) {
  const root = project.root;
  const editing = had !== undefined;
  const hadDoes = had?.does ?? null;
  const sample = (key: string) => tGame(`personWizard.sample.${key}`);

  const [view, setView] = useState<MapView | null>(null);
  const [cell, setCell] = useState<Cell | null>(had ? { x: had.x, y: had.y } : given ? { x: given.x, y: given.y } : null);
  const [sprite, setSprite] = useState(had?.sprite ?? "");
  const [spriteFilter, setSpriteFilter] = useState("");
  const [name, setName] = useState(had ? personName(had) : "");
  const [movement, setMovement] = useState<Movement>(had?.movement ?? "still");
  const [facing, setFacing] = useState<Dir>(had?.facing ?? "down");
  const [kind, setKind] = useState<PersonKind>(hadDoes?.kind ?? (had?.scene.length ? "blocks" : "say"));

  const [texts, setTexts] = useState<string[]>(hadDoes?.kind === "say" && hadDoes.texts.length > 0 ? hadDoes.texts : [sample("say")]);
  const gift = hadDoes && "before" in hadDoes ? hadDoes : null;
  const [before, setBefore] = useState<Record<string, string>>({
    item: hadDoes?.kind === "item" ? hadDoes.before : sample("itemBefore"),
    pokemon: hadDoes?.kind === "pokemon" ? hadDoes.before : sample("pokemonBefore"),
    heal: hadDoes?.kind === "heal" ? hadDoes.before : sample("healBefore"),
    shop: hadDoes?.kind === "shop" ? hadDoes.before : tGame("cosas.sample.shopBefore"),
    guard: hadDoes?.kind === "guard" ? hadDoes.before : tGame("cosas.sample.guardBefore"),
  });
  const [after, setAfter] = useState<Record<string, string>>({
    item: hadDoes?.kind === "item" ? hadDoes.after : sample("itemAfter"),
    pokemon: hadDoes?.kind === "pokemon" ? hadDoes.after : sample("pokemonAfter"),
    heal: hadDoes?.kind === "heal" ? hadDoes.after : sample("healAfter"),
    shop: hadDoes?.kind === "shop" ? hadDoes.after : tGame("cosas.sample.shopAfter"),
    guard: hadDoes?.kind === "guard" ? hadDoes.after : tGame("cosas.sample.guardAfter"),
  });
  const [item, setItem] = useState(gift?.kind === "item" ? gift.item : "");
  const [amountText, setAmountText] = useState(String(gift?.kind === "item" ? gift.amount : 1));
  const [species, setSpecies] = useState(gift?.kind === "pokemon" ? gift.species : "");
  const [levelText, setLevelText] = useState(String(gift?.kind === "pokemon" ? gift.level : 5));

  const fight = hadDoes?.kind === "battle" ? hadDoes : null;
  const [pic, setPic] = useState(fight?.fighter.pic ?? "");
  const [picFilter, setPicFilter] = useState("");
  const [fighterName, setFighterName] = useState(fight?.fighter.name ?? "");
  const [fighterClass, setFighterClass] = useState(fight?.fighter.class ?? "");
  /** A kind of trainer that is not in the game is being made. */
  const [newClass, setNewClass] = useState(false);
  const [skill, setSkill] = useState<Skill>(fight?.fighter.skill ?? "normal");
  const [team, setTeam] = useState<TeamRow[]>(fight ? fight.fighter.team.map((m) => ({ species: m.species, level: String(m.level) })) : [{ species: "", level: "5" }]);
  const [intro, setIntro] = useState(fight?.intro ?? sample("battleIntro"));
  const [defeat, setDefeat] = useState(fight?.defeat ?? sample("battleDefeat"));
  const [afterBattle, setAfterBattle] = useState(fight?.after ?? sample("battleAfter"));
  const [onSight, setOnSight] = useState(fight ? fight.sight > 0 : true);
  const [sight, setSight] = useState(fight && fight.sight > 0 ? fight.sight : 3);
  const [goods, setGoods] = useState(gift?.kind === "shop" ? gift.goods : []);
  const [needs, setNeeds] = useState(() => needsOf(gift?.kind === "guard" ? gift.needs : null));
  const [take, setTake] = useState(gift?.kind === "guard" ? !!gift.take : true);
  const [home, setHome] = useState(gift?.kind === "heal" ? !!gift.home : true);
  const hadPrize = fight?.prize ?? null;
  const [prize, setPrize] = useState<PrizeKind>(!hadPrize ? "none" : hadPrize.badge ? (hadPrize.item ? "both" : "badge") : "item");
  const [badge, setBadge] = useState(hadPrize?.badge ?? 0);
  const [got, setGot] = useState(hadPrize?.got || null);
  const [prizeItem, setPrizeItem] = useState(hadPrize?.item ?? "");
  const [prizeAmount, setPrizeAmount] = useState(String(hadPrize?.amount ?? 1));
  const [prizeWords, setPrizeWords] = useState(hadPrize?.words || tGame("cosas.sample.prizeWords"));
  const [withBadge, withItem] = [prize === "badge" || prize === "both", prize === "item" || prize === "both"];
  const [material, setMaterial] = useState<TrainerMaterial | null>(null);

  const [picking, setPicking] = useState<"item" | "species" | "prize" | number | null>(null);
  const [states, setStates] = useState<Record<string, Told>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ npc: Npc; issues: Issue[] } | null>(null);

  const steps: Step[] = [
    "spot",
    "look",
    "name",
    "stance",
    "does",
    ...(kind === "item" || kind === "pokemon" ? (["gift"] as Step[]) : []),
    ...(kind === "battle" ? (["fighterLook", "fighterName", "team"] as Step[]) : []),
    ...(kind === "shop" ? (["goods"] as Step[]) : []),
    ...(kind === "guard" ? (["needs"] as Step[]) : []),
    ...(kind !== "blocks" ? (["words"] as Step[]) : []),
    ...(kind === "heal" ? (["home"] as Step[]) : []),
    ...(kind === "battle" ? (["when", "skill", "prize"] as Step[]) : []),
    ...(kind === "battle" && withBadge ? (["badge"] as Step[]) : []),
    ...(kind === "battle" && withItem ? (["prizeItem"] as Step[]) : []),
    ...(kind === "battle" && prize !== "none" ? (["prizeWords"] as Step[]) : []),
    "summary",
  ];
  // Changing someone starts at what they do, or where something has to be mended; a tile chosen on the map, at what
  // they look like.
  const [at, setAt] = useState(() => {
    if (!editing) return given ? steps.indexOf("look") : 0;
    const mend = fix ? stepOfIssue(fix) : null;
    return steps.indexOf(mend && steps.includes(mend) ? mend : "does");
  });
  const step = steps[Math.min(at, steps.length - 1)];

  useEffect(() => {
    if (view?.name === map) return;
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        setCell((c) => (c && c.x < v.width && c.y < v.height ? c : null));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, view?.name]);

  // What the project has to make a trainer with, the first time someone is going to challenge.
  useEffect(() => {
    if (kind !== "battle" || material) return;
    let live = true;
    api
      .trainerMaterial(root)
      .then((m) => live && setMaterial(m))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, kind, material]);

  const badges = useRead(() => api.badges(root), setError, kind === "battle");
  /** Who gives each badge already. */
  const givers = useMemo(() => {
    const out: Record<number, string> = {};
    for (const [m, list] of Object.entries(people))
      for (const n of list) if (n.does?.kind === "battle" && n.does.prize?.badge && !(m === map && n.id === had?.id)) out[n.does.prize.badge] ??= personName(n);
    return out;
  }, [people, map, had?.id]);
  // Until one is chosen, the first that nobody gives.
  const badgeNow = badge || ([1, 2, 3, 4, 5, 6, 7, 8].find((n) => !givers[n]) ?? 1);
  const gotNow = got ?? tGame("cosas.sample.got", { n: tGame(`cosas.badge.nth.${badgeNow}`) });

  const trainerName = fighterName.trim();
  // The trainer's name has to be written with letters the game has.
  const nameCheck = useTextCheck(root, trainerName);
  const oddLetter = trainerName.match(NOT_IN_TRAINER_NAMES)?.[0];
  const nameBad = trainerName === "" ? null : (oddLetter ?? nameCheck.found?.bad_char ?? null);
  const nameChecking = trainerName !== "" && !oddLetter && !nameCheck.settled;

  const others = useMemo(() => (people[map] ?? []).filter((n) => n.id !== had?.id), [people, map, had?.id]);
  const fighters = Object.entries(people).reduce((n, [m, list]) => n + list.filter((p) => p.does?.kind === "battle" && !(m === map && p.id === had?.id)).length, 0);
  const noRoom = fighters >= trainerRoom;

  const spot = view && cell ? ground(view, cell) : null;
  const taken = cell ? others.find((n) => n.x === cell.x && n.y === cell.y) : undefined;
  const beside = view && cell ? view.events.find((e) => e.x === cell.x && e.y === cell.y && !(people[map] ?? []).some((n) => n.x === e.x && n.y === e.y)) : undefined;

  const amountOk = /^\d+$/.test(amountText.trim()) && Number(amountText) >= 1 && Number(amountText) <= 99;
  const prizeAmountOk = /^\d+$/.test(prizeAmount.trim()) && Number(prizeAmount) >= 1 && Number(prizeAmount) <= 99;
  const typedName = name.trim();
  const trainerNameOk = trainerName !== "" && [...trainerName].length <= TRAINER_NAME_MAX && (nameChecking || nameBad === null);
  const teamOk = team.length >= 1 && team.length <= TEAM_MAX && team.every((m) => m.species !== "" && levelOk(m.level));
  /** Whether the game has to remember what this person does. The ones that had it so already keep their mark. */
  const once = (d: Pick<Npc, "does">["does"]) => !!d && (["item", "pokemon", "guard"].includes(d.kind) || (d.kind === "battle" && !!d.prize?.item));
  const forgetful = room?.marks === 0 && !once(hadDoes);
  const wordsOk = !Object.values(states).includes("wrong");
  const named = (list: "items" | "species", id: string) => data[list].find((c) => c.id === id)?.name ?? id;
  const classOf = (id: string) => material?.kit.classes.find((c) => c.id === id)?.name ?? "";
  /** What the battle says: a game in English has its own word for it. */
  const classSaid = (id: string) => {
    const found = material?.kit.classes.find((c) => c.id === id);
    return found?.game ?? found?.english ?? classOf(id);
  };

  const ready: Record<Step, boolean> = {
    // A tile nobody can step on is allowed (behind a counter, on a chair); one with somebody on it is not.
    spot: view?.name === map && cell !== null && !taken,
    look: sprite !== "",
    name: typedName !== "" && [...typedName].length <= NAME_MAX,
    stance: true,
    does: (kind !== "battle" || !noRoom) && !(forgetful && ["item", "pokemon", "guard"].includes(kind)),
    goods: goodsOk(goods),
    needs: condOf(needs) !== null,
    home: true,
    prize: !(forgetful && withItem),
    badge: true,
    prizeItem: prizeItem !== "" && prizeAmountOk,
    prizeWords: wordsOk,
    gift: kind === "item" ? item !== "" && amountOk : species !== "" && levelOk(levelText),
    fighterLook: pic !== "",
    fighterName: trainerNameOk && fighterClass !== "",
    team: teamOk,
    words: wordsOk,
    when: true,
    skill: true,
    summary: true,
  };

  const report = (id: string, state: Told) => setStates((s) => ((s[id] ?? "fine") === state ? s : { ...s, [id]: state }));

  const handedOver = (): Prize => ({
    ...(withBadge ? { badge: badgeNow, got: gotNow.trim() } : {}),
    ...(withItem ? { item: prizeItem, amount: Number(prizeAmount) } : {}),
    words: prizeWords.trim(),
  });

  const does = (): Does | null => {
    switch (kind) {
      case "say":
        return { kind, texts: texts.map((s) => s.trim()).filter((s) => s !== "") };
      case "item":
        return { kind, item, amount: Number(amountText), before: before.item.trim(), after: after.item.trim() };
      case "pokemon":
        return { kind, species, level: Number(levelText), before: before.pokemon.trim(), after: after.pokemon.trim() };
      case "heal":
        return { kind, before: before.heal.trim(), after: after.heal.trim(), ...(home ? { home } : {}) };
      case "shop":
        return { kind, goods, before: before.shop.trim(), after: after.shop.trim() };
      case "guard": {
        const asked = condOf(needs);
        return asked && { kind, needs: asked, ...(take && canTake(needs) ? { take } : {}), before: before.guard.trim(), after: after.guard.trim() };
      }
      case "battle":
        return {
          kind,
          fighter: { name: trainerName, pic, class: fighterClass, skill, team: team.map((m): Member => ({ species: m.species, level: Number(m.level) })) },
          sight: onSight ? sight : 0,
          intro: intro.trim(),
          defeat: defeat.trim(),
          after: afterBattle.trim(),
          ...(prize === "none" ? {} : { prize: handedOver() }),
        };
      case "blocks":
        return null;
    }
  };

  /** The blocks someone keeps: the ones they had, or the usual thing they did turned into blocks. */
  const blocks = (id: string): SceneStep[] => {
    if (kind !== "blocks") return had?.scene ?? [];
    if (had && had.scene.length > 0) return had.scene;
    // The mark is the same for the whole game: it carries the place, and a name nobody else there has.
    const alone = !others.some((n) => personName(n).toLowerCase() === typedName.toLowerCase());
    if (hadDoes) return doesToSteps(hadDoes, t("personWizard.mark", { name: alone ? typedName : id, map }), id);
    return [{ type: "say", speaker: null, text: sample("say") }];
  };

  const save = async () => {
    if (!cell) return;
    setBusy(true);
    setError(null);
    try {
      // The file may have changed since the wizard opened: the person goes into what is there now.
      const scenes = await api.readScenes(root, map);
      const id = had?.id ?? personId(typedName, scenes.npcs.map((n) => n.id));
      const npc: Npc = { id, name: typedName, sprite, x: cell.x, y: cell.y, movement, facing, face_player: had?.face_player ?? true, does: does(), scene: blocks(id) };
      const npcs = had ? scenes.npcs.map((n) => (n.id === had.id ? npc : n)) : [...scenes.npcs, npc];
      await api.saveScenes(root, map, { ...scenes, npcs });
      // Saved already: a check that fails is told, but the person is there.
      let found: Issue[] = [];
      try {
        found = await api.checkScenes(root);
      } catch (e) {
        setError(e);
      }
      onSaved(map, npc, found);
      setDone({ npc, issues: found.filter((i) => i.map === map && i.npc === id) });
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = () => {
    setError(null);
    if (step === "summary") void save();
    else setAt(at + 1);
  };

  const title = t(editing ? "personWizard.titleEdit" : "personWizard.title", { name: had ? personName(had) : "" });

  if (done) {
    const mustFix = done.issues.some((i) => i.stops);
    return (
      <Wizard
        guide={step.startsWith("prize") || step === "badge" ? "leader" : KIND_GUIDE[kind]}
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {kind === "blocks" && (
              <button className="primary" onClick={() => onBlocks(map, done.npc.id)}>
                🧩 {t("personWizard.openBlocks")}
              </button>
            )}
            <button className={kind === "blocks" ? "" : "primary"} onClick={onClose}>
              {t("personWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t(editing ? "personWizard.doneEdit" : "personWizard.done", { name: personName(done.npc), map: placeName(map) })}</div>
        {done.issues.length > 0 && (
          <div className={`banner ${mustFix ? "error" : "warn"}`} role="alert">
            <strong>{t(mustFix ? "personWizard.doneIssues" : "build.scenesOdd")}</strong>
            <ul className="issues">
              {done.issues.map((i, n) => (
                <li key={n}>{issueText(i)}</li>
              ))}
            </ul>
          </div>
        )}
        <p className="muted small">{t(kind === "blocks" ? "personWizard.doneBlocks" : "personWizard.doneNote")}</p>
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const [spriteFound, picFound] = [finder(spriteFilter), finder(picFilter)];
  const shownSprites = data.sprites.filter((s) => pictures[s.id] && spriteFound(s.name, s.english));
  const shownPics = (material?.kit.pics ?? []).filter((p) => material?.pictures[p.id] && picFound(p.name, p.english));
  const choosePic = (id: string) => {
    const usual = (which: string) => material?.kit.pics.find((p) => p.id === which)?.class;
    setPic(id);
    // The game's own word for someone who looks like this, unless another was chosen by hand.
    const said = usual(id);
    if (said && (fighterClass === "" || fighterClass === usual(pic))) setFighterClass(said);
  };
  const wordsOf = kind === "shop" || kind === "guard" ? "cosas.person.words" : "personWizard.words";
  const wordFields: { id: string; label: string; help?: string; value: string; set: (v: string) => void }[] =
    kind === "say"
      ? []
      : kind === "battle"
        ? [
            { id: "intro", label: t("personWizard.words.intro"), help: t("personWizard.words.introHelp"), value: intro, set: setIntro },
            { id: "defeat", label: t("personWizard.words.defeat"), help: t("personWizard.words.defeatHelp"), value: defeat, set: setDefeat },
            { id: "afterBattle", label: t("personWizard.words.afterBattle"), help: t("personWizard.words.afterBattleHelp"), value: afterBattle, set: setAfterBattle },
          ]
        : [
            { id: "before", label: t(`${wordsOf}.before.${kind}`), value: before[kind] ?? "", set: (v) => setBefore({ ...before, [kind]: v }) },
            { id: "after", label: t(`${wordsOf}.after.${kind}`), help: t(`${wordsOf}.afterHelp.${kind}`), value: after[kind] ?? "", set: (v) => setAfter({ ...after, [kind]: v }) },
          ];
  const dirs: Dir[] = ["up", "left", "right", "down"];
  const arrows: Record<Dir, string> = { up: "↑", left: "←", right: "→", down: "↓" };

  return (
    <>
      <Wizard
        guide={step.startsWith("prize") || step === "badge" ? "leader" : KIND_GUIDE[kind]}
        title={title}
        step={at}
        total={steps.length}
        wide={step === "spot" || step === "look" || step === "fighterLook" || step === "words" || step === "prizeWords" || step === "summary" ? "extra" : true}
        onClose={onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t(editing ? "personWizard.saveEdit" : "personWizard.save") : undefined}
        nextDisabled={!ready[step]}
        checking={step === "words" || step === "prizeWords" ? Object.values(states).includes("checking") : step === "fighterName" && nameChecking}
        busy={busy}
      >
        {step === "spot" &&
          (view?.name === map ? (
            <>
              <h3>{t("personWizard.askSpot", { map: placeName(map) })}</h3>
              <p className="muted small">{t("personWizard.spotHelp")}</p>
              <TilePicker
                key={view.name}
                plain
                view={view}
                value={cell}
                onPick={setCell}
                figure={pictures[sprite]}
                people={others.map((n) => ({ x: n.x, y: n.y, title: personName(n), image: pictures[n.sprite] }))}
              />
              {cell && taken && <div className="banner error">{t("personWizard.spotTaken", { name: personName(taken) })}</div>}
              {spot === "wall" && !taken && <div className="banner warn">{t("personWizard.spotBlocked")}</div>}
              {spot === "water" && !taken && <div className="banner warn">{t("personWizard.spotWater")}</div>}
              {spot && spot !== "wall" && !taken && beside && <div className="banner warn">{t("personWizard.spotBusy")}</div>}
              {spot === "land" && !taken && !beside && <div className="banner ok">{t("personWizard.spotOk")}</div>}
            </>
          ) : (
            <p className="muted">{t("newMap.loading")}</p>
          ))}

        {step === "look" && (
          <>
            <h3>{t("personWizard.askLook")}</h3>
            <p className="muted small">{t("personWizard.lookHelp")}</p>
            <input
              data-browse
              autoFocus
              placeholder={t("picker.search")}
              value={spriteFilter}
              onChange={(e) => setSpriteFilter(e.target.value)}
              onKeyDown={enterPicks(spriteFilter, shownSprites[0]?.id, sprite, setSprite)}
            />
            <div className="pick-grid look-grid">
              {onDraw && spriteFilter.trim() === "" && (
                <button className="draw-new" id="draw-person" disabled={full?.person} title={full?.person ? t("drawWizard.fresh.fullNow") : undefined} onClick={() => onDraw("person", setSprite)}>
                  <span className="no-picture" aria-hidden>
                    ✏
                  </span>
                  <span>{t(full?.person ? "drawWizard.fresh.fullNow" : "personWizard.drawNew")}</span>
                </button>
              )}
              {shownSprites.map((s) => (
                <button key={s.id} className={s.id === sprite ? "active" : ""} data-sprite={s.id} onClick={() => setSprite(s.id)} title={s.name}>
                  <img className="pixel" src={pictures[s.id]} alt="" />
                  <span>{s.name}</span>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "name" && (
          <>
            <h3>{t("personWizard.askName")}</h3>
            <p className="muted small">{t("personWizard.nameHelp")}</p>
            <div className="person-name">
              {pictures[sprite] && <img className="pixel" src={pictures[sprite]} alt="" />}
              <input
                id="person-name"
                autoFocus
                maxLength={NAME_MAX}
                placeholder={t("personWizard.namePlaceholder")}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </div>
          </>
        )}

        {step === "stance" && (
          <>
            <h3>{t("personWizard.askStance", { name: typedName })}</h3>
            <div className="choices">
              {(["still", "look_around", "wander"] as const).map((m) => (
                <button key={m} className={movement === m ? "choice active" : "choice"} data-movement={m} onClick={() => setMovement(m)}>
                  <strong>{t(`personWizard.stance.${m}`)}</strong>
                  <small className="muted">{t(`personWizard.stance.${m}Help`)}</small>
                </button>
              ))}
            </div>
            {movement === "still" && (
              <div className="row facing">
                <span className="label">{t("personWizard.askFacing")}</span>
                <div className="seg">
                  {dirs.map((d) => (
                    <button key={d} className={facing === d ? "active" : ""} data-facing={d} onClick={() => setFacing(d)} title={t(`blocks.dirs.${d}`)}>
                      {arrows[d]} {t(`blocks.dirs.${d}`)}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </>
        )}

        {step === "does" && (
          <>
            <h3>{t("personWizard.askDoes", { name: typedName })}</h3>
            <div className="choices">
              {KINDS.map(({ kind: k, icon }) => (
                <button key={k} className={kind === k ? "choice active" : "choice"} data-kind={k} disabled={k === "battle" && noRoom && kind !== "battle"} onClick={() => setKind(k)}>
                  <strong>
                    {icon} {kindText(k)}
                  </strong>
                  <small className="muted">{kindText(k, "Help")}</small>
                </button>
              ))}
            </div>
            {kind === "blocks" && hadDoes?.kind === "battle" && <div className="banner warn">{t("personWizard.blocksNoFighter", { name: hadDoes.fighter.name })}</div>}
            {noRoom && <div className="banner warn">{t(trainerRoom === 0 ? "personWizard.noTrainers" : "personWizard.noRoom", { n: trainerRoom })}</div>}
            {!ready.does && kind !== "battle" && <div className="banner error">{t("cosas.room.none")}</div>}
            {!noRoom && kind === "battle" && <p className="muted small">{t("personWizard.room", { used: fighters, n: trainerRoom })}</p>}
          </>
        )}

        {step === "gift" && kind === "item" && (
          <>
            <h3>{t("personWizard.askItem", { name: typedName })}</h3>
            <div className="row">
              <button id="pick-item" className={item ? "" : "primary"} onClick={() => setPicking("item")}>
                {item ? named("items", item) : t("personWizard.pickItem")}
              </button>
              <label>
                {t("personWizard.amount")} <input className="amount" inputMode="numeric" value={amountText} onChange={(e) => setAmountText(e.target.value)} />
              </label>
              {!amountOk && <span className="error-text small">{t("personWizard.amountLimit")}</span>}
            </div>
            <p className="muted small">{t("personWizard.onceHelp")}</p>
          </>
        )}

        {step === "gift" && kind === "pokemon" && (
          <>
            <h3>{t("personWizard.askPokemon", { name: typedName })}</h3>
            <div className="row">
              <button id="pick-species" className={species ? "" : "primary"} onClick={() => setPicking("species")}>
                {species ? named("species", species) : t("startWizard.monPick")}
              </button>
              <label>
                {t("startWizard.monLevel")} <input className="amount" inputMode="numeric" value={levelText} onChange={(e) => setLevelText(e.target.value)} />
              </label>
              {!levelOk(levelText) && <span className="error-text small">{t("startWizard.monLevelLimit")}</span>}
            </div>
            <p className="muted small">{t("personWizard.onceHelp")}</p>
          </>
        )}

        {step === "fighterLook" && (
          <>
            <h3>{t("personWizard.askFighterLook", { name: typedName })}</h3>
            <p className="muted small">{t("personWizard.fighterLookHelp")}</p>
            {material ? (
              <>
                <input
                  data-browse
                  autoFocus
                  placeholder={t("picker.search")}
                  value={picFilter}
                  onChange={(e) => setPicFilter(e.target.value)}
                  onKeyDown={enterPicks(picFilter, shownPics[0]?.id, pic, choosePic)}
                />
                <div className="pick-grid fighter-grid">
                  {onDraw && picFilter.trim() === "" && (
                    <button
                      className="draw-new"
                      id="draw-trainer"
                      disabled={full?.trainer}
                      title={full?.trainer ? t("drawWizard.fresh.fullNow") : undefined}
                      onClick={() =>
                        onDraw("trainer", (id) => {
                          // Asked for again, with the new one.
                          setMaterial(null);
                          setPic(id);
                        })
                      }
                    >
                      <span className="no-picture" aria-hidden>
                        ✏
                      </span>
                      <span>{t(full?.trainer ? "drawWizard.fresh.fullNow" : "personWizard.drawNewTrainer")}</span>
                    </button>
                  )}
                  {shownPics.map((p) => (
                    <button
                      key={p.id}
                      className={p.id === pic ? "active" : ""}
                      data-pic={p.id}
                      title={p.name}
                      onClick={() => choosePic(p.id)}
                    >
                      <img className="pixel" src={material.pictures[p.id]} alt="" />
                      <span>{p.name}</span>
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <p className="muted">{t("newMap.loading")}</p>
            )}
          </>
        )}

        {step === "fighterName" && material && (
          <>
            <h3>{t("personWizard.askFighterName")}</h3>
            <p className="muted small">{t("personWizard.fighterNameHelp", { max: TRAINER_NAME_MAX })}</p>
            <div className="fighter-card">
              {material.pictures[pic] && <img className="pixel" src={material.pictures[pic]} alt="" />}
              <div>
                <input id="fighter-name" autoFocus maxLength={TRAINER_NAME_MAX + 4} placeholder={t("personWizard.fighterNamePlaceholder")} value={fighterName} onChange={(e) => setFighterName(e.target.value)} />
                {[...trainerName].length > TRAINER_NAME_MAX && <p className="error-text small">{t("personWizard.fighterNameLong", { max: TRAINER_NAME_MAX })}</p>}
                {nameBad && <p className="error-text small">{t("text.bad", { c: nameBad })}</p>}
                <label>
                  {t("personWizard.askClass")}
                  <select id="fighter-class" value={fighterClass} onChange={(e) => setFighterClass(e.target.value)}>
                    {fighterClass === "" && <option value="">{t("personWizard.pickClass")}</option>}
                    {oncePerName(material.kit.classes, fighterClass).map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>
                </label>
                <button className="small" id="fighter-new-class" onClick={() => setNewClass(true)}>
                  {t("mundo.openClass")}
                </button>
                <p className="muted small">{t("personWizard.classHelp")}</p>
                {trainerNameOk && fighterClass && (
                  <p className="fighter-says">
                    {t("personWizard.inBattle")} <strong>{classSaid(fighterClass)} {trainerName}</strong>
                  </p>
                )}
              </div>
            </div>
          </>
        )}

        {step === "team" && (
          <>
            <h3>{t("personWizard.askTeam", { name: trainerName })}</h3>
            <p className="muted small">{t("personWizard.teamHelp", { max: TEAM_MAX })}</p>
            <ol className="team">
              {team.map((m, i) => (
                <li key={i}>
                  <button className={m.species ? "" : "primary"} data-member={i} onClick={() => setPicking(i)}>
                    {m.species ? named("species", m.species) : t("startWizard.monPick")}
                  </button>
                  <label>
                    {t("startWizard.monLevel")}{" "}
                    <input className="amount" inputMode="numeric" value={m.level} onChange={(e) => setTeam(team.map((x, j) => (j === i ? { ...x, level: e.target.value } : x)))} />
                  </label>
                  {!levelOk(m.level) && <span className="error-text small">{t("startWizard.monLevelLimit")}</span>}
                  {team.length > 1 && (
                    <button className="small ghost" onClick={() => setTeam(team.filter((_, j) => j !== i))}>
                      {t("personWizard.teamRemove")}
                    </button>
                  )}
                </li>
              ))}
            </ol>
            {team.length < TEAM_MAX && (
              <div>
                <button className="small" id="team-add" onClick={() => setTeam([...team, { species: "", level: team[team.length - 1]?.level ?? "5" }])}>
                  + {t("personWizard.teamAdd")}
                </button>
              </div>
            )}
          </>
        )}

        {step === "words" && kind === "say" && (
          <>
            <h3>{t("personWizard.askSay", { name: typedName })}</h3>
            <p className="muted small">{t("personWizard.sayHelp")}</p>
            <div className="say-list">
              {texts.map((text, i) => (
                <TalkField
                  key={i}
                  root={root}
                  id={`say-${i}`}
                  label={t(texts.length === 1 ? "personWizard.sayOne" : "personWizard.sayN", { n: i + 1 })}
                  value={text}
                  autoFocus={i === 0}
                  onChange={(v) => setTexts(texts.map((x, j) => (j === i ? v : x)))}
                  onTold={report}
                  extra={
                    texts.length > 1 ? (
                      <button className="small ghost" onClick={() => setTexts(texts.filter((_, j) => j !== i))}>
                        {t("personWizard.sayRemove")}
                      </button>
                    ) : undefined
                  }
                />
              ))}
            </div>
            {texts.length < TEXTS_MAX && (
              <div>
                <button className="small" id="say-add" onClick={() => setTexts([...texts, ""])}>
                  + {t("personWizard.sayAdd")}
                </button>
              </div>
            )}
          </>
        )}

        {step === "words" && kind !== "say" && (
          <>
            <h3>{t("personWizard.askWords", { name: kind === "battle" ? trainerName : typedName })}</h3>
            {wordFields.map((f, i) => (
              <TalkField key={`${kind}-${f.id}`} root={root} id={`${kind}-${f.id}`} label={f.label} help={f.help} value={f.value} autoFocus={i === 0} onChange={f.set} onTold={report} />
            ))}
          </>
        )}

        {step === "when" && (
          <>
            <h3>{t("personWizard.askWhen", { name: trainerName })}</h3>
            <div className="choices">
              <button className={onSight ? "choice active" : "choice"} data-when="sight" onClick={() => setOnSight(true)}>
                <strong>👀 {t("personWizard.when.sight")}</strong>
                <small className="muted">{t("personWizard.when.sightHelp")}</small>
              </button>
              <button className={!onSight ? "choice active" : "choice"} data-when="talk" onClick={() => setOnSight(false)}>
                <strong>💬 {t("personWizard.when.talk")}</strong>
                <small className="muted">{t("personWizard.when.talkHelp")}</small>
              </button>
            </div>
            {onSight && (
              <div className="row facing">
                <span className="label">{t("personWizard.askSight")}</span>
                <div className="seg">
                  {[1, 2, 3, 4, 5, 6, 7].map((n) => (
                    <button key={n} className={sight === n ? "active" : ""} data-sight={n} onClick={() => setSight(n)}>
                      {n}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {onSight && <p className="muted small">{t(movement === "still" ? "personWizard.sightStill" : "personWizard.sightMoving", { dir: t(`personWizard.toward.${facing}`) })}</p>}
          </>
        )}

        {step === "skill" && (
          <>
            <h3>{t("personWizard.askSkill", { name: trainerName })}</h3>
            <div className="choices">
              {(["easy", "normal", "hard"] as const).map((s) => (
                <button key={s} className={skill === s ? "choice active" : "choice"} data-skill={s} onClick={() => setSkill(s)}>
                  <strong>{t(`personWizard.skill.${s}`)}</strong>
                  <small className="muted">{t(`personWizard.skill.${s}Help`)}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "goods" && (
          <>
            <h3>{t("cosas.goods.ask", { name: typedName })}</h3>
            <p className="muted small">{t("cosas.goods.help")}</p>
            <GoodsField root={root} data={data} goods={goods} onChange={setGoods} onError={setError} />
          </>
        )}

        {step === "needs" && (
          <>
            <h3>{t("cosas.needs.ask")}</h3>
            <NeedsField root={root} data={data} needs={needs} onChange={setNeeds} marks={marks} onError={setError} />
            {canTake(needs) && (
              <label className="radio">
                <input type="checkbox" id="needs-take" checked={take} onChange={(e) => setTake(e.target.checked)} />
                {t("cosas.needs.take")}
              </label>
            )}
            <p className="muted small">{t("cosas.needs.guardHelp")}</p>
          </>
        )}

        {step === "home" && (
          <>
            <h3>{t("cosas.home.ask")}</h3>
            <div className="choices">
              {([true, false] as const).map((yes) => (
                <button key={String(yes)} className={home === yes ? "choice active" : "choice"} data-home={String(yes)} onClick={() => setHome(yes)}>
                  <strong>{t(yes ? "cosas.home.yes" : "cosas.home.no")}</strong>
                  <small className="muted">{t(yes ? "cosas.home.yesHelp" : "cosas.home.noHelp")}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "prize" && (
          <>
            <h3>{t("cosas.prize.ask", { name: trainerName })}</h3>
            <p className="muted small">{t("cosas.prize.help")}</p>
            <div className="choices">
              {(["none", "badge", "item", "both"] as const).map((p) => (
                <button key={p} className={prize === p ? "choice active" : "choice"} data-prize={p} onClick={() => setPrize(p)}>
                  <strong>{t(`cosas.prize.${p}`)}</strong>
                  <small className="muted">{t(`cosas.prize.${p}Help`)}</small>
                </button>
              ))}
            </div>
            {!ready.prize && <div className="banner error">{t("cosas.room.none")}</div>}
          </>
        )}

        {step === "badge" && (
          <>
            <h3>{t("cosas.badge.ask")}</h3>
            <BadgePick badges={badges} value={badgeNow} onPick={setBadge} given={givers} brings />
            <p className="muted small">{t("cosas.badge.help")}</p>
          </>
        )}

        {step === "prizeItem" && (
          <>
            <h3>{t("cosas.prize.askItem", { name: trainerName })}</h3>
            <div className="row">
              <button id="pick-prize" className={prizeItem ? "" : "primary"} onClick={() => setPicking("prize")}>
                {prizeItem ? named("items", prizeItem) : t("personWizard.pickItem")}
              </button>
              <label>
                {t("personWizard.amount")} <input className="amount" inputMode="numeric" value={prizeAmount} onChange={(e) => setPrizeAmount(e.target.value)} />
              </label>
              {!prizeAmountOk && <span className="error-text small">{t("personWizard.amountLimit")}</span>}
            </div>
            <p className="muted small">{t("cosas.prize.itemNote")}</p>
          </>
        )}

        {step === "prizeWords" && (
          <>
            <h3>{t("cosas.prize.askWords", { name: trainerName })}</h3>
            <TalkField root={root} id="prize-words" label={t("cosas.prize.words")} help={t("cosas.prize.wordsHelp")} value={prizeWords} autoFocus onChange={setPrizeWords} onTold={report} />
            {withBadge && <TalkField root={root} id="prize-got" label={t("cosas.prize.got")} help={t("cosas.prize.gotHelp")} value={gotNow} onChange={setGot} onTold={report} />}
          </>
        )}

        {step === "summary" && cell && (
          <>
            <h3>{t("personWizard.summary")}</h3>
            <div className="with-preview">
              <dl className="summary">
                <dt>{t("personWizard.sumWho")}</dt>
                <dd className="sum-who">
                  {pictures[sprite] && <img className="pixel" src={pictures[sprite]} alt="" />} {typedName}
                </dd>
                <dt>{t("personWizard.sumWhere")}</dt>
                <dd>{placeName(map)}</dd>
                <dt>{t("personWizard.sumStance")}</dt>
                <dd>{movement === "still" ? t("personWizard.sumStill", { dir: t(`personWizard.toward.${facing}`) }) : t(`personWizard.stance.${movement}`)}</dd>
                <dt>{t("personWizard.sumDoes")}</dt>
                <dd>{kind === "blocks" ? t("personWizard.does.blocks") : doesLine({ id: "", sprite, x: 0, y: 0, movement, facing, face_player: true, does: does(), scene: [] }, data)}</dd>
                {kind === "battle" && (
                  <>
                    <dt>{t("personWizard.sumFighter")}</dt>
                    <dd>
                      {classOf(fighterClass)} {trainerName} · {t(`personWizard.skill.${skill}`)}
                    </dd>
                    <dt>{t("personWizard.sumTeam")}</dt>
                    <dd>{team.map((m) => t("startWizard.sumMonValue", { name: named("species", m.species), level: Number(m.level) })).join(" · ")}</dd>
                    <dt>{t("personWizard.sumWhen")}</dt>
                    <dd>{onSight ? t("personWizard.sumSight", { n: sight }) : t("personWizard.when.talk")}</dd>
                  </>
                )}
              </dl>
              {view && (
                <figure className="map-preview start-preview">
                  <div className="start-stage">
                    <img className="pixel" src={view.imagen} alt={placeName(map)} />
                    <span className="start-dot" style={{ left: `${((cell.x + 0.5) / view.width) * 100}%`, top: `${((cell.y + 0.5) / view.height) * 100}%` }} />
                  </div>
                </figure>
              )}
            </div>
            <p className="muted small">{t("personWizard.noteTest")}</p>
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking !== null && (
        <Picker
          title={t(picking === "item" || picking === "prize" ? "personWizard.pickItem" : "startWizard.monPick")}
          items={(picking === "item" || picking === "prize" ? data.items : data.species).map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value={picking === "item" ? item : picking === "prize" ? prizeItem : picking === "species" ? species : (team[picking]?.species ?? "")}
          onPick={(id) => {
            if (picking === "item") setItem(id);
            else if (picking === "prize") setPrizeItem(id);
            else if (picking === "species") setSpecies(id);
            else setTeam(team.map((m, j) => (j === picking ? { ...m, species: id } : m)));
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
      {newClass && (
        <ClassWizard
          root={root}
          editing={null}
          letters={CLASS_LETTERS}
          onClose={() => setNewClass(false)}
          onSaved={(kept) => {
            // Asked for again, with the new one.
            setMaterial(null);
            setFighterClass(kept.id);
          }}
        />
      )}
    </>
  );
}
