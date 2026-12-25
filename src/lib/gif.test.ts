import { describe, expect, it } from "vitest";
import { GIF_BYTES, isGif, readGif } from "./gif";

const [RED, GREEN, BLUE, WHITE] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
const LIST = [RED, GREEN, BLUE, WHITE];
const two = (n: number) => [n & 255, n >> 8];
const letters = (s: string) => [...s].map((c) => c.charCodeAt(0));
const pieces = (data: number[]) => {
  const out: number[] = [];
  for (let at = 0; at < data.length; at += 255) out.push(Math.min(255, data.length - at), ...data.slice(at, at + 255));
  return [...out, 0];
};

/** The numbers of the points, packed as a GIF wants them. */
function packed(points: number[], bits: number): number[] {
  const [clear, end] = [1 << bits, (1 << bits) + 1];
  const out: number[] = [];
  let [held, has] = [0, 0];
  let wide = bits + 1;
  const put = (word: number) => {
    held |= word << has;
    has += wide;
    for (; has >= 8; has -= 8, held >>>= 8) out.push(held & 255);
  };
  let words = new Map<string, number>();
  let next = end + 1;
  const start = () => {
    words = new Map(Array.from({ length: clear }, (_, n) => [String(n), n]));
    [next, wide] = [end + 1, bits + 1];
  };
  start();
  put(clear);
  let was = "";
  for (const p of points) {
    const more = was ? `${was},${p}` : String(p);
    if (words.has(more)) {
      was = more;
      continue;
    }
    put(words.get(was)!);
    if (next < 4096) {
      words.set(more, next++);
      if (next > 1 << wide && wide < 12) wide++;
    } else {
      put(clear);
      start();
    }
    was = String(p);
  }
  if (was) put(words.get(was)!);
  put(end);
  if (has > 0) out.push(held & 255);
  return out;
}

interface Made {
  points: number[];
  /** Where it goes, if it is not the whole of it. */
  at?: [number, number, number, number];
  /** In hundredths of a second. */
  time?: number;
  clear?: number;
  after?: number;
  list?: number[][];
  mixed?: boolean;
}

const listBits = (list: number[][]) => Math.max(1, Math.ceil(Math.log2(list.length)));
const listed = (list: number[][]) => Array.from({ length: 1 << listBits(list) }, (_, n) => list[n] ?? [0, 0, 0]).flat();

function gif(w: number, h: number, made: Made[], { list = LIST as number[][] | null, tail = true, before = [] as number[] } = {}): Uint8Array {
  const out = [...letters("GIF89a"), ...two(w), ...two(h), list ? 0x80 | (listBits(list) - 1) : 0, 0, 0, ...(list ? listed(list) : []), ...before];
  for (const m of made) {
    const [x, y, pw, ph] = m.at ?? [0, 0, w, h];
    if (m.time !== undefined || m.clear !== undefined || m.after) out.push(0x21, 0xf9, 4, ((m.after ?? 0) << 2) | (m.clear === undefined ? 0 : 1), ...two(m.time ?? 0), m.clear ?? 0, 0);
    out.push(0x2c, ...two(x), ...two(y), ...two(pw), ...two(ph), (m.list ? 0x80 | (listBits(m.list) - 1) : 0) | (m.mixed ? 0x40 : 0), ...(m.list ? listed(m.list) : []));
    const order = m.mixed ? [...Array(ph).keys()].filter((r) => r % 8 === 0).concat([...Array(ph).keys()].filter((r) => r % 8 === 4), [...Array(ph).keys()].filter((r) => r % 4 === 2), [...Array(ph).keys()].filter((r) => r % 2 === 1)) : [...Array(ph).keys()];
    const bits = Math.max(2, listBits(m.list ?? list ?? LIST));
    out.push(bits, ...pieces(packed(order.flatMap((r) => m.points.slice(r * pw, (r + 1) * pw)), bits)));
  }
  return Uint8Array.from(tail ? [...out, 0x3b] : out);
}

/** Its points, as letters. */
const seen = (rgba: Uint8ClampedArray) =>
  Array.from({ length: rgba.length / 4 }, (_, i) => {
    const [r, g, b, a] = rgba.subarray(i * 4, i * 4 + 4);
    return a === 0 ? "." : r && g && b ? "w" : r ? "r" : g ? "g" : b ? "b" : "k";
  }).join("");
const refused = (bytes: Uint8Array) => {
  try {
    readGif(bytes);
  } catch (e) {
    return (e as { code: string }).code;
  }
  return "nothing";
};

