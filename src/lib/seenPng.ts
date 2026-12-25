// Only for the tests: what a PNG says to a program that is not this one, and a browser that draws as much as they need.
import { inflateSync } from "node:zlib";
import { vi } from "vitest";

/** Its points as they are seen, four numbers each. */
export interface Seen {
  w: number;
  h: number;
  rgba: number[];
}

function crc(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
  }
  return ~c >>> 0;
}

/** Reads one with a list of colours, and says no to anything out of its place. */
export function seenPng(url: string): Seen {
  const [head, body] = url.split(",");
  const bytes = Uint8Array.from(atob(body), (c) => c.charCodeAt(0));
  const four = (at: number) => new DataView(bytes.buffer).getUint32(at);
  if (head !== "data:image/png;base64" || four(0) !== 0x89504e47 || four(4) !== 0x0d0a1a0a) throw new Error("not a PNG");
  const parts: Record<string, Uint8Array> = {};
  let at = 8;
  for (; at < bytes.length; at += 12 + four(at)) {
    const data = bytes.subarray(at + 4, at + 8 + four(at));
    if (crc(data) !== four(at + 8 + four(at))) throw new Error("a part is broken");
    parts[String.fromCharCode(...data.subarray(0, 4))] = data.subarray(4);
  }
  const { IHDR, PLTE, tRNS, IDAT, IEND } = parts;
  if (at !== bytes.length || !IEND || IHDR[8] !== 8 || IHDR[9] !== 3) throw new Error("not one with a list");
  const [w, h] = [0, 4].map((n) => new DataView(IHDR.buffer, IHDR.byteOffset).getUint32(n));
  const rows = inflateSync(IDAT);
  if (rows.length !== (w + 1) * h) throw new Error("it does not have its points");
  const rgba: number[] = [];
  for (let y = 0; y < h; y++) {
    if (rows[y * (w + 1)] !== 0) throw new Error("a row is written in another way");
    for (let x = 0; x < w; x++) {
      const n = rows[y * (w + 1) + 1 + x];
      rgba.push(PLTE[n * 3], PLTE[n * 3 + 1], PLTE[n * 3 + 2], tRNS[n] ?? 255);
    }
  }
  return { w, h, rgba };
}

/** The colour of a point: `null` where nothing is seen. */
export const pointOf = ({ w, rgba }: Seen, x: number, y: number) => (rgba[(y * w + x) * 4 + 3] ? rgba.slice((y * w + x) * 4, (y * w + x) * 4 + 3) : null);

/** Every point that is seen: where it is, and its colour. */
export const pointsIn = (seen: Seen) =>
  Array.from({ length: seen.w * seen.h }, (_, i) => [i % seen.w, Math.floor(i / seen.w)] as const).flatMap(([x, y]) => (pointOf(seen, x, y) ? [[x, y, ...pointOf(seen, x, y)!]] : []));

/** What jsdom does not have: images that open, a canvas that gives back the one drawn in it and a sheet to press on. */
export function drawsHere() {
  vi.stubGlobal(
    "Image",
    class {
      onload = () => {};
      onerror = () => {};
      seen: Seen | null = null;
      get naturalWidth() {
        return this.seen!.w;
      }
      get naturalHeight() {
        return this.seen!.h;
      }
      set src(url: string) {
        try {
          this.seen = seenPng(url);
        } catch {
          this.seen = null;
        }
        queueMicrotask(() => (this.seen ? this.onload() : this.onerror()));
      }
    },
  );
  vi.stubGlobal("ResizeObserver", class {
    observe() {}
    disconnect() {}
  });
  Element.prototype.setPointerCapture = () => {};
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => {
    let on: Seen | null = null;
    return {
      drawImage: (img: { seen?: Seen }) => (on = img.seen ?? on),
      getImageData: () => ({ data: on!.rgba }),
      createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4) }),
      putImageData: () => {},
      clearRect: () => {},
      fillRect: () => {},
    };
  }) as never);
}
