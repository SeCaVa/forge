// Drawing with pixels, in memory: what each tool of the sprite editor does to a drawing.
// Nothing here touches the screen or the files, so it can be tested alone.
//
// A drawing is never changed in place: every tool gives back a new one, and what a tool leaves alone is the very same
// object as before. To undo is to go back to the one there was.
import { line } from "./paint";

export type Colour = [number, number, number];

/** Colours in one of the lists of the console. The first of each is the see-through one. */
export const ROW = 16;
/** Points across a square of the console: a big picture is made of them, and each one takes its colours from one list. */
export const SQUARE = 8;

/** One pose of a drawing: the number of the colour of every point, row by row. 0 is see-through. */
export type Pose = Uint8Array;

export interface Drawing {
  /** Points of a pose. */
  width: number;
  height: number;
  poses: Pose[];
  /** What each number looks like: one list of sixteen or, in some big pictures, several one after another. The first of
   * each is the see-through one and is not shown. */
  colours: Colour[];
  /** The colours of the shiny one, when the drawing has one. */
  shiny: Colour[] | null;
  /** The colours it has other times it is seen: at sunset, by night… */
  looks: Colour[][];
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Points cut or copied from a drawing, to put somewhere else. */
export interface Patch {
  w: number;
  h: number;
  px: Uint8Array;
}

export type Point = [number, number];

/** The colours of the drawing each time it is seen: the usual ones first. */
const times = (d: Drawing): Colour[][] => [d.colours, ...(d.shiny ? [d.shiny] : []), ...d.looks];
export const seenAs = (d: Drawing, look: number): Colour[] => times(d)[look] ?? d.colours;

/** A colour as the console shows it: 32 steps of red, of green and of blue. */
export function onConsole(c: Colour): Colour {
  return c.map((v) => {
    const five = Math.min(255, Math.max(0, Math.round(v))) >> 3;
    return (five << 3) | (five >> 2);
  }) as Colour;
}

export const sameColour = (a: Colour, b: Colour) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];

export const toHex = (c: Colour) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

