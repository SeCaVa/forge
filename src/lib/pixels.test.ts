import { describe, expect, it } from "vitest";
import {
  Past,
  alikeAt,
  between,
  box,
  brush,
  change,
  clear,
  clip,
  copy,
  counts,
  dot,
  flip,
  fromHex,
  mirrored,
  nearest,
  onConsole,
  oneList,
  oval,
  painted,
  pale,
  patchAt,
  putDown,
  push,
  quarter,
  recolour,
  sameDrawing,
  stamp,
  stroke,
  toHex,
  topple,
  twinned,
  used,
  withColour,
  withColours,
  withPose,
  type Drawing,
  type Point,
} from "./pixels";

/** A drawing written with digits: every line is a row and `.` is see-through. */
function drawn(...poses: string[]): Drawing {
  const rows = poses.map((p) => p.trim().split(/\s+/));
  return {
    width: rows[0][0].length,
    height: rows[0].length,
    poses: rows.map((r) => Uint8Array.from([...r.join("")].map((c) => (c === "." ? 0 : Number(c))))),
    colours: [[255, 0, 255], [0, 0, 0], [248, 0, 0], [0, 248, 0]].map((c) => onConsole(c as [number, number, number])),
    shiny: null,
    looks: [],
  };
}

const text = (d: Drawing, pose = d.poses[0]) => {
  const rows = [];
  for (let y = 0; y < d.height; y++) rows.push([...pose.slice(y * d.width, (y + 1) * d.width)].map((c) => (c === 0 ? "." : c)).join(""));
  return rows.join(" ");
};

const at = (d: Drawing, points: Point[], colour = 1) => text(d, dot(d, new Uint8Array(d.width * d.height), points, colour));

const empty5 = drawn("..... ..... ..... ..... .....");

describe("los colores", () => {
  it("se quedan en los que enseña la consola", () => {
    expect(onConsole([255, 0, 7])).toEqual([255, 0, 0]);
    expect(onConsole([8, 130, 300])).toEqual([8, 132, 255]);
    // Doing it again changes nothing.
    for (let v = 0; v < 256; v++) expect(onConsole(onConsole([v, v, v]))).toEqual(onConsole([v, v, v]));
  });

  it("se escriben y se leen como en cualquier programa de dibujo", () => {
    expect(toHex([8, 132, 255])).toBe("#0884ff");
    expect(fromHex(" 0884FF")).toEqual([8, 132, 255]);
    expect(fromHex("#fa0")).toEqual([255, 170, 0]);
    expect(fromHex("#fa")).toBeNull();
    expect(fromHex("rojo")).toBeNull();
  });

  it("se busca el que más se parece, y nunca el transparente", () => {
    const list = [[255, 0, 255], [0, 0, 0], [248, 0, 0], [0, 248, 0]] as [number, number, number][];
    expect(nearest(list, [255, 0, 255])).toBe(2);
    expect(nearest(list, [10, 200, 30])).toBe(3);
    expect(nearest(list, [20, 20, 20])).toBe(1);
  });

  it("cambian en la lista normal o en la variocolor, y no en las dos", () => {
    const d = { ...empty5, shiny: empty5.colours };
    const plain = withColour(d, 0, 1, [255, 255, 255]);
    expect(plain.colours[1]).toEqual([255, 255, 255]);
    expect(plain.shiny).toBe(d.shiny);
    const shiny = withColour(d, 1, 1, [255, 255, 255]);
    expect(shiny.colours).toBe(d.colours);
    expect(shiny.shiny![1]).toEqual([255, 255, 255]);
    expect(withColour(empty5, 1, 1, [255, 255, 255])).toBe(empty5);
    // The same colour to the console is no change.
    expect(withColour(d, 0, 1, [3, 0, 0])).toBe(d);
  });
});

