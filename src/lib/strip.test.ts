import { describe, expect, it } from "vitest";
import type { Points } from "./drawnImage";
import { canCut, grain, guessCuts, hasSomething, inPoses, partsOf, smaller, timesOf, words } from "./strip";

/** An image with a figure in each of these parts, `k` times its size, and how many of them have something. */
function sheet(pose: [number, number], columns: number, rows: number, { k = 1, many = columns * rows, fill = 0.7 } = {}): Points {
  const [pw, ph] = pose.map((n) => n * k);
  const [w, h] = [pw * columns, ph * rows];
  const px = new Int16Array(w * h).fill(-1);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const part = Math.floor(y / ph) * columns + Math.floor(x / pw);
      const [a, b] = [Math.floor((x % pw) / k), Math.floor((y % ph) / k)];
      if (part < many && ((a + 0.5) / pose[0] - 0.5) ** 2 + ((b + 0.5) / pose[1] - 0.5) ** 2 < (fill / 2) ** 2) px[y * w + x] = (a * 3 + b * 5 + part) % 40;
    }
  return { w, h, px };
}
const guess = (p: Points, [width, height]: [number, number], poses: number) => {
  const { columns, rows } = guessCuts(p, { width, height }, poses);
  return [columns, rows];
};

describe("una imagen con varias posturas", () => {
  it("guardada más grande de como se dibujó, vuelve a su tamaño punto por punto", () => {
    const [w, h] = [12, 10];
    const small = new Uint8ClampedArray(w * h * 4).map((_, i) => (i * 37) % 251);
    const big = (n: number) => {
      const to = new Uint8ClampedArray(w * h * n * n * 4);
      for (let y = 0; y < h * n; y++) for (let x = 0; x < w * n; x++) words(to)[y * w * n + x] = words(small)[Math.floor(y / n) * w + Math.floor(x / n)];
      return { w: w * n, h: h * n, px: words(to), rgba: to };
    };
    for (const n of [1, 2, 3, 12]) {
      const it = big(n);
      expect(grain([it]), `${n}`).toBe(n);
      expect(smaller(it.rgba, it.w, it.h, n)).toEqual(small);
    }
    // One that is all of one colour says nothing of the others.
    const plain = { ...big(3), px: new Uint32Array(w * h * 9).fill(7) };
    expect(grain([plain, big(3), plain])).toBe(3);
  });

  it("se corta en partes iguales, fila a fila", () => {
    expect(partsOf(60, 40, { columns: 3, rows: 2 })).toEqual([0, 20].flatMap((y) => [0, 20, 40].map((x) => ({ x, y, w: 20, h: 20 }))));
    // One that does not come out even: none goes past the edge.
    for (const r of partsOf(65, 33, { columns: 4, rows: 2 })) {
      expect([r.w, r.h]).toEqual([16, 16]);
      expect(r.x + r.w).toBeLessThanOrEqual(65);
      expect(r.y + r.h).toBeLessThanOrEqual(33);
    }
  });

  it("no se corta en trozos en los que no cabe nada", () => {
    expect(canCut(64, 0)).toBe(false);
    expect(canCut(64, 1)).toBe(true);
    expect(canCut(64, 16)).toBe(true);
    expect(canCut(256, 17)).toBe(false);
    expect(canCut(10, 3)).toBe(false);
  });

  it("sabe dónde hay algo", () => {
    const p = sheet([16, 16], 3, 2, { many: 4 });
    expect(partsOf(p.w, p.h, { columns: 3, rows: 2 }).map((r) => hasSomething(p, r))).toEqual([true, true, true, true, false, false]);
  });

  it("adivina las filas y las columnas: en tira, de arriba abajo y en cuadrícula", () => {
    expect(guess(sheet([64, 64], 2, 1), [64, 64], 2)).toEqual([2, 1]);
    expect(guess(sheet([64, 64], 1, 4), [64, 64], 2)).toEqual([1, 4]);
    expect(guess(sheet([32, 32], 4, 4), [32, 32], 2)).toEqual([4, 4]);
    expect(guess(sheet([16, 32], 9, 1), [16, 32], 3)).toEqual([9, 1]);
    expect(guess(sheet([24, 24], 6, 1), [24, 24], 4)).toEqual([6, 1]);
  });

  it("también si es de otro tamaño, o está ampliada", () => {
    expect(guess(sheet([80, 80], 4, 1), [64, 64], 2)).toEqual([4, 1]);
    expect(guess(sheet([48, 48], 3, 1), [64, 64], 2)).toEqual([3, 1]);
    expect(guess(sheet([32, 32], 3, 1, { k: 4 }), [32, 32], 2)).toEqual([3, 1]);
    expect(guess(sheet([16, 32], 4, 1, { k: 3 }), [16, 32], 2)).toEqual([4, 1]);
  });

  it("no corta un dibujo por la mitad si puede evitarlo", () => {
    // Side by side, wider than a pose: by its size alone it would be three.
    expect(guess(sheet([96, 64], 2, 1, { fill: 0.95 }), [64, 64], 2)).toEqual([2, 1]);
  });

  it("si solo hay un dibujo no lo hace trozos", () => {
    expect(guess(sheet([64, 64], 1, 1, { fill: 0.95 }), [64, 64], 2)).toEqual([1, 1]);
    expect(guess(sheet([64, 64], 1, 1, { k: 2 }), [64, 64], 4)).toEqual([1, 1]);
    expect(guess(sheet([100, 120], 1, 1), [64, 64], 2)).toEqual([1, 1]);
    // With nothing see-through it cannot be known: its size says it.
    const water: Points = { w: 64, h: 16, px: Int16Array.from({ length: 1024 }, (_, i) => i % 7) };
    expect(guess(water, [16, 16], 4)).toEqual([4, 1]);
  });

  it("siempre da algo que se puede cortar", () => {
    for (const [w, h] of [[1, 1], [7, 3], [9, 200], [513, 8], [2000, 1]]) {
      const p: Points = { w, h, px: new Int16Array(w * h).fill(3) };
      const { columns, rows } = guessCuts(p, { width: 64, height: 64 }, 2);
      expect(columns >= 1 && rows >= 1 && w / columns >= 1 && h / rows >= 1, `${w}×${h}`).toBe(true);
    }
  });
});

describe("qué dibujo va en cada postura", () => {
  it("los mismos, en orden", () => expect(inPoses(["a", "b", "c"], 3)).toEqual(["a", "b", "c"]));
  it("si sobran, repartidos", () => {
    expect(inPoses([0, 1, 2, 3, 4, 5, 6, 7], 4)).toEqual([0, 2, 4, 6]);
    expect(inPoses([0, 1, 2, 3, 4], 2)).toEqual([0, 2]);
  });
  it("si faltan, vuelta a empezar", () => expect(inPoses([0, 1, 2], 8)).toEqual([0, 1, 2, 0, 1, 2, 0, 1]));

  it("el tiempo de los que no caben es del que hay antes: todo dura lo mismo", () => {
    expect(timesOf([100, 50, 20, 30], 2)).toEqual([150, 50]);
    expect(timesOf([100, 50], 2)).toEqual([100, 50]);
    expect(timesOf([100, 50], 4)).toEqual([100, 50, 100, 50]);
    for (const n of [2, 3, 5, 7]) expect(timesOf(Array(11).fill(40), n).reduce((a, b) => a + b, 0)).toBe(440);
  });
});
