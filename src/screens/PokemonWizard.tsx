import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  isForgeError,
  type Abilities,
  type Choice,
  type Cry,
  type GameData,
  type MonKit,
  type MonModel,
  type MonSeen,
  type MonShown,
  type Monster,
  type MonsView,
  type Stats,
} from "../lib/api";
import {
  breaksSaves,
  fromTenths,
  HEAVIEST,
  movesOf,
  movesProblem,
  MOVES_MAX,
  NAME_MAX,
  newTurn,
  NO_ABILITY,
  PARTS,
  partsOf,
  pressType,
  rowsOf,
  sameWords,
  sizeReady,
  startingAs,
  stepOfIssue,
  stepsOf,
  strength,
  TALLEST,
  toTenths,
  total,
  turnMade,
  turnOf,
  turnReady,
  type Look,
  type MonStep,
  type MoveRow,
  type TurnRow,
  whole,
} from "../lib/pokemon";
import { CATCHES, changeOf, GAME_PARTS, gamePartsOf, gameRows, gameStepOf, gameSteps, MAX_CATCH, MAX_EXP, ownParts, type GameJob, type GamePart } from "../lib/gameMon";
import { confirmAsk } from "../lib/ask";
import { asPng } from "../lib/image";
import { enterPicks, finder } from "../lib/search";
import { NumberAsk, TickAsk } from "../components/Asks";
import { cryDraft, cryFrom, cryReady, type CryDraft } from "../lib/sound";
import CryAsk from "../components/CryAsk";
import ErrorBox from "../components/ErrorBox";
import Picker, { type PickItem } from "../components/Picker";
import Wizard from "../components/Wizard";
import { useChecked, useTextCheck } from "../components/useChecked";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  mons: MonsView;
  /** The one being changed, or `null` for a new one. */
  editing: Monster | null;
  /** The cry it has been given, if any, and whether this engine can take new ones. */
  cry: Cry | null;
  cries: boolean;
  /** What has to be mended of it, if that is why it is being changed. */
  fix?: string;
  /** It has been opened to draw it: that is how it looks, unless something else is answered. */
  draw?: boolean;
  /** One of the game's is changed instead of one of the person's. */
  game?: GameJob;
  onClose: () => void;
  onSaved: (kept: Monster) => void;
  /** The person wants to draw it now. */
  onDraw: (kept: Monster) => void;
}

const LIMIT = 200;
const STATS = ["hp", "attack", "defense", "spAttack", "spDefense", "speed"] as const;
const SLOTS = ["usual", "second", "hidden"] as const;
const WAYS = ["level", "item", "friendship", "trade"] as const;
const LOOKS: Look[] = ["same", "dyed", "own", "hand"];
/** The turn of the colours offered first: the opposite ones. */
const OPPOSITE = 180;

interface DexRow {
  category: string;
  height: string;
  weight: string;
  text: string;
}

interface Picked {
  name: string;
  data: string;
}

/** What is being picked from a list over the wizard. */
type Picking = { what: "ability"; at: number } | { what: "move"; at: number } | { what: "species" | "stone"; at: number | "from" } | null;

/** How a Pokémon looks in a battle and in the menus. */
export function MonFaces({ seen, shiny }: { seen: MonSeen; shiny?: string }) {
  return (
    <div className="mon-faces">
      <figure>
        <img className="pixel" src={seen.front} width={128} height={128} alt="" />
        <figcaption>{t("monWizard.faces.front")}</figcaption>
      </figure>
      <figure>
        <img className="pixel" src={seen.back} width={128} height={128} alt="" />
        <figcaption>{t("monWizard.faces.back")}</figcaption>
      </figure>
      {shiny && (
        <figure>
          <img className="pixel" src={shiny} width={128} height={128} alt="" />
          <figcaption>{t("monWizard.faces.shiny")}</figcaption>
        </figure>
      )}
      <figure>
        <img className="pixel" src={seen.icon} width={64} height={64} alt="" />
        <figcaption>{t("monWizard.faces.icon")}</figcaption>
      </figure>
    </div>
  );
}

/**
 * «Pokémon nuevo»: a Pokémon that starts out as one of the game's. Its name, who it is like and how it looks, and
 * then only what the person wants to change of it.
 */
