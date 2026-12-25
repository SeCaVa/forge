// The moves and the items: what the person says of one of the game's or of a new one, as their wizards ask for it.
import type { GameItem, GameMove, ItemSaid, ItemsView, MoveSaid, MovesView } from "./api";
import { t } from "../i18n";

export const MOVE_PARTS = ["name", "type", "category", "power", "accuracy", "pp", "text"] as const;
export type MovePart = (typeof MOVE_PARTS)[number];
export const ITEM_PARTS = ["name", "amount", "price", "text"] as const;
export type ItemPart = (typeof ITEM_PARTS)[number];

export const MAX_POWER = 250;
export const MAX_PP = 40;

/** What can be another in a move like that one: one that does no harm has no power, nor a way of doing it. */
export const partsOfMove = (m: Pick<GameMove, "powered" | "category">): MovePart[] => MOVE_PARTS.filter((p) => (p === "power" ? m.powered : p !== "category" || m.category !== "status"));

/** What can be another in an item like that one. */
export const partsOfItem = (i: Pick<GameItem, "named" | "priced" | "amount">): ItemPart[] => ITEM_PARTS.filter((p) => (p === "name" ? i.named : p === "price" ? i.priced : p !== "amount" || !!i.amount));

/**
 * How a new item like that one is told about: the end of a key. A stone (`Stone`), and what a Pokémon carries to turn
 * into another (`Carried`), only do that with the ones the person says.
 */
export const likeness = (i: Pick<GameItem, "kind" | "evolves">): "" | "Stone" | "Carried" => (!i.evolves ? "" : i.kind === "stone" ? "Stone" : "Carried");

/** What has been said of one, among what can be. */
export const saidOf = <P extends string>(said: Partial<Record<P, unknown>> | undefined, parts: readonly P[]): Set<P> => new Set(parts.filter((p) => said?.[p] !== undefined));

/** With another name, the one that was there is what helps to know which it is. */
const calledNow = (of: { name: string; english?: string; game?: string }, name: string | undefined) => (name ? { name, english: of.name, game: undefined } : { name: of.name, english: of.english, game: of.game });

/** A move as it is with what is said of it. */
export const moveNow = (m: GameMove, said: MoveSaid | undefined): GameMove => ({ ...m, ...said, ...calledNow(m, said?.name) });

/** An item as it is with what is said of it. */
export const itemNow = (i: GameItem, said: ItemSaid | undefined): GameItem => ({
  ...i,
  plural: said?.plural ?? i.plural,
  text: said?.text ?? i.text,
  price: said?.price ?? i.price,
  ...(i.amount ? { amount: { ...i.amount, n: said?.amount ?? i.amount.n } } : {}),
  ...calledNow(i, said?.name),
});

export const moveId = (id: string): string => `MOVE_FORGE_${id}`;
export const itemId = (id: string): string => `ITEM_FORGE_${id}`;

/** `a, b y c`. */
export const listed = (words: string[]): string => (words.length < 2 ? (words[0] ?? "") : t("journey.coverAnd", { list: words.slice(0, -1).join(", "), last: words[words.length - 1] }));

/** How a move does its harm and how much, in a few words. */
export function moveHint(m: Pick<GameMove, "type" | "category" | "power" | "powered">, types: { id: string; name: string }[]): string {
  const type = types.find((x) => x.id === m.type)?.name ?? "";
  if (m.category === "status") return t("datos.moves.hintStatus", { type });
  return t(m.powered ? "datos.moves.hint" : "datos.moves.hintOwn", { type, kind: t(`datos.moves.category.${m.category}Short`), power: m.power });
}

/** What the project has now in «Movimientos y objetos», in a line. */
export function thingsLine(moves: MovesView, items: ItemsView): string {
  const count = (key: string, n: number) => n > 0 && t(`datos.things.${key}${n === 1 ? "One" : ""}`, { n });
  const parts = [
    count("newMoves", moves.own.length),
    count("newItems", items.own.length),
    count("changedMoves", Object.keys(moves.changed).length),
    count("changedItems", Object.keys(items.changed).length),
  ].filter((p): p is string => !!p);
  if (!moves.available && !items.available) return t("datos.things.missing");
  return parts.length === 0 ? t("journey.original") : t("datos.things.line", { list: listed(parts) });
}

/** A whole number between two others, typed by hand. `null` if it is not. */
export function wholeOf(typed: string, least: number, most: number): number | null {
  if (!/^\d{1,6}$/.test(typed.trim())) return null;
  const n = Number(typed);
  return n >= least && n <= most ? n : null;
}
