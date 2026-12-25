// Painting a map in memory: what a brush stroke, a fill or an undo changes.
// Nothing here touches the screen or the files, so it can be tested alone.
import type { Palette, Piece } from "./api";

/** Bits of a block that say which tile it is; the rest are collision and elevation. */
export const TILE = 0x3ff;

/** Whether a block stops the player (its collision bits are not 0). */
export const blocksWay = (block: number) => ((block >> 10) & 3) !== 0;

/** In a stamp: a cell it does not have. The map keeps what it had there. */
export const HOLE = -1;

/** How to paint the tiles taken from the palette. */
export type Walk = "usual" | "open" | "solid";

/** A rectangle of blocks to paint with. */
export interface Stamp {
  width: number;
  height: number;
  /** Whole blocks (tile, collision and elevation), row by row; `HOLE` where it has nothing. */
  blocks: number[];
  /** A whole thing of the game's maps (a house, a tree): it is painted exactly as the game has it. */
  piece?: boolean;
  /** A piece made from an image of the person's. */
  mine?: boolean;
  /** One of theirs that is a ground with edges (its `id`): they are chosen while painting. */
  edged?: string;
  /** Palette entries it was made from. Absent when copied from a map: that is pasted exactly as it was. */
  entries?: number[];
  /** How those entries were turned into blocks. */
  walk?: Walk;
}

export interface Change {
  /** Cell: `y * width + x`. */
  i: number;
  before: number;
  after: number;
}

/** A map being painted: its size and its blocks, changed in place. See `ownPaint.ts` for what is over 16 bits. */
export interface Board {
  width: number;
  height: number;
  blocks: Uint32Array;
}

/** What a block of a stamp is where there was another: with the person's things, the ground stays. */
export type Lay = (block: number, now: number) => number;
const asIs: Lay = (block) => block;

export function stampFromPalette(p: Palette, entries: number[], width: number, walk: Walk): Stamp {
  return { width, height: entries.length / width, blocks: entries.map((e) => p[walk][e]), entries, walk };
}

/** A whole thing of the game, or one of the person's, ready to paint. */
export function stampFromPiece(p: Piece): Stamp {
  return { width: p.width, height: p.height, blocks: p.blocks, piece: true, mine: p.mine !== null };
}

/** Copies the rectangle between two cells of the map, both included. */
export function stampFromMap(b: Board, x0: number, y0: number, x1: number, y1: number): Stamp {
  const [left, top] = [Math.min(x0, x1), Math.min(y0, y1)];
  const [width, height] = [Math.abs(x1 - x0) + 1, Math.abs(y1 - y0) + 1];
  const blocks: number[] = [];
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) blocks.push(b.blocks[(top + y) * b.width + left + x]);
  return { width, height, blocks };
}

const mod = (a: number, n: number) => ((a % n) + n) % n;

/**
 * Where the stamp goes when the pointer is on (x, y) in a stroke that began on
 * (startX, startY): on a grid of the stamp's size, so that dragging a piece of
 * several tiles lays copies side by side instead of smearing it.
 */
export function snap(stamp: Stamp, startX: number, startY: number, x: number, y: number): [number, number] {
  return [x - mod(x - startX, stamp.width), y - mod(y - startY, stamp.height)];
}

/** Puts the stamp with its top-left corner on (x, y). Returns what changed. */
export function place(b: Board, stamp: Stamp, x: number, y: number, lay: Lay = asIs): Change[] {
  const out: Change[] = [];
  for (let sy = 0; sy < stamp.height; sy++)
    for (let sx = 0; sx < stamp.width; sx++) {
      const [cx, cy] = [x + sx, y + sy];
      if (cx < 0 || cy < 0 || cx >= b.width || cy >= b.height) continue;
      const i = cy * b.width + cx;
      const block = stamp.blocks[sy * stamp.width + sx];
      const after = block < 0 ? block : lay(block, b.blocks[i]);
      if (after < 0 || b.blocks[i] === after) continue;
      out.push({ i, before: b.blocks[i], after });
      b.blocks[i] = after;
    }
  return out;
}

/** The patch of equal tiles around (x, y). */
export function patch(b: Board, x: number, y: number): number[] {
  if (x < 0 || y < 0 || x >= b.width || y >= b.height) return [];
  const target = b.blocks[y * b.width + x] & TILE;
  const seen = new Uint8Array(b.width * b.height);
  const todo = [y * b.width + x];
  const out: number[] = [];
  seen[todo[0]] = 1;
  while (todo.length) {
    const i = todo.pop()!;
    out.push(i);
    const [cx, cy] = [i % b.width, Math.floor(i / b.width)];
    for (const [nx, ny] of [
      [cx - 1, cy],
      [cx + 1, cy],
      [cx, cy - 1],
      [cx, cy + 1],
    ]) {
      if (nx < 0 || ny < 0 || nx >= b.width || ny >= b.height) continue;
      const n = ny * b.width + nx;
      if (seen[n] || (b.blocks[n] & TILE) !== target) continue;
      seen[n] = 1;
      todo.push(n);
    }
  }
  return out;
}