export default function PokemonWizard({ root, data, mons, editing, cry, cries, fix, draw, game, onClose, onSaved, onDraw }: Props) {
  const [at, setAt] = useState(0);
  /** Of one of the game's: how everything is now, whether it has been changed or not. */
  const [its] = useState(() => game && gameRows(game));
  const [catching, setCatching] = useState(its?.catch ?? "");
  const [giving, setGiving] = useState(its?.exp ?? "");
  const [kit, setKit] = useState<MonKit | null>(null);
  const [name, setName] = useState(its?.name ?? editing?.name ?? "");
  const [base, setBase] = useState(game?.id ?? editing?.base ?? "");
  const [query, setQuery] = useState("");
  /** The Pokémon it is like, once read. */
  const [like, setLike] = useState<{ id: string; model: MonModel; shown: MonShown } | null>(null);
  const drawn = !!editing?.hand?.battle;
  const [look, setLook] = useState<Look>(drawn || draw ? "hand" : (editing?.look.kind ?? "same"));
  const [turn, setTurn] = useState<number | null>(editing?.look.kind === "dyed" ? editing.look.turn : null);
  const [shiny, setShiny] = useState<number | null>(editing && editing.look.kind !== "same" ? editing.look.shiny : null);
  const [front, setFront] = useState<Picked | null>(null);
  const [back, setBack] = useState<Picked | null>(null);
  const [behind, setBehind] = useState(editing?.look.kind === "own" && editing.look.back);
  const [own, setOwn] = useState<MonShown | null>(null);
  /** The last ones that could be used: one that cannot does not take their place. */
  const good = useRef<{ front: Picked | null; back: Picked | null }>({ front: null, back: null });
  const [parts, setParts] = useState<Set<GamePart>>(
    () => new Set<GamePart>(game ? gamePartsOf(game.now) : [...(editing ? partsOf(editing) : []), ...(cry ? (["cry"] as const) : [])]),
  );
  const [called, setCalled] = useState<CryDraft>(() => cryDraft(cry ?? undefined));
  const [types, setTypes] = useState<string[] | null>(its?.types ?? editing?.types ?? null);
  const [stats, setStats] = useState<Stats | null>(its?.stats ?? editing?.stats ?? null);
  const [abilities, setAbilities] = useState<Abilities | null>(its?.abilities ?? editing?.abilities ?? null);
  const [moves, setMoves] = useState<MoveRow[] | null>(its?.moves ?? (editing?.moves ? rowsOf(editing.moves) : null));
  const [evolves, setEvolves] = useState<TurnRow[]>(() => its?.evolves ?? (editing?.evolves ?? []).map(turnOf));
  const [from, setFrom] = useState<TurnRow | null>(editing?.from ? turnOf(editing.from) : null);
  const [dex, setDex] = useState<DexRow | null>(
    its ? its.dex : editing?.dex ? { ...editing.dex, height: fromTenths(editing.dex.height), weight: fromTenths(editing.dex.weight) } : null,
  );
  const [picking, setPicking] = useState<Picking>(null);
  const [reading, setReading] = useState(false);
  const [pickError, setPickError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [made, setMade] = useState<{ mon: Monster; seen: MonSeen } | null>(null);
  const frontInput = useRef<HTMLInputElement>(null);
  const backInput = useRef<HTMLInputElement>(null);

  /** What there is of it in the project: a new one, once it is saved, is no longer new if something else fails. */
  const there = useRef(editing);

  const stepsNow = () => (game ? gameSteps(parts) : stepsOf(look, ownParts(parts), called.how));
  const steps = stepsNow();
  const step = steps[Math.min(at, steps.length - 1)];
  const goTo = (s: MonStep) => setAt(Math.max(0, stepsNow().indexOf(s)));

  // Opened from what is wrong with it, the wizard starts there.
  useEffect(() => {
    if (fix) goTo(game ? gameStepOf(fix) : stepOfIssue(fix, false));
  }, []);

  useEffect(() => {
    let live = true;
    api
      .monKit(root)
      .then((k) => live && setKit(k))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root]);

  // The Pokémon it is like: its drawing, and what the parts that are going to be changed start out as.
  useEffect(() => {
    if (!base || like?.id === base) return;
    let live = true;
    setPickError(null);
    api
      .monModel(root, base)
      .then(({ model, shown }) => {
        if (!live) return;
        const [old, now] = [like && startingAs(like.model), startingAs(model)];
        const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
        // What was only as in the one chosen before follows the new one; what the person has changed stays.
        const follow = <K extends keyof typeof now>(key: K, mine: (typeof now)[K] | null) => (!mine || (old && same(mine, old[key])) ? now[key] : mine);
        setTypes((v) => follow("types", v));
        setStats((v) => follow("stats", v));
        setAbilities((v) => follow("abilities", v));
        setMoves((v) => follow("moves", v));
        setDex((v) => follow("dex", v));
        setLike({ id: base, model: game?.was ?? model, shown });
      })
      .catch((e) => live && setPickError(e));
    return () => {
      live = false;
    };
  }, [root, base, like]);

  // The person's drawings as the game will show them.
  const kept = editing?.look.kind === "own" ? editing.id : null;
  useEffect(() => {
    if (look !== "own" || (!front && !kept)) return;
    // The one from behind may not have been picked yet: the one in front is seen all the same.
    let live = true;
    setReading(true);
    api
      .monPreview(root, kept, front?.data ?? null, back?.data ?? null, behind)
      .then((s) => {
        if (!live) return;
        good.current = { front, back };
        setOwn(s);
      })
      .catch((e) => {
        if (!live) return;
        setPickError(e);
        // The one that cannot be used is the last one picked: there stays what there was, with the reason.
        if (step === "behind") setBack(good.current.back);
        else {
          setFront(good.current.front);
          setOwn(null);
        }
      })
      .finally(() => live && setReading(false));
    return () => {
      live = false;
    };
  }, [root, look, front, back, behind, kept]);

  // A letter the game cannot write is told as soon as it is typed.
  const nameCheck = useTextCheck(root, name);
  const mark = /["\\{}$]/.exec(name)?.[0];
  const oddName = name.trim() === "" ? null : (mark ?? nameCheck.found?.bad_char ?? null);
  const nameChecking = name.trim() !== "" && !mark && !nameCheck.settled;

  const saying = dex?.text ?? "";
  const { found: lines, settled: linesSettled } = useChecked(saying, () => api.dexText(root, saying));

  const pickFile = async (which: "front" | "back", file: File | undefined) => {
    if (!file) return;
    setPickError(null);
    try {
      const picked = { name: file.name, data: await asPng(file, { big: "pokemon_art_big", bad: "pokemon_art_bad" }) };
      if (which === "front") {
        setOwn(null);
        setFront(picked);
      } else setBack(picked);
    } catch (e) {
      setPickError(e);
    } finally {
      for (const input of [frontInput, backInput]) if (input.current) input.current.value = "";
    }
  };

  const bases = useMemo(() => new Set(kit?.bases ?? []), [kit]);
  const found = useMemo(() => {
    const is = finder(query);
    const all = data.species.filter((c) => bases.has(c.id) && is(c.name, c.english, c.id));
    return { list: all.slice(0, LIMIT), total: all.length };
  }, [data.species, bases, query]);

  const named = (list: readonly Choice[] | undefined, id: string) => list?.find((c) => c.id === id)?.name ?? "";
  const baseName = named(data.species, base);
  const me = game?.id ?? (editing ? `SPECIES_FORGE_${editing.id}` : "");
  const typeName = (id: string) => named(kit?.types, id);
  const title = game ? t("datos.mons.titleEdit", { name: game.was.name }) : editing ? t("monWizard.titleEdit", { name: editing.name }) : t("monWizard.title");

  /** What is going to be drawn by hand is what it already is, and not the one it is like. */
  const asItIs = look === "hand" && !!editing && (drawn || editing.look.kind !== "same");
  /** The colours it has under what is going to be drawn, now that it is like another one. */
  const under = asItIs && !drawn && editing.look.kind === "dyed" && editing.base !== base ? editing.look : null;
  const dyed = under ?? (look === "dyed" ? { turn, shiny } : null);
  /** How it looks with what has been chosen so far. */
  const seen = ((): MonSeen | null => {
    if (asItIs && !under) return mons.faces[editing.id] ?? null;
    if (look === "own") return own?.seen ?? null;
    if (!like || like.id !== base) return null;
    const tint = dyed && like.shown.tints.find((x) => x.turn === dyed.turn);
    return tint ? { ...tint, shiny: "" } : like.shown.seen;
  })();
  /** The drawings to choose the colours of the shiny one from. */
  const shinyTints = (() => {
    const shown = look === "own" ? own : like?.shown;
    if (!shown) return [];
    const plain = dyed ? [{ turn: 0, front: shown.seen.front }] : [];
    return [...plain, ...shown.tints].filter((x) => !dyed || x.turn !== dyed.turn);
  })();
  const shinySeen = asItIs && !under ? seen?.shiny : !dyed && look !== "own" ? like?.shown.seen.shiny : shinyTints.find((x) => x.turn === (dyed ?? { shiny }).shiny)?.front;

  const wrongMoves = moves ? movesProblem(moves) : null;
  const height = toTenths(dex?.height ?? "");
  const weight = toTenths(dex?.weight ?? "");
  const sized = sizeReady(height, TALLEST, like?.model.dex.height) && sizeReady(weight, HEAVIEST, like?.model.dex.weight);
  const tooLong = !!lines && lines.lines.length > lines.most && !sameWords(saying, like?.model.dex.text);
  const dexReady = !!dex && dex.category.trim() !== "" && sized && dex.text.trim() !== "" && (!linesSettled || !lines || (!tooLong && !lines.bad_char));

  const ready: Record<MonStep, boolean> = {
    name: name.trim() !== "" && (nameChecking || !oddName),
    base: !!like && like.id === base,
    look: true,
    tint: turn !== null,
    drawing: !!own && !reading,
    behind: !reading && (!behind || !!back || (editing?.look.kind === "own" && editing.look.back)),
    shiny: shiny !== null && shinyTints.some((x) => x.turn === shiny),
    parts: true,
    types: !!types && types.length > 0,
    stats: true,
    abilities: !!abilities && abilities[0] !== NO_ABILITY,
    moves: !!moves && !wrongMoves,
    evolves: evolves.every(turnReady),
    from: !from || turnReady(from),
    dex: dexReady,
    catch: whole(catching, 1, MAX_CATCH) !== null,
    exp: whole(giving, 1, MAX_EXP) !== null,
    ...cryReady(called),
    summary: true,
  };

  const monster = (): Monster => ({
    id: there.current?.id ?? "",
    slot: there.current?.slot ?? 0,
    name: name.trim(),
    base,
    // Drawn by hand, what there is under it stays: the rest of its drawings go by it.
    look: look === "hand" ? (editing?.look ?? { kind: "same" }) : look === "same" ? { kind: "same" } : look === "dyed" ? { kind: "dyed", turn: turn ?? 0, shiny: shiny ?? 0 } : { kind: "own", shiny: shiny ?? 0, back: behind },
    ...(editing?.hand ? { hand: { ...editing.hand, battle: look === "hand" && drawn } } : {}),
    ...(parts.has("types") && types ? { types } : {}),
    ...(parts.has("stats") && stats ? { stats } : {}),
    ...(parts.has("abilities") && abilities ? { abilities } : {}),
    ...(parts.has("moves") && moves ? { moves: movesOf(moves) } : {}),
    ...(parts.has("evolution") ? { evolves: evolves.map(turnMade), ...(from ? { from: turnMade(from) } : {}) } : {}),
    ...(parts.has("dex") && dex ? { dex: { category: dex.category.trim(), height: height ?? 0, weight: weight ?? 0, text: dex.text.trim().replace(/\s+/g, " ") } } : {}),
  });

  const next = async () => {
    setError(null);
    setPickError(null);
    if (step === "look" && drawn && look !== "hand" && !(await confirmAsk(t("monWizard.look.handLost", { name: editing.name })))) return;
    if (step === "look" && look !== "same" && look !== "hand") {
      if (turn === null) setTurn(OPPOSITE);
      if (shiny === null) setShiny(look === "dyed" ? 0 : OPPOSITE);
    }
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      if (game && its) {
        const rows = { ...its, name, types: types ?? its.types, stats: stats ?? its.stats, abilities: abilities ?? its.abilities, moves: moves ?? its.moves, evolves, dex: dex ?? its.dex, catch: catching, exp: giving };
        const now = await api.changeGameMon(root, game.id, { ...changeOf(parts, rows), ...(game.now.motion ? { motion: game.now.motion } : {}) });
        onSaved(monster());
        if (seen) return setMade({ mon: { ...monster(), name: now.name ?? game.was.name }, seen: { ...seen, shiny: shinySeen ?? "" } });
        return onClose();
      }
      const kept = await api.saveMon(root, monster(), look === "own" ? (front?.data ?? null) : null, look === "own" && behind ? (back?.data ?? null) : null);
      there.current = kept;
      const from = parts.has("cry") ? cryFrom(called, base) : null;
      if (from) await api.saveCry(root, `SPECIES_FORGE_${kept.id}`, from, from.kind === "own" ? (called.file?.data ?? null) : null);
      else if (cry) await api.removeCry(root, `SPECIES_FORGE_${kept.id}`);
      onSaved(kept);
      if (seen) setMade({ mon: kept, seen: { ...seen, shiny: shinySeen ?? "" } });
      else onClose();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (made) {
    return (
      <Wizard
        guide={game ? "gameMon" : "mon"}
        title={title}
        step={null}
        total={steps.length}
        wide
        onClose={onClose}
        footer={
          <>
            <button className={look === "hand" ? "" : "primary"} onClick={onClose}>
              {t("monWizard.finish")}
            </button>
            {look === "hand" && (
              <button className="primary" id="mon-draw" onClick={() => onDraw(made.mon)}>
                ✏ {t(drawn ? "monWizard.drawMore" : "monWizard.drawNow")}
              </button>
            )}
          </>
        }
      >
        <div className="banner ok">{t(game ? (parts.size === 0 ? "datos.mons.doneOriginal" : "datos.mons.done") : editing ? "monWizard.changed" : "monWizard.done", { name: made.mon.name })}</div>
        <MonFaces seen={made.seen} shiny={made.seen.shiny} />
        {look === "hand" && !drawn && <p>{t(asItIs ? "monWizard.doneHandAsIs" : "monWizard.doneHand", { base: baseName })}</p>}
        <p>{t(game ? "datos.mons.everywhere" : "monWizard.whereNow")}</p>
      </Wizard>
    );
  }

  /** What the core finds wrong when it is saved, in words and with the way to its question. */
  const refused = isForgeError(error) && error.code === "pokemon_invalid" ? /^(\S+) ?(.*)$/.exec(error.detail) : null;

  const tints = (list: { turn: number; front: string }[], chosen: number | null, pick: (turn: number) => void) => (
    <div className="mon-tints">
      {list.map((x) => (
        <button key={x.turn} className={x.turn === chosen ? "active" : ""} data-turn={x.turn} aria-pressed={x.turn === chosen} onClick={() => pick(x.turn)}>
          <img className="pixel" src={x.front} width={96} height={96} alt="" />
        </button>
      ))}
    </div>
  );

  const typeChip = (id: string) => (
    <span key={id} className="type-chip" data-type={id}>
      {typeName(id)}
    </span>
  );

  const turnRow = (row: TurnRow, at: number | "from", change: (r: TurnRow) => void, remove?: () => void) => (
    <div className="mon-turn" key={at}>
      <button onClick={() => setPicking({ what: "species", at })}>{row.species ? named(data.species, row.species) : t("monWizard.evolves.pick")}</button>
      <select value={row.game ? "game" : row.kind} aria-label={t("monWizard.evolves.how")} onChange={(e) => change(e.target.value === "game" ? { ...row, game: true } : { ...row, game: false, kind: e.target.value as TurnRow["kind"] })}>
        {game?.was.turns.some((x) => !x.how && x.species === row.species) && <option value="game">{t("datos.mons.ownWay")}</option>}
        {WAYS.map((w) => (
          <option key={w} value={w}>
            {t(`monWizard.evolves.ways.${w}`)}
          </option>
        ))}
      </select>
      {!row.game && row.kind === "level" && (
        <input className="amount" inputMode="numeric" aria-label={t("monWizard.evolves.ways.level")} value={row.level} onChange={(e) => change({ ...row, level: e.target.value })} />
      )}
      {!row.game && row.kind === "item" && <button onClick={() => setPicking({ what: "stone", at })}>{row.item ? named(data.items, row.item) : t("monWizard.evolves.pickItem")}</button>}
      {remove && (
        <button className="small ghost" onClick={remove}>
          {t("monWizard.remove")}
        </button>
      )}
    </div>
  );

  /** A line for each thing of its own, for the last screen. */
  const summary = (): [string, string][] => {
    const out: [string, string][] = game
      ? []
      : [
          [t("monWizard.summary.like"), baseName],
          [t("monWizard.summary.look"), t(`monWizard.look.${look}`, { base: baseName })],
        ];
    if (parts.has("name")) out.push([t("datos.mons.part.name"), name.trim()]);
    if (parts.has("types") && types) out.push([t("monWizard.parts.types"), types.map(typeName).join(" / ")]);
    if (parts.has("stats") && stats) out.push([t("monWizard.parts.stats"), t(`monWizard.stats.strength.${strength(total(stats))}`)]);
    if (parts.has("abilities") && abilities) {
      out.push([
        t("monWizard.parts.abilities"),
        abilities
          .filter((a) => a !== NO_ABILITY)
          .map((a) => named(kit?.abilities, a))
          .join(" · "),
      ]);
    }
    if (parts.has("moves") && moves) out.push([t("monWizard.parts.moves"), t(moves.length === 1 ? "monWizard.summary.movesOne" : "monWizard.summary.moves", { n: moves.length })]);
    const way = (r: TurnRow) => {
      const how = { level: r.level, item: named(data.items, r.item) };
      return `${named(data.species, r.species)} (${r.game ? t("datos.mons.ownWay") : t(`monWizard.summary.ways.${r.kind}`, how)})`;
    };
    if (parts.has("evolution")) {
      out.push([t("monWizard.summary.evolves"), evolves.length > 0 ? evolves.map(way).join(" · ") : t("monWizard.summary.no")]);
      if (from) out.push([t("monWizard.summary.from"), way(from)]);
    }
    if (parts.has("dex") && dex) out.push([t("monWizard.parts.dex"), t("monWizard.summary.dex", { category: dex.category.trim(), height: dex.height, weight: dex.weight })]);
    if (parts.has("catch")) out.push([t("datos.mons.part.catch"), catching]);
    if (parts.has("exp")) out.push([t("datos.mons.part.exp"), giving]);
    if (parts.has("cry") && called.how !== "same") out.push([t("monWizard.parts.cry"), called.how === "other" ? t("sonido.cryIs.otherOf", { name: named(data.species, called.species ?? "") }) : t(`sonido.cryIs.${called.how}`)]);
    return out;
  };

  const pickList = (): { title: string; items: PickItem[]; value: string; pick: (id: string) => void } | null => {
    if (!picking || !kit) return null;
    if (picking.what === "ability") {
      const none = picking.at > 0 ? [{ id: NO_ABILITY, name: t("monWizard.abilities.none") }] : [];
      return {
        title: t(`monWizard.abilities.${SLOTS[picking.at]}`),
        items: [...none, ...kit.abilities.map((a) => ({ id: a.id, name: a.name, hint: a.text || a.english }))],
        value: abilities?.[picking.at] ?? "",
        pick: (id) => setAbilities((all) => (all ? (all.map((a, i) => (i === picking.at ? id : a)) as Abilities) : all)),
      };
    }
    if (picking.what === "move") {
      const hint = (m: MonKit["moves"][number]) =>
        m.category === "status" ? t("monWizard.moves.hintStatus", { type: typeName(m.type) }) : t("monWizard.moves.hint", { type: typeName(m.type), kind: t(`monWizard.moves.${m.category}`), power: m.power });
      return {
        title: t("monWizard.moves.pick"),
        items: kit.moves.map((m) => ({ id: m.id, name: m.name, hint: hint(m) })),
        value: moves?.[picking.at]?.move ?? "",
        pick: (id) => setMoves((all) => all && all.map((m, i) => (i === picking.at ? { ...m, move: id } : m))),
      };
    }
    const which = picking.at;
    const row = which === "from" ? from : evolves[which];
    const set = (more: Partial<TurnRow>) => (which === "from" ? setFrom((r) => r && { ...r, ...more }) : setEvolves((all) => all.map((r, i) => (i === which ? { ...r, ...more } : r))));
    if (picking.what === "stone") {
      const stones = new Set(kit.stones);
      return {
        title: t("monWizard.evolves.pickItem"),
        items: data.items.filter((c) => stones.has(c.id)).map((c) => ({ id: c.id, name: c.name, hint: c.english })),
        value: row?.item ?? "",
        pick: (id) => set({ item: id }),
      };
    }
    // One of the game's that turns into it has to be one Forge can write to.
    const mine = (id: string) => id.startsWith("SPECIES_FORGE_");
    return {
      title: t(which === "from" ? "monWizard.from.pick" : "monWizard.evolves.pick"),
      items: data.species.filter((c) => c.id !== me && (which !== "from" || mine(c.id) || bases.has(c.id))).map((c) => ({ id: c.id, name: c.name, hint: c.english })),
      value: row?.species ?? "",
      pick: (id) => set({ species: id, game: false }),
    };
  };
  const list = pickList();

  const fileRow = (which: "front" | "back", picked: Picked | null, saved: boolean) => (
    <div className="row">
      <button className={picked || saved ? "" : "primary"} onClick={() => (which === "front" ? frontInput : backInput).current?.click()} disabled={reading}>
        {t(picked || saved ? "monWizard.drawing.other" : "monWizard.drawing.choose")}
      </button>
      <input
        ref={which === "front" ? frontInput : backInput}
        className="file-hidden"
        data-file={which}
        type="file"
        accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
        onChange={(e) => void pickFile(which, e.target.files?.[0])}
      />
      <span className="muted small" data-picked>
        {picked ? picked.name : saved ? t("monWizard.drawing.saved") : t("monWizard.drawing.none")}
      </span>
    </div>
  );

  return (
    <>
      <Wizard
        guide={game ? "gameMon" : "mon"}
        title={title}
        step={at}
        total={steps.length}
        wide
        onClose={onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t(editing || game ? "monWizard.keep" : "monWizard.create") : undefined}
        nextDisabled={!ready[step] || !kit}
        checking={(step === "name" && nameChecking) || (step === "dex" && !linesSettled)}
        busy={busy}
      >
        {step === "name" && (
          <>
            <h3>{t(game ? "datos.mons.name.ask" : "monWizard.name.ask")}</h3>
            <input
              id="mon-name"
              autoFocus
              value={name}
              maxLength={NAME_MAX}
              placeholder={t("monWizard.name.placeholder")}
              onChange={(e) => setName(e.target.value)}
            />
            {oddName ? <p className="warn-text small">{t("monWizard.oddLetter", { letter: oddName })}</p> : <p className="muted small">{t("monWizard.name.help", { max: NAME_MAX })}</p>}
            <ErrorBox error={error} />
          </>
        )}

        {step === "base" && (
          <>
            <h3>{t("monWizard.base.ask", { name: name.trim() })}</h3>
            <p className="muted small">{t("monWizard.base.help")}</p>
            <div className="mon-base">
              <div>
                <input
                  id="mon-search"
                  data-browse
                  autoFocus
                  value={query}
                  placeholder={t("monWizard.base.search")}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={enterPicks(query, found.list[0]?.id, base, setBase)}
                />
                <div className="pick-list">
                  {found.list.map((c) => (
                    <button key={c.id} className={c.id === base ? "active" : ""} data-species={c.id} onClick={() => setBase(c.id)}>
                      <span>{c.name}</span>
                      {c.english && <small className="muted">{c.english}</small>}
                    </button>
                  ))}
                  {kit && found.total === 0 && <p className="muted small">{t("monWizard.base.nobody")}</p>}
                </div>
                {found.total > LIMIT && <p className="muted small">{t("monWizard.base.more", { n: found.total })}</p>}
              </div>
              <div className="mon-card">
                {like && like.id === base ? (
                  <>
                    <img className="pixel" src={like.shown.seen.front} width={192} height={192} alt={baseName} />
                    <strong>{baseName}</strong>
                    <span className="mon-types">{like.model.types.map(typeChip)}</span>
                    <small className="muted">{t(`monWizard.stats.strength.${strength(total(like.model.stats))}`)}</small>
                  </>
                ) : (
                  <span className="muted small">{t(base ? "monWizard.reading" : "monWizard.base.none")}</span>
                )}
              </div>
            </div>
            <ErrorBox error={pickError ?? error} />
          </>
        )}

        {step === "look" && (
          <>
            <h3>{t("monWizard.look.ask")}</h3>
            <div className="choices">
              {LOOKS.map((k) => (
                <button key={k} className={look === k ? "choice active" : "choice"} data-look={k} onClick={() => setLook(k)}>
                  <strong>{t(`monWizard.look.${k}`, { base: baseName })}</strong>
                  <small className="muted">{t(k === "hand" && drawn ? "monWizard.look.handNow" : k === "hand" && editing && editing.look.kind !== "same" ? "monWizard.look.handAsIs" : `monWizard.look.${k}Help`, { base: baseName })}</small>
                </button>
              ))}
            </div>
            {asItIs && seen ? (
              <MonFaces seen={seen} shiny={shinySeen} />
            ) : (
              look !== "own" && like && <MonFaces seen={like.shown.seen} shiny={look === "dyed" ? undefined : like.shown.seen.shiny} />
            )}
          </>
        )}

        {step === "tint" && like && (
          <>
            <h3>{t("monWizard.tint.ask")}</h3>
            {tints(like.shown.tints, turn, setTurn)}
            <p className="muted small">{t("monWizard.icons")}</p>
          </>
        )}

        {step === "drawing" && (
          <>
            <h3>{t("monWizard.drawing.ask")}</h3>
            <p className="muted small">{t("monWizard.drawing.help")}</p>
            <p className="muted small">{t("monWizard.icons")}</p>
            {fileRow("front", front, !!kept)}
            <ErrorBox error={pickError} />
            {own && (
              <>
                <MonFaces seen={own.seen} />
                <ul className="fit-notes small">
                  <li>{t("monWizard.drawing.asGame")}</li>
                  {own.notes.solid && <li className="warn-text">{t("monWizard.drawing.solid")}</li>}
                  {own.notes.smaller && <li>{t("monWizard.drawing.smaller")}</li>}
                  {own.notes.fewer_colours && <li>{t("monWizard.drawing.fewer")}</li>}
                </ul>
              </>
            )}
          </>
        )}

        {step === "behind" && (
          <>
            <h3>{t("monWizard.behind.ask")}</h3>
            <p className="muted small">{t("monWizard.behind.help")}</p>
            <div className="choices">
              {([false, true] as const).map((b) => (
                <button key={String(b)} className={behind === b ? "choice active" : "choice"} data-behind={String(b)} onClick={() => setBehind(b)}>
                  <strong>{t(b ? "monWizard.behind.mine" : "monWizard.behind.same")}</strong>
                  <small className="muted">{t(b ? "monWizard.behind.mineHelp" : "monWizard.behind.sameHelp")}</small>
                </button>
              ))}
            </div>
            {behind && fileRow("back", back, editing?.look.kind === "own" && editing.look.back)}
            <ErrorBox error={pickError} />
            {own && ready.behind && <MonFaces seen={own.seen} />}
          </>
        )}

        {step === "shiny" && (
          <>
            <h3>{t("monWizard.shiny.ask")}</h3>
            <p className="muted small">{t("monWizard.shiny.help")}</p>
            {tints(shinyTints, shiny, setShiny)}
          </>
        )}

        {step === "parts" && game && (
          <>
            <h3>{t("datos.mons.parts.ask", { name: game.was.name })}</h3>
            <p className="muted small">{t("datos.mons.parts.help")}</p>
            <TickAsk<GamePart>
              list={GAME_PARTS.map((p) => ({ id: p, name: t(`datos.mons.part.${p}`), help: t(`datos.mons.part.${p}Help`) }))}
              value={parts}
              onChange={setParts}
            />
            {parts.size === 0 && <p className="muted small">{t(Object.keys(game.now).length > 0 ? "datos.backToGame" : "datos.nothingYet")}</p>}
          </>
        )}

        {step === "catch" && game && (
          <>
            <h3>{t("datos.mons.catch.ask", { name: name.trim() })}</h3>
            <p className="muted small">{t("datos.mons.catch.help")}</p>
            <div className="row">
              {CATCHES.map(([n, key]) => (
                <button key={n} className={String(n) === catching.trim() ? "small active" : "small"} data-catch={n} onClick={() => setCatching(String(n))}>
                  {t(`datos.mons.catch.${key}`)}
                </button>
              ))}
            </div>
            <NumberAsk id="mon-catch" label={t("datos.mons.part.catch")} value={catching} onChange={setCatching} least={1} most={MAX_CATCH} was={game.was.catch} />
          </>
        )}

        {step === "exp" && game && (
          <>
            <h3>{t("datos.mons.exp.ask", { name: name.trim() })}</h3>
            <p className="muted small">{t("datos.mons.exp.help")}</p>
            <div className="row">
              {([50, 200] as const).map((n) => (
                <button key={n} className="small" data-exp={n} onClick={() => setGiving(String(Math.min(MAX_EXP, Math.max(1, Math.round((game.was.exp * n) / 100)))))}>
                  {t(n < 100 ? "datos.mons.exp.half" : "datos.mons.exp.double")}
                </button>
              ))}
            </div>
            <NumberAsk id="mon-exp" label={t("datos.mons.part.exp")} value={giving} onChange={setGiving} least={1} most={MAX_EXP} was={game.was.exp} />
          </>
        )}

        {step === "parts" && !game && (
          <>
            <h3>{t("monWizard.parts.ask", { base: baseName })}</h3>
            <p className="muted small">{t("monWizard.parts.help", { base: baseName })}</p>
            <div className="choices">
              {PARTS.filter((p) => p !== "cry" || cries || parts.has(p)).map((p) => (
                <button
                  key={p}
                  className={parts.has(p) ? "choice active" : "choice"}
                  data-part={p}
                  aria-pressed={parts.has(p)}
                  onClick={() => setParts((all) => new Set(all.has(p) ? [...all].filter((x) => x !== p) : [...all, p]))}
                >
                  <strong>
                    {parts.has(p) ? "✓ " : ""}
                    {t(`monWizard.parts.${p}`)}
                  </strong>
                  <small className="muted">{t(`monWizard.parts.${p}Help`)}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "types" && types && (
          <>
            <h3>{t("monWizard.types.ask")}</h3>
            <p className="muted small">{t("monWizard.types.help")}</p>
            <div className="type-grid">
              {kit?.types.map((x) => (
                <button key={x.id} className={types.includes(x.id) ? "type-chip active" : "type-chip"} data-type={x.id} aria-pressed={types.includes(x.id)} onClick={() => setTypes(pressType(types, x.id))}>
                  {x.name}
                </button>
              ))}
            </div>
            <p>{t("monWizard.types.now", { types: types.map(typeName).join(" / ") })}</p>
          </>
        )}

        {step === "stats" && stats && (
          <>
            <h3>{t("monWizard.stats.ask")}</h3>
            <div className="row">
              <button className="small" onClick={() => like && setStats(like.model.stats)}>
                {t("monWizard.stats.as", { base: baseName })}
              </button>
              {([90, 110] as const).map((n) => (
                <button key={n} className="small" onClick={() => setStats(stats.map((s) => Math.min(255, Math.max(1, Math.round((s * n) / 100)))) as Stats)}>
                  {t(n < 100 ? "monWizard.stats.less" : "monWizard.stats.more")}
                </button>
              ))}
            </div>
            <div className="mon-stats">
              {STATS.map((k, i) => (
                <label key={k}>
                  <span>{t(`monWizard.stats.${k}`)}</span>
                  <input type="range" min={1} max={255} value={stats[i]} data-stat={k} onChange={(e) => setStats(stats.map((s, j) => (j === i ? Number(e.target.value) : s)) as Stats)} />
                  <output>{stats[i]}</output>
                </label>
              ))}
            </div>
            <p>
              <strong>{t(`monWizard.stats.strength.${strength(total(stats))}`)}</strong>{" "}
              <span className="muted small">{like && t("monWizard.stats.total", { n: total(stats), base: baseName, was: total(like.model.stats) })}</span>
            </p>
          </>
        )}

        {step === "abilities" && abilities && (
          <>
            <h3>{t("monWizard.abilities.ask")}</h3>
            <p className="muted small">{t("monWizard.abilities.help")}</p>
            {SLOTS.map((slot, i) => {
              const its = kit?.abilities.find((a) => a.id === abilities[i]);
              return (
                <div className="mon-ability" key={slot}>
                  <span>{t(`monWizard.abilities.${slot}`)}</span>
                  <button data-ability={slot} onClick={() => setPicking({ what: "ability", at: i })}>
                    {its?.name ?? t("monWizard.abilities.none")}
                  </button>
                  {its?.text && <small className="muted">{its.text}</small>}
                </div>
              );
            })}
          </>
        )}

        {step === "moves" && moves && (
          <>
            <h3>{t("monWizard.moves.ask")}</h3>
            <p className="muted small">{t("monWizard.moves.help", { max: MOVES_MAX })}</p>
            <ol className="mon-moves">
              {moves.map((m, i) => {
                const its = kit?.moves.find((x) => x.id === m.move);
                return (
                  <li key={i}>
                    <label>
                      <span className="muted small">{t("monWizard.moves.level")}</span>
                      <input className="amount" inputMode="numeric" value={m.level} onChange={(e) => setMoves(moves.map((x, j) => (j === i ? { ...x, level: e.target.value } : x)))} />
                    </label>
                    <button onClick={() => setPicking({ what: "move", at: i })}>{its?.name ?? t("monWizard.moves.pick")}</button>
                    {its && typeChip(its.type)}
                    <button className="small ghost" onClick={() => setMoves(moves.filter((_, j) => j !== i))}>
                      {t("monWizard.remove")}
                    </button>
                  </li>
                );
              })}
            </ol>
            <div className="row">
              <button
                className="small"
                id="move-add"
                disabled={moves.length >= MOVES_MAX}
                onClick={() => {
                  setMoves([...moves, { level: moves[moves.length - 1]?.level ?? "1", move: "" }]);
                  setPicking({ what: "move", at: moves.length });
                }}
              >
                + {t("monWizard.moves.add")}
              </button>
            </div>
            {wrongMoves && <p className="warn-text small">{t(`monWizard.moves.${wrongMoves === "level" ? "levelWrong" : wrongMoves}`)}</p>}
          </>
        )}

        {step === "evolves" && (
          <>
            <h3>{t("monWizard.evolves.ask", { name: name.trim() })}</h3>
            <div className="choices">
              <button className={evolves.length === 0 ? "choice active" : "choice"} data-evolves="false" onClick={() => setEvolves([])}>
                <strong>{t("monWizard.evolves.no")}</strong>
              </button>
              <button className={evolves.length > 0 ? "choice active" : "choice"} data-evolves="true" onClick={() => evolves.length === 0 && setEvolves([newTurn()])}>
                <strong>{t("monWizard.evolves.yes")}</strong>
                <small className="muted">{t("monWizard.evolves.yesHelp")}</small>
              </button>
            </div>
            {evolves.map((r, i) =>
              turnRow(r, i, (now) => setEvolves(evolves.map((x, j) => (j === i ? now : x))), evolves.length > 1 ? () => setEvolves(evolves.filter((_, j) => j !== i)) : undefined),
            )}
            {evolves.length > 0 && evolves.length < 8 && (
              <div className="row">
                <button className="small" onClick={() => setEvolves([...evolves, newTurn()])}>
                  + {t("monWizard.evolves.add")}
                </button>
              </div>
            )}
          </>
        )}

        {step === "from" && (
          <>
            <h3>{t("monWizard.from.ask", { name: name.trim() })}</h3>
            <div className="choices">
              <button className={!from ? "choice active" : "choice"} data-from="false" onClick={() => setFrom(null)}>
                <strong>{t("monWizard.from.no")}</strong>
                <small className="muted">{t("monWizard.from.noHelp")}</small>
              </button>
              <button className={from ? "choice active" : "choice"} data-from="true" onClick={() => !from && setFrom(newTurn())}>
                <strong>{t("monWizard.from.yes")}</strong>
                <small className="muted">{t("monWizard.from.yesHelp")}</small>
              </button>
            </div>
            {from && turnRow(from, "from", setFrom)}
          </>
        )}

        {step === "dex" && dex && (
          <>
            <h3>{t("monWizard.dex.ask")}</h3>
            <div className="row mon-dex">
              <label>
                <span>{t("monWizard.dex.category", { max: NAME_MAX })}</span>
                <input id="dex-category" value={dex.category} maxLength={NAME_MAX} placeholder={t("monWizard.dex.categoryPlaceholder")} onChange={(e) => setDex({ ...dex, category: e.target.value })} />
              </label>
              <label>
                <span>{t("monWizard.dex.height")}</span>
                <input id="dex-height" inputMode="decimal" value={dex.height} onChange={(e) => setDex({ ...dex, height: e.target.value })} />
              </label>
              <label>
                <span>{t("monWizard.dex.weight")}</span>
                <input id="dex-weight" inputMode="decimal" value={dex.weight} onChange={(e) => setDex({ ...dex, weight: e.target.value })} />
              </label>
            </div>
            <label className="mon-dex-text">
              <span>{t("monWizard.dex.text")}</span>
              <textarea id="dex-text" rows={4} value={dex.text} onChange={(e) => setDex({ ...dex, text: e.target.value })} />
            </label>
            {lines && lines.lines.length > 0 && (
              <div className="dex-page" aria-label={t("monWizard.dex.preview")}>
                {lines.lines.map((l, i) => (
                  <span key={i} className={tooLong && i >= lines.most ? "over" : ""}>
                    {l}
                  </span>
                ))}
              </div>
            )}
            {lines?.bad_char ? (
              <p className="warn-text small">{t("monWizard.oddLetter", { letter: lines.bad_char })}</p>
            ) : lines && tooLong ? (
              <p className="warn-text small">{t("monWizard.dex.long", { most: lines.most })}</p>
            ) : dex.height.trim() !== "" && dex.weight.trim() !== "" && !sized ? (
              <p className="warn-text small">{t("monWizard.dex.size")}</p>
            ) : (
              <p className="muted small">{t("monWizard.dex.help")}</p>
            )}
          </>
        )}

        {(step === "cry" || step === "cryTune" || step === "cryFile") && (
          <CryAsk root={root} data={data} step={step} draft={called} onChange={setCalled} name={name.trim()} me={editing && me} natural={base} />
        )}

        {step === "summary" && (
          <>
            <h3>{t(game ? "datos.mons.summary.ask" : "monWizard.summary.ask", { name: game?.was.name ?? name.trim() })}</h3>
            {seen && <MonFaces seen={seen} shiny={shinySeen} />}
            <dl className="summary">
              {summary().map(([k, v]) => (
                <Fragment key={k}>
                  <dt>{k}</dt>
                  <dd>{v}</dd>
                </Fragment>
              ))}
            </dl>
            <p className="muted small">{t(game ? (parts.size === 0 ? "datos.mons.summary.original" : "datos.mons.summary.rest") : "monWizard.summary.rest", { base: baseName })}</p>
            {!editing && !game && breaksSaves(mons) && <div className="banner warn">{t("monWizard.summary.saves", { n: mons.save_room })}</div>}
            {refused ? (
              <div className="banner error" role="alert">
                <strong>{t(`pokemon.issue.${refused[1]}`, { detail: refused[2] })}</strong>
                <button className="link" onClick={() => goTo(game ? gameStepOf(refused[1]) : stepOfIssue(refused[1], !!from && evolves.length === 0))}>
                  {t("monWizard.summary.fix")}
                </button>
              </div>
            ) : (
              <ErrorBox error={error} />
            )}
          </>
        )}
      </Wizard>
      {list && (
        <Picker
          title={list.title}
          items={list.items}
          value={list.value}
          onPick={(id) => {
            list.pick(id);
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