describe("los pinceles", () => {
  it("pintan donde se señala y dejan el dibujo de antes como estaba", () => {
    const before = empty5.poses[0].slice();
    const after = dot(empty5, empty5.poses[0], [[1, 1], [9, 9], [-1, 0]], 2);
    expect(text(empty5, after)).toBe("..... .2... ..... ..... .....");
    expect(empty5.poses[0]).toEqual(before);
    // Nothing new to paint: the very same pose.
    expect(dot(empty5, after, [[1, 1]], 2)).toBe(after);
  });

  it("de varios puntos quedan centrados en el que se señala", () => {
    expect(at(empty5, brush(2, 2, 1))).toBe("..... ..... ..1.. ..... .....");
    expect(at(empty5, brush(2, 2, 2))).toBe("..... ..... ..11. ..11. .....");
    expect(at(empty5, brush(2, 2, 3))).toBe("..... .111. .111. .111. .....");
  });

  it("no dejan huecos al ir deprisa", () => {
    const points = stroke([0, 0], [4, 2], 1);
    for (let i = 1; i < points.length; i++) expect(Math.max(Math.abs(points[i][0] - points[i - 1][0]), Math.abs(points[i][1] - points[i - 1][1]))).toBe(1);
  });

  it("en espejo pintan también al otro lado", () => {
    expect(at(empty5, mirrored([[0, 0], [1, 2]], 5, true))).toBe("1...1 ..... .1.1. ..... .....");
    expect(at(empty5, mirrored([[0, 0]], 5, false))).toBe("1.... ..... ..... ..... .....");
  });
});

describe("las formas", () => {
  it("la caja sale entera o solo con su borde, se empiece por la esquina que se empiece", () => {
    expect(at(empty5, box([4, 3], [1, 1], false, 1))).toBe("..... .1111 .1..1 .1111 .....");
    expect(at(empty5, box([1, 1], [4, 3], true, 1))).toBe("..... .1111 .1111 .1111 .....");
    expect(at(empty5, box([0, 0], [4, 4], false, 2))).toBe("11111 11111 11.11 11111 11111");
  });

  it("el círculo es igual por los cuatro lados", () => {
    for (const [w, h] of [[5, 5], [6, 6], [9, 4], [1, 7], [16, 16], [2, 2]])
      for (const filled of [true, false]) {
        const d = { ...empty5, width: w, height: h, poses: [new Uint8Array(w * h)] };
        const pose = dot(d, d.poses[0], oval([0, 0], [w - 1, h - 1], filled, 1), 1);
        expect(used(d, pose)).toEqual({ x: 0, y: 0, w, h });
        expect(change(d, pose, flip)).toEqual(pose);
        expect(change(d, pose, topple)).toEqual(pose);
      }
    expect(at(empty5, oval([0, 0], [4, 4], false, 1))).toBe(".111. 1...1 1...1 1...1 .111.");
  });
});

describe("el bote de pintura", () => {
  const d = drawn("11.1 1..1 .11. 1..1");

  it("llena solo lo que se toca por un lado", () => {
    expect(text(d, dot(d, d.poses[0], patchAt(d, d.poses[0], [0, 0]), 2))).toBe("22.1 2..1 .11. 1..1");
    expect(patchAt(d, d.poses[0], [9, 0])).toEqual([]);
  });

  it("o todo lo que tiene ese color", () => {
    expect(text(d, dot(d, d.poses[0], alikeAt(d, d.poses[0], [0, 0]), 2))).toBe("22.2 2..2 .22. 2..2");
  });
});

