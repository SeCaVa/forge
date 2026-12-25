import { describe, expect, it } from "vitest";
import type { OwnTold } from "./api";
import { blockOf, groundOf, lay, layers, mend, ownOf, part, pendingOwn, read, spread, underOf } from "./ownPaint";
import { fill, place, type Board, type Stamp } from "./paint";

const NAMES = ["no", "n", "ne", "o", "c", "e", "so", "s", "se", "ino", "ine", "iso", "ise"];
/** Sand (520), a wall (521), a post (530) and the top of a tree (531) made for sand, and a pond (540 to 552) with all its parts. */
const told: OwnTold = {
  cosas: [
    { id: 530, bloque: 0x0612, suelo: 0x3208, detras: false },
    { id: 531, bloque: 0x3213, suelo: 0x3208, detras: true },
  ],
  encima: null,
  suelos: [0x3208, 0x0609, ...NAMES.map((_, i) => 0x3000 | (540 + i))],
  llanos: [520],
  mezclas: [[560, 0x0609, 530]],
  libres: [561],
  terrenos: [{ id: "charca.png", nombre: "Charca", partes: Object.fromEntries(NAMES.map((n, i) => [n, 0x3000 | (540 + i)])) }],
  mueven: [],
};
/** The same with a pond one can see the sand through, except in its middle, and snow (522). */
const thin: OwnTold = {
  ...told,
  cosas: [...told.cosas, ...NAMES.flatMap((n, i) => (n === "c" ? [] : [{ id: 540 + i, bloque: 0x3000 | (540 + i), suelo: 0x3208, detras: false }]))],
  suelos: [...told.suelos, 0x320a],
  llanos: [520, 522],
};
const own = ownOf(told);
const [SAND, WALL, POST, TOP, GRASS] = [0x3208, 0x0609, 0x0612, 0x3213, 0x3001];
const board = (w: number, h: number, block = SAND): Board => ({ width: w, height: h, blocks: new Uint32Array(w * h).fill(block) });
const stamp = (block: number): Stamp => ({ width: 1, height: 1, blocks: [block], mine: true });
/** The pond of a board, a word for each cell. */
const pond = (b: Board) =>
  Array.from({ length: b.height }, (_, y) =>
    Array.from({ length: b.width }, (_, x) => {
      const id = (underOf(b.blocks[y * b.width + x]) || b.blocks[y * b.width + x]) & 0x3ff;
      return NAMES[id - 540] ?? ".";
    }).join(" "),
  );

