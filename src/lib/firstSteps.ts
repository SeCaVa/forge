// «Empieza por aquí»: the first four things that are done in the first project, that tick themselves off when they are.
import type { MapEntry, StoryView } from "./api";
import type { Npc, Step } from "../scene/model";
import type { PartId, Place } from "./guide";

export const FIRST_STEPS = [
  { id: "town", place: "chapter", part: "town" },
  { id: "talk", place: "person", part: "talk" },
  { id: "fight", place: "person", part: "trainer" },
  { id: "play", place: "testHere", part: "here" },
] as const satisfies readonly { id: string; place: Place; part: PartId }[];
export type FirstStep = (typeof FIRST_STEPS)[number]["id"];

const fights = (scene: Step[]) => /"type":"(trainer|wild)_battle"/.test(JSON.stringify(scene));

/**
 * What has been done, seen in the project itself: whatever way it was done, and undone if it is taken away. That it
 * has been tried leaves nothing in the project, and has to be told.
 */
export function doneOf(maps: MapEntry[], story: StoryView | null, tried: boolean): Record<FirstStep, boolean> {
  const people: Npc[] = Object.values(story?.people ?? {}).flat();
  const scenes = [...people, ...Object.values(story?.autos ?? {}).flat()].map((n) => n.scene);
  return {
    town: maps.some((m) => m.own),
    talk: people.some((n) => (n.does ? n.does.kind !== "battle" : n.scene.length > 0 && !fights(n.scene))),
    fight: people.some((n) => n.does?.kind === "battle") || scenes.some(fights),
    play: tried,
  };
}

/** What is remembered of the card, in this computer: whose it is, or that it is not to be seen again. */
type Kept = { root: string; tried: boolean } | "closed";
const KEY = "forge.primeros-pasos";

type Store = Pick<Storage, "getItem" | "setItem">;
/** Without a place to remember it there is no card: it could not be closed for good. */
const store = (): Store | null => (typeof localStorage === "undefined" ? null : localStorage);

function read(from: Store | null): Kept | null {
  try {
    const kept = JSON.parse(from?.getItem(KEY) ?? "null");
    return kept === "closed" || (typeof kept?.root === "string" && typeof kept.tried === "boolean") ? kept : null;
  } catch {
    return null;
  }
}
function write(to: Store | null, kept: Kept) {
  try {
    to?.setItem(KEY, JSON.stringify(kept));
  } catch {
    // It will be asked again another day.
  }
}

/** A project has just been made. The card is for the first one, or for the next if nothing had been tried in it yet. */
export function cardFor(root: string, first: boolean, at = store()) {
  const kept = read(at);
  if (kept !== "closed" && (kept ? !kept.tried : first)) write(at, { root, tried: false });
}

/** The card of this project, if it has one. */
export function cardOf(root: string, at = store()): { tried: boolean } | null {
  const kept = read(at);
  return kept && kept !== "closed" && kept.root === root ? { tried: kept.tried } : null;
}

export function noteTried(root: string, at = store()) {
  if (cardOf(root, at)) write(at, { root, tried: true });
}

/** It is never seen again, in this project or in another. */
export const closeCard = (at = store()) => write(at, "closed");
