// Painting with the person's pieces: a thing goes on the ground there is, and a ground with edges chooses them.
// Nothing here touches the screen or the files, so it can be tested alone.
//
// On the board, a cell is its block and, in the high half, the block that is under it when it is a thing on a ground
// that is not the one of its picture. In the files each of those pairs is a square of its own, which the core makes.
import { TILE, type Board, type Change } from "./paint";
import type { OwnTold } from "./api";

export const blockOf = (cell: number) => cell & 0xffff;
export const underOf = (cell: number) => cell >>> 16;
const on = (block: number, under: number) => ((under << 16) | block) >>> 0;
const same = (a: number, b: number) => (a & TILE) === (b & TILE);

export interface OwnThing {
  /** Its place in the picture of the things without ground. */
  at: number;
  block: number;
  floor: number;
  behind: boolean;
}

export interface Edged {
  id: string;
  name: string;
  /** The block of each part. */
  parts: Record<string, number>;
  /** The squares that are one of its parts. */
  is: Set<number>;
}

/** The person's pieces, ready to be asked about. */
export interface Own {
  things: Map<number, OwnThing>;
  grounds: Map<number, number>;
  /** Of them, the ones that are plain ground. */
  flat: Set<number>;
  mixes: Map<number, { under: number; over: number }>;
  edged: Edged[];
  /** Squares not to offer: they are empty, or a pair of others. */
  hidden: Set<number>;
}

export function ownOf(told: OwnTold): Own {
  return {
    things: new Map(told.cosas.map((c, at) => [c.id, { at, block: c.bloque, floor: c.suelo, behind: c.detras }])),
    grounds: new Map(told.suelos.map((b) => [b & TILE, b])),
    flat: new Set(told.llanos),
    mixes: new Map(told.mezclas.map(([id, under, over]) => [id, { under, over }])),
    edged: told.terrenos.map((e) => ({ id: e.id, name: e.nombre, parts: e.partes, is: new Set(Object.values(e.partes).map((b) => b & TILE)) })),
    hidden: new Set([...told.libres, ...told.mezclas.map((m) => m[0])]),
  };
}

/** A block of the files as a cell of the board. */
export function read(own: Own, block: number): number {
  const mix = own.mixes.get(block & TILE);
  return mix ? on(mix.over | (block & ~TILE), mix.under) : block;
}

/** The ground of a cell, for what is painted on it: none where there is nothing to stand on. */
export function groundOf(own: Own, cell: number): number | null {
  if (underOf(cell)) return underOf(cell);
  const id = cell & TILE;
  // First, because the edge of a ground stays too, although one sees what it was made for through it.
  const ground = own.grounds.get(id);
  if (ground !== undefined) return ground;
  const thing = own.things.get(id);
  if (thing) return same(thing.floor, cell) ? null : thing.floor;
  // Of the game's, only what can be stepped on.
  return ((cell >> 10) & 3) === 0 ? blockOf(cell) : null;
}

/** The squares one sees in a cell, from the top down: a thing, the edge it stands on, and what that was made for. */
export function layers(own: Own | null, cell: number): number[] {
  const id = cell & TILE;
  const under = underOf(cell) || own?.things.get(id)?.floor;
  return under && (under & TILE) !== id ? [id, ...layers(own, under)] : [id];
}

/** What a block is when it is painted where there was `now`. */
export const lay = (own: Own, block: number, now: number) => stand(own, block, groundOf(own, now));

/** A block on a ground, or on the one it was made for. */
function stand(own: Own, block: number, ground: number | null): number {
  const thing = own.things.get(block & TILE);
  if (!thing || underOf(block)) return block;
  const under = ground ?? thing.floor;
  if (same(under, thing.floor)) return block;
  // Behind the top of a tree, one walks as on what is under it.
  const ways = thing.behind && block === thing.block ? under : block;
  return on((block & TILE) | (ways & 0xffff & ~TILE), under);
}

/** Which part of a ground with edges goes on a square, by where there is more of it (across and down from there). */
export function part(is: (dx: number, dy: number) => boolean): string {
  const [n, s, o, e] = [is(0, -1), is(0, 1), is(-1, 0), is(1, 0)];
  if (n && s && o && e) {
    const without = (
      [
        ["ino", -1, -1],
        ["ine", 1, -1],
        ["iso", -1, 1],
        ["ise", 1, 1],
      ] as const
    ).filter(([, dx, dy]) => !is(dx, dy));
    return without.length === 1 ? without[0][0] : "c";
  }
  // A strip one square wide has no part of its own: the side that leaves more to see.
  if (!n && !s) return o && e ? "n" : o ? "e" : e ? "o" : "c";
  if (!o && !e) return n && s ? "o" : n ? "s" : "n";
  return `${n ? (s ? "" : "s") : "n"}${o ? (e ? "" : "e") : "o"}`;
}

