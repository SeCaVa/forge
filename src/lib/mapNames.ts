// Friendly choices for the «Mapa nuevo» wizard: the name people type becomes
// the folder name the engine needs, and «what kind of place» picks an existing
// map of the project to copy the look from.
import type { Game, MapEntry } from "./api";

/** «Mi pueblo del norte 2» → `MiPuebloDelNorte2` (letters and digits only). */
export function internalName(text: string): string {
  const words = text
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/ñ/g, "n")
    .replace(/Ñ/g, "N")
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean);
  const name = words.map((w) => w[0].toUpperCase() + w.slice(1)).join("");
  return (/^[0-9]/.test(name) ? "Mapa" + name : name).slice(0, 40);
}

export type Kind = "town" | "route" | "house" | "cave";

export const KINDS: Kind[] = ["town", "route", "house", "cave"];

/** First match wins; the patterns go from the most typical map to any map of that kind. */
const PATTERNS: Record<Kind, RegExp[]> = {
  town: [/^(LittlerootTown|PalletTown)(_Frlg)?$/, /^[A-Za-z]+(Town|City)(_Frlg)?$/],
  route: [/^Route(101|1)(_Frlg)?$/, /^Route\d+(_Frlg)?$/],
  house: [/^(LittlerootTown_BrendansHouse_1F|PalletTown_PlayersHouse_1F(_Frlg)?)$/, /House\d*(_1F)?(_Frlg)?$/],
  cave: [/^(GraniteCave_1F|MtMoon_1F(_Frlg)?)$/, /(Cave|Tunnel|MtMoon)[A-Za-z0-9_]*$/],
};

const isFrlg = (m: MapEntry) => m.name.endsWith("_Frlg");

/** The map a new one of this kind starts from, preferring the maps of the project's own game. */
export function templateFor(kind: Kind, maps: MapEntry[], game: Game): string | null {
  const own = maps.filter((m) => isFrlg(m) === (game === "firered"));
  for (const pool of [own, maps]) {
    for (const re of PATTERNS[kind]) {
      const hit = pool.find((m) => re.test(m.name));
      if (hit) return hit.name;
    }
  }
  return null;
}

export interface Size {
  id: "small" | "medium" | "large";
  width: number;
  height: number;
}

export const SIZES: Size[] = [
  { id: "small", width: 12, height: 10 },
  { id: "medium", width: 24, height: 20 },
  { id: "large", width: 40, height: 40 },
];

/** Largest side the engine handles comfortably, and the smallest that makes sense. */
export const SIDE = { min: 4, max: 100 };

export function validSide(n: number): boolean {
  return Number.isInteger(n) && n >= SIDE.min && n <= SIDE.max;
}

/**
 * Whether the game can hold a map of this size. It keeps the map in memory
 * with a margin around it (7 tiles on each side and one more column), in a
 * space of 10240 tiles: a map that does not fit is not drawn at all.
 */
export function fitsGame(width: number, height: number): boolean {
  const side = (n: number) => Number.isInteger(n) && n >= 1 && n <= 255;
  return side(width) && side(height) && (width + 15) * (height + 14) <= 0x2800;
}

/** The tallest map of this width that the game can hold. */
export function tallestFor(width: number): number {
  return Math.min(255, Math.floor(0x2800 / (width + 15)) - 14);
}
