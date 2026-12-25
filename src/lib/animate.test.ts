import { describe, expect, it } from "vitest";
import { animated, drawnApart, EFFECTS, FORCES, together, withPosesAt, type Effect, type Force } from "./animate";
import { onConsole, used, type Colour, type Drawing, type Pose } from "./pixels";

const [LINE, SHADE, BODY, LIGHT, EYE] = [1, 2, 3, 4, 5];
const COLOURS: Colour[] = [[255, 0, 255], [16, 16, 24], [160, 72, 32], [232, 120, 48], [248, 200, 120], [40, 32, 80], ...Array.from({ length: 10 }, (): Colour => [0, 0, 0])].map((c) => onConsole(c as Colour));

/** What `inside` says, with a line around it. */
function outlined(w: number, h: number, inside: (x: number, y: number) => number, below = false): Drawing {
  const there = (x: number, y: number) => x >= 0 && y >= 0 && x < w && (y < h || (below && y === h)) && inside(x, Math.min(y, h - 1)) > 0;
  const pose = Uint8Array.from({ length: w * h }, (_, i) => {
    const [x, y] = [i % w, Math.floor(i / w)];
    if (!there(x, y)) return 0;
    return there(x + 1, y) && there(x - 1, y) && there(x, y + 1) && there(x, y - 1) ? inside(x, y) : LINE;
  });
  return { width: w, height: h, poses: [pose], colours: COLOURS, shiny: null, looks: [] };
}
const round = (x: number, y: number, cx: number, cy: number, rx: number, ry: number) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1;

/** Somebody with a head, a body and two feet. */
const beast = (w: number, h = w) =>
  outlined(w, h, (x0, y0) => {
    const [x, y] = [((x0 + 0.5) * 64) / w, ((y0 + 0.5) * 64) / h];
    if (round(x, y, 32, 22, 14, 14)) return round(x, y, 26, 20, 3, 4) ? EYE : x > 38 ? SHADE : x < 26 ? LIGHT : BODY;
    if (round(x, y, 32, 44, 15, 13)) return x > 38 ? SHADE : BODY;
    return round(x, y, 24, 57, 7, 4.5) || round(x, y, 40, 57, 7, 4.5) ? SHADE : 0;
  });
/** It takes the whole sheet, up to its four sides. */
const box = (w: number, h = w) => outlined(w, h, (x, y) => (x + y > w ? SHADE : (x + y) % 7 === 0 ? LIGHT : BODY));
/** Seen from the waist up: it goes on below the sheet. */
const bust = (s: number) => outlined(s, s, (x, y) => (round(x, y, s / 2, s * 0.35, s * 0.25, s * 0.3) ? BODY : round(x, y, s / 2, s, s * 0.42, s * 0.42) ? SHADE : 0), true);
/** Nothing of it is see-through. */
const water = (s: number): Drawing => ({ ...box(s), poses: [Uint8Array.from({ length: s * s }, (_, i) => ((i % s) + Math.floor(i / s) * 3) % 8 < 3 ? LIGHT : BODY)] });

const SIZES: [number, number][] = [[16, 16], [16, 32], [24, 24], [64, 32], [64, 64]];
const MANY = [2, 3, 5, 8];
const all = (d: Drawing, what: (poses: Pose[], effect: Effect, force: Force, name: string) => void, many = MANY) => {
  for (const effect of EFFECTS) for (const force of FORCES) for (const n of many) what(animated(d, d.poses[0], effect, force, n), effect, force, `${effect} ${force} ×${n} ${d.width}×${d.height}`);
};
const seen = (p: Pose) => p.reduce((n, c) => n + (c ? 1 : 0), 0);
/** The points next to something see-through that are not of the line. */
const gaps = (d: Drawing, p: Pose) => {
  const { width: w, height: h } = d;
  return [...p].filter((c, i) => {
    if (!c || c === LINE) return false;
    const [x, y] = [i % w, Math.floor(i / w)];
    return (x > 0 && !p[i - 1]) || (x < w - 1 && !p[i + 1]) || (y > 0 && !p[i - w]) || (y < h - 1 && !p[i + w]);
  }).length;
};
const touches = (d: Drawing, p: Pose) => {
  const r = used(d, p);
  return r && [r.x === 0, r.y === 0, r.x + r.w === d.width, r.y + r.h === d.height];
};

