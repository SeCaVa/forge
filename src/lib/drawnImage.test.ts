import { describe, expect, it } from "vitest";
import { bare, blank, CELL, centred, cut, drawingOf, listIn, onCells, pngOf, pointsOf, withCells, withoutBackground, withPoses, type Points } from "./drawnImage";
import { dot, onConsole, ROW, sameDrawing, withColour, withPose, type Drawing, type Point } from "./pixels";
import { pointOf, pointsIn, seenPng } from "./seenPng";

const paint = (d: Drawing, points: Point[], colour: number, pose = 0) => withPose(d, pose, dot(d, d.poses[pose], points, colour));
/** As the browser gives it back when it is opened again. */
const reopened = (png: string, poses = 1) => {
  const { w, h, rgba } = seenPng(png);
  return drawingOf(pointsOf(rgba, w, h), poses, listIn(png));
};
/** Points from letters: a dot is see-through, and any other letter a colour of its own. */
const of = (...rows: string[]): Points => ({
  w: rows[0].length,
  h: rows.length,
  px: Int16Array.from(rows.join(""), (c) => (c === "." ? -1 : c.charCodeAt(0) * 7)),
});
const rowsOf = (p: Points) => Array.from({ length: p.h }, (_, y) => Array.from(p.px.subarray(y * p.w, (y + 1) * p.w), (c) => (c < 0 ? "." : String.fromCharCode(c / 7))).join(""));

describe("una hoja para dibujar", () => {
  it("empieza vacía, con quince colores distintos que la consola sabe enseñar", () => {
    const d = blank(32, 48);
    expect([d.width, d.height, d.poses.length, d.colours.length]).toEqual([32, 48, 1, ROW]);
    expect(bare(d)).toBe(true);
    const paints = d.colours.slice(1);
    expect(new Set(paints.map(String)).size).toBe(15);
    for (const c of paints) expect(onConsole(c)).toEqual(c);
    expect(bare(paint(d, [[3, 3]], 1))).toBe(false);
  });

  it("sale como un PNG de su tamaño, con cada punto en su sitio y lo demás transparente", () => {
    const d = paint(paint(blank(32, 48), [[0, 0], [31, 47]], 14), [[5, 9]], 2);
    const seen = seenPng(pngOf(d));
    expect([seen.w, seen.h]).toEqual([32, 48]);
    expect(pointsIn(seen)).toEqual([[0, 0, ...d.colours[14]], [5, 9, ...d.colours[2]], [31, 47, ...d.colours[14]]]);
    expect(pointOf(seen, 1, 0)).toBeNull();
  });

  it("una pantalla entera también, que ocupa más de lo que cabe de una vez en un PNG sin apretar", () => {
    const d = blank(240, 160);
    const full = withPoses({ ...d, poses: [d.poses[0].map((_, i) => 1 + (i % 15))] }, 2);
    const seen = seenPng(pngOf(full));
    expect([seen.w, seen.h]).toEqual([480, 160]);
    expect(pointOf(seen, 479, 159)).toEqual(d.colours[1 + ((240 * 160 - 1) % 15)]);
    expect(pointsIn(seen)).toHaveLength(480 * 160);
  });

  it("con varias posturas van una al lado de otra, y también se puede sacar cada una", () => {
    const d = paint(withPoses(paint(blank(16, 16), [[1, 1]], 3), 2), [[2, 2]], 4, 1);
    const [a, b, both] = [pngOf(d, [d.poses[0]]), pngOf(d, [d.poses[1]]), pngOf(d)].map((p) => pointsIn(seenPng(p)));
    const [three, four] = [d.colours[3], d.colours[4]];
    expect(a).toEqual([[1, 1, ...three]]);
    expect(b).toEqual([[1, 1, ...three], [2, 2, ...four]]);
    expect(both).toEqual([[1, 1, ...three], [17, 1, ...three], [18, 2, ...four]]);
  });
});

