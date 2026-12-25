import { useEffect, useRef, type CSSProperties } from "react";
import type { Palette } from "../lib/api";
import { ownOf, underOf, type Own } from "../lib/ownPaint";
import { TILE, type Stamp } from "../lib/paint";

/** The tiles of a map, ready to draw with. */
export interface Tiles {
  palette: Palette;
  sheet: HTMLImageElement;
  /** Tile number → its place in the picture. */
  entryOf: Map<number, number>;
  /** The person's pieces, the picture of the ones without ground, and the ones that move. */
  own: Own | null;
  over: HTMLImageElement | null;
  moving: Map<number, Motion>;
}

interface Motion {
  img: HTMLImageElement;
  row: number;
  poses: number;
  every: number;
}

/** The ground of a group that has none yet: nothing, which is seen black. */
const NOTHING = 0x3000;
/** Frames between two looks at what moves: the fastest pose lasts four. */
export const LOOK = 4;

const load = (src: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject({ code: "map_render", detail: "paleta" });
    img.src = src;
  });

export async function readTiles(palette: Palette): Promise<Tiles> {
  const told = palette.propias;
  const [sheet, over, ...strips] = await Promise.all([load(palette.imagen), told?.encima ? load(told.encima) : null, ...(told?.mueven ?? []).map((m) => load(m.imagen))]);
  const moving = new Map((told?.mueven ?? []).flatMap((m, k) => m.ids.map((id, row): [number, Motion] => [id, { img: strips[k], row, poses: m.posturas, every: m.fotogramas }])));
  return { palette, sheet: sheet!, entryOf: new Map(palette.ids.map((id, e) => [id, e])), own: told ? ownOf(told) : null, over, moving };
}

/** Draws one tile of the palette picture at (x, y) of a canvas, 16 px wide. */
export function drawEntry(g: CanvasRenderingContext2D, { palette, sheet }: Tiles, entry: number | undefined, x: number, y: number) {
  if (entry === undefined) {
    g.fillStyle = "#f0f";
    g.fillRect(x, y, 16, 16);
    return;
  }
  g.drawImage(sheet, (entry % palette.columns) * 16, Math.floor(entry / palette.columns) * 16, 16, 16, x, y, 16, 16);
}

/** Which pose of a square is seen at a moment. */
export const poseAt = (m: { poses: number; every: number }, frame: number) => Math.floor(frame / m.every) % m.poses;

/** Draws a cell of a map (see `ownPaint.ts`) at a moment. `bare`: a thing without its ground. */
export function drawCell(g: CanvasRenderingContext2D, tiles: Tiles, cell: number, x: number, y: number, frame = 0, bare = false) {
  const id = cell & TILE;
  const [thing, motion] = [tiles.own?.things.get(id), tiles.moving.get(id)];
  if (thing && !bare) {
    const ground = underOf(cell) || thing.floor;
    if (ground === NOTHING || (ground & TILE) === id) {
      g.fillStyle = "#000";
      g.fillRect(x, y, 16, 16);
    } else drawCell(g, tiles, ground, x, y, frame);
  }
  if (motion) g.drawImage(motion.img, poseAt(motion, frame) * 16, motion.row * 16, 16, 16, x, y, 16, 16);
  else if (thing && tiles.over) g.drawImage(tiles.over, (thing.at % 8) * 16, Math.floor(thing.at / 8) * 16, 16, 16, x, y, 16, 16);
  else drawEntry(g, tiles, tiles.entryOf.get(id), x, y);
}

/** A picture of what is going to be painted. `bare`: over the map, whose ground is seen under the things. */
export function StampPicture({ stamp, tiles, scale, bare, className, style }: { stamp: Stamp; tiles: Tiles; scale: number; bare?: boolean; className?: string; style?: CSSProperties }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, stamp.width * 16, stamp.height * 16);
    // Where the stamp has nothing, what is under it shows through.
    stamp.blocks.forEach((b, i) => b >= 0 && drawCell(g, tiles, b, (i % stamp.width) * 16, Math.floor(i / stamp.width) * 16, 0, bare && underOf(b) === 0));
  }, [stamp, tiles, bare]);
  return (
    <canvas
      ref={canvas}
      className={`pixel ${className ?? ""}`}
      width={stamp.width * 16}
      height={stamp.height * 16}
      style={{ width: stamp.width * 16 * scale, height: stamp.height * 16 * scale, ...style }}
    />
  );
}