describe("mover trozos", () => {
  const d = drawn("12.. 3... .... ....");

  it("se corta, se da la vuelta y se pega sin tapar con lo transparente", () => {
    const r = between([1, 1], [0, 0]);
    const p = copy(d, d.poses[0], r);
    expect([...p.px]).toEqual([1, 2, 3, 0]);
    expect([...flip(p).px]).toEqual([2, 1, 0, 3]);
    expect([...topple(p).px]).toEqual([3, 0, 1, 2]);
    expect([...quarter(p).px]).toEqual([3, 1, 0, 2]);
    const back = [1, 2, 3, 4].reduce((q) => quarter(q), p);
    expect(back).toEqual(p);
    const cut = clear(d, d.poses[0], r);
    expect(used(d, cut)).toBeNull();
    expect(text(d, stamp(d, d.poses[0], flip(p), 0, 0))).toBe("21.. 33.. .... ....");
    // Half of it out of the drawing.
    expect(text(d, stamp(d, cut, p, 3, 3))).toBe(".... .... .... ...1");
  });

  it("de lo que queda fuera de la hoja no se trae nada del otro lado", () => {
    const d = drawn("..1 23. ..3");
    expect([...copy(d, d.poses[0], { x: -1, y: 0, w: 2, h: 3 }).px]).toEqual([0, 0, 0, 2, 0, 0]);
    expect([...copy(d, d.poses[0], { x: 2, y: 2, w: 2, h: 2 }).px]).toEqual([3, 0, 0, 0]);
  });

  it("un cuarto de vuelta también a lo que no es cuadrado", () => {
    const p = { w: 3, h: 1, px: Uint8Array.from([1, 2, 3]) };
    expect(quarter(p)).toEqual({ w: 1, h: 3, px: Uint8Array.from([1, 2, 3]) });
    expect(quarter(quarter(p)).px).toEqual(Uint8Array.from([3, 2, 1]));
  });

  it("el dibujo entero se empuja y lo que sale se pierde", () => {
    expect(text(d, push(d, d.poses[0], 1, 1))).toBe(".... .12. .3.. ....");
    expect(text(d, push(d, d.poses[0], -1, 0))).toBe("2... .... .... ....");
    expect(push(d, d.poses[0], 0, 0)).toBe(d.poses[0]);
  });

  it("de una caja solo cuenta lo que cae dentro del dibujo", () => {
    expect(clip(d, { x: -1, y: 2, w: 3, h: 9 })).toEqual({ x: 0, y: 2, w: 2, h: 2 });
    expect(clip(d, { x: 4, y: 0, w: 1, h: 1 })).toBeNull();
  });
});

describe("lo que casi no se ve sobre blanco", () => {
  it("es lo que es casi todo blanco", () => {
    const d = { ...drawn("111 .2."), colours: [[0, 0, 0], [248, 248, 248], [0, 0, 0], [0, 0, 0]] as Drawing["colours"] };
    expect(pale(d, d.poses[0])).toBe(true);
    expect(pale(d, Uint8Array.from([1, 2, 2, 0, 0, 0]))).toBe(false);
    expect(pale(d, new Uint8Array(6))).toBe(false);
  });
});

