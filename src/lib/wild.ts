import type { WildKind, WildRow, WildSeen, WildZone } from "./api";

/** The words for how common one is, from the most to the least. */
export const COMMON = [5, 4, 3, 2, 1];
/** Out of 180 steps (or rocks), how many end in a fight: what the engine keeps, for what the person chooses. */
const STEPS = [36, 20, 10, 4];
const ROCKS = [180, 90, 45, 20];

/** One fight every so many steps, more or less. */
export const stepsFor = (rate: number): number => Math.max(1, Math.round(180 / Math.max(1, rate)));
/** Out of every hundred rocks, how many have one behind. */
export const rocksFor = (rate: number): number => Math.min(100, Math.round((rate * 100) / 180));

/** What there is to choose from: the usual ones and, if they are others, the game's and the one it has now. */
export function ratesFor(kind: WildKind, ...also: number[]): number[] {
  const usual = kind === "rocks" ? ROCKS : STEPS;
  const said = kind === "rocks" ? rocksFor : stepsFor;
  const all = [...also.filter((r) => r > 0), ...usual];
  // Two that would be told the same are the same to the person.
  return all.filter((r, i) => all.findIndex((o) => said(o) === said(r)) === i).sort((a, b) => b - a);
}

/** How often to start with where the game has nobody. */
export const usualRate = (kind: WildKind): number => (kind === "water" ? 4 : 20);

export const nobody = (zone: WildZone): boolean => zone.lists.every((l) => l.length === 0);

/** Who comes out now, and how often each: the person's if they have changed it, or the game's. */
export function now(seen: WildSeen): { zone: WildZone; shares: number[][] } {
  return seen.own ? { zone: seen.own, shares: seen.own_shares } : { zone: seen.game, shares: seen.game_shares };
}

/** Who is in a list, the most common first. */
export const faces = (list: WildRow[], shares: number[] = []): { species: string; share: number }[] =>
  list.map((r, i) => ({ species: r.species, share: shares[i] ?? 0 })).sort((a, b) => b.share - a.share);

/** A line being written: what is typed as a level may not be a number yet. */
export interface Draft {
  species: string;
  min: string;
  max: string;
  common: number;
}

export const toDrafts = (lists: WildRow[][]): Draft[][] => lists.map((l) => l.map((r) => ({ species: r.species, min: String(r.min), max: String(r.max), common: r.common })));
export const toRows = (lists: Draft[][]): WildRow[][] => lists.map((l) => l.map((d) => ({ species: d.species, min: Number(d.min), max: Number(d.max), common: d.common })));

const isLevel = (text: string) => /^\s*\d+\s*$/.test(text) && Number(text) >= 1 && Number(text) <= 100;

/** What is wrong with the levels of a line: they are not levels, or the first one is the higher one. */
export function wrongLevels(d: Draft): "limit" | "order" | null {
  if (!isLevel(d.min) || !isLevel(d.max)) return "limit";
  return Number(d.min) > Number(d.max) ? "order" : null;
}

/** The line for one more Pokémon: with the levels of the last one, as they usually go together. */
export function another(species: string, list: Draft[], others: Draft[][]): Draft {
  const like = list[list.length - 1] ?? others.flat()[0];
  return { species, min: like?.min ?? "3", max: like?.max ?? "5", common: 3 };
}
