import { describe, expect, it } from "vitest";
import type { Palette } from "./api";
import { HOLE, History, blocksWay, fill, line, merge, pending, place, shown, snap, stampFromMap, stampFromPalette, stampFromPiece, type Board, type Change } from "./paint";

/** A 4×3 map of grass (tile 1, walkable at elevation 3). */
const board = (): Board => ({ width: 4, height: 3, blocks: new Uint32Array(12).fill(0x3001) });

const palette: Palette = {
  imagen: "",
  columns: 8,
  ids: [0, 1, 2, 3, 512],
  door: [0, 0, 0, 1, 0],
  usual: [0x3000, 0x3001, 0x0402, 0x3003, 0x3200],
  open: [0x3000, 0x3001, 0x3002, 0x3003, 0x3200],
  solid: [0x0400, 0x0401, 0x0402, 0x0403, 0x0600],
  used: [0, 40, 7, 2, 7],
  tilesets: ["gTileset_Uno", "gTileset_Dos"],
  propias: null,
  pieces: [{ width: 3, height: 2, blocks: [HOLE, 0x0402, HOLE, 0x0402, 0x3003, 0x0402], door: true, local: false, times: 4, mine: null, id: null }],
};

describe("pintar un mapa", () => {
  it("pinta cada tile como suele estar en el juego, o como se le pida", () => {
    // a tree (entry 2) blocks the way unless told otherwise
    expect(stampFromPalette(palette, [2], 1, "usual").blocks).toEqual([0x0402]);
    expect(stampFromPalette(palette, [2], 1, "open").blocks).toEqual([0x3002]);
    expect(stampFromPalette(palette, [1, 2], 2, "solid")).toEqual({ width: 2, height: 1, blocks: [0x0401, 0x0402], entries: [1, 2], walk: "solid" });
    expect([blocksWay(0x0402), blocksWay(0x3002)]).toEqual([true, false]);
  });

  it("pone un trozo y dice qué ha cambiado", () => {
    const b = board();
    const stamp = { width: 2, height: 2, blocks: [0x3001, 0x0402, 0x0402, 0x3003] };
    const changes = place(b, stamp, 3, 2);
    // only the corner fits, and it was already grass
    expect(changes).toEqual([]);
    expect(place(b, stamp, 2, 1)).toEqual([
      { i: 7, before: 0x3001, after: 0x0402 },
      { i: 10, before: 0x3001, after: 0x0402 },
      { i: 11, before: 0x3001, after: 0x3003 },
    ]);
    expect(place(b, stamp, -1, -1)).toEqual([{ i: 0, before: 0x3001, after: 0x3003 }]);
  });

  it("al arrastrar un trozo de varios tiles lo repite sin pisarlo", () => {
    const stamp = { width: 2, height: 3, blocks: [1, 2, 3, 4, 5, 6] };
    expect(snap(stamp, 5, 5, 5, 5)).toEqual([5, 5]);
    expect(snap(stamp, 5, 5, 6, 7)).toEqual([5, 5]);
    expect(snap(stamp, 5, 5, 7, 8)).toEqual([7, 8]);
    expect(snap(stamp, 5, 5, 4, 4)).toEqual([3, 2]);
    // one tile follows the pointer
    expect(snap({ width: 1, height: 1, blocks: [1] }, 5, 5, 2, 9)).toEqual([2, 9]);
  });

  it("pinta una pieza entera sin tocar lo que queda en sus huecos", () => {
    const b = board();
    b.blocks[0] = 0x3003;
    const stamp = stampFromPiece(palette.pieces[0]);
    expect(stamp).toMatchObject({ width: 3, height: 2, piece: true });
    const changes = place(b, stamp, 0, 0);
    // the two top corners keep what the map had: a door and grass
    expect([...b.blocks.slice(0, 8)]).toEqual([0x3003, 0x0402, 0x3001, 0x3001, 0x0402, 0x3003, 0x0402, 0x3001]);
    expect(changes.map((c) => c.i)).toEqual([1, 4, 5, 6]);
    // the same when a zone is filled with it
    const c = board();
    fill(c, stamp, 0, 0);
    expect([...c.blocks.slice(0, 3)]).toEqual([0x3001, 0x0402, 0x3001]);
    expect(shown(palette, "pieces", b)).toEqual([]);
  });

  it("copia un trozo del mapa tal cual", () => {
    const b = board();
    b.blocks.set([0x0402, 0x3003], 5);
    expect(stampFromMap(b, 2, 1, 1, 0)).toEqual({ width: 2, height: 2, blocks: [0x3001, 0x3001, 0x0402, 0x3003] });
    expect(stampFromMap(b, 3, 2, 3, 2)).toEqual({ width: 1, height: 1, blocks: [0x3001] });
  });

  it("rellena solo la zona del mismo tile", () => {
    const b = board();
    // a wall down the second column splits the map in two
    for (const i of [1, 5, 9]) b.blocks[i] = 0x0402;
    const changes = fill(b, { width: 1, height: 1, blocks: [0x3003] }, 3, 1);
    expect(changes.map((c) => c.i).sort((x, y) => x - y)).toEqual([2, 3, 6, 7, 10, 11]);
    expect([...b.blocks]).toEqual([0x3001, 0x0402, 0x3003, 0x3003, 0x3001, 0x0402, 0x3003, 0x3003, 0x3001, 0x0402, 0x3003, 0x3003]);
    // with a piece of two tiles it makes a pattern from the cell that was clicked
    fill(b, { width: 2, height: 1, blocks: [0x3001, 0x3200] }, 2, 0);
    expect([...b.blocks.slice(0, 4)]).toEqual([0x3001, 0x0402, 0x3001, 0x3200]);
    // the same tile with another collision is still the same patch
    b.blocks[3] = 0x0401;
    expect(fill(b, { width: 1, height: 1, blocks: [0x3003] }, 0, 0).map((c) => c.i)).toEqual([0, 4, 8]);
  });

  it("un arrastre rápido no deja huecos", () => {
    expect(line(0, 0, 3, 1)).toEqual([
      [0, 0],
      [1, 0],
      [2, 1],
      [3, 1],
    ]);
    expect(line(2, 2, 2, 2)).toEqual([[2, 2]]);
    expect(line(1, 3, 1, 0).length).toBe(4);
  });

  it("deshace y rehace trazos enteros", () => {
    const b = board();
    const h = new History();
    const one = { width: 1, height: 1, blocks: [0x0402] };
    // one stroke over two cells, the second painted twice
    const stroke = new Map<number, Change>();
    merge(stroke, place(b, one, 0, 0));
    merge(stroke, place(b, one, 1, 0));
    merge(stroke, place(b, { width: 1, height: 1, blocks: [0x3003] }, 1, 0));
    h.push([...stroke.values()]);
    h.push(place(b, one, 3, 2));
    h.push([]);
    expect([b.blocks[0], b.blocks[1], b.blocks[11]]).toEqual([0x0402, 0x3003, 0x0402]);
    expect(h.undo(b)).toEqual([11]);
    expect(h.undo(b).sort()).toEqual([0, 1]);
    expect([...b.blocks]).toEqual([...board().blocks]);
    expect([h.canUndo, h.canRedo]).toEqual([false, true]);
    expect(h.undo(b)).toEqual([]);
    h.redo(b);
    expect([b.blocks[0], b.blocks[1], b.blocks[11]]).toEqual([0x0402, 0x3003, 0x3001]);
    // painting again forgets what was undone
    h.push(place(b, one, 2, 2));
    expect(h.canRedo).toBe(false);
  });

  it("sabe qué falta por guardar", () => {
    const b = board();
    const saved = b.blocks.slice();
    expect(pending(b, saved)).toEqual([]);
    place(b, { width: 1, height: 1, blocks: [0x0402] }, 2, 1);
    expect(pending(b, saved)).toEqual([{ x: 2, y: 1, block: 0x0402 }]);
  });

  it("filtra la paleta", () => {
    const b = board();
    b.blocks[4] = 0x3200;
    expect(shown(palette, "all", b)).toEqual([0, 1, 2, 3, 4]);
    expect(shown(palette, "doors", b)).toEqual([3]);
    expect(shown(palette, "map", b)).toEqual([1, 4]);
    // most used first; the unused one is left out
    expect(shown(palette, "common", b)).toEqual([1, 2, 4, 3]);
  });
});