/** What was typed as a colour (`#a1b2c3`, `a1b2c3` or `#abc`), or `null` if it is none. */
export function fromHex(text: string): Colour | null {
  const hex = text.trim().replace(/^#/, "");
  if (!/^([0-9a-f]{3}|[0-9a-f]{6})$/i.test(hex)) return null;
  const six = hex.length === 3 ? [...hex].map((d) => d + d).join("") : hex;
  return [0, 2, 4].map((i) => parseInt(six.slice(i, i + 2), 16)) as Colour;
}

/** The number of the colour closest to `c`, of those that are seen. The eye tells greens apart best and blues worst. */
export function nearest(colours: Colour[], c: Colour): number {
  let [best, least] = [1, Infinity];
  colours.forEach((o, i) => {
    if (i % ROW === 0) return;
    const far = 3 * (o[0] - c[0]) ** 2 + 6 * (o[1] - c[1]) ** 2 + (o[2] - c[2]) ** 2;
    if (far < least) [best, least] = [i, far];
  });
  return best;
}

/** The drawing with one of its poses changed for another. */
export function withPose(d: Drawing, n: number, pose: Pose): Drawing {
  return pose === d.poses[n] ? d : { ...d, poses: d.poses.map((p, i) => (i === n ? pose : p)) };
}

/** The points of a brush of `size` whose centre is on (x, y). */
export function brush(x: number, y: number, size: number): Point[] {
  const from = Math.floor((size - 1) / 2);
  const out: Point[] = [];
  for (let dy = 0; dy < size; dy++) for (let dx = 0; dx < size; dx++) out.push([x - from + dx, y - from + dy]);
  return out;
}

/** The same points and their reflections, when what is drawn on one side is drawn on the other too. */
export function mirrored(points: Point[], width: number, on: boolean): Point[] {
  return on ? points.concat(points.map(([x, y]) => [width - 1 - x, y] as Point)) : points;
}

/** The points with a colour. Those outside of the drawing do not count. */
export function dot(d: Drawing, pose: Pose, points: Point[], colour: number): Pose {
  let out: Pose | null = null;
  for (const [x, y] of points) {
    if (x < 0 || y < 0 || x >= d.width || y >= d.height) continue;
    const i = y * d.width + x;
    if ((out ?? pose)[i] === colour) continue;
    out ??= pose.slice();
    out[i] = colour;
  }
  return out ?? pose;
}

/** From one point to another with a brush, without gaps. */
export function stroke(from: Point, to: Point, size: number): Point[] {
  return line(from[0], from[1], to[0], to[1]).flatMap(([x, y]) => brush(x, y, size));
}

/** The rectangle between two corners, both included. */
export function between(a: Point, b: Point): Rect {
  const [x, y] = [Math.min(a[0], b[0]), Math.min(a[1], b[1])];
  return { x, y, w: Math.abs(a[0] - b[0]) + 1, h: Math.abs(a[1] - b[1]) + 1 };
}

export const inside = (r: Rect, [x, y]: Point) => x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h;

/** The part of a rectangle that falls in the drawing, or `null` if none does. */
export function clip(d: Drawing, r: Rect): Rect | null {
  const [x, y] = [Math.max(0, r.x), Math.max(0, r.y)];
  const [right, bottom] = [Math.min(d.width, r.x + r.w), Math.min(d.height, r.y + r.h)];
  return right > x && bottom > y ? { x, y, w: right - x, h: bottom - y } : null;
}

/** The points of a box, whole or only its edge of `size` points. */
export function box(a: Point, b: Point, filled: boolean, size: number): Point[] {
  const r = between(a, b);
  const out: Point[] = [];
  for (let y = 0; y < r.h; y++)
    for (let x = 0; x < r.w; x++) if (filled || Math.min(x, y, r.w - 1 - x, r.h - 1 - y) < size) out.push([r.x + x, r.y + y]);
  return out;
}

/** The points of the ellipse that fits in the box between two corners, whole or only its edge of `size` points. */
export function oval(a: Point, b: Point, filled: boolean, size: number): Point[] {
  const r = between(a, b);
  // Widths of every row, from the centre of its points: the same on both sides whatever the size.
  const half = (y: number) => {
    const ny = (y + 0.5 - r.h / 2) / (r.h / 2);
    return Math.max(0.5, Math.sqrt(Math.max(0, 1 - ny * ny)) * (r.w / 2));
  };
  const has = (x: number, y: number) => x >= 0 && y >= 0 && x < r.w && y < r.h && Math.abs(x + 0.5 - r.w / 2) <= half(y);
  const out: Point[] = [];
  for (let y = 0; y < r.h; y++)
    for (let x = 0; x < r.w; x++) {
      if (!has(x, y)) continue;
      const edge = !(has(x - size, y) && has(x + size, y) && has(x, y - size) && has(x, y + size));
      if (filled || edge) out.push([r.x + x, r.y + y]);
    }
  return out;
}

/** The patch of points of one colour around (x, y): those that touch by a side. */
export function patchAt(d: Drawing, pose: Pose, [x, y]: Point): Point[] {
  if (x < 0 || y < 0 || x >= d.width || y >= d.height) return [];
  const first = y * d.width + x;
  const seen = new Uint8Array(pose.length);
  const todo = [first];
  const out: Point[] = [];
  seen[first] = 1;
  while (todo.length) {
    const i = todo.pop()!;
    const [cx, cy] = [i % d.width, Math.floor(i / d.width)];
    out.push([cx, cy]);
    for (const [nx, ny] of [[cx - 1, cy], [cx + 1, cy], [cx, cy - 1], [cx, cy + 1]]) {
      if (nx < 0 || ny < 0 || nx >= d.width || ny >= d.height) continue;
      const n = ny * d.width + nx;
      if (seen[n] || pose[n] !== pose[first]) continue;
      seen[n] = 1;
      todo.push(n);
    }
  }
  return out;
}

/** Every point of the pose with the colour of the one at (x, y). */
export function alikeAt(d: Drawing, pose: Pose, [x, y]: Point): Point[] {
  if (x < 0 || y < 0 || x >= d.width || y >= d.height) return [];
  const colour = pose[y * d.width + x];
  const out: Point[] = [];
  pose.forEach((c, i) => c === colour && out.push([i % d.width, Math.floor(i / d.width)]));
  return out;
}

/** The points in a rectangle. What is out of the drawing is see-through. */
export function copy(d: Drawing, pose: Pose, r: Rect): Patch {
  const px = new Uint8Array(r.w * r.h);
  for (let y = 0; y < r.h; y++)
    for (let x = 0; x < r.w; x++) {
      const [cx, cy] = [r.x + x, r.y + y];
      if (cx >= 0 && cy >= 0 && cx < d.width && cy < d.height) px[y * r.w + x] = pose[cy * d.width + cx];
    }
  return { w: r.w, h: r.h, px };
}

export const clear = (d: Drawing, pose: Pose, r: Rect): Pose => dot(d, pose, box([r.x, r.y], [r.x + r.w - 1, r.y + r.h - 1], true, 1), 0);

/** The pose with a patch on it, its corner on (x, y). What is see-through in the patch lets the pose show. */
export function stamp(d: Drawing, pose: Pose, p: Patch, x: number, y: number): Pose {
  let out: Pose | null = null;
  for (let py = 0; py < p.h; py++)
    for (let px = 0; px < p.w; px++) {
      const [cx, cy, c] = [x + px, y + py, p.px[py * p.w + px]];
      if (!c || cx < 0 || cy < 0 || cx >= d.width || cy >= d.height) continue;
      const i = cy * d.width + cx;
      if ((out ?? pose)[i] === c) continue;
      out ??= pose.slice();
      out[i] = c;
    }
  return out ?? pose;
}

const mapped = (p: Patch, w: number, h: number, from: (x: number, y: number) => number): Patch => {
  const px = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[y * w + x] = p.px[from(x, y)];
  return { w, h, px };
};

/** Seen in a mirror: left is right. */
export const flip = (p: Patch): Patch => mapped(p, p.w, p.h, (x, y) => y * p.w + p.w - 1 - x);
/** Upside down. */
export const topple = (p: Patch): Patch => mapped(p, p.w, p.h, (x, y) => (p.h - 1 - y) * p.w + x);
/** A quarter of a turn, as the hands of a clock go. */
export const quarter = (p: Patch): Patch => mapped(p, p.h, p.w, (x, y) => (p.h - 1 - x) * p.w + y);

/** The whole pose, or the part in `r`, seen another way and put back in the same place. A quarter turn needs a square one. */
export function change(d: Drawing, pose: Pose, how: (p: Patch) => Patch, r: Rect = { x: 0, y: 0, w: d.width, h: d.height }): Pose {
  return stamp(d, clear(d, pose, r), how(copy(d, pose, r)), r.x, r.y);
}

/** The whole pose moved. What goes out by one side is lost, as when a sheet of paper is pushed. */
export function push(d: Drawing, pose: Pose, dx: number, dy: number): Pose {
  if (!dx && !dy) return pose;
  return stamp(d, new Uint8Array(pose.length), { w: d.width, h: d.height, px: pose }, dx, dy);
}

/** Whether a square of a pose, the one with its corner on (x, y), is not as it was. */
function differs(d: Drawing, was: Pose, now: Pose, x: number, y: number): boolean {
  for (let i = 0; i < SQUARE * SQUARE; i++) {
    const at = (y + (i >> 3)) * d.width + x + (i & 7);
    if (was[at] !== now[at]) return true;
  }
  return false;
}

/** The pose with a single list of colours in each square that has changed, that is all the console can show: the one of
 * the colour it was painted with (`lead`), or the one most of its points are of. The rest of the square takes the colours
 * of that list that are most like the ones it had. */
export function oneList(d: Drawing, was: Pose, now: Pose, lead = 0): Pose {
  if (d.colours.length <= ROW || was === now) return now;
  let out: Pose | null = null;
  const turned = new Map<number, number>();
  for (let y = 0; y < d.height; y += SQUARE)
    for (let x = 0; x < d.width; x += SQUARE) {
      if (!differs(d, was, now, x, y)) continue;
      const many = new Array<number>(d.colours.length / ROW).fill(0);
      let led = false;
      for (let i = 0; i < SQUARE * SQUARE; i++) {
        const c = now[(y + (i >> 3)) * d.width + x + (i & 7)];
        if (c) many[Math.floor(c / ROW)]++;
        led ||= !!c && c === lead;
      }
      if (many.filter(Boolean).length < 2) continue;
      const list = led ? Math.floor(lead / ROW) : many.indexOf(Math.max(...many));
      for (let i = 0; i < SQUARE * SQUARE; i++) {
        const at = (y + (i >> 3)) * d.width + x + (i & 7);
        const c = now[at];
        if (!c || Math.floor(c / ROW) === list) continue;
        const key = list * d.colours.length + c;
        if (!turned.has(key)) turned.set(key, list * ROW + nearest(d.colours.slice(list * ROW, (list + 1) * ROW), d.colours[c]));
        out ??= now.slice();
        out[at] = turned.get(key)!;
      }
    }
  return out ?? now;
}

/** A square of a drawing: which pose, and its corner. */
export type Square = [number, number, number];

/** The drawing with the squares that are the same one in the game changed at once. `twins`: which are, two by two. */
export function twinned(was: Drawing, now: Drawing, twins: [Square, Square][]): Drawing {
  if (was === now || was.poses.length !== now.poses.length) return now;
  let poses = now.poses;
  const along = (from: Square, to: Square) => {
    const [a, b] = [poses[from[0]], poses[to[0]]];
    if (!a || !b || !differs(now, was.poses[from[0]], a, from[1], from[2])) return;
    const made = stamp(now, clear(now, b, { x: to[1], y: to[2], w: SQUARE, h: SQUARE }), copy(now, a, { x: from[1], y: from[2], w: SQUARE, h: SQUARE }), to[1], to[2]);
    if (made.some((c, i) => c !== b[i])) poses = poses.map((p, n) => (n === to[0] ? made : p));
  };
  // One after another, there and back: what changes in one gets to all the ones that are the same.
  twins.forEach(([a, b]) => along(a, b));
  [...twins].reverse().forEach(([a, b]) => along(b, a));
  return poses === now.poses ? now : { ...now, poses };
}

/** Something taken off a pose: the drawing it was taken from, that pose without it, and what it is. */
export interface Held {
  from: Drawing;
  base: Pose;
  patch: Patch;
}

/** The drawing with what is held put there, or without it. It always starts from the one it was taken from: what it goes
 * over on the way is left as it was, also in the squares that are the same one as those. */
export function putDown(held: Held, n: number, at: { x: number; y: number } | null, twins: [Square, Square][] = []): Drawing {
  const { from, base, patch } = held;
  const pose = at ? stamp(from, base, patch, at.x, at.y) : base;
  return twinned(from, withPose(from, n, oneList(from, from.poses[n], pose)), twins);
}

/** One colour changed for another in every pose. */
export function recolour(d: Drawing, from: number, to: number): Drawing {
  if (from === to || !d.poses.some((p) => p.includes(from))) return d;
  return { ...d, poses: d.poses.map((p) => (p.includes(from) ? p.map((c) => (c === from ? to : c)) : p)) };
}

/** How many points each colour has in the whole drawing. */
export function counts(d: Drawing): number[] {
  const out = new Array<number>(d.colours.length).fill(0);
  for (const p of d.poses) for (const c of p) out[c]++;
  return out;
}

/** One of the colours changed for another, in the usual ones or in the ones it has another time (see `seenAs`). */
export function withColour(d: Drawing, look: number, n: number, c: Colour): Drawing {
  const list = times(d)[look];
  const seen = onConsole(c);
  if (!list?.[n] || sameColour(list[n], seen)) return d;
  const next = list.map((old, i) => (i === n ? seen : old));
  if (look === 0) return { ...d, colours: next };
  if (d.shiny && look === 1) return { ...d, shiny: next };
  const at = look - (d.shiny ? 2 : 1);
  return { ...d, looks: d.looks.map((l, i) => (i === at ? next : l)) };
}

/** A colour the game always has as far from another one as it came: how the two were each of the times they are seen. */
export interface After {
  of: number;
  at: number;
  came: [Colour, Colour][];
}

/** One of the colours changed for another, with the ones that go with it. */
export function withColours(d: Drawing, look: number, n: number, c: Colour, after: After[]): Drawing {
  const out = withColour(d, look, n, c);
  if (out === d) return d;
  const now = times(out)[look][n];
  return after.filter((a) => a.of === n && a.came[look]).reduce((next, { at, came }) => {
    const [was, there] = came[look];
    return withColour(next, look, at, there.map((v, i) => Math.min(31, Math.max(0, (v >> 3) + (now[i] >> 3) - (was[i] >> 3))) << 3) as Colour);
  }, out);
}

/** The rectangle where a pose has something, or `null` in an empty one. */
export function used(d: Drawing, pose: Pose): Rect | null {
  let [left, top, right, bottom] = [d.width, d.height, -1, -1];
  pose.forEach((c, i) => {
    if (!c) return;
    const [x, y] = [i % d.width, Math.floor(i / d.width)];
    [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
  });
  return right < 0 ? null : { x: left, y: top, w: right - left + 1, h: bottom - top + 1 };
}

/** Nearly all that is drawn is nearly white: on something white it would not be seen. */
export function pale(d: Drawing, pose: Pose): boolean {
  let [all, white] = [0, 0];
  for (const c of pose) {
    if (!c) continue;
    all++;
    if (Math.min(...d.colours[c]) >= 176) white++;
  }
  return all > 0 && white >= all * 0.6;
}

/** The pose as the bytes of a canvas: red, green, blue and how solid each point is. */
export function painted(d: Drawing, pose: Pose, look = 0): Uint8ClampedArray {
  const list = seenAs(d, look);
  const out = new Uint8ClampedArray(pose.length * 4);
  pose.forEach((c, i) => {
    if (!c) return;
    const [r, g, b] = list[c] ?? [255, 0, 255];
    out.set([r, g, b, 255], i * 4);
  });
  return out;
}

export function sameDrawing(a: Drawing, b: Drawing): boolean {
  if (a === b) return true;
  const lists = (x: Colour[] | null, y: Colour[] | null) => x === y || (!!x && !!y && x.length === y.length && x.every((c, i) => i % ROW === 0 || sameColour(c, y[i])));
  return (
    a.width === b.width &&
    a.height === b.height &&
    a.poses.length === b.poses.length &&
    lists(a.colours, b.colours) &&
    lists(a.shiny, b.shiny) &&
    a.looks.length === b.looks.length &&
    a.looks.every((l, n) => lists(l, b.looks[n])) &&
    a.poses.every((p, n) => p === b.poses[n] || p.every((c, i) => c === b.poses[n][i]))
  );
}

/** How many steps back there are, at most. */
const STEPS = 200;

/** The drawing and what it has been, to go back and forth. It does not change either: each step gives back another. */
export class Past<T> {
  private constructor(
    readonly now: T,
    private readonly before: T[],
    private readonly after: T[],
    /** What the last step was made with, when it can go on: the same colour being looked for is one step, not twenty. */
    private readonly going: string | null,
  ) {}

  static of<T>(now: T) {
    return new Past(now, [], [], null);
  }

  /** What is drawn from now on. The very same drawing is not a step, nor is going on with the same `going`. */
  to(next: T, going: string | null = null): Past<T> {
    if (next === this.now) return this;
    if (going !== null && going === this.going) return new Past(next, this.before, [], going);
    return new Past(next, [...this.before.slice(1 - STEPS), this.now], [], going);
  }

  get canUndo() {
    return this.before.length > 0;
  }

  get canRedo() {
    return this.after.length > 0;
  }

  undo(): Past<T> {
    if (!this.canUndo) return this;
    return new Past(this.before[this.before.length - 1], this.before.slice(0, -1), [this.now, ...this.after], null);
  }

  redo(): Past<T> {
    if (!this.canRedo) return this;
    return new Past(this.after[0], [...this.before, this.now], this.after.slice(1), null);
  }
}
