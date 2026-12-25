// What is chosen of a movie and of its scenes, one question at a time. Nothing here draws or asks for anything.

import type { Crossing, FrontHow, Motion, Movie, MovieFront, MovieScene, ShownMovie, ShownScene } from "./api";
import { FRAMES, SCREEN, type Playing } from "./movie";
import { number } from "./format";

/** The movie that is the opening of the game. */
export const INTRO = "intro";

export const CROSSINGS: Crossing[] = ["cut", "black", "white", "slide", "blinds"];
export const MOTIONS: Motion[] = ["still", "left", "right", "up", "down", "shake"];
export const HOWS: FrontHow[] = ["stay", "appear", "cross", "arrive", "leave"];
/** Seconds a scene lasts, and each of the pictures that take turns. */
export const LENGTHS = [2, 3, 4, 6, 8, 10];
export const TURNS = [0.25, 0.5, 1, 2];
export const [SHORTEST, LONGEST] = [0.5, 60];
/** A little, quite a lot and a lot, in points. */
export const SWAY = [8, 20, 40];
export const TREMOR = [1, 2, 4];
export const COLOURS = ["#000000", "#ffffff", "#1c2a4e", "#24513f", "#6b2430", "#f2c14e", "#7fb4e8"];

export const BLANK: MovieScene = {
  pictures: [],
  every: 1,
  colour: "#000000",
  text: "",
  place: "bottom",
  box: false,
  dark: false,
  seconds: 4,
  wait: false,
  enter: "black",
  leave: "black",
  motion: "still",
  points: 0,
  front: null,
};

/** The sign that says who makes the game. */
export const signOf = (text: string): MovieScene => ({ ...BLANK, text, place: "middle", seconds: 3 });

/** What was answered about the sign, `null` without one, and the scene that was made of it. */
export interface Signed<K> {
  text: string | null;
  key: K | null;
  /** The scene that went when the answer was changed to none, and its place: it comes back as it was. */
  gone?: { scene: MovieScene; at: number };
}

/**
 * The scenes after answering about the sign again: the one that was made of it says what it says now, or goes. With the
 * same answer as before they stay as the person has left them.
 */
export function withSign<K, I extends { key: K; scene: MovieScene }>(items: I[], was: Signed<K> | null, text: string | null, item: (scene: MovieScene) => I): { items: I[]; signed: Signed<K> } {
  const there = was !== null && items.some((i) => i.key === was.key);
  if (was && was.text === text && (there || items.length > 0)) return { items, signed: was };
  if (there && text !== null) return { items: items.map((i) => (i.key === was.key ? { ...i, scene: { ...i.scene, text } } : i)), signed: { ...was, text } };
  if (text === null) {
    const at = there ? items.findIndex((i) => i.key === was.key) : -1;
    const gone = at < 0 ? was?.gone : { scene: items[at].scene, at };
    return { items: at < 0 ? items : items.filter((_, i) => i !== at), signed: { text, key: null, gone } };
  }
  // It is the first thing that is seen, but where the person had put it.
  const one = item({ ...(was?.gone?.scene ?? signOf(text)), text });
  const at = was?.gone?.at ?? 0;
  return { items: [...items.slice(0, at), one, ...items.slice(at)], signed: { text, key: one.key } };
}

export const newMovie = (id: string): Movie => ({ id, name: "", music: null, scenes: [], skip: id === INTRO, after: "title" });

export type SceneStep = "behind" | "text" | "letters" | "time" | "enter" | "leave" | "motion" | "front" | "act";

/** The questions of a scene: the ones that make no difference are not asked. */
export function sceneSteps(s: MovieScene): SceneStep[] {
  return [
    "behind",
    "text",
    ...(s.text.trim() ? (["letters"] as const) : []),
    "time",
    "enter",
    "leave",
    ...(s.pictures.length > 0 ? (["motion"] as const) : []),
    "front",
    ...(s.front ? (["act"] as const) : []),
  ];
}

/** How the scene moves when that is chosen: as much as it did, if that is an amount for it. */
export function moved(s: MovieScene, motion: Motion): MovieScene {
  if (motion === "still") return { ...s, motion, points: 0 };
  const amounts = motion === "shake" ? TREMOR : SWAY;
  return { ...s, motion, points: s.motion !== "still" && (s.motion === "shake") === (motion === "shake") && s.points > 0 ? s.points : amounts[motion === "shake" ? 1 : 0] };
}

/** The amount of the ones there are to choose from that is nearest. */
export const nearestOf = (amounts: number[], n: number): number => amounts.reduce((best, a) => (Math.abs(a - n) < Math.abs(best - n) ? a : best));

/** What they do makes them come from somewhere, or go away. */
export const sided = (how: FrontHow): boolean => how === "cross" || how === "arrive" || how === "leave";
/** Where they are matters: whoever crosses is everywhere. */
export const placed = (f: MovieFront): boolean => f.how !== "cross";

/** A scene without what is not asked about any more. */
export function tidy(s: MovieScene): MovieScene {
  const still = s.pictures.length === 0;
  return { ...s, text: s.text.trim(), colour: still ? (s.colour ?? "#000000") : null, ...(still ? { motion: "still" as const, points: 0 } : {}) };
}

/** The pictures that have just been picked and are in one of these scenes. */
export function newPictures(scenes: MovieScene[], picked: Record<string, string>): Record<string, string> {
  const used = new Set(scenes.flatMap((s) => s.pictures));
  return Object.fromEntries(Object.entries(picked).filter(([name]) => used.has(name)));
}

export function move<T>(list: T[], from: number, to: number): T[] {
  const out = [...list];
  out.splice(to, 0, ...out.splice(from, 1));
  return out;
}

/** The scenes that could be drawn, as one movie. */
export function reel(scenes: (ShownScene | null)[], skip: boolean, white: boolean): ShownMovie {
  const there = scenes.filter((s): s is ShownScene => s !== null);
  const sum = (of: (s: ShownScene) => number) => there.reduce((n, s) => n + of(s), 0);
  return { scenes: there, bytes: sum((s) => s.bytes), frames: sum((s) => s.enter + s.stay + s.leave), skip, white };
}

/** The moment of a scene that tells the most of it: everything has come, and nobody has gone yet. */
export function best(s: ShownScene, scene = 0): Playing {
  const last = s.enter + s.stay - 1;
  const [from, to] = s.figure?.when ?? [0, 0];
  const crosses = !!s.figure && s.figure.x[0] !== s.figure.x[1];
  const goes = crosses && s.figure!.x[1] !== s.figure!.x[0] && to >= last;
  const at = !crosses ? last : goes ? from : s.figure!.x[1] >= SCREEN[0] || s.figure!.x[1] <= -s.figure!.width ? Math.floor((from + to) / 2) : to;
  return { scene, at: Math.max(s.enter, Math.min(last, at)), out: 0, skip: 0, over: false };
}

/** Seconds, as they are said: «2,5». */
export const seconds = (frames: number): string => number(Math.round((frames / FRAMES) * 10) / 10, 1);
/** What it takes in the game, in thousands of bytes. */
export const kilobytes = (bytes: number): number => Math.max(1, Math.round(bytes / 1024));