describe("abrir una imagen que ya hay", () => {
  it("la que se dibujó aquí vuelve punto por punto, con sus colores en el mismo orden", () => {
    let d = withColour(blank(32, 16), 0, 7, [120, 8, 248]);
    d = paint(paint(withPoses(d, 2), [[0, 0], [15, 15]], 7), [[4, 4], [31, 0]], 12, 1);
    const png = pngOf(d);
    const again = reopened(png, 2);
    expect(again.fewer).toBe(false);
    expect(sameDrawing(again.drawing, d)).toBe(true);
    expect(pngOf(again.drawing)).toBe(png);
  });

  it("de cualquier otra se quedan los colores como los enseña la consola, y lo medio transparente se ve o no se ve", () => {
    const rgba = [255, 130, 7, 255, 10, 20, 30, 127, 10, 20, 30, 128, 0, 0, 0, 0];
    const { drawing: d, fewer } = drawingOf(pointsOf(rgba, 4, 1), 1);
    expect(fewer).toBe(false);
    const seen = seenPng(pngOf(d));
    expect([0, 1, 2, 3].map((x) => pointOf(seen, x, 0))).toEqual([onConsole([255, 130, 7]), null, onConsole([10, 20, 30]), null]);
  });

  it("detrás de una pantalla entera hay negro: con quince colores y huecos no pierde ninguno, y si cabe el negro sigue pintado", () => {
    expect(Array.from(pointsOf([255, 255, 255, 128, 9, 9, 9, 0], 2, 1, true).px)).toEqual([(16 << 10) | (16 << 5) | 16, -1]);
    const d = blank(16, 1);
    const drawn = { ...d, poses: [d.poses[0].map((_, i) => i)] };
    // El juego la enseña con el negro ya puesto.
    const shown = seenPng(pngOf(drawn)).rgba.map((v, i) => (i % 4 === 3 ? 255 : v));
    const { drawing, fewer } = drawingOf(pointsOf(shown, 16, 1, true), 1, listIn(pngOf(drawn)));
    expect(fewer).toBe(false);
    expect(sameDrawing(drawing, drawn)).toBe(true);
    const lines = drawingOf(pointsOf([0, 0, 0, 255, 0, 0, 0, 0, 80, 80, 80, 255], 3, 1, true), 1).drawing;
    expect(pointsIn(seenPng(pngOf(lines))).map((p) => p.slice(0, 3))).toEqual([[0, 0, 0], [2, 0, 82]]);
  });

  it("si tiene más de quince colores, junta los más parecidos y lo dice", () => {
    const rgba = Array.from({ length: 64 }, (_, i) => [(i % 32) * 8, i < 32 ? 0 : 248, 40, 255]).flat();
    const { drawing: d, fewer } = drawingOf(pointsOf(rgba, 64, 1), 1);
    expect(fewer).toBe(true);
    const seen = seenPng(pngOf(d));
    const got = pointsIn(seen);
    expect(got).toHaveLength(64);
    expect(new Set(got.map((p) => String(p.slice(2)))).size).toBeLessThanOrEqual(15);
    // Ninguno se va lejos: ni un rojo acaba en amarillo.
    got.forEach(([x, , r, g]) => {
      expect(Math.abs(r - (x % 32) * 8)).toBeLessThanOrEqual(40);
      expect(g > 128).toBe(x >= 32);
    });
  });

  it("con quince justos no toca ninguno", () => {
    const rgba = Array.from({ length: 15 }, (_, i) => [i * 16, 8, 80, 255]).flat();
    const { drawing: d, fewer } = drawingOf(pointsOf(rgba, 15, 1), 1);
    expect(fewer).toBe(false);
    expect(pointsIn(seenPng(pngOf(d))).map((p) => p[2])).toEqual(Array.from({ length: 15 }, (_, i) => onConsole([i * 16, 0, 0])[0]));
  });

  it("quita el fondo que llega a los bordes, y no el del mismo color que hay dentro", () => {
    const got = withoutBackground(of("aaaaaaaa", "abbbabba", "ababacca", "abbbabba", "aaaaaaaa"), 1);
    expect(rowsOf(got)).toEqual(["........", ".bbb.bb.", ".bab.cc.", ".bbb.bb.", "........"]);
    // Cada postura tiene el suyo.
    expect(rowsOf(withoutBackground(of("aaabbb", "acabab", "aaabbb"), 2))).toEqual(["......", ".c..a.", "......"]);
  });
});

describe("en las casillas del mapa", () => {
  const at = (d: Drawing) => pointsIn(seenPng(pngOf(d))).map(([x, y]) => [x, y]);

  it("una de casillas enteras se queda como está, y otra se pone de pie y en medio, como en el juego", () => {
    const whole = paint(blank(32, 16), [[1, 1]], 1);
    expect(onCells(whole)).toBe(whole);
    const odd = onCells(paint(blank(20, 10), [[2, 1], [11, 8]], 1));
    expect([odd.width, odd.height]).toEqual([16, 16]);
    expect(at(odd)).toEqual([[3, 8], [12, 15]]);
  });

  it("de una más pequeña que la hoja, lo de alrededor queda vacío", () => {
    const logo = centred(paint(blank(10, 4), [[0, 0], [9, 3]], 1), 182, 60);
    expect([logo.width, logo.height]).toEqual([182, 60]);
    expect(at(logo)).toEqual([[86, 28], [95, 31]]);
    expect(at(cut(paint(blank(248, 160), [[8, 0]], 1), { x: 8, y: 0, w: 240, h: 160 }))).toEqual([[0, 0]]);
  });

  it("al cambiar de tamaño sigue en el suelo, y avisa solo si se pierde algo", () => {
    const d = paint(blank(CELL, CELL), [[4, 15]], 1);
    const tree = withCells(d, 2 * CELL, 3 * CELL);
    expect(tree.loses).toBe(false);
    expect(at(tree.drawing)).toEqual([[4, 47]]);
    expect(at(withCells(tree.drawing, CELL, CELL).drawing)).toEqual([[4, 15]]);
    expect(withCells(tree.drawing, CELL, CELL).loses).toBe(false);
    const high = withCells(paint(blank(CELL, 2 * CELL), [[0, 0]], 1), CELL, CELL);
    expect([high.loses, bare(high.drawing)]).toEqual([true, true]);
    // Un suelo con orillas crece por la derecha: lo que había sigue siendo lo mismo.
    expect(at(withCells(paint(blank(48, 48), [[0, 0]], 1), 80, 48, true).drawing)).toEqual([[0, 0]]);
  });

  it("las posturas nuevas empiezan como la última", () => {
    const d = withPoses(paint(blank(16, 16), [[1, 1]], 1), 3);
    expect(d.poses).toHaveLength(3);
    expect(at(d)).toEqual([[1, 1], [17, 1], [33, 1]]);
    expect(withPoses(d, 2).poses).toHaveLength(2);
  });
});
