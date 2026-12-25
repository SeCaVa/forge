// The things of the person's own that move by themselves on the maps: how many drawings they have, in which order
// they go and how long each one is seen. Nothing here touches the screen, so it can be tested alone.
import type { MonBeat } from "./api";
import type { Drawing } from "./pixels";

/** The sizes one can have: from an item on the ground to a windmill. */
export const LOOP_SIZES: { key: string; size: [number, number] }[] = [
  { key: "t16x16", size: [16, 16] },
  { key: "t16x32", size: [16, 32] },
  { key: "t32x32", size: [32, 32] },
  { key: "t64x32", size: [64, 32] },
  { key: "t64x64", size: [64, 64] },
];
/** Drawings it can have. */
export const COUNTS = [1, 2, 3, 4, 5, 6, 7, 8];
/** The most a drawing can be seen in one go, and how many there can be one after another. */
export const LONGEST = 600;
export const MOST = 40;
/** How long all of them can take. */
export const WHOLE = 3600;

/** `round`: from the first to the last, and again. `back`: there and back. */
export type Order = "round" | "back";

export interface Pace {
  order: Order;
  /** How long each drawing is seen, in sixtieths of a second. */
  ticks: number;
  /** What the first one stays besides, before it all starts again. */
  rest: number;
}

export const SPEEDS: { id: string; ticks: number }[] = [
  { id: "calm", ticks: 40 },
  { id: "slow", ticks: 20 },
  { id: "normal", ticks: 10 },
  { id: "fast", ticks: 5 },
];
export const RESTS: { id: string; ticks: number }[] = [
  { id: "none", ticks: 0 },
  { id: "short", ticks: 60 },
  { id: "long", ticks: 180 },
];
export const USUAL: Pace = { order: "round", ticks: 10, rest: 0 };

/** The drawings one after another at that pace. */
export function beatsOf(count: number, { order, ticks, rest }: Pace): MonBeat[] {
  const there = Array.from({ length: count }, (_, n) => n);
  // With two there is only one way of going and coming back.
  const all = order === "back" ? [...there, ...there.slice(1, -1).reverse()] : there;
  return all.map((pose, i) => ({ pose, ticks: count === 1 ? 60 : ticks + (i === 0 ? rest : 0) }));
}

/** The pace of these, or `null` if they were put together by hand. */
export function paceOf(beats: MonBeat[], count: number): Pace | null {
  if (count < 2) return USUAL;
  const ticks = beats[1]?.ticks ?? 0;
  const rest = (beats[0]?.ticks ?? 0) - ticks;
  if (rest < 0) return null;
  const orders: Order[] = ["round", "back"];
  const order = orders.find((o) => same(beatsOf(count, { order: o, ticks, rest }), beats));
  return order ? { order, ticks, rest } : null;
}

const same = (a: MonBeat[], b: MonBeat[]) => a.length === b.length && a.every((x, i) => x.pose === b[i].pose && x.ticks === b[i].ticks);

/** The same pace when there are more drawings, or fewer. One made by hand cannot follow: the usual one is left. */
export function repaced(beats: MonBeat[], from: number, to: number): MonBeat[] {
  if (from === to) return beats;
  return beatsOf(to, (from > 1 && paceOf(beats, from)) || USUAL);
}

/** The drawings that are never seen at that pace. The game would lose them. */
export const unseen = (beats: MonBeat[], count: number): number[] => Array.from({ length: count }, (_, n) => n).filter((n) => !beats.some((b) => b.pose === n));

/** Whether it is a pace for that many drawings: it shows them all, and none that there is not. */
export const plays = (beats: MonBeat[], count: number): boolean => unseen(beats, count).length === 0 && beats.every((b) => b.pose < count);

/** The steps the editor plays them with. */
export const stepsOf = (beats: MonBeat[]) => beats.map((b) => ({ pose: b.pose, flip: false, ms: (b.ticks * 1000) / 60 }));

/** What was brought says how long each of its pictures is seen: the same, as near as the game can. */
export const beatsFrom = (ms: number[]): MonBeat[] => ms.map((m, pose) => ({ pose, ticks: Math.min(LONGEST, Math.max(1, Math.round((m * 60) / 1000))) }));

/** The drawing with that many poses: the new ones start as the last there was. */
export function withCount(d: Drawing, count: number): Drawing {
  if (d.poses.length === count) return d;
  const last = d.poses[d.poses.length - 1];
  return { ...d, poses: Array.from({ length: count }, (_, n) => d.poses[n] ?? last.slice()) };
}