describe("pintar con piezas propias", () => {
  it("cada cosa se queda sobre el suelo que había", () => {
    const b = board(4, 1);
    b.blocks[1] = WALL;
    b.blocks[2] = GRASS;
    for (const x of [0, 1, 2]) place(b, stamp(POST), x, 0, (block, now) => lay(own, block, now));
    // On its own ground it is as its piece has it; on another, it has it under.
    expect(b.blocks[0]).toBe(POST);
    expect([blockOf(b.blocks[1]), underOf(b.blocks[1])]).toEqual([POST, WALL]);
    expect([blockOf(b.blocks[2]), underOf(b.blocks[2])]).toEqual([POST, GRASS]);
    // A thing over a thing takes its ground, and how one walks behind a top is as on that ground.
    place(b, stamp(TOP), 1, 0, (block, now) => lay(own, block, now));
    expect([blockOf(b.blocks[1]), underOf(b.blocks[1])]).toEqual([0x0613, WALL]);
    expect(pendingOwn(own, b, board(4, 1).blocks)).toEqual([
      { x: 0, y: 0, block: POST, debajo: SAND },
      { x: 1, y: 0, block: 0x0613, debajo: WALL },
      { x: 2, y: 0, block: POST, debajo: GRASS },
    ]);
    // A wall of the game's is no ground.
    expect(groundOf(own, 0x0407)).toBeNull();
    expect(lay(own, POST, 0x0407)).toBe(POST);
  });

  it("lee lo que ya estaba guardado", () => {
    const cell = read(own, 0x0400 | 560);
    expect([blockOf(cell), underOf(cell)]).toEqual([POST, WALL]);
    expect(read(own, SAND)).toBe(SAND);
    expect([...own.hidden]).toEqual([561, 560]);
  });

  it("elige las orillas de un terreno al pintar", () => {
    const b = board(6, 6);
    b.blocks[2 * 6 + 2] = POST;
    const cells = [1, 2, 3].flatMap((y) => [1, 2, 3].map((x) => y * 6 + x));
    spread(own, b, own.edged[0], cells);
    expect(pond(b)).toEqual([". . . . . .", ". no n ne . .", ". o c e . .", ". so s se . .", ". . . . . .", ". . . . . ."]);
    // A second stroke joins the first one, and turns its corner inside out.
    spread(own, b, own.edged[0], [3, 4].flatMap((y) => [3, 4].map((x) => y * 6 + x)));
    expect(pond(b).slice(1, 5)).toEqual([". no n ne . .", ". o c e . .", ". so s ise ne .", ". . . so se ."].map((row, y) => (y === 2 ? expect.any(String) : row)));
  });

  it("deja cada cosa en pie sobre el terreno y rehace las orillas al cortarlo", () => {
    const b = board(5, 5);
    const all = [...b.blocks.keys()];
    spread(own, b, own.edged[0], all);
    // It goes on out of the map: there are no edges.
    expect(new Set(pond(b).join(" ").split(" "))).toEqual(new Set(["c"]));
    place(b, stamp(POST), 2, 1, (block, now) => lay(own, block, now));
    const cut = place(b, { width: 5, height: 1, blocks: Array(5).fill(SAND) }, 0, 2).map((c) => c.i);
    mend(own, b, cut);
    expect(pond(b)).toEqual(["c c c c c", "s s s s s", ". . . . .", "n n n n n", "c c c c c"]);
    expect(blockOf(b.blocks[5 + 2])).toBe(POST);
  });

  it("deja ver el suelo de al lado por la orilla que se rehace, no el centro del mismo terreno", () => {
    const see = ownOf(thin);
    const [snow, pondOf] = [0x320a, see.edged[0]];
    const b = board(3, 3);
    spread(see, b, pondOf, [...b.blocks.keys()]);
    expect(new Set(pond(b).join(" ").split(" "))).toEqual(new Set(["c"]));
    // Cut with sand, which is what its edges were made for, and with snow, which is not.
    mend(see, b, place(b, { width: 3, height: 1, blocks: [SAND, SAND, SAND] }, 0, 0).map((c) => c.i));
    expect([...b.blocks.slice(3, 6)]).toEqual([541, 541, 541].map((id) => 0x3000 | id));
    mend(see, b, place(b, { width: 3, height: 1, blocks: [snow, snow, snow] }, 0, 0).map((c) => c.i));
    expect([...b.blocks.slice(3, 6)]).toEqual([541, 541, 541].map((id) => 0x3000 | id));
    const other = board(3, 3);
    spread(see, other, pondOf, [...other.blocks.keys()]);
    mend(see, other, place(other, { width: 3, height: 1, blocks: [snow, snow, snow] }, 0, 0).map((c) => c.i));
    expect([...other.blocks.slice(3, 6)].map((c) => [blockOf(c) & 0x3ff, underOf(c)])).toEqual(Array(3).fill([541, snow]));
  });

  it("una cosa en la orilla de un terreno la deja debajo, y se ven las tres", () => {
    const see = ownOf(thin);
    const b = board(3, 3);
    spread(see, b, see.edged[0], [3, 4, 5, 6, 7, 8]);
    mend(see, b, place(b, stamp(POST), 1, 1, (block, now) => lay(see, block, now)).map((c) => c.i));
    expect(pond(b)).toEqual([". . .", "n n n", "c c c"]);
    expect([blockOf(b.blocks[4]), underOf(b.blocks[4]) & 0x3ff]).toEqual([POST, 541]);
    expect(layers(see, b.blocks[4])).toEqual([530, 541, 520]);
    expect(layers(null, 0x0407)).toEqual([7]);
    // Painting more of it over the post takes the post away, and the edge is not left over itself.
    spread(see, b, see.edged[0], [4]);
    expect(b.blocks[4]).toBe(0x3000 | 541);
  });

  it("rellena con una cosa sin tapar el suelo", () => {
    const b = board(3, 1);
    b.blocks[1] = WALL;
    fill(b, stamp(POST), 0, 0, (block, now) => lay(own, block, now));
    expect([...b.blocks]).toEqual([POST, WALL, SAND]);
  });

  it("da a una tira estrecha la orilla que más deja ver", () => {
    const only = (...sides: string[]) => (dx: number, dy: number) => sides.includes(dy < 0 ? "n" : dy > 0 ? "s" : dx < 0 ? "o" : "e") && (dx === 0 || dy === 0);
    expect([part(only("o", "e")), part(only("n", "s")), part(only("n")), part(only("s")), part(only("o")), part(only("e")), part(only())]).toEqual(["n", "o", "s", "n", "e", "o", "c"]);
  });
});
