// How a Pokémon moves when it comes out: its two poses one after another, and what the game does meanwhile with the
// drawing. Nothing here touches the screen, so it can be tested alone.
//
// What each movement does, picture by picture, was written down from the engine itself (see tools/movimientos_pokemon):
// what is seen here is what will be seen in the game.
import type { MonBeat, MonMotion, MonMoves } from "./api";
import traces from "./monMoves.json";
import type { Colour, Pose } from "./pixels";

/** The game shows this many pictures a second. */
export const RATE = 60;
/** The side of the drawing, and of the place it moves in: some jump or grow out of their own. */
export const SIDE = 64;
export const ROOM = 96;
/** One that does not move. */
export const QUIET = "FORGE_QUIETO";
/** The most a pose can be seen in one go, all of them together, and how many there can be. */
export const LONGEST = 180;
export const WHOLE = 900;
export const MOST_BEATS = 40;
export const LATEST = 180;

/** Where the drawing is at some moment. */
export interface State {
  x: number;
  y: number;
  /** Which point of the drawing is seen at each point of the screen, from the middle of both: 256 is 1. */
  turn: [number, number, number, number];
  hidden: boolean;
  /** How much of a light it is painted with, from 0 to 16. */
  mix: number;
  light: Colour;
}

const STILL: State = { x: 0, y: 0, turn: [256, 0, 0, 256], hidden: false, mix: 0, light: [0, 0, 0] };

const wide = (five: number) => (five << 3) | (five >> 2);

/** Every picture of a movement. They are only written out for the ones that are seen. */
const written = new Map<string, State[]>();

function states(id: string): State[] {
  const known = written.get(id);
  if (known) return known;
  const channels = (traces as Record<string, number[][]>)[id];
  if (!channels) return [];
  const [x, y, a, b, c, d, hidden, mix, light] = channels.map((pairs) => {
    const all: number[] = [];
    for (let i = 0; i < pairs.length; i += 2) for (let n = 0; n < pairs[i + 1]; n++) all.push(pairs[i]);
    return all;
  });
  const all = x.map((_, i): State => ({
    x: x[i],
    y: y[i],
    turn: [a[i], b[i], c[i], d[i]],
    hidden: hidden[i] !== 0,
    mix: mix[i],
    light: [light[i] & 31, (light[i] >> 5) & 31, (light[i] >> 10) & 31].map(wide) as Colour,
  }));
  written.set(id, all);
  return all;
}

/** How long a movement takes, in pictures. */
export const lengthOf = (id: string): number => states(id).length;

/** What a movement does to the drawing after so many pictures. Before it starts and once it is over, nothing. */
export const stateAt = (id: string, tick: number): State => (tick < 0 ? STILL : (states(id)[Math.floor(tick)] ?? STILL));

/** Which pose is seen after so many pictures. Once they are over, the first one stays. */
export function poseAt(beats: MonBeat[], tick: number): number {
  let left = tick;
  for (const b of beats) {
    if (left < b.ticks) return b.pose;
    left -= b.ticks;
  }
  return 0;
}

export const ticksOf = (beats: MonBeat[]): number => beats.reduce((sum, b) => sum + b.ticks, 0);

/** How long all of it takes. */
export const lasts = (m: Pick<MonMoves, "beats" | "front" | "wait">): number => Math.max(ticksOf(m.beats), m.front === QUIET ? 0 : m.wait + lengthOf(m.front));

/** Paints the drawing as it is at that moment, as the console does: each point of the screen is a point of the drawing
 * or none. `out`: a square of `ROOM` points, that is left with only this. */
export function paint(out: Uint8ClampedArray, pose: Pose, colours: Colour[], s: State): void {
  out.fill(0);
  if (s.hidden) return;
  const [a, b, c, d] = s.turn;
  const lit = colours.map((colour) => colour.map((v, i) => v + ((s.light[i] - v) * s.mix) / 16));
  const middle = ROOM / 2;
  for (let v = 0; v < ROOM; v++) {
    for (let u = 0; u < ROOM; u++) {
      const [dx, dy] = [u - middle - s.x, v - middle - s.y];
      const [px, py] = [((a * dx + b * dy) >> 8) + SIDE / 2, ((c * dx + d * dy) >> 8) + SIDE / 2];
      // Beyond twice its size there is nothing: the console has no room for it.
      if (px < 0 || py < 0 || px >= SIDE || py >= SIDE || Math.abs(dx) > SIDE || Math.abs(dy) > SIDE) continue;
      const point = pose[py * SIDE + px];
      if (point === 0) continue;
      const at = (v * ROOM + u) * 4;
      const [r, g, blue] = lit[point] ?? [0, 0, 0];
      [out[at], out[at + 1], out[at + 2], out[at + 3]] = [r, g, blue, 255];
    }
  }
}

