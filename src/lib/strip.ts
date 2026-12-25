// Something that moves in an image of the person's: several poses in one, side by side or one under another, or the
// pictures of a GIF. Where each one is, and which goes in each pose of the drawing.
// Nothing here touches the screen, so it can be tested alone.
import type { Points } from "./drawnImage";
import type { Rect } from "./pixels";

export interface Cuts {
  columns: number;
  rows: number;
}

/** In how many an image can be cut by each side, and the least each part has. */
export const MOST_CUTS = 16;
const LEAST = 4;

/** Whether it can be cut in one more, or in one less. */
export const canCut = (side: number, parts: number): boolean => parts >= 1 && parts <= MOST_CUTS && side / parts >= LEAST;

/** Each of its parts, all of one size, row by row. */
export function partsOf(w: number, h: number, { columns, rows }: Cuts): Rect[] {
  const [pw, ph] = [Math.floor(w / columns), Math.floor(h / rows)];
  return Array.from({ length: columns * rows }, (_, n) => ({ x: Math.round(((n % columns) * w) / columns), y: Math.round((Math.floor(n / columns) * h) / rows), w: pw, h: ph }));
}

/** There is something in that part, and it is not all of one colour. */
export function hasSomething({ w, px }: Points, r: Rect): boolean {
  const first = px[r.y * w + r.x];
  for (let y = r.y; y < r.y + r.h; y++) for (let x = r.x; x < r.x + r.w; x++) if (px[y * w + x] !== first) return true;
  return false;
}

/** How many times bigger each point was saved, the same in all of them: they are of one size. */
export function grain(all: { w: number; h: number; px: ArrayLike<number> }[]): number {
  const same = (k: number) =>
    all.every(({ w, h, px }) => {
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (px[y * w + x] !== px[(y - (y % k)) * w + x - (x % k)]) return false;
      return true;
    });
  const { w, h } = all[0];
  for (let k = MOST_CUTS; k > 1; k--) if (w % k === 0 && h % k === 0 && w / k >= 8 && h / k >= 8 && same(k)) return k;
  return 1;
}

/** The points of an image as the browser gives them, a number each. */
export const words = (rgba: Uint8ClampedArray): Uint32Array => new Uint32Array(rgba.buffer, rgba.byteOffset, rgba.length / 4);

/** What was drawn point by point and saved `k` times bigger, as it was drawn. */
export function smaller(rgba: Uint8ClampedArray, w: number, h: number, k: number): Uint8ClampedArray {
  if (k === 1) return rgba;
  const [wide, high, from] = [w / k, h / k, words(rgba)];
  const out = new Uint8ClampedArray(wide * high * 4);
  const to = words(out);
  for (let y = 0; y < high; y++) for (let x = 0; x < wide; x++) to[y * wide + x] = from[y * k * w + x * k];
  return out;
}

/** Which part of the lines goes through something that is drawn. */
function crossed({ w, h, px }: Points, { columns, rows }: Cuts): number {
  const parts = partsOf(w, h, { columns, rows });
  let [all, bad] = [0, 0];
  for (const r of parts) {
    if (r.x > 0) {
      all++;
      for (let y = r.y; y < r.y + r.h; y++) if (px[y * w + r.x] >= 0 && px[y * w + r.x - 1] >= 0 && ++bad) break;
    }
    if (r.y > 0) {
      all++;
      for (let x = r.x; x < r.x + r.w; x++) if (px[r.y * w + x] >= 0 && px[(r.y - 1) * w + x] >= 0 && ++bad) break;
    }
  }
  return all ? bad / all : 0;
}

/** How an image is cut, before anybody says it: in parts with the shape of a pose, and through nothing that is drawn if it
 * can be. `p`: without what it has behind. `poses`: how many are needed. */
export function guessCuts(p: Points, pose: { width: number; height: number }, poses: number): Cuts {
  const k = grain([p]);
  const [w, h] = [p.w / k, p.h / k];
  const off = Math.log(pose.width / pose.height);
  // One drawing on its own is not cut in pieces.
  const alone = p.px.includes(-1) ? Math.abs(Math.log(w / h) - off) + 0.15 * Math.log(poses) + (w === pose.width && h === pose.height ? 0 : 0.5) : Infinity;
  let [best, least]: [Cuts, number] = [{ columns: 1, rows: 1 }, alone];
  for (let rows = 1; canCut(h, rows); rows++)
    for (let columns = 1; canCut(w, columns); columns++) {
      if (rows * columns < 2) continue;
      const [pw, ph] = [w / columns, h / rows];
      const cost =
        Math.abs(Math.log(pw / ph) - off) +
        (w % columns ? 0.5 : 0) +
        (h % rows ? 0.5 : 0) +
        0.15 * Math.abs(Math.log((rows * columns) / poses)) -
        (pw === pose.width && ph === pose.height ? 0.5 : 0);
      if (cost >= least) continue;
      const all = cost + 2 * crossed(p, { columns, rows });
      if (all < least) [best, least] = [{ columns, rows }, all];
    }
  return best;
}

/** Which of these goes in each pose: in order, spread out if there are too many, and over again if there are not enough. */
export const inPoses = <T>(there: T[], poses: number): T[] => Array.from({ length: poses }, (_, n) => there[there.length > poses ? Math.floor((n * there.length) / poses) : n % there.length]);

/** How long each pose is seen: with the time of the ones that are left out after it, so that all of it lasts the same. */
export function timesOf(ms: number[], poses: number): number[] {
  if (ms.length <= poses) return inPoses(ms, poses);
  const from = (n: number) => Math.floor((n * ms.length) / poses);
  return Array.from({ length: poses }, (_, n) => ms.slice(from(n), from(n + 1)).reduce((sum, t) => sum + t, 0));
}
