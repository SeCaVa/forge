// Looking for something in a list by typing: accents, capitals and the order of the words do not matter.
import type { KeyboardEvent } from "react";
import { otherNames } from "./tongue";

export const plain = (s: string): string =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}♀♂!?%]+/gu, " ")
    .trim();

/**
 * Whether something with these texts (its name, its name in English, the engine's constant) is what is being typed.
 * What it is called in the other language of Forge counts too.
 */
export function finder(typed: string): (...texts: (string | null | undefined)[]) => boolean {
  const words = plain(typed).split(" ").filter(Boolean);
  if (words.length === 0) return () => true;
  return (...texts) => {
    const shown = plain(texts.flatMap((text) => (text ? [text, ...otherNames(text)] : [])).join(" "));
    return words.every((w) => shown.includes(w));
  };
}

/** The ones with a name no other one before them has; the chosen one stands for all of its name. */
export function oncePerName<T extends { id: string; name: string }>(list: T[], chosen: string): T[] {
  const first = new Map<string, T>();
  for (const c of list) if (!first.has(c.name) || c.id === chosen) first.set(c.name, c);
  return [...first.values()];
}

/**
 * Enter in the box over a list of answers takes the first one that is shown. Pressed again it is for whoever is
 * around: with that one already chosen, or with nothing typed, a wizard goes on.
 */
export function enterPicks(typed: string, first: string | undefined, chosen: string, pick: (id: string) => void) {
  return (e: Pick<KeyboardEvent, "key" | "preventDefault">) => {
    if (e.key !== "Enter" || typed.trim() === "" || (first !== undefined && first === chosen)) return;
    e.preventDefault();
    if (first !== undefined) pick(first);
  };
}
