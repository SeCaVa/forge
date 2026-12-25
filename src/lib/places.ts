// What the maps are called on screen. The engine names their folders in English and for programmers
// (`OldaleTown_PokemonCenter_1F`); a person looks for them by the name the game gives the place and by what is
// inside: «Pueblo Escaso · Centro Pokémon, planta 1». The maps made in Forge keep the name they were given.
import type { MapEntry } from "./api";
import { finder, plain } from "./search";
import { has, t } from "../i18n";
import { alsoCalled, inTheOther, otherNames } from "./tongue";

/** `B1F`, `Route124`, `House3`, `PrettyPetalFlowerShop`: one piece of the name of a folder, in words. */
export function pieceName(piece: string): string {
  if (has(`places.words.${piece}`)) return t(`places.words.${piece}`);
  const [, below, floor] = /^(B?)(\d+)F$/.exec(piece) ?? [];
  if (floor) return t(below ? "places.basement" : "places.floor", { n: Number(floor) });
  const [, word, digits] = /^(\D*)(\d+)(?:[A-Z]?)$/.exec(piece) ?? [];
  if (digits && has(`places.words.${word}`)) return `${t(`places.words.${word}`)} ${Number(digits)}`;
  // `2R` and `4P`: the number goes first.
  const [, n, unit] = /^(\d+)([RP])$/.exec(piece) ?? [];
  if (n) return t(unit === "R" ? "places.room" : "places.players", { n: Number(n) });
  // Not one of the game's: its words apart, as they are.
  const words = piece.replace(/([a-z])([A-Z0-9])/g, "$1 $2").replace(/([A-Z])([A-Z][a-z])/g, "$1 $2");
  return words.charAt(0) + words.slice(1).toLowerCase();
}

const inText = (s: string) => (/^[A-ZÁÉÍÓÚ][a-záéíóúñ]/.test(s) ? s.charAt(0).toLowerCase() + s.slice(1) : s);

/** The name of a map on its own: two of them can come out the same (see `namePlaces`). */
export function describe(m: Pick<MapEntry, "name" | "place" | "own" | "title">): string {
  if (m.own) return m.title || m.name;
  const pieces = m.name.replace(/_Frlg$/, "").split("_").filter(Boolean);
  // The first one is the place itself, that the game has a name for, unless it is something inside of it.
  const from = m.place && !has(`places.words.${pieces[0]}`) ? 1 : 0;
  // «Prado Isla Inta · Prado» says it twice, and so does “Five Isle Meadow · Meadow”.
  const place = ` ${m.place} `.toLowerCase();
  const said = (p: string) => place.startsWith(` ${p} `.toLowerCase()) || place.endsWith(` ${p} `.toLowerCase());
  const rest = pieces.slice(from).map(pieceName).filter((p) => !said(p));
  const inside = rest.map((p, i) => (i === 0 ? p : inText(p))).join(", ");
  return [m.place, inside].filter(Boolean).join(" · ") || m.name;
}

/** Every map with a name no other one has. */
export function namePlaces(maps: Pick<MapEntry, "name" | "place" | "own" | "title">[]): Map<string, string> {
  const named = maps.map((m) => [m.name, describe(m)] as const);
  const times = new Map<string, number>();
  for (const [, label] of named) times.set(label, (times.get(label) ?? 0) + 1);
  return new Map(named.map(([name, label]) => [name, (times.get(label) ?? 0) > 1 && label !== name ? `${label} (${name})` : label]));
}

let labels = new Map<string, string>();
let ids = new Map<string, string>();

/** Learns the maps of the project that is open, for the two that follow. */
export function learnPlaces(maps: MapEntry[]) {
  labels = namePlaces(maps);
  // Each one can be looked for by what Forge calls it in its other language too.
  const place = (shown: string) => otherNames(shown)[0] ?? shown;
  const others = inTheOther(() => namePlaces(maps.map((m) => ({ ...m, place: place(m.place) }))));
  for (const [name, label] of labels) alsoCalled(label, others.get(name) ?? "");
  ids = new Map(maps.map((m) => [m.id, m.name]));
}

/** What a map is called on screen, from the name of its folder. */
export const placeName = (name: string): string => labels.get(name) ?? name;

/** The same from the constant the engine knows it by; nothing when it is not in the game. */
export const placeOfId = (id: string): string | undefined => {
  const name = ids.get(id);
  return name === undefined ? undefined : placeName(name);
};

/** Whether a map is one the person may be looking for: every word they typed is in its name, on screen or of its folder. */
export function looksFor(typed: string): (m: Pick<MapEntry, "name" | "id">) => boolean {
  const found = finder(typed);
  // The folder is written all together: «oldale town» is `OldaleTown`.
  const joined = plain(typed).replace(/ /g, "");
  return (m) => found(placeName(m.name)) || plain(m.name).replace(/ /g, "").includes(joined) || m.id.toLowerCase() === typed.trim().toLowerCase();
}

/** A map in a list headed by the place it is in: only what is inside of it. */
export function insideOf(title: string, m: Pick<MapEntry, "name" | "place">): string {
  const [label, before] = [placeName(m.name), `${m.place} · `];
  return m.place && title.endsWith(` ${m.place}`) && label.startsWith(before) ? label.slice(before.length) : label;
}

/** What a group of maps of the engine is called: the houses of a town go by the town they are in. */
export function groupName(group: string, maps: Pick<MapEntry, "place" | "own">[]): string {
  const [, base, , more] = /^(.*?)(_Frlg)?(?:_(\d+))?$/.exec(group) ?? [];
  const after = more ? ` (${more})` : "";
  if (has(`places.groups.${base}`)) return t(`places.groups.${base}`) + after;
  const place = maps.find((m) => !m.own && m.place)?.place;
  return base.startsWith("Indoor") && place ? t("places.inside", { place }) + (base.endsWith("Prototype") ? ` (${pieceName("Prototype").toLowerCase()})` : "") + after : group;
}
