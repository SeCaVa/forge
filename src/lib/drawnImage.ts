// A picture of the person's that is drawn in Forge and not picked from a file: what its sheet starts as, how one there is
// already gets on it, and the PNG it goes to the core as, that takes it as any other image.
// Nothing here touches the screen but `readPoints`, so it can be tested alone.
import { clip, copy, nearest, onConsole, ROW, used, type Colour, type Drawing, type Pose, type Rect } from "./pixels";

/** Points across a square of the maps, and how many of those a piece can take on each side. */
export const CELL = 16;
export const MOST_CELLS = 16;

/** What there is to paint with at first. The same for everything: the pieces of a map that share their colours take less room in the game. */
const PAINTS: Colour[] = [
  [24, 24, 40], [248, 248, 248], [184, 184, 200], [96, 96, 120], [40, 104, 56],
  [80, 168, 72], [152, 216, 104], [96, 56, 40], [168, 104, 56], [232, 208, 144],
  [40, 72, 152], [72, 144, 224], [160, 216, 248], [208, 56, 56], [248, 208, 72],
];

/** An image as the console can show it: the colour of each point, with 5 bits a channel in one number, or -1 where nothing is seen. */
export interface Points {
  w: number;
  h: number;
  px: Int16Array;
  /** It has black behind. */
  solid?: boolean;
}

const packed = ([r, g, b]: ArrayLike<number> & Iterable<number>) => ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
const channel = (c: number, n: number) => (c >> (10 - 5 * n)) & 31;
const colourOf = (c: number) => onConsole([0, 1, 2].map((n) => channel(c, n) << 3) as Colour);

/** The bytes of a canvas as the core reads an image. `solid`: it has black behind, and what is half see-through is seen over it. */
export function pointsOf(rgba: ArrayLike<number>, w: number, h: number, solid = false): Points {
  const px = new Int16Array(w * h);
  for (let i = 0; i < px.length; i++) {
    const a = rgba[i * 4 + 3];
    const c = [0, 1, 2].map((n) => (solid ? Math.floor((rgba[i * 4 + n] * a + 127) / 255) : rgba[i * 4 + n]));
    px[i] = a >= (solid ? 1 : 128) ? packed(c) : -1;
  }
  return { w, h, px, solid };
}

export async function readPoints(png: string, solid = false): Promise<Points> {
  const bad = { code: "drawing_image_bad", detail: "" };
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(bad);
    img.src = png;
  });
  const canvas = document.createElement("canvas");
  const [w, h] = ([canvas.width, canvas.height] = [img.naturalWidth, img.naturalHeight]);
  const g = canvas.getContext("2d");
  if (!g) throw bad;
  g.drawImage(img, 0, 0);
  return pointsOf(g.getImageData(0, 0, w, h).data, w, h, solid);
}

/** The colours a drawing of Forge was painted with, in their order: its PNG says them. `null` in most of the others. */
export function listIn(png: string): Colour[] | null {
  // They come before the points.
  const start = atob(png.slice(png.indexOf(",") + 1).slice(0, 4096));
  const at = start.indexOf(`\0\0\0${String.fromCharCode(ROW * 3)}PLTE`) + 8;
  if (at < 8 || start.length < at + ROW * 3) return null;
  return Array.from({ length: ROW }, (_, n) => [0, 1, 2].map((i) => start.charCodeAt(at + n * 3 + i)) as Colour);
}

/** Without the colour of the corner wherever it gets to the edge, as the core takes a background away: pose by pose. */
export function withoutBackground({ w, h, px }: Points, poses: number): Points {
  const out = px.slice();
  const wide = w / poses;
  for (let left = 0; left < w; left += wide) {
    const back = px[left];
    if (back < 0) continue;
    const todo: number[] = [];
    for (let x = 0; x < wide; x++) todo.push(left + x, (h - 1) * w + left + x);
    for (let y = 0; y < h; y++) todo.push(y * w + left, y * w + left + wide - 1);
    while (todo.length) {
      const i = todo.pop()!;
      if (out[i] !== back) continue;
      out[i] = -1;
      const x = (i % w) - left;
      if (x > 0) todo.push(i - 1);
      if (x < wide - 1) todo.push(i + 1);
      if (i >= w) todo.push(i - w);
      if (i + w < out.length) todo.push(i + w);
    }
  }
  return { w, h, px: out };
}

