// The person's own Pokémon, as «Pokémon nuevo» asks for them step by step.
import { crySteps, type CryHow, type CryStep } from "./sound";
import type { EvolveHow, LearnedMove, MonLook, MonModel, Monster, MonsView, MonUses, Stats } from "./api";
import { quoted, typedNumber } from "./format";
import { listed } from "./said";
import { t } from "../i18n";

/** Letters of the name of a Pokémon, and of what kind of Pokémon it is («Semilla»). */
export const NAME_MAX = 12;
/** Most moves it can learn by levels. */
export const MOVES_MAX = 40;
export const NO_ABILITY = "ABILITY_NONE";

/** What can be changed of a Pokémon besides its name and its looks. What is not marked is as in the one it is like. */
export const PARTS = ["types", "stats", "abilities", "moves", "evolution", "dex", "cry"] as const;
export type Part = (typeof PARTS)[number];

export type MonStep = "name" | "base" | "look" | "tint" | "drawing" | "behind" | "shiny" | "parts" | "types" | "stats" | "abilities" | "moves" | "evolves" | "from" | "dex" | CryStep | "catch" | "exp" | "summary";

/** The questions there are, by what has been answered so far. */
/** How it looks: as its look says, or drawn by hand over whatever that is. */
export type Look = MonLook["kind"] | "hand";

export function stepsOf(look: Look, parts: ReadonlySet<Part>, cry: CryHow = "same"): MonStep[] {
  const drawn: MonStep[] = look === "dyed" ? ["tint", "shiny"] : look === "own" ? ["drawing", "behind", "shiny"] : [];
  const more = PARTS.filter((p) => parts.has(p)).flatMap((p): MonStep[] => (p === "evolution" ? ["evolves", "from"] : p === "cry" ? crySteps(cry) : [p]));
  return ["name", "base", "look", ...drawn, "parts", ...more, "summary"];
}

/** What a kept Pokémon has of its own. */
export function partsOf(m: Monster): Set<Part> {
  const has: Record<Part, boolean> = {
    types: !!m.types,
    stats: !!m.stats,
    abilities: !!m.abilities,
    moves: !!m.moves,
    evolution: !!m.from || (m.evolves?.length ?? 0) > 0,
    dex: !!m.dex,
    // That is not in it, but with the rest of what sounds.
    cry: false,
  };
  return new Set(PARTS.filter((p) => has[p]));
}

/** `5` → `0,5`: the engine keeps heights and weights in tenths. */
export const fromTenths = (n: number): string => typedNumber(n / 10);

/** `0,5`, `0.5` or `12` → tenths. `null` if it is not a number like that. */
export function toTenths(typed: string): number | null {
  const found = /^(\d{1,4})(?:[.,](\d)0*)?$/.exec(typed.trim());
  return found ? Number(found[1]) * 10 + Number(found[2] ?? 0) : null;
}

/** The most a Pokémon can measure and weigh, in tenths of a metre and of a kilo. */
export const TALLEST = 999;
export const HEAVIEST = 9999;

/** A height or a weight one can have. The one it had (`was`) always is: some giant ones have one nobody could ask for. */
export const sizeReady = (n: number | null, most: number, was?: number): boolean => n !== null && ((n >= 1 && n <= most) || n === was);

/** Whether a text of the Pokédex is the one it had (`was`): some of the game's have more lines than there is room for. */
export const sameWords = (text: string, was?: string): boolean => was !== undefined && text.trim().split(/\s+/).join(" ") === was.trim().split(/\s+/).join(" ");

export const total = (s: Stats): number => s.reduce((a, b) => a + b, 0);

/** How strong a Pokémon is all in all, by what the game's own have: a key under `monWizard.stats.strength.*`. */
export function strength(sum: number): "start" | "middle" | "late" | "legend" {
  return sum < 360 ? "start" : sum < 460 ? "middle" : sum < 570 ? "late" : "legend";
}

/** A whole number between two others, typed by hand. `null` if it is not. */
export function whole(typed: string, least: number, most: number): number | null {
  if (!/^\d{1,4}$/.test(typed.trim())) return null;
  const n = Number(typed);
  return n >= least && n <= most ? n : null;
}

/** A move with its level as it is typed. */
export interface MoveRow {
  level: string;
  move: string;
}

export const rowsOf = (moves: LearnedMove[]): MoveRow[] => [...moves].sort((a, b) => a.level - b.level).map((m) => ({ level: String(Math.max(1, m.level)), move: m.move }));