describe("un GIF que se mueve", () => {
  it("se reconoce por lo que lleva dentro", () => {
    expect(isGif(gif(1, 1, [{ points: [0] }]))).toBe(true);
    expect(isGif(Uint8Array.from(letters("GIF87a...")))).toBe(true);
    expect(isGif(Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a]))).toBe(false);
    expect(isGif(new Uint8Array())).toBe(false);
  });

  it("da cada dibujo entero y lo que dura", () => {
    const got = readGif(gif(2, 2, [{ points: [0, 1, 2, 3], time: 12 }, { points: [3, 3, 0, 0], time: 50 }]));
    expect([got.w, got.h]).toEqual([2, 2]);
    expect(got.pictures.map((p) => [seen(p.rgba), p.ms])).toEqual([["rgbw", 120], ["wwrr", 500]]);
  });

  it("sin prisa donde no dice cuánto, o casi nada, como hacen todos", () => {
    const got = readGif(gif(1, 1, [{ points: [0] }, { points: [1], time: 0 }, { points: [1], time: 1 }, { points: [1], time: 2 }]));
    expect(got.pictures.map((p) => p.ms)).toEqual([100, 100, 100, 20]);
  });

  it("lo que no se pinta deja ver lo de antes", () => {
    const got = readGif(gif(2, 2, [{ points: [0, 0, 0, 0] }, { points: [1, 3, 3, 1], clear: 3 }]));
    expect(got.pictures.map((p) => seen(p.rgba))).toEqual(["rrrr", "grrg"]);
    expect(seen(readGif(gif(2, 1, [{ points: [0, 3], clear: 3 }])).pictures[0].rgba)).toBe("r.");
  });

  it("un dibujo puede ser solo un trozo, y salirse", () => {
    const got = readGif(gif(3, 2, [{ points: [0, 0, 0, 0, 0, 0] }, { points: [1, 2], at: [1, 1, 2, 1] }, { points: [3, 3, 3, 3], at: [2, 1, 2, 2] }]));
    expect(got.pictures.map((p) => seen(p.rgba))).toEqual(["rrrrrr", "rrrrgb", "rrrrgw"]);
  });

  it("quita lo que hay que quitar después de cada uno: nada, su trozo o lo que pintó", () => {
    const after = (n: number) => {
      const piece = { at: [0, 0, 1, 1] as [number, number, number, number] };
      return readGif(gif(2, 1, [{ points: [0, 0] }, { points: [1], ...piece, after: n }, { points: [2], at: [1, 0, 1, 1] }])).pictures.map((p) => seen(p.rgba));
    };
    expect(after(0)).toEqual(["rr", "gr", "gb"]);
    expect(after(1)).toEqual(["rr", "gr", "gb"]);
    expect(after(2)).toEqual(["rr", "gr", ".b"]);
    expect(after(3)).toEqual(["rr", "gr", "rb"]);
  });

  it("con sus propios colores en uno de los dibujos, y con las filas salteadas", () => {
    const own = readGif(gif(2, 1, [{ points: [0, 1] }, { points: [0, 1], list: [WHITE, BLUE] }]));
    expect(own.pictures.map((p) => seen(p.rgba))).toEqual(["rg", "wb"]);
    const rows = Array.from({ length: 13 }, (_, y) => y % 4);
    const got = readGif(gif(1, 13, [{ points: rows, mixed: true }]));
    expect(seen(got.pictures[0].rgba)).toBe(rows.map((n) => "rgbw"[n]).join(""));
  });

  it("uno grande, con más palabras de las que caben de una vez", () => {
    const list = Array.from({ length: 256 }, (_, n) => [n, 255 - n, (n * 7) & 255]);
    let last = 1;
    const points = Array.from({ length: 200 * 150 }, () => (last = (last * 16807) % 2147483647) & 255);
    const { rgba } = readGif(gif(200, 150, [{ points }], { list })).pictures[0];
    expect(points.every((p, i) => rgba[i * 4] === p && rgba[i * 4 + 1] === 255 - p && rgba[i * 4 + 3] === 255)).toBe(true);
    // All of one colour: words that are made of themselves.
    expect(seen(readGif(gif(100, 100, [{ points: Array(10000).fill(2) }])).pictures[0].rgba)).toBe("b".repeat(10000));
  });

  it("salta lo que no es un dibujo, y no le importa que le falte el final", () => {
    const loop = [0x21, 0xff, 11, ...letters("NETSCAPE2.0"), 3, 1, 0, 0, 0];
    const note = [0x21, 0xfe, ...pieces(letters("hola"))];
    expect(readGif(gif(1, 1, [{ points: [1] }], { before: [...loop, ...note], tail: false })).pictures.map((p) => seen(p.rgba))).toEqual(["g"]);
  });

  it("dice que está roto en vez de dar cualquier cosa", () => {
    const good = gif(8, 8, [{ points: Array.from({ length: 64 }, (_, i) => (i * 5) % 4) }]);
    expect(refused(Uint8Array.from(letters("<svg></svg>")))).toBe("drawing_gif_bad");
    // Cut anywhere before its picture is over.
    for (let n = 6; n < good.length - 1; n++) expect(refused(good.slice(0, n)), `${n}`).toBe("drawing_gif_bad");
    expect(refused(gif(0, 5, []))).toBe("drawing_gif_bad");
    expect(refused(gif(1, 1, []))).toBe("drawing_gif_bad");
    expect(refused(gif(1, 1, [{ points: [0] }], { list: null }))).toBe("drawing_gif_bad");
  });

  it("no revienta con ningún destrozo", () => {
    const good = gif(9, 9, [{ points: Array.from({ length: 81 }, (_, i) => (i * 7) % 4), time: 5, after: 2 }, { points: [1, 2, 3, 0], at: [2, 2, 2, 2], after: 3, clear: 0 }]);
    let last = 7;
    const any = (n: number) => (last = (last * 16807) % 2147483647) % n;
    for (let k = 0; k < 500; k++) {
      const bytes = good.slice();
      for (let n = 0; n <= k % 3; n++) bytes[any(bytes.length)] = any(256);
      expect(["nothing", "drawing_gif_bad", "drawing_gif_big"]).toContain(refused(bytes));
    }
  });

  it("dice que es demasiado antes de abrirlo", () => {
    expect(refused(new Uint8Array(GIF_BYTES + 1))).toBe("drawing_gif_big");
    expect(refused(gif(3000, 10, []))).toBe("drawing_gif_big");
    expect(refused(gif(1, 1, Array.from({ length: 401 }, () => ({ points: [0] }))))).toBe("drawing_gif_big");
    // Few bytes that would be a lot of points.
    const tiny: Made = { points: [0], at: [0, 0, 1, 1] };
    expect(refused(gif(2048, 2048, Array.from({ length: 7 }, () => tiny)))).toBe("drawing_gif_big");
    expect(refused(gif(4, 4, [{ points: [0], at: [0, 0, 65535, 65535] }]))).toBe("drawing_gif_big");
  });
});