/**
 * Fills the patch of equal tiles around (x, y) with the stamp, repeated like
 * wallpaper from that cell. Returns what changed.
 */
export function fill(b: Board, stamp: Stamp, x: number, y: number, lay: Lay = asIs): Change[] {
  const out: Change[] = [];
  for (const i of patch(b, x, y)) {
    const [cx, cy] = [i % b.width, Math.floor(i / b.width)];
    const block = stamp.blocks[mod(cy - y, stamp.height) * stamp.width + mod(cx - x, stamp.width)];
    const after = block < 0 ? block : lay(block, b.blocks[i]);
    if (after >= 0 && b.blocks[i] !== after) out.push({ i, before: b.blocks[i], after });
  }
  for (const c of out) b.blocks[c.i] = c.after;
  return out;
}

/** Every cell on the straight line between two cells, both included: a fast drag leaves no gaps. */
export function line(x0: number, y0: number, x1: number, y1: number): [number, number][] {
  const out: [number, number][] = [];
  const [dx, dy] = [Math.abs(x1 - x0), -Math.abs(y1 - y0)];
  const [sx, sy] = [x0 < x1 ? 1 : -1, y0 < y1 ? 1 : -1];
  let [x, y, err] = [x0, y0, dx + dy];
  for (;;) {
    out.push([x, y]);
    if (x === x1 && y === y1) return out;
    const e2 = 2 * err;
    if (e2 >= dy) {
      err += dy;
      x += sx;
    }
    if (e2 <= dx) {
      err += dx;
      y += sy;
    }
  }
}

/** Joins the changes of one stroke: a cell painted twice keeps how it was at first. */
export function merge(into: Map<number, Change>, changes: Change[]) {
  for (const c of changes) {
    const first = into.get(c.i);
    into.set(c.i, first ? { ...first, after: c.after } : c);
  }
}

/** What has been painted, to take it back and to put it again. */
export class History {
  private done: Change[][] = [];
  private undone: Change[][] = [];

  /** Records one stroke. A stroke that changed nothing is not a step. */
  push(changes: Change[]) {
    const real = changes.filter((c) => c.before !== c.after);
    if (!real.length) return;
    this.done.push(real);
    this.undone = [];
  }

  get canUndo() {
    return this.done.length > 0;
  }

  get canRedo() {
    return this.undone.length > 0;
  }

  /** Takes the last stroke back. Returns the cells to draw again. */
  undo(b: Board): number[] {
    const step = this.done.pop();
    if (!step) return [];
    for (const c of step) b.blocks[c.i] = c.before;
    this.undone.push(step);
    return step.map((c) => c.i);
  }

  redo(b: Board): number[] {
    const step = this.undone.pop();
    if (!step) return [];
    for (const c of step) b.blocks[c.i] = c.after;
    this.done.push(step);
    return step.map((c) => c.i);
  }
}

/** The cells that differ from what is saved, as the save call wants them. */
export function pending(b: Board, saved: Uint32Array): { x: number; y: number; block: number }[] {
  const out = [];
  for (let i = 0; i < b.blocks.length; i++) {
    if (b.blocks[i] !== saved[i]) out.push({ x: i % b.width, y: Math.floor(i / b.width), block: b.blocks[i] });
  }
  return out;
}

/** What the list shows: whole things, or single tiles in one of four ways. */
export type Filter = "pieces" | "all" | "map" | "doors" | "common";

/** How many tiles «Los más usados» shows. */
const COMMON = 64;

/** The palette entries a filter shows, in the order they are shown. `hidden`: tiles not to offer. */
export function shown(p: Palette, filter: Filter, b: Board, hidden?: Set<number>): number[] {
  if (filter === "pieces") return [];
  const all = p.ids.map((_, e) => e).filter((e) => !hidden?.has(p.ids[e]));
  if (filter === "doors") return all.filter((e) => p.door[e] === 1);
  if (filter === "map") {
    const here = new Set<number>();
    for (const block of b.blocks) here.add(block & TILE);
    return all.filter((e) => here.has(p.ids[e]));
  }
  if (filter === "common") {
    return all
      .filter((e) => p.used[e] > 0)
      .sort((a, c) => p.used[c] - p.used[a] || a - c)
      .slice(0, COMMON);
  }
  return all;
}