describe("un dibujo que se mueve solo", () => {
  it("salen las posturas que se piden, del tamaño del dibujo, y la primera es la misma", () => {
    for (const [w, h] of SIZES) {
      const d = beast(w, h);
      const before = d.poses[0].slice();
      all(d, (poses, _, __, name) => {
        expect(poses.length, name).toBe(Number(name.match(/×(\d)/)![1]));
        expect(poses[0] === d.poses[0] && poses.every((p) => p.length === w * h), name).toBe(true);
      });
      expect(d.poses[0]).toEqual(before);
    }
  });

  it("siempre hay algo que se mueve", () => {
    for (const make of [beast, box, bust, water])
      for (const s of [16, 64]) {
        const d = make(s);
        all(d, (poses, _, __, name) => expect(poses.some((p) => p.some((c, i) => c !== poses[0][i])), `${make.name} ${name}`).toBe(true));
      }
  });

  it("no trae ningún color que no estuviera en la lista, y solo el brillo cambia los que se usan", () => {
    for (const make of [beast, box, bust, water]) {
      const d = make(32);
      const mine = new Set(d.poses[0]);
      all(d, (poses, effect, _, name) => {
        const other = poses.flatMap((p) => [...p].filter((c) => c > EYE || !(mine.has(c) || c === 0 || effect === "shine" || effect === "blink")));
        expect(other, `${make.name} ${name}`).toEqual([]);
      }, [2, 5]);
    }
  });

  it("la línea que lo rodea no se rompe nunca", () => {
    for (const [w, h] of SIZES)
      for (const d of [beast(w, h), box(w, h)]) all(d, (poses, _, __, name) => expect(poses.map((p) => gaps(d, p)), name).toEqual(poses.map(() => 0)));
  });

  it("al que no tiene línea no se le pone", () => {
    // Flat, with its legs of another colour: no point of them can get to the row of the body.
    const flat = Uint8Array.from({ length: 32 * 32 }, (_, i) => {
      const [x, y] = [i % 32, Math.floor(i / 32)];
      return y < 6 || y > 28 || x < 8 || x > 23 ? 0 : y < 20 ? BODY : x < 14 || x > 17 ? EYE : 0;
    });
    const d = { ...beast(32), poses: [flat] };
    const row = (p: Pose, y: number) => [...new Set(p.subarray(y * 32, (y + 1) * 32))].sort();
    for (const effect of ["sway", "wave", "shake"] as const)
      for (const p of animated(d, flat, effect, "big", 4)) for (let y = 0; y < 32; y++) expect(row(p, y), `${effect}, la fila ${y}`).toEqual(row(flat, y));
  });

  it("no se corta por el borde de la hoja", () => {
    for (const [w, h] of SIZES) {
      const d = beast(w, h);
      const least = seen(d.poses[0]);
      all(d, (poses, effect, _, name) => {
        // These are narrower or go away on purpose.
        if (effect === "spin" || effect === "pulse" || effect === "blink") return;
        for (const p of poses) expect(seen(p), name).toBeGreaterThan(least * 0.72);
      });
    }
    for (const s of [16, 32, 64]) {
      const d = box(s);
      all(d, (poses, effect, _, name) => {
        if (effect === "blink") return;
        // It was closed by its line on the four sides, and it still is.
        for (const p of poses) {
          const r = used(d, p)!;
          const [top, bottom] = [r.y, r.y + r.h - 1].map((y) => p.subarray(y * s + r.x, y * s + r.x + r.w));
          expect([...top, ...bottom].filter((c) => c && c !== LINE), name).toEqual([]);
        }
      });
    }
  });

  it("lo que está de pie no se despega del suelo al respirar, balancearse, ondear ni latir", () => {
    for (const s of [16, 24, 32, 64]) {
      const d = beast(s);
      const { y, h } = used(d, d.poses[0])!;
      const feet = (p: Pose) => [...p.subarray((y + h - 1) * s, (y + h) * s)];
      all(d, (poses, effect, _, name) => {
        if (!["breathe", "sway", "wave", "pulse"].includes(effect)) return;
        for (const p of poses) {
          expect(used(d, p)!.y + used(d, p)!.h, name).toBe(y + h);
          if (effect !== "pulse") expect(feet(p), name).toEqual(feet(d.poses[0]));
        }
      });
    }
  });

  it("lo que sigue por debajo de la hoja no deja un hueco al subir", () => {
    const d = bust(64);
    all(d, (poses, effect, _, name) => effect !== "blink" && poses.forEach((p) => expect(touches(d, p)![3], name).toBe(true)));
  });

  it("lo que llena la hoja la sigue llenando", () => {
    const d = water(16);
    all(d, (poses, effect, _, name) => effect !== "blink" && effect !== "spin" && poses.forEach((p) => expect(p.includes(0), name).toBe(false)));
  });

  it("con más fuerza se mueve más", () => {
    const d = beast(64);
    const moved = (e: Effect, f: Force) => animated(d, d.poses[0], e, f, 4).reduce((n, p) => n + p.reduce((m, c, i) => m + (c === d.poses[0][i] ? 0 : 1), 0), 0);
    for (const e of EFFECTS) {
      const [small, medium, big] = FORCES.map((f) => moved(e, f));
      expect(small, e).toBeLessThan(medium);
      expect(medium, e).toBeLessThan(big);
    }
  });

  it("al girar se le ve por detrás como en un espejo", () => {
    const d = beast(32);
    const half = animated(d, d.poses[0], "spin", "medium", 4)[2];
    const { x, y, w, h } = used(d, d.poses[0])!;
    for (let r = y; r < y + h; r++) for (let c = 0; c < w; c++) expect(half[r * 32 + x + c]).toBe(d.poses[0][r * 32 + x + w - 1 - c]);
  });

  it("el brillo es del color más claro que más se parece, y la línea y los ojos no brillan", () => {
    const d = beast(64);
    const [first] = d.poses;
    let shone = 0;
    for (const p of animated(d, first, "shine", "medium", 6))
      p.forEach((c, i) => {
        if (c === first[i]) return;
        shone++;
        expect([[SHADE, BODY], [BODY, LIGHT]]).toContainEqual([first[i], c]);
      });
    expect(shone).toBeGreaterThan(50);
  });

  it("al parpadear del todo no se ve nada", () => {
    const d = beast(32);
    expect(seen(animated(d, d.poses[0], "blink", "big", 2)[1])).toBe(0);
    const line = animated(d, d.poses[0], "blink", "medium", 2)[1];
    expect([...new Set(line)].sort()).toEqual([0, LINE]);
  });

  it("de una hoja vacía salen vacías", () => {
    const d = { ...beast(16), poses: [new Uint8Array(256)] };
    all(d, (poses) => poses.forEach((p) => expect(seen(p)).toBe(0)), [2]);
  });
});