/** The colours that stand for all of these, `most` at most: the group that is spread the most is cut in two again and again. */
function merged(count: Map<number, number>, most: number): number[] {
  type Group = { all: [number, number][]; by: number; spread: number };
  const group = (all: [number, number][]): Group => {
    const wide = [0, 1, 2].map((n) => {
      const v = all.map(([c]) => channel(c, n));
      return v.reduce((a, b) => Math.max(a, b)) - v.reduce((a, b) => Math.min(a, b));
    });
    const by = wide.indexOf(Math.max(...wide));
    const seen = all.reduce((sum, [, n]) => sum + n, 0);
    return { all, by, spread: wide[by] * (Math.floor(Math.log2(seen)) + 1) };
  };
  const groups = [group([...count])];
  while (groups.length < most) {
    const at = groups.reduce((best, g, i) => (g.spread > groups[best].spread ? i : best), 0);
    const { all, by, spread } = groups[at];
    if (spread === 0) break;
    all.sort(([a], [b]) => channel(a, by) - channel(b, by) || a - b);
    const half = all.reduce((sum, [, n]) => sum + n, 0) / 2;
    let [cut, seen] = [0, 0];
    while (cut < all.length - 1 && seen <= half) seen += all[cut++][1];
    groups.splice(at, 1, group(all.slice(0, cut)), group(all.slice(cut)));
  }
  return groups.map(({ all }) => {
    const seen = all.reduce((sum, [, n]) => sum + n, 0);
    return [0, 1, 2].reduce((c, n) => (c << 5) | Math.round(all.reduce((sum, [p, times]) => sum + channel(p, n) * times, 0) / seen), 0);
  });
}

/** An image with its poses side by side, to draw in it. `list`: the colours it was painted with, that go on in their places.
 * `fewer`: it had more than there can be here, and the ones that are most alike are one. */
export function drawingOf({ w, h, px, solid }: Points, poses: number, list: Colour[] | null = null): { drawing: Drawing; fewer: boolean } {
  const count = new Map<number, number>();
  for (const c of px) if (c >= 0) count.set(c, (count.get(c) ?? 0) + 1);
  // Over black, what is black can go unpainted, and leaves room for one more.
  if (solid && count.size === ROW) count.delete(0);
  const fewer = count.size >= ROW;
  const kept = fewer ? merged(count, ROW - 1) : [...count.keys()];
  const mine = list?.map(packed);
  const paints = mine && kept.every((c) => mine.indexOf(c, 1) > 0) ? mine : [0, ...[...new Set([...kept, ...PAINTS.map(packed)])].slice(0, ROW - 1)];
  const colours = paints.map(colourOf);
  const turn = new Map([...count.keys()].map((c) => [c, fewer ? nearest(colours, colourOf(c)) : paints.indexOf(c, 1)]));
  const width = w / poses;
  const pose = (n: number): Pose => Uint8Array.from({ length: width * h }, (_, i) => turn.get(px[Math.floor(i / width) * w + n * width + (i % width)]) ?? 0);
  return { drawing: { width, height: h, poses: Array.from({ length: poses }, (_, n) => pose(n)), colours, shiny: null, looks: [] }, fewer };
}

/** A sheet with nothing on it. */
export const blank = (width: number, height: number): Drawing => drawingOf({ w: width, h: height, px: new Int16Array(width * height).fill(-1) }, 1).drawing;

export const bare = (d: Drawing): boolean => !d.poses.some((p) => p.some((c) => c !== 0));

/** The part of a drawing in a rectangle, that may go past it. */
export const cut = (d: Drawing, r: Rect): Drawing => ({ ...d, width: r.w, height: r.h, poses: d.poses.map((p) => copy(d, p, r).px) });

/** Where something is drawn in any of its poses, or `null` in an empty one. */
function drawn(d: Drawing): Rect | null {
  const all = d.poses.flatMap((p) => used(d, p) ?? []);
  if (all.length === 0) return null;
  const [x, y] = [Math.min(...all.map((r) => r.x)), Math.min(...all.map((r) => r.y))];
  return { x, y, w: Math.max(...all.map((r) => r.x + r.w)) - x, h: Math.max(...all.map((r) => r.y + r.h)) - y };
}

const whole = (n: number) => n % CELL === 0;

/** On the squares of the map, where the core puts it: one of whole squares stays as it is, and any other goes in the
 * middle, standing on the bottom. */
