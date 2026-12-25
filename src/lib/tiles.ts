// What a tile of a map is to whoever has to stand on it, for the screens that ask for one.
import type { MapView } from "./api";

/** `wall`: nobody can step on it. `water`: the player is on it only when surfing or diving. */
export type Ground = "land" | "wall" | "water";

export function ground(view: Pick<MapView, "width" | "walk" | "water">, { x, y }: { x: number; y: number }): Ground {
  const i = y * view.width + x;
  if ((view.walk[i] ?? 0) >> 4 !== 0) return "wall";
  return view.water[i] === 1 ? "water" : "land";
}