describe("las posturas que van juntas", () => {
  it("son las que tienen la misma palabra", () => {
    const groups = ["front/", "back/", "front/", "go/south", "go/north"];
    expect(together(groups, 0)).toEqual([0, 2]);
    expect(together(groups, 2)).toEqual([0, 2]);
    expect(together(groups, 1)).toEqual([1]);
    expect(together(groups, 3)).toEqual([3]);
    expect(together([], 0)).toEqual([]);
  });

  it("sabe si se perdería algo", () => {
    const of = (...poses: number[][]): Drawing => ({ ...beast(16), width: 2, height: 1, poses: poses.map((p) => Uint8Array.from(p)) });
    const first = Uint8Array.from([1, 2]);
    expect(drawnApart(of([1, 2], [1, 2], [3, 3]), [0, 1], first)).toBe(false);
    expect(drawnApart(of([1, 2], [0, 0], [3, 3]), [0, 1], first)).toBe(false);
    expect(drawnApart(of([1, 2], [1, 0], [3, 3]), [0, 1], first)).toBe(true);
  });

  it("solo cambian ellas", () => {
    const d = { ...beast(16), poses: [1, 2, 3].map((c) => Uint8Array.from([c])) };
    const next = withPosesAt(d, [0, 2], [Uint8Array.from([4]), Uint8Array.from([5])]);
    expect(next.poses.map((p) => p[0])).toEqual([4, 2, 5]);
    expect(next.poses[1]).toBe(d.poses[1]);
  });
});
