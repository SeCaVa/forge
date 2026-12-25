/** Whether the player steps on a piece: nowhere, everywhere, or square by square. */
export type Walk = "solid" | "floor" | "mixed";

/** The answer that says the same as one for each square. `ways`: 0 it stops the player, 1 the player steps on it, 2 passes behind it. */
export function walkOf(ways: number[]): Walk {
  if (ways.every((w) => w === 0)) return "solid";
  return ways.every((w) => w === 1) ? "floor" : "mixed";
}

/** What happens around a piece that takes the place of another of a different size. */
export function resized(was: { width: number; height: number }, now: { width: number; height: number }): "covers" | "uncovers" | "both" | null {
  const covers = now.width > was.width || now.height > was.height;
  const uncovers = now.width < was.width || now.height < was.height;
  return covers && uncovers ? "both" : covers ? "covers" : uncovers ? "uncovers" : null;
}

/** What to do with a piece. */
export type Doing = "name" | "look" | "image" | "remove";

/** What there is to ask about an image besides what it is for. */
export interface Asks {
  /** It has a background to ask about. */
  background: boolean;
  /** It can be a ground with edges. */
  edges: boolean;
  /** Some square of it is not told by what happens there. */
  walk: boolean;
  /** Something of it can be a door. */
  solid: boolean;
}

/** The questions about an image, one on each screen, once it is picked. */
export function askSteps({ background, edges, walk, solid }: Asks): string[] {
  return [...(background ? ["background"] : []), "moves", ...(edges ? ["edges"] : []), "does", ...(walk ? ["walk"] : []), ...(solid ? ["door"] : [])];
}

/** The questions to change a piece. */
export function changeSteps(doing: Doing, asks: Asks): string[] {
  if (doing === "name" || doing === "remove") return ["what", doing];
  return ["what", ...(doing === "image" ? ["pick"] : []), ...askSteps(asks), "check"];
}

/** Where each part of a ground with edges is, by the size of its image in squares: nine squares, or nine, four inner corners and two more middles. */
export function partsOf(width: number, height: number): Record<string, [number, number]> | null {
  if (height !== 3 || (width !== 3 && width !== 5)) return null;
  const nine: Record<string, [number, number]> = { no: [0, 0], n: [1, 0], ne: [2, 0], o: [0, 1], c: [1, 1], e: [2, 1], so: [0, 2], s: [1, 2], se: [2, 2] };
  return width === 3 ? nine : { ...nine, ino: [3, 0], ine: [4, 0], iso: [3, 1], ise: [4, 1], c2: [3, 2], c3: [4, 2] };
}

/** How fast something moves, in frames for each pose. */
export const PACES = { slow: 32, normal: 16, fast: 8 } as const;
export type Pace = keyof typeof PACES;

/** The answer that says the same as a number of frames, or none if it is one of its own. */
export const paceOf = (frames: number): Pace | null => (Object.keys(PACES) as Pace[]).find((k) => PACES[k] === frames) ?? null;

/** Puts the poses that come in images of their own side by side, as the core wants them. All have to be of the size of the first one. */
export async function joinPoses(images: string[]): Promise<string> {
  const read = (data: string) =>
    new Promise<HTMLImageElement>((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject({ code: "tiles_image_bad", detail: "" });
      img.src = data;
    });
  const all = await Promise.all(images.map(read));
  const [w, h] = [all[0].naturalWidth, all[0].naturalHeight];
  const other = all.find((img) => img.naturalWidth !== w || img.naturalHeight !== h);
  if (other) throw { code: "tiles_poses_size", detail: `${other.naturalWidth}×${other.naturalHeight} ≠ ${w}×${h}` };
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [w * all.length, h];
  const g = canvas.getContext("2d");
  if (!g) throw { code: "tiles_image_bad", detail: "" };
  all.forEach((img, n) => g.drawImage(img, n * w, 0));
  return canvas.toDataURL("image/png");
}
