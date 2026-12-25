// The order of the Pokédex: the list the person makes, one Pokémon for each number.
import type { DexKind, DexOrder, DexOrderView } from "./api";
import { listed } from "./said";
import { t } from "../i18n";

export const isOwn = (id: string): boolean => id.startsWith("SPECIES_FORGE_");

/** The list with the one of a place in another one, counting from 0. */
export function moved(list: string[], from: number, to: number): string[] {
  const out = [...list];
  const [one] = out.splice(from, 1);
  if (one !== undefined) out.splice(to, 0, one);
  return out;
}

/** The place of the number typed, counting from 0; the last one if it is too big. `null` if it says no number. */
export function placeOf(typed: string, length: number): number | null {
  const text = typed.trim();
  if (!/^\d+$/.test(text) || Number(text) < 1) return null;
  return Math.min(Number(text), length) - 1;
}

/** The number as the game shows it. */
export const numbered = (n: number): string => String(n).padStart(3, "0");

/** The game's that come out in the person's places and would not be in the Pokédex. */
export const forgotten = (view: Pick<DexOrderView, "met">, order: DexOrder): string[] => (order.kind === "only" ? view.met.filter((id) => !order.list.includes(id)) : []);

/** The game's that go after the ones of the list. */
export const after = (view: Pick<DexOrderView, "game">, order: DexOrder): number => (order.kind === "mine_first" ? view.game.filter((id) => !order.list.includes(id)).length : 0);

/** The numbers some people of the game ask for that cannot be reached with this list. */
export const outOfReach = (view: Pick<DexOrderView, "asked">, order: DexOrder): number[] => (order.kind === "only" ? view.asked.filter((n) => n > order.list.length) : []);

/**
 * The order of the adventure for that list: what Forge proposes and, where it is met, whoever the person added. The
 * ones that are met nowhere stay at the end as they were.
 */
export function byAdventure(proposed: DexOrderView["proposed"], kind: Exclude<DexKind, "game">, list: string[]): string[] {
  const wanted = new Set([...proposed[kind], ...list]);
  const met = proposed.only.filter((id) => wanted.has(id));
  return [...new Set([...met, ...proposed[kind], ...list])];
}

/** How the Pokédex is now, in a line. */
export function orderLine(view: DexOrderView, own: number, name: (id: string) => string): string {
  const { kind, list } = view.order;
  if (kind === "game" || list.length === 0) return t(own > 0 ? "dexOrder.line.gameOwn" : "dexOrder.line.game");
  const some = listed([...list.slice(0, 3).map(name), ...(list.length > 3 ? [t("dexOrder.line.more", { n: list.length - 3 })] : [])]);
  return kind === "only" ? t(list.length === 1 ? "dexOrder.line.onlyOne" : "dexOrder.line.only", { n: list.length, list: some }) : t("dexOrder.line.mine", { list: some });
}