// ---------------------------------------------------------------- the movements there are

export const GROUPS = ["jumps", "shakes", "sways", "stretch", "size", "slides", "lights"] as const;
export type Group = (typeof GROUPS)[number];

/** The same movement, slower, bigger… `one`: there is only this one. */
export type Way = "one" | "slow" | "normal" | "fast" | "faster" | "small" | "small_slow" | "big" | "short" | "twice" | "twice_slow" | "long" | "stages" | "again" | "red" | "orange" | "yellow" | "green" | "blue" | "purple" | "black" | "white";

export interface Kind {
  id: string;
  group: Group;
  ways: [Way, string][];
}

const kind = (group: Group, id: string, ways: Partial<Record<Way, string>> | string): Kind => ({
  id,
  group,
  ways: (typeof ways === "string" ? [["one", ways]] : Object.entries(ways)).map(([way, name]) => [way as Way, `ANIM_${name}`]),
});
/** Three speeds of one with the same name. */
const speeds = (name: string) => ({ slow: `${name}_SLOW`, normal: name, fast: `${name}_FAST` });
const twice = (name: string) => ({ slow: `${name}_SLOW`, normal: name, twice: `${name}_TWICE` });

export const KINDS: Kind[] = [
  kind("jumps", "hops", { small: "V_JUMPS_SMALL", big: "V_JUMPS_BIG" }),
  kind("jumps", "squish", { slow: "V_SQUISH_AND_BOUNCE_SLOW", normal: "V_SQUISH_AND_BOUNCE" }),
  kind("jumps", "flat", { normal: "DEEP_V_SQUISH_AND_BOUNCE", twice: "DEEP_V_SQUISH_AND_BOUNCE_TWICE" }),
  kind("jumps", "bounce", { small: "BOUNCE_ROTATE_TO_SIDES_SMALL", small_slow: "BOUNCE_ROTATE_TO_SIDES_SMALL_SLOW", slow: "BOUNCE_ROTATE_TO_SIDES_SLOW", normal: "BOUNCE_ROTATE_TO_SIDES" }),
  kind("jumps", "side_jumps", "H_JUMPS"),
  kind("jumps", "up_and_sides", "V_JUMPS_H_JUMPS"),
  kind("jumps", "rapid_hops", "RAPID_H_HOPS"),
  kind("jumps", "jump_stretch", { normal: "H_JUMPS_V_STRETCH", twice: "H_JUMPS_V_STRETCH_TWICE" }),
  kind("jumps", "hop_forward", "TIP_HOP_FORWARD"),
  kind("jumps", "front_flip", "FRONT_FLIP"),
  kind("jumps", "back_flip", { normal: "BACK_FLIP", big: "BACK_FLIP_BIG" }),
  kind("jumps", "tumble", { normal: "TUMBLING_FRONT_FLIP", twice: "TUMBLING_FRONT_FLIP_TWICE" }),
  kind("shakes", "shake_sides", speeds("H_SHAKE")),
  kind("shakes", "shake_up", { slow: "V_SHAKE_SLOW", normal: "V_SHAKE", twice_slow: "V_SHAKE_TWICE_SLOW", twice: "V_SHAKE_TWICE" }),
  kind("shakes", "shake_down", speeds("V_SHAKE_BACK")),
  kind("shakes", "stomp", speeds("V_SHAKE_LOW_TWICE")),
  kind("shakes", "vibrate", { normal: "H_VIBRATE", fast: "H_VIBRATE_FAST", faster: "H_VIBRATE_FASTEST" }),
  kind("shakes", "vibrate_round", "CIRCULAR_VIBRATE"),
  kind("shakes", "vibrate_corners", "VIBRATE_TO_CORNERS"),
  kind("shakes", "twist", { normal: "TWIST", twice: "TWIST_TWICE" }),
  kind("shakes", "nod", "PIVOT_SHAKE"),
  kind("shakes", "tip_shake", "TIP_AND_SHAKE"),
  kind("shakes", "shake_slide", speeds("V_SHAKE_H_SLIDE")),
  kind("shakes", "jolt", speeds("JOLT_RIGHT")),
  kind("shakes", "slam", "ROTATE_UP_SLAM_DOWN"),
  kind("sways", "tilt", { normal: "ROTATE_TO_SIDES", fast: "ROTATE_TO_SIDES_FAST", twice: "ROTATE_TO_SIDES_TWICE" }),
  kind("sways", "tilt_up", "ROTATE_UP_TO_SIDES"),
  kind("sways", "swing", { normal: "SWING_CONCAVE", fast: "SWING_CONCAVE_FAST", short: "SWING_CONCAVE_FAST_SHORT" }),
  kind("sways", "swing_low", { normal: "SWING_CONVEX", fast: "SWING_CONVEX_FAST", short: "SWING_CONVEX_FAST_SHORT" }),
  kind("sways", "rock", "H_PIVOT"),
  kind("sways", "wobble_sides", "H_SLIDE_WOBBLE"),
  kind("sways", "wobble_up", { small: "V_SLIDE_WOBBLE_SMALL", normal: "V_SLIDE_WOBBLE" }),
  kind("sways", "wobble_rise", "RISING_WOBBLE"),
  // The engine calls fast the one that takes the longest.
  kind("sways", "dip", { slow: "H_DIP_FAST", normal: "H_DIP", twice: "H_DIP_TWICE" }),
  kind("sways", "spin", { normal: "SPIN", long: "SPIN_LONG" }),
  kind("stretch", "taller", "V_STRETCH"),
  kind("stretch", "taller_both", twice("V_STRETCH_BOTH_ENDS")),
  kind("stretch", "wider", "H_STRETCH"),
  kind("stretch", "wider_far", twice("H_STRETCH_FAR")),
  kind("stretch", "swell", "CIRCULAR_STRETCH_TWICE"),
  kind("stretch", "spring", { normal: "V_SPRING", again: "V_REPEATED_SPRING" }),
  kind("stretch", "spring_rise", "SPRING_RISING"),
  kind("stretch", "accordion", speeds("H_SPRING")),
  kind("stretch", "accordion_sides", speeds("H_REPEATED_SPRING")),
  kind("size", "grow", { normal: "GROW", twice: "GROW_TWICE", stages: "GROW_IN_STAGES" }),
  kind("size", "grow_jerks", twice("GROW_STUTTER")),
  kind("size", "grow_shaking", "GROW_VIBRATE"),
  kind("size", "breathe", speeds("SHRINK_GROW")),
  kind("size", "breathe_shaking", speeds("SHRINK_GROW_VIBRATE")),
  kind("size", "lunge", "LUNGE_GROW"),
  kind("size", "go_away", "H_SLIDE_SHRINK"),
  kind("size", "go_round", "CIRCLE_INTO_BG"),
  kind("slides", "slide", speeds("H_SLIDE")),
  kind("slides", "float", { slow: "V_SLIDE_SLOW", normal: "V_SLIDE" }),
  kind("slides", "zigzag", { slow: "ZIGZAG_SLOW", fast: "ZIGZAG_FAST" }),
  kind("slides", "round", { slow: "CIRCLE_C_CLOCKWISE_SLOW", normal: "CIRCLE_C_CLOCKWISE", long: "CIRCLE_C_CLOCKWISE_LONG" }),
  kind("slides", "arc_small", twice("CONCAVE_ARC_SMALL")),
  kind("slides", "arc", twice("CONCAVE_ARC_LARGE")),
  kind("slides", "arcs", twice("CONVEX_DOUBLE_ARC")),
  kind("slides", "triangle", twice("TRIANGLE_DOWN")),
  kind("slides", "eight", "FIGURE_8"),
  kind("slides", "petals", "FOUR_PETAL"),
  kind("slides", "charge", "BACK_AND_LUNGE"),
  kind("slides", "step_forward", "TIP_MOVE_FORWARD"),
  kind("lights", "glow", { red: "GLOW_RED", orange: "GLOW_ORANGE", yellow: "GLOW_YELLOW", blue: "GLOW_BLUE", purple: "GLOW_PURPLE", black: "GLOW_BLACK" }),
  kind("lights", "glow_shaking", { white: "SHAKE_GLOW_WHITE_SLOW", purple: "SHAKE_GLOW_PURPLE_SLOW", black: "SHAKE_GLOW_BLACK_SLOW" }),
  kind("lights", "glow_red", speeds("SHAKE_GLOW_RED")),
  kind("lights", "glow_green", speeds("SHAKE_GLOW_GREEN")),
  kind("lights", "glow_blue", speeds("SHAKE_GLOW_BLUE")),
  kind("lights", "spark", "FLASH_YELLOW"),
  kind("lights", "spark_shaking", speeds("SHAKE_FLASH_YELLOW")),
  kind("lights", "blink", "FLICKER"),
  kind("lights", "blink_more", "FLICKER_INCREASING"),
];