describe("los dibujos hechos de cuadraditos", () => {
  // Two squares side by side, with two rows of colours: the second one, the same ones the other way round.
  const greys = Array.from({ length: 16 }, (_, i) => onConsole([i * 16, i * 16, i * 16]));
  const wide = (pose: Uint8Array): Drawing => ({ width: 16, height: 8, poses: [pose], colours: [...greys, greys[0], ...greys.slice(1).reverse()], shiny: null, looks: [] });
  const was = new Uint8Array(128).fill(1);

  it("cada uno usa una sola fila de colores", () => {
    const d = wide(was);
    // Un trazo de la segunda fila en el primer cuadrado: el cuadrado entero pasa a esa fila, y se ve igual.
    const now = dot(d, was, [[0, 0]], 20);
    const out = oneList(d, was, now, 20);
    expect(out[0]).toBe(20);
    expect(out[1]).toBe(31);
    expect(d.colours[out[1]]).toEqual(d.colours[1]);
    // El de al lado no se ha tocado.
    expect(out[8]).toBe(1);
    // Sin color que mande, el que más hay.
    expect(oneList(d, was, now)[0]).toBe(nearest(greys, d.colours[20]));
  });

  it("no toca nada si no hace falta", () => {
    const d = wide(was);
    const same = dot(d, was, [[3, 3]], 5);
    expect(oneList(d, was, same, 5)).toBe(same);
    expect(oneList(d, was, was, 5)).toBe(was);
    // Lo transparente no es de ninguna fila.
    const holed = dot(d, was, [[3, 3]], 0);
    expect(oneList(d, was, holed)).toBe(holed);
    const small = { ...d, colours: greys };
    const any = dot(small, was, [[0, 0]], 3);
    expect(oneList(small, was, any)).toBe(any);
  });

  it("los que son el mismo cambian juntos, por donde se dibuje", () => {
    const d: Drawing = { ...wide(was), poses: [was, was] };
    const twins: [[number, number, number], [number, number, number]][] = [[[0, 0, 0], [1, 8, 0]]];
    const drawnIn = (pose: number, p: Point) => withPose(d, pose, dot(d, d.poses[pose], [p], 7));
    const there = twinned(d, drawnIn(0, [2, 1]), twins);
    expect(there.poses[1][16 + 10]).toBe(7);
    const back = twinned(d, drawnIn(1, [8, 0]), twins);
    expect(back.poses[0][0]).toBe(7);
    // Lo que se borra también, y fuera de los gemelos no pasa nada.
    const cleared = twinned(d, withPose(d, 0, clear(d, was, { x: 0, y: 0, w: 1, h: 1 })), twins);
    expect(cleared.poses[1][8]).toBe(0);
    const out = drawnIn(0, [9, 0]);
    expect(twinned(d, out, twins)).toBe(out);
    expect(twinned(d, d, twins)).toBe(d);
  });

  it("lo que se mueve y vuelve queda como estaba, aunque el dibujo tenga cuadros que son el mismo", () => {
    // Tres letras de un cuadro: la primera y la última son la misma, como las dos aes de GAME FREAK.
    const letters = Uint8Array.from({ length: 24 * 8 }, (_, i) => ([(i % 24) % 5 ? 3 : 1, (i % 24) % 3 ? 4 : 2, 0][Math.floor((i % 24) / 8) % 2] ?? 0));
    const row = letters.map((c, i) => (i % 24 >= 16 ? letters[i - 16] : c));
    const d: Drawing = { ...wide(was), width: 24, height: 8, poses: [row], colours: greys };
    const twins: [[number, number, number], [number, number, number]][] = [[[0, 0, 0], [0, 16, 0]]];
    for (const x of [0, 16]) {
      const r = { x, y: 0, w: 8, h: 8 };
      const held = { from: d, base: clear(d, row, r), patch: copy(d, row, r) };
      // Por el camino pasa por encima de la de al lado, y las dos iguales van a la vez.
      const over = putDown(held, 0, { x: 5, y: 0 }, twins).poses[0];
      expect([...copy(d, over, { x: 0, y: 0, w: 8, h: 8 }).px]).toEqual([...copy(d, over, { x: 16, y: 0, w: 8, h: 8 }).px]);
      expect([...putDown(held, 0, r, twins).poses[0]]).toEqual([...row]);
      // Al borrarla se van las dos, y la de en medio sigue.
      const gone = putDown(held, 0, null, twins).poses[0];
      expect([...gone]).toEqual([...row.map((c, i) => (i % 24 >= 8 && i % 24 < 16 ? c : 0))]);
    }
  });

  it("el color que va con otro cambia a la vez, y a la misma distancia", () => {
    const d: Drawing = { ...wide(was), colours: greys, looks: [greys] };
    const after = [{ of: 9, at: 10, came: [[greys[9], greys[10]]] as [Drawing["colours"][number], Drawing["colours"][number]][] }];
    const red = withColours(d, 0, 9, [248, 0, 80], after);
    // De 9 a 10 iba dos escalones más claro: el rojo ya está arriba del todo.
    expect([red.colours[9], red.colours[10]].map(toHex)).toEqual([onConsole([248, 0, 80]), onConsole([248, 16, 96])].map(toHex));
    expect(toHex(withColours(red, 0, 9, greys[9], after).colours[10])).toBe(toHex(greys[10]));
    // Los demás no se llevan a nadie, ni las otras veces que se ve.
    expect(withColours(d, 0, 3, [248, 0, 0], after).colours[10]).toBe(greys[10]);
    expect(withColours(d, 1, 9, [248, 0, 0], after).looks[0][10]).toBe(greys[10]);
    expect(withColours(d, 0, 9, greys[9], after)).toBe(d);
  });

  it("tienen otros colores según el momento", () => {
    const d: Drawing = { ...wide(was), looks: [greys.map(() => [8, 8, 8])] };
    const other = withColour(d, 1, 1, [255, 0, 0]);
    expect(other.colours).toBe(d.colours);
    expect(other.looks[0][1]).toEqual([255, 0, 0]);
    expect([...painted(other, other.poses[0], 1)].slice(0, 4)).toEqual([255, 0, 0, 255]);
    expect(sameDrawing(d, other)).toBe(false);
    expect(withColour(d, 2, 1, [255, 0, 0])).toBe(d);
  });
});