/** What is wrong with the moves, if anything: a key under `monWizard.moves.*`. */
export function movesProblem(rows: MoveRow[]): "empty" | "level" | "first" | null {
  if (rows.some((r) => r.move === "")) return "empty";
  if (rows.some((r) => whole(r.level, 1, 100) === null)) return "level";
  return rows.some((r) => Number(r.level) === 1) ? null : "first";
}

export const movesOf = (rows: MoveRow[]): LearnedMove[] => rows.map((r) => ({ level: Number(r.level), move: r.move })).sort((a, b) => a.level - b.level);

/** How a Pokémon turns into another, as it is being chosen. */
export interface TurnRow {
  species: string;
  kind: EvolveHow["kind"];
  level: string;
  item: string;
  /** In the game's own way, for one of the game's: none of the others is it. */
  game?: boolean;
}

export const newTurn = (level = "16"): TurnRow => ({ species: "", kind: "level", level, item: "" });

export function turnOf(e: { species: string; how: EvolveHow }): TurnRow {
  return { species: e.species, kind: e.how.kind, level: e.how.kind === "level" ? String(e.how.level) : "16", item: e.how.kind === "item" ? e.how.item : "" };
}

export const turnReady = (r: TurnRow): boolean => r.species !== "" && (r.kind !== "level" || whole(r.level, 2, 100) !== null) && (r.kind !== "item" || r.item !== "");

export function turnMade(r: TurnRow): { species: string; how: EvolveHow } {
  const how: EvolveHow = r.kind === "level" ? { kind: "level", level: Number(r.level) } : r.kind === "item" ? { kind: "item", item: r.item } : { kind: r.kind };
  return { species: r.species, how };
}

/**
 * Whether the next new Pokémon is the one with which the saved games have to make room for more: the ones saved
 * before cannot be gone on with. It goes by its place, which is the first one free.
 */
export function breaksSaves(view: Pick<MonsView, "pokemon" | "save_room">): boolean {
  const taken = new Set(view.pokemon.map((m) => m.slot));
  let slot = 0;
  while (taken.has(slot)) slot++;
  return slot >= view.save_room && Math.max(-1, ...taken) < view.save_room;
}

/** The step where a problem the core finds is mended. */
export function stepOfIssue(code: string, from: boolean): MonStep {
  if (code.startsWith("name_") || code === "char") return "name";
  if (code.startsWith("category_") || code.startsWith("text_") || code === "size") return "dex";
  if (code.startsWith("move") || code === "level") return "moves";
  if (code.startsWith("ability")) return "abilities";
  if (code.startsWith("evolves_") || code === "item") return from ? "from" : "evolves";
  return code === "base" || code === "types" || code === "stats" ? code : "summary";
}

/** Two types of a Pokémon after pressing one: it goes if it was there, and the oldest one leaves its place to a third. */
export function pressType(types: string[], pressed: string): string[] {
  if (types.includes(pressed)) return types.length > 1 ? types.filter((x) => x !== pressed) : types;
  return [...types.slice(-1), pressed];
}

/** Everything a new Pokémon starts with when a part of it is going to be changed: as the one it is like. */
export const startingAs = (m: MonModel) => ({
  types: m.types,
  stats: m.stats,
  abilities: m.abilities,
  moves: rowsOf(m.moves),
  dex: { category: m.dex.category, height: fromTenths(m.dex.height), weight: fromTenths(m.dex.weight), text: m.dex.text },
});

/** Where one of the person's Pokémon can be come across, in words. `name`: what each Pokémon is called. */
export function usesLine(uses: MonUses | undefined, name: (id: string) => string): string {
  const one = (n: number, single: string, many: string) => (n === 0 ? "" : t(n === 1 ? single : many, { n }));
  const grows = (uses?.grows ?? []).map(name).filter(Boolean);
  const said = uses && [
    uses.start ? t("mons.usesStart") : "",
    one(uses.wild, "mons.wildOne", "mons.wild"),
    one(uses.scenes, "mons.usesOne", "mons.uses"),
    one(uses.teams, "mons.teamsOne", "mons.teams"),
    grows.length > 0 ? t("mons.grows", { list: listed(grows) }) : "",
    uses.films.length > 0 ? t("mons.films", { list: listed(uses.films.map((f) => (f ? quoted(f) : t("mons.filmIntro")))) }) : "",
  ].filter(Boolean);
  return said?.length ? said.join(" ") : t("mons.usesNone");
}

/** Whether somebody has it in what the person has made, and it has to be changed for another before it goes. */
export const isNeeded = (uses?: MonUses): boolean => !!uses && (uses.start || uses.scenes > 0 || uses.teams > 0 || uses.films.length > 0);