/** Which kind a movement is, and in which way. */
export function kindOf(id: string): { kind: Kind; way: Way } | null {
  for (const k of KINDS) {
    const way = k.ways.find(([, name]) => name === id);
    if (way) return { kind: k, way: way[0] };
  }
  return null;
}

/** The movement of a kind that is looked at first: the usual one, or the first there is. */
export const usual = (k: Kind): string => (k.ways.find(([way]) => way === "normal") ?? k.ways[0])[1];

/** From behind the engine has three of each, and the nature of the Pokémon decides which one is seen. The one in the
 * middle says what it is like. */
export const BACKS: Record<string, [string, string, string]> = Object.fromEntries(
  (
    [
      ["H_VIBRATE", "H_VIBRATE_FASTEST", "H_VIBRATE_FAST", "H_VIBRATE"],
      ["H_SLIDE", "H_SLIDE_FAST", "H_SLIDE", "H_SLIDE_SLOW"],
      ["H_SPRING", "H_SPRING_FAST", "H_SPRING", "H_SPRING_SLOW"],
      ["H_SPRING_REPEATED", "H_REPEATED_SPRING_FAST", "H_REPEATED_SPRING", "H_REPEATED_SPRING_SLOW"],
      ["SHRINK_GROW", "SHRINK_GROW_FAST", "SHRINK_GROW", "SHRINK_GROW_SLOW"],
      ["GROW", "GROW_TWICE", "GROW", "GROW_IN_STAGES"],
      ["CIRCLE_COUNTERCLOCKWISE", "CIRCLE_C_CLOCKWISE_LONG", "CIRCLE_C_CLOCKWISE", "CIRCLE_C_CLOCKWISE_SLOW"],
      ["H_SHAKE", "H_SHAKE_FAST", "H_SHAKE", "H_SHAKE_SLOW"],
      ["V_SHAKE", "V_SHAKE_BACK_FAST", "V_SHAKE_BACK", "V_SHAKE_BACK_SLOW"],
      ["V_SHAKE_H_SLIDE", "V_SHAKE_H_SLIDE_FAST", "V_SHAKE_H_SLIDE", "V_SHAKE_H_SLIDE_SLOW"],
      ["V_STRETCH", "V_STRETCH_BOTH_ENDS_TWICE", "V_STRETCH_BOTH_ENDS", "V_STRETCH_BOTH_ENDS_SLOW"],
      ["H_STRETCH", "H_STRETCH_FAR_TWICE", "H_STRETCH_FAR", "H_STRETCH_FAR_SLOW"],
      ["GROW_STUTTER", "GROW_STUTTER_TWICE", "GROW_STUTTER", "GROW_STUTTER_SLOW"],
      ["V_SHAKE_LOW", "V_SHAKE_LOW_TWICE_FAST", "V_SHAKE_LOW_TWICE", "V_SHAKE_LOW_TWICE_SLOW"],
      ["TRIANGLE_DOWN", "TRIANGLE_DOWN_TWICE", "TRIANGLE_DOWN", "TRIANGLE_DOWN_SLOW"],
      ["CONCAVE_ARC_LARGE", "CONCAVE_ARC_LARGE_TWICE", "CONCAVE_ARC_LARGE", "CONCAVE_ARC_LARGE_SLOW"],
      ["CONVEX_DOUBLE_ARC", "CONVEX_DOUBLE_ARC_TWICE", "CONVEX_DOUBLE_ARC", "CONVEX_DOUBLE_ARC_SLOW"],
      ["CONCAVE_ARC_SMALL", "CONCAVE_ARC_SMALL_TWICE", "CONCAVE_ARC_SMALL", "CONCAVE_ARC_SMALL_SLOW"],
      ["DIP_RIGHT_SIDE", "H_DIP_TWICE", "H_DIP", "H_DIP_FAST"],
      ["SHRINK_GROW_VIBRATE", "SHRINK_GROW_VIBRATE_FAST", "SHRINK_GROW_VIBRATE", "SHRINK_GROW_VIBRATE_SLOW"],
      ["JOLT_RIGHT", "JOLT_RIGHT_FAST", "JOLT_RIGHT", "JOLT_RIGHT_SLOW"],
      ["SHAKE_FLASH_YELLOW", "SHAKE_FLASH_YELLOW_FAST", "SHAKE_FLASH_YELLOW", "SHAKE_FLASH_YELLOW_SLOW"],
      ["SHAKE_GLOW_RED", "SHAKE_GLOW_RED_FAST", "SHAKE_GLOW_RED", "SHAKE_GLOW_RED_SLOW"],
      ["SHAKE_GLOW_GREEN", "SHAKE_GLOW_GREEN_FAST", "SHAKE_GLOW_GREEN", "SHAKE_GLOW_GREEN_SLOW"],
      ["SHAKE_GLOW_BLUE", "SHAKE_GLOW_BLUE_FAST", "SHAKE_GLOW_BLUE", "SHAKE_GLOW_BLUE_SLOW"],
    ] as const
  ).map(([name, ...three]) => [`BACK_ANIM_${name}`, three.map((m) => `ANIM_${m}`) as [string, string, string]]),
);