/** The block for a part. The middle has others to change with, always the same in the same place. */
function blockFor(edged: Edged, name: string, x: number, y: number): number {
  if (name !== "c" && edged.parts[name] !== undefined) return edged.parts[name];
  const others: number[] = [];
  for (let n = 2; edged.parts[`c${n}`] !== undefined; n++) others.push(edged.parts[`c${n}`]);
  const turn = Math.floor((((x * 7919) ^ (y * 104729)) * 31) / 8) % (5 + others.length);
  return turn < 5 ? edged.parts.c : others[turn - 5];
}

/** Whether a cell has a ground with edges, seen or under a thing. */
const has = (edged: Edged, cell: number) => edged.is.has(cell & TILE) || (underOf(cell) > 0 && edged.is.has(underOf(cell) & TILE));

/** The cells around some, and themselves. */
function around(b: Board, cells: Iterable<number>): Set<number> {
  const out = new Set<number>();
  for (const i of cells) {
    const [x, y] = [i % b.width, Math.floor(i / b.width)];
    for (let dy = -1; dy <= 1; dy++)
      for (let dx = -1; dx <= 1; dx++) if (x + dx >= 0 && x + dx < b.width && y + dy >= 0 && y + dy < b.height) out.add(i + dy * b.width + dx);
  }
  return out;
}

/** What is seen through the part of a ground with edges that goes on a cell: what there was or, if it was the middle of
 *  that same ground, the plain one next to it. `null`: the one it was made for. */
function through(own: Own, b: Board, edged: Edged, i: number): number | null {
  const now = b.blocks[i];
  if (!edged.is.has(now & TILE)) return groundOf(own, now);
  if (underOf(now)) return underOf(now);
  if (own.things.has(now & TILE)) return null;
  const beside = [...around(b, [i])].map((j) => groundOf(own, b.blocks[j]));
  return beside.find((ground) => ground !== null && own.flat.has(ground & TILE) && !edged.is.has(ground & TILE)) ?? null;
}

/** Gives each cell of a ground the part it needs now. */
function fit(own: Own, b: Board, edged: Edged, cells: Iterable<number>, is: (i: number) => boolean): Change[] {
  const out: Change[] = [];
  for (const i of cells) {
    if (!is(i)) continue;
    const [x, y] = [i % b.width, Math.floor(i / b.width)];
    // The edge of the map is no edge: it goes on out of it.
    const near = (dx: number, dy: number) => is(Math.min(b.height - 1, Math.max(0, y + dy)) * b.width + Math.min(b.width - 1, Math.max(0, x + dx)));
    const block = blockFor(edged, part(near), x, y);
    const now = b.blocks[i];
    // A thing that stands on it stays there. An edge one can see through is itself on the ground there was.
    const over = !edged.is.has(now & TILE) && edged.is.has(underOf(now) & TILE);
    const after = over ? on(blockOf(now), block) : stand(own, block, through(own, b, edged, i));
    if (after !== now) out.push({ i, before: now, after });
  }
  for (const c of out) b.blocks[c.i] = c.after;
  return out;
}

/** Paints a ground with edges on some cells, and the ones next to them that have it take the part they need now. */
export function spread(own: Own, b: Board, edged: Edged, cells: number[]): Change[] {
  const painted = new Set(cells);
  const is = (i: number) => painted.has(i) || has(edged, b.blocks[i]);
  // What stood on what is painted goes away, as with any other ground.
  const cleared: Change[] = [];
  for (const i of painted) {
    const now = b.blocks[i];
    if (edged.is.has(now & TILE)) continue;
    const after = groundOf(own, now) ?? now;
    if (after !== now) cleared.push({ i, before: now, after });
    b.blocks[i] = after;
  }
  const parts = fit(own, b, edged, around(b, painted), is);
  const first = new Map(cleared.map((c) => [c.i, c.before]));
  const out = parts.map((c) => ({ ...c, before: first.get(c.i) ?? c.before }));
  const done = new Set(parts.map((c) => c.i));
  return [...out, ...cleared.filter((c) => !done.has(c.i))];
}

/** After painting something else, the grounds with edges next to it that have been cut take new edges. */
export function mend(own: Own, b: Board, changed: number[]): Change[] {
  const out: Change[] = [];
  const cells = around(b, changed);
  for (const edged of own.edged) {
    const lost = changed.some((i) => !has(edged, b.blocks[i]));
    if (lost) out.push(...fit(own, b, edged, cells, (i) => has(edged, b.blocks[i])));
  }
  return out;
}

/** The cells that differ from what is saved, with what is under each thing. */
export function pendingOwn(own: Own, b: Board, saved: Uint32Array): { x: number; y: number; block: number; debajo?: number }[] {
  const out = [];
  for (let i = 0; i < b.blocks.length; i++) {
    const cell = b.blocks[i];
    if (cell === saved[i]) continue;
    const under = underOf(cell) || own.things.get(cell & TILE)?.floor;
    out.push({ x: i % b.width, y: Math.floor(i / b.width), block: blockOf(cell), ...(under ? { debajo: under } : {}) });
  }
  return out;
}
