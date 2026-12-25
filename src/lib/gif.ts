// Images that move: every picture of a GIF, whole, and how long each is seen. The program that shows the windows only
// gives the first one.
// Nothing here touches the screen, so it can be tested alone.

/** Heaviest one, its longest side, how many pictures, and how many points there are to keep of all of them. */
export const GIF_BYTES = 8 * 1024 * 1024;
const MAX_SIDE = 2048;
const MAX_PICTURES = 400;
const MAX_POINTS = 24 * 1024 * 1024;
/** What it says when it does not say how long, and what everybody takes that for. In milliseconds. */
const NO_TIME = 10;
const USUAL_TIME = 100;

export interface Gif {
  w: number;
  h: number;
  /** Each picture as the bytes of a canvas, and the milliseconds it is seen. */
  pictures: { rgba: Uint8ClampedArray; ms: number }[];
}

const bad = (detail: string) => ({ code: "drawing_gif_bad", detail });
const big = (detail: string) => ({ code: "drawing_gif_big", detail });

/** Whether a file is a GIF by what it has inside. */
export const isGif = (start: Uint8Array): boolean => ["GIF87a", "GIF89a"].includes(String.fromCharCode(...start.subarray(0, 6)));

/** The numbers of the colours of a picture, unpacked. The ones that are missing at its end stay undrawn (-1). */
function unpacked(data: Uint8Array, bits: number, many: number): Int16Array {
  if (bits < 1 || bits > 8) throw bad(`${bits} bits`);
  const out = new Int16Array(many).fill(-1);
  const [clear, end] = [1 << bits, (1 << bits) + 1];
  /** What each word is: the one before it and one more number. */
  const before = new Int16Array(4096);
  const last = new Uint8Array(4096);
  const first = new Uint8Array(4096);
  const long = new Uint16Array(4096);
  for (let n = 0; n < clear; n++) [last[n], first[n], long[n]] = [n, n, 1];
  let [next, wide, was] = [end + 1, bits + 1, -1];
  let [held, has, at] = [0, 0, 0];
  for (const byte of data) {
    held |= byte << has;
    has += 8;
    while (has >= wide) {
      const word = held & ((1 << wide) - 1);
      held >>>= wide;
      has -= wide;
      if (word === clear) {
        [next, wide, was] = [end + 1, bits + 1, -1];
        continue;
      }
      if (word === end || at >= many) return out;
      if (word > next || (word === next && was < 0) || (was < 0 && word > end)) throw bad(`word ${word} of ${next}`);
      if (was >= 0 && next < 4096) {
        // One that is not there yet is the last one with its own beginning after it.
        [before[next], last[next], first[next], long[next]] = [was, first[word === next ? was : word], first[was], long[was] + 1];
        next++;
        if (next === 1 << wide && wide < 12) wide++;
      } else if (word >= next) throw bad(`word ${word} of ${next}`);
      let to = at + long[word] - 1;
      at = to + 1;
      for (let w = word; ; w = before[w]) {
        if (to < many) out[to] = last[w];
        if (long[w] === 1) break;
        to--;
      }
      was = word;
    }
  }
  return out;
}

/** Row by row, whatever the order it was kept in. */
function* rowsOf(h: number, mixed: boolean): Generator<number> {
  if (!mixed) for (let y = 0; y < h; y++) yield y;
  else for (const [from, by] of [[0, 8], [4, 8], [2, 4], [1, 2]]) for (let y = from; y < h; y += by) yield y;
}

export function readGif(bytes: Uint8Array): Gif {
  if (bytes.length > GIF_BYTES) throw big(`${bytes.length} bytes`);
  if (!isGif(bytes)) throw bad("GIF");
  let at = 6;
  const take = (n: number): Uint8Array => {
    if (at + n > bytes.length) throw bad(`${bytes.length} bytes`);
    return bytes.subarray(at, (at += n));
  };
  const byte = () => take(1)[0];
  const two = () => byte() | (byte() << 8);
  const colours = (said: number) => (said & 0x80 ? take(3 * (2 << (said & 7))) : null);
  /** The pieces a long part is cut in. */
  const pieces = (): Uint8Array[] => {
    const all: Uint8Array[] = [];
    for (let n = byte(); n > 0; n = byte()) all.push(take(n));
    return all;
  };

  const [w, h, said] = [two(), two(), byte()];
  take(2);
  if (w === 0 || h === 0) throw bad(`${w}×${h}`);
  if (w > MAX_SIDE || h > MAX_SIDE) throw big(`${w}×${h}`);
  const everybody = colours(said);

  const pictures: Gif["pictures"] = [];
  const now = new Uint8ClampedArray(w * h * 4);
  let [ms, clear, after] = [USUAL_TIME, -1, 0];
  for (;;) {
    // Some end without saying so.
    const what = at < bytes.length ? byte() : 0x3b;
    if (what === 0x3b) break;
    if (what === 0x21) {
      const kind = byte();
      const [data] = pieces();
      if (kind !== 0xf9 || !data || data.length < 4) continue;
      const time = (data[1] | (data[2] << 8)) * 10;
      ms = time <= NO_TIME ? USUAL_TIME : time;
      clear = data[0] & 1 ? data[3] : -1;
      after = (data[0] >> 2) & 7;
      continue;
    }
    if (what !== 0x2c) throw bad(`part ${what}`);
    if (pictures.length >= MAX_PICTURES || (pictures.length + 1) * w * h > MAX_POINTS) throw big(`${w}×${h}×${pictures.length + 1}`);
    const [x, y, pw, ph, how] = [two(), two(), two(), two(), byte()];
    if (pw * ph > MAX_POINTS) throw big(`${pw}×${ph}`);
    const list = colours(how) ?? everybody;
    if (!list) throw bad("colours");
    const bits = byte();
    const all = pieces();
    const data = new Uint8Array(all.reduce((sum, p) => sum + p.length, 0));
    all.reduce((n, p) => (data.set(p, n), n + p.length), 0);
    const numbers = unpacked(data, bits, pw * ph);
    const before = after === 3 ? now.slice() : null;
    let from = 0;
    for (const row of rowsOf(ph, (how & 0x40) !== 0)) {
      for (let col = 0; col < pw; col++) {
        const n = numbers[from++];
        if (n < 0 || n === clear || n * 3 >= list.length || x + col >= w || y + row >= h) continue;
        now.set([list[n * 3], list[n * 3 + 1], list[n * 3 + 2], 255], ((y + row) * w + x + col) * 4);
      }
    }
    pictures.push({ rgba: now.slice(), ms });
    // What has to be there for the next one.
    if (before) now.set(before);
    else if (after === 2) for (let row = y; row < Math.min(h, y + ph); row++) now.fill(0, (row * w + x) * 4, (row * w + Math.min(w, x + pw)) * 4);
    [ms, clear, after] = [USUAL_TIME, -1, 0];
  }
  if (pictures.length === 0) throw bad("0");
  return { w, h, pictures };
}