// ---------------------------------------------------------------- the poses one after another

/** Ways of showing the two poses to start from. In pictures. */
export const RHYTHMS: { id: string; beats: MonBeat[] }[] = [
  { id: "once", beats: beatsOf([0, 15], [1, 40]) },
  { id: "twice", beats: beatsOf([0, 10], [1, 20], [0, 20], [1, 20]) },
  { id: "calm", beats: beatsOf([0, 30], [1, 30], [0, 30], [1, 30]) },
  { id: "flutter", beats: beatsOf([1, 6], [0, 6], [1, 6], [0, 6], [1, 6], [0, 6], [1, 6]) },
  { id: "blink", beats: beatsOf([0, 20], [1, 5], [0, 8], [1, 5]) },
  { id: "hold", beats: beatsOf([0, 10], [1, 90]) },
];

function beatsOf(...all: [number, number][]): MonBeat[] {
  return all.map(([pose, ticks]) => ({ pose, ticks }));
}

export const sameBeats = (a: MonBeat[], b: MonBeat[]): boolean => a.length === b.length && a.every((x, i) => x.pose === b[i].pose && x.ticks === b[i].ticks);

/** Changes how long one is seen, without going past what the game keeps. */
export function timed(beats: MonBeat[], at: number, ticks: number): MonBeat[] {
  const rest = ticksOf(beats) - beats[at].ticks;
  const now = Math.max(1, Math.min(LONGEST, WHOLE - rest, Math.round(ticks)));
  return beats.map((b, i) => (i === at ? { ...b, ticks: now } : b));
}

/** One more at the end, of the other pose. */
export function longer(beats: MonBeat[]): MonBeat[] {
  const last = beats[beats.length - 1];
  return roomFor(beats) ? [...beats, { pose: last ? 1 - last.pose : 0, ticks: Math.min(last?.ticks ?? 15, WHOLE - ticksOf(beats)) }] : beats;
}

export const roomFor = (beats: MonBeat[]): boolean => beats.length < MOST_BEATS && ticksOf(beats) < WHOLE;

/** What there is to keep: only what is not as it was. */
export function chosen(now: MonMoves, first: MonMoves): MonMotion {
  return {
    ...(now.beats.length > 0 && !sameBeats(now.beats, first.beats) ? { beats: now.beats } : {}),
    ...(now.front !== first.front ? { front: now.front } : {}),
    ...(now.wait !== first.wait ? { wait: now.wait } : {}),
    ...(now.back !== first.back ? { back: now.back } : {}),
  };
}

/** Seconds as people say them: «0,5 s». */
export const seconds = (ticks: number, comma: string): string => (Math.round((ticks / RATE) * 100) / 100).toString().replace(".", comma) + " s";
