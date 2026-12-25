// The Pokémon of the game that the person changes: the same questions as for one of their own, and a few more.
import type { GameMon, GameMonsView, GameTurn, MonChange } from "./api";
import { fromTenths, movesOf, PARTS, rowsOf, stepOfIssue, toTenths, turnMade, turnOf, type MonStep, type MoveRow, type Part, type TurnRow } from "./pokemon";
import { t } from "../i18n";
import { inGame } from "./tongue";

/** What can be changed of one of the game's. What is not marked is as it came. Its cry is changed in «Música y sonidos». */
export const GAME_PARTS = ["name", ...PARTS.filter((p) => p !== "cry"), "catch", "exp"] as const;
export type GamePart = (typeof GAME_PARTS)[number] | Part;

export const MAX_CATCH = 255;
export const MAX_EXP = 999;
/** How hard they are to catch, by the ones of the game: the starters are 45 and the legendary ones 3. */
export const CATCHES = [
  [255, "easiest"],
  [190, "easy"],
  [90, "normal"],
  [45, "hard"],
  [3, "hardest"],
] as const;

/** One of the game's that is being changed: how it came, and what has been changed of it so far. */
export interface GameJob {
  id: string;
  was: GameMon;
  now: MonChange;
}

/** The questions there are, by what is marked. */
export const gameSteps = (parts: ReadonlySet<GamePart>): MonStep[] => ["parts", ...GAME_PARTS.filter((p) => parts.has(p)).map((p): MonStep => (p === "evolution" ? "evolves" : p)), "summary"];

/** What has been changed of one. */
export function gamePartsOf(c: MonChange): Set<GamePart> {
  const has = (p: (typeof GAME_PARTS)[number]) => (p === "evolution" ? c.evolves : c[p]) !== undefined;
  return new Set(GAME_PARTS.filter(has));
}

/** What one turns into, as it is being chosen. Without a way, it is the game's own. */
export const gameTurnOf = (e: GameTurn): TurnRow => (e.how ? turnOf({ species: e.species, how: e.how }) : { ...turnOf({ species: e.species, how: { kind: "level", level: 16 } }), game: true });
export const gameTurnMade = (r: TurnRow): GameTurn => (r.game ? { species: r.species } : turnMade(r));

/** Everything as it is now, to be answered from there. */
export function gameRows({ was, now }: GameJob) {
  const dex = now.dex ?? was.dex;
  return {
    name: now.name ?? inGame(was),
    types: now.types ?? was.types,
    stats: now.stats ?? was.stats,
    abilities: now.abilities ?? was.abilities,
    moves: rowsOf(now.moves ?? was.moves),
    evolves: (now.evolves ?? was.turns).map(gameTurnOf),
    dex: { category: dex.category, height: fromTenths(dex.height), weight: fromTenths(dex.weight), text: dex.text },
    catch: String(now.catch ?? was.catch),
    exp: String(now.exp ?? was.exp),
  };
}
type Rows = ReturnType<typeof gameRows>;

/** What is kept: only the parts that are marked. */
export function changeOf(parts: ReadonlySet<GamePart>, r: Omit<Rows, "moves"> & { moves: MoveRow[] }): MonChange {
  const has = (p: GamePart) => parts.has(p);
  return {
    ...(has("name") ? { name: r.name.trim() } : {}),
    ...(has("types") ? { types: r.types } : {}),
    ...(has("stats") ? { stats: r.stats } : {}),
    ...(has("abilities") ? { abilities: r.abilities } : {}),
    ...(has("moves") ? { moves: movesOf(r.moves) } : {}),
    ...(has("dex") ? { dex: { category: r.dex.category.trim(), height: toTenths(r.dex.height) ?? 0, weight: toTenths(r.dex.weight) ?? 0, text: r.dex.text.trim().replace(/\s+/g, " ") } } : {}),
    ...(has("evolution") ? { evolves: r.evolves.map(gameTurnMade) } : {}),
    ...(has("catch") ? { catch: Number(r.catch) } : {}),
    ...(has("exp") ? { exp: Number(r.exp) } : {}),
  };
}

/** The step where a problem the core finds is mended, and what has to be marked for it to be there. */
export function gameStepOf(code: string): MonStep {
  return code === "catch" || code === "exp" ? code : stepOfIssue(code, false);
}

/** What of the game's Pokémon has been changed, in a line; nothing if nothing has. */
export function gameMonsLine(view: GameMonsView | null): string {
  const n = Object.keys(view?.changed ?? {}).length;
  return n === 0 ? "" : t(n === 1 ? "datos.mons.lineOne" : "datos.mons.line", { n });
}

/** The own parts of a new Pokémon among these, for the questions they have in common. */
export const ownParts = (parts: ReadonlySet<GamePart>): Set<Part> => new Set(PARTS.filter((p) => parts.has(p)));