export function onCells(d: Drawing): Drawing {
  const most = CELL * MOST_CELLS;
  if (whole(d.width) && whole(d.height) && d.width <= most && d.height <= most) return d;
  const r = drawn(d);
  if (!r) return d;
  const up = (n: number) => Math.ceil(n / CELL) * CELL;
  if (whole(d.width) && whole(d.height)) {
    const [x, y] = [r.x - (r.x % CELL), r.y - (r.y % CELL)];
    return cut(d, { x, y, w: up(r.x + r.w - x), h: up(r.y + r.h - y) });
  }
  const [w, h] = [up(r.w), up(r.h)];
  return cut(d, { x: r.x - Math.floor((w - r.w) / 2), y: r.y + r.h - h, w, h });
}

/** On a sheet of this size, in its middle. */
export const centred = (d: Drawing, w: number, h: number): Drawing => cut(d, { x: -Math.floor((w - d.width) / 2), y: -Math.floor((h - d.height) / 2), w, h });

/** The same drawing with more squares, or fewer: it stands on the same floor, in the middle or by its `left`, and what goes
 * past the new sheet is lost. */
export function withCells(d: Drawing, w: number, h: number, left = false): { drawing: Drawing; loses: boolean } {
  const x = left ? 0 : Math.trunc((d.width - w) / 2 / CELL) * CELL;
  const r = { x, y: d.height - h, w, h };
  const [was, stays] = [drawn(d), clip(d, r)];
  const loses = !!was && (!stays || was.x < stays.x || was.y < stays.y || was.x + was.w > stays.x + stays.w || was.y + was.h > stays.y + stays.h);
  return { drawing: cut(d, r), loses };
}

/** With this many poses. The new ones start as the last there was, to change only what moves. */
export const withPoses = (d: Drawing, n: number): Drawing => ({ ...d, poses: Array.from({ length: n }, (_, i) => d.poses[Math.min(i, d.poses.length - 1)]) });

// ---------------------------------------------------------------- the PNG

const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? (n >>> 1) ^ 0xedb88320 : n >>> 1;
  return n;
});

const four = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];

function joined(parts: ArrayLike<number>[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((sum, p) => sum + p.length, 0));
  parts.reduce((at, p) => (out.set(p, at), at + p.length), 0);
  return out;
}

function chunk(type: string, data: ArrayLike<number>): Uint8Array {
  const body = joined([[...type].map((c) => c.charCodeAt(0)), data]);
  const crc = body.reduce((c, b) => CRC[(c ^ b) & 255] ^ (c >>> 8), 0xffffffff);
  return joined([four(data.length), body, four(~crc >>> 0)]);
}

/** Bytes as a PNG wants them packed, but just as they are: what is drawn here is small. */
function stored(data: Uint8Array): Uint8Array {
  const MOST = 0xffff;
  const parts: ArrayLike<number>[] = [[0x78, 0x01]];
  for (let at = 0; at < data.length; at += MOST) {
    const n = Math.min(MOST, data.length - at);
    parts.push([at + n >= data.length ? 1 : 0, n & 255, n >> 8, ~n & 255, (~n >> 8) & 255], data.subarray(at, at + n));
  }
  let [a, b] = [1, 0];
  for (const v of data) {
    a = (a + v) % 65521;
    b = (b + a) % 65521;
  }
  return joined([...parts, four(((b << 16) | a) >>> 0)]);
}

/** The drawing as an image, with these poses side by side: a data URL of a PNG with its list of colours, the first of them see-through. */
export function pngOf(d: Drawing, poses: Pose[] = d.poses): string {
  const [w, h] = [d.width * poses.length, d.height];
  const rows = new Uint8Array((w + 1) * h);
  poses.forEach((p, n) => {
    for (let y = 0; y < h; y++) rows.set(p.subarray(y * d.width, (y + 1) * d.width), y * (w + 1) + 1 + n * d.width);
  });
  const png = joined([
    [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a],
    chunk("IHDR", [...four(w), ...four(h), 8, 3, 0, 0, 0]),
    chunk("PLTE", d.colours.flat()),
    chunk("tRNS", [0]),
    chunk("IDAT", stored(rows)),
    chunk("IEND", []),
  ]);
  let text = "";
  for (let at = 0; at < png.length; at += 0x8000) text += String.fromCharCode(...png.subarray(at, at + 0x8000));
  return `data:image/png;base64,${btoa(text)}`;
}