describe("el dibujo entero", () => {
  it("cambia un color por otro en todas las posturas", () => {
    const d = drawn("12", "21");
    const after = recolour(d, 1, 3);
    expect(after.poses.map((p) => text(d, p))).toEqual(["32", "23"]);
    expect(recolour(d, 3, 1)).toBe(d);
    expect(counts(after)).toEqual([0, 0, 2, 2]);
  });

  it("se ve con sus colores y deja pasar lo de detrás por lo transparente", () => {
    const d = drawn(".2");
    expect([...painted(d, d.poses[0])]).toEqual([0, 0, 0, 0, 255, 0, 0, 255]);
    const shiny = { ...d, shiny: d.colours.map(() => [0, 0, 255] as [number, number, number]) };
    expect([...painted(shiny, d.poses[0], 1)].slice(4)).toEqual([0, 0, 255, 255]);
  });

  it("es el mismo si se ve igual", () => {
    const d = drawn("12", "21");
    expect(sameDrawing(d, drawn("12", "21"))).toBe(true);
    expect(sameDrawing(d, drawn("12", "22"))).toBe(false);
    expect(sameDrawing(d, { ...d, shiny: d.colours })).toBe(false);
    // The see-through one is never seen.
    expect(sameDrawing(d, { ...d, colours: d.colours.map((c, i) => (i ? c : [0, 0, 0])) as Drawing["colours"] })).toBe(true);
  });
});

describe("deshacer y rehacer", () => {
  it("va y vuelve, y al dibujar otra cosa se olvida lo que venía después", () => {
    const [a, b, c] = [drawn("1."), drawn(".1"), drawn("11")];
    let p = Past.of(a).to(b);
    expect(p.canUndo && !p.canRedo).toBe(true);
    p = p.undo();
    expect(p.now).toBe(a);
    expect(p.redo().now).toBe(b);
    p = p.to(c);
    expect(p.canRedo).toBe(false);
    expect(p.undo().now).toBe(a);
    expect(p.undo().undo()).toEqual(p.undo());
    // The same drawing is no step.
    expect(p.to(c)).toBe(p);
    expect(withPose(c, 0, c.poses[0])).toBe(c);
  });

  it("buscar un color es un solo paso, por muchos que se prueben", () => {
    let p = Past.of(0).to(1, "color 3").to(2, "color 3").to(3, "color 3");
    expect(p.undo().now).toBe(0);
    p = p.to(4, "color 4");
    expect(p.undo().now).toBe(3);
    // After going back it is another step.
    expect(p.undo().to(9, "color 3").undo().now).toBe(3);
  });

  it("guarda los últimos doscientos pasos", () => {
    let p = Past.of(0);
    for (let i = 1; i <= 300; i++) p = p.to(i);
    let n = 0;
    for (; p.canUndo; n++) p = p.undo();
    expect([n, p.now]).toEqual([200, 100]);
  });
});
