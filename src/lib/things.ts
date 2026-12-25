// What signs, objects, shops and badges are called on screen, and how many of them a place has.
import { namesIn } from "../scene/names";
import type { Auto, Cond, Good, Holds, Npc, Prize, Thing } from "../scene/model";
import { t } from "../i18n";
import type { Badge, GameData, Room } from "./api";
import { inOrder, number } from "./format";

export type ThingKind = Holds["kind"] | "look";

export const THING_ICON: Record<ThingKind, string> = { sign: "🪧", item: "🎒", pc: "🖥", look: "🔎" };
/** How an object is seen on the ground when nothing else is chosen: what the core gives it too. */
export const BALL = "OBJ_EVENT_GFX_ITEM_BALL";

export const thingKind = (it: Pick<Thing, "does">): ThingKind => it.does?.kind ?? "look";

/** Whether it stands on the map like a person, and can be walked into. */
export const stands = (it: Pick<Thing, "does">) => it.does?.kind === "item" && !it.does.hidden;

/** An object by the name it has in the game: never by its inner one, not even when it is not there any more. */
export const itemName = (data: GameData | null, id: string) => (data ? (data.items.find((c) => c.id === id)?.name ?? t("cosas.goneItem")) : "…");

/** A text in one line, cut where a list has no more room for it. */
export function short(text: string, most = 48): string {
  const line = text.replace(/\s+/g, " ").trim();
  return line.length > most ? `${line.slice(0, most - 1)}…` : line;
}

const several = (one: string, many: string, n: number) => t(n === 1 ? one : many, { n });

/** What it is called: it has no name of its own. */
export function thingName(it: Pick<Thing, "does">): string {
  if (it.does?.kind === "item") return t(it.does.hidden ? "cosas.name.hidden" : "cosas.name.item");
  return t(`cosas.name.${thingKind(it)}`);
}

/** What it is called and where it is, to tell it from others like it. */
export const thingAt = (it: Thing) => t("cosas.nameAt", { name: thingName(it), x: it.x, y: it.y });

const manyOf = (name: string, n: number) => (n === 1 ? name : `${n} × ${name}`);

export function thingLine(it: Thing, data: GameData | null): string {
  const d = it.does;
  if (!d) return t((it.scene ?? []).length > 0 ? "cosas.line.blocks" : "cosas.line.nothing");
  if (d.kind === "sign") return t("cosas.line.sign", { text: short(d.text) });
  if (d.kind === "item") return manyOf(itemName(data, d.item), d.amount);
  return t("cosas.line.pc");
}

/** «Poción, Antídoto y 3 cosas más». */
export function goodsLine(goods: Good[], data: GameData | null): string {
  const names = goods.map((g) => itemName(data, g.item));
  if (names.length === 0) return t("cosas.goods.none");
  return listed(names, 3);
}

/** A list in words; past `most`, only how many more there are. */
export function listed(names: string[], most = Infinity): string {
  const shown = names.length > most + 1 ? [...names.slice(0, most), t("cosas.andMore", { n: names.length - most })] : names;
  return shown.length > 1 ? `${shown.slice(0, -1).join(", ")} ${t("cosas.and")} ${shown[shown.length - 1]}` : (shown[0] ?? "");
}

export const priceText = (n: number) => t("cosas.price", { n: number(n) });

/** What is asked for, as in «hasta que … ». */
export function needsText(needs: Cond, data: GameData | null): string {
  switch (needs.type) {
    case "badge":
      return t("cosas.needs.line.badge", { n: needs.badge });
    case "badges":
      return several("cosas.needs.line.badgesOne", "cosas.needs.line.badges", needs.count);
    case "has_item":
      return t("cosas.needs.line.item", { what: manyOf(itemName(data, needs.item), needs.amount) });
    case "money":
      return t("cosas.needs.line.money", { what: priceText(needs.amount) });
    case "flag":
      return t(needs.set ? "cosas.needs.line.mark" : "cosas.needs.line.noMark", { name: needs.flag });
    default:
      return t("cosas.needs.line.other");
  }
}

/** What a trainer hands over on losing. */
export function prizeText(prize: Prize, data: GameData | null): string {
  const parts = [...(prize.badge ? [t("cosas.prize.line.badge", { n: prize.badge })] : []), ...(prize.item ? [manyOf(itemName(data, prize.item), prize.amount ?? 1)] : [])];
  return listed(parts);
}

const moveName = (id: string) => t(`cosas.move.${id}`);

/** What a badge lets the player do in the game, a sentence each. */
export function badgeBrings(badge: Badge): string[] {
  const moves = badge.moves.map(moveName);
  return [
    ...(moves.length > 0 ? [t(moves.length === 1 ? "cosas.badge.move" : "cosas.badge.moves", { moves: listed(moves) })] : []),
    t(badge.number === 8 ? "cosas.badge.obeyAll" : "cosas.badge.obey", { level: badge.number * 10 + 10 }),
  ];
}

export interface Counts {
  signs: number;
  items: number;
  hidden: number;
  shops: number;
  pcs: number;
  looks: number;
}

export function counted(things: Thing[], people: Npc[]): Counts {
  const of = (kind: ThingKind) => things.filter((it) => thingKind(it) === kind);
  const hidden = of("item").filter((it) => !stands(it)).length;
  return {
    signs: of("sign").length,
    items: of("item").length - hidden,
    hidden,
    shops: people.filter((n) => n.does?.kind === "shop").length,
    pcs: of("pc").length,
    looks: of("look").length,
  };
}

/** «2 carteles, 1 objeto y 1 tienda». Empty where there is nothing of the kind. */
export function countsText(c: Counts): string {
  return listed((Object.keys(c) as (keyof Counts)[]).filter((k) => c[k] > 0).map((k) => several(`cosas.count.${k}One`, `cosas.count.${k}`, c[k])));
}

/** Everything the person has put somewhere, counted: who stands there, the things and what happens by itself. */
export function madeText(is: { npcs: Npc[]; autos: Auto[]; things: Thing[] }): string {
  const counts = counted(is.things, is.npcs);
  const people = is.npcs.length - counts.shops;
  const one = (n: number, single: string, many: string) => (n > 0 ? [several(single, many, n)] : []);
  const things = (Object.keys(counts) as (keyof Counts)[]).flatMap((k) => one(counts[k], `cosas.count.${k}One`, `cosas.count.${k}`));
  return listed([...one(people, "story.peopleOne", "story.peopleCount"), ...things, ...one(is.autos.length, "story.autosOne", "story.autosCount")]);
}

/** From how many marks left on it is worth saying it. */
const FEW = 30;

/** What to say when the game can hardly remember more things, or none. Empty while there is room. */
export function roomText(room: Room | undefined): string {
  if (!room) return "";
  if (room.marks === 0) return t("cosas.room.none");
  if (room.marks <= FEW) return several("cosas.room.fewOne", "cosas.room.few", room.marks);
  return room.hidden === 0 ? t("cosas.room.noHidden") : "";
}

/** The marks the author's scenes put, to ask for one of them. */
export function marksOf(all: { npcs: Npc[]; autos: Auto[]; things: Thing[] }): string[] {
  const out = new Set<string>();
  for (const it of [...all.npcs, ...all.autos, ...all.things]) namesIn(it.scene ?? [], "flag", out);
  return [...out].sort(inOrder);
}
