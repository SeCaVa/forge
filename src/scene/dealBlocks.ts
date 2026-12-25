// The blocks of shops, badges, objects and money: what `blocks.ts` puts next to its own.
import type * as Blockly from "blockly/core";
import { t } from "../i18n";
import { goodsOf, goodsText, MONEY_MAX } from "./goods";
import type { Cond, Step } from "./model";

const BADGES = ["1", "2", "3", "4", "5", "6", "7", "8"];

type Block = Record<string, unknown>;

/** The pieces `blocks.ts` makes its own definitions with. */
interface Kit {
  step: (type: string, colour: number, rest: Block) => Block;
  pick: (name: string, kind: string) => Block;
  num: (name: string, value: number, min: number, max: number) => Block;
  /** The two ways of a condition: «entonces» and «si no». */
  ways: Block;
  give: number;
  logic: number;
}

export function dealDefinitions({ step, pick, num, ways, give, logic }: Kit): Block[] {
  const m = (type: string, n = 0) => t(`cosas.blocks.${type}.m${n}`);
  const own = (type: string, colour: number, rest: Block) => ({ ...step(`forge_${type}`, colour, rest), tooltip: t(`cosas.blocks.${type}.tip`) });
  const badge = { type: "field_dropdown", name: "BADGE", options: BADGES.map((n) => [n, n]) };
  const op = { type: "field_dropdown", name: "OP", options: ["give", "take"].map((v) => [t(`cosas.blocks.money.${v}`), v]) };
  const text = pick("TEXT", "text");
  const things = [pick("ITEM", "item"), num("AMOUNT", 1, 1, 99)];
  const money = (n: number) => num("AMOUNT", n, 1, MONEY_MAX);
  return [
    own("shop", give, { message0: m("shop"), args0: [pick("GOODS", "goods")] }),
    own("give_badge", give, { message0: m("give_badge"), args0: [badge], message1: m("give_badge", 1), args1: [text] }),
    own("take_item", give, { message0: m("take_item"), args0: things }),
    own("money", give, { message0: m("money"), args0: [op, money(500)] }),
    own("set_home", give, { message0: m("set_home") }),
    own("if_badge", logic, { message0: m("if_badge"), args0: [badge], ...ways }),
    own("if_badges", logic, { message0: m("if_badges"), args0: [num("COUNT", 1, 1, 8)], ...ways }),
    own("if_item", logic, { message0: m("if_item"), args0: things, ...ways }),
    own("if_money", logic, { message0: m("if_money"), args0: [money(500)], ...ways }),
  ];
}

export const GIVE = ["forge_shop", "forge_give_badge", "forge_take_item", "forge_money", "forge_set_home"].map((type) => ({ type }));
export const LOGIC = ["forge_if_badge", "forge_if_badges", "forge_if_item", "forge_if_money"].map((type) => ({ type }));

type State = { type: string; fields?: Record<string, unknown> };
type Deal = Extract<Step, { type: "shop" | "give_badge" | "take_item" | "money" | "set_home" }>;

export function dealState(s: Deal): State {
  switch (s.type) {
    case "shop":
      return { type: "forge_shop", fields: { GOODS: goodsText(s.goods) } };
    case "give_badge":
      return { type: "forge_give_badge", fields: { BADGE: String(s.badge), TEXT: s.text } };
    case "take_item":
      return { type: "forge_take_item", fields: { ITEM: s.item, AMOUNT: s.amount } };
    case "money":
      return { type: "forge_money", fields: { OP: s.op, AMOUNT: s.amount } };
    case "set_home":
      return { type: "forge_set_home" };
  }
}

/** The block of a condition of this kind, without its two ways. */
export function condState(c: Extract<Cond, { type: "badge" | "badges" | "has_item" | "money" }>): State {
  switch (c.type) {
    case "badge":
      return { type: "forge_if_badge", fields: { BADGE: String(c.badge) } };
    case "badges":
      return { type: "forge_if_badges", fields: { COUNT: c.count } };
    case "has_item":
      return { type: "forge_if_item", fields: { ITEM: c.item, AMOUNT: c.amount } };
    case "money":
      return { type: "forge_if_money", fields: { AMOUNT: c.amount } };
  }
}

const str = (b: Blockly.Block, f: string) => String(b.getFieldValue(f) ?? "");
const int = (b: Blockly.Block, f: string) => Number(b.getFieldValue(f) ?? 0);

export function readDeal(b: Blockly.Block): Deal | null {
  switch (b.type) {
    case "forge_shop":
      return { type: "shop", goods: goodsOf(str(b, "GOODS")) };
    case "forge_give_badge":
      return { type: "give_badge", badge: int(b, "BADGE"), text: str(b, "TEXT") };
    case "forge_take_item":
      return { type: "take_item", item: str(b, "ITEM"), amount: int(b, "AMOUNT") };
    case "forge_money":
      return { type: "money", op: str(b, "OP") === "take" ? "take" : "give", amount: int(b, "AMOUNT") };
    case "forge_set_home":
      return { type: "set_home" };
  }
  return null;
}

export function readCond(b: Blockly.Block): Cond | null {
  switch (b.type) {
    case "forge_if_badge":
      return { type: "badge", badge: int(b, "BADGE") };
    case "forge_if_badges":
      return { type: "badges", count: int(b, "COUNT") };
    case "forge_if_item":
      return { type: "has_item", item: str(b, "ITEM"), amount: int(b, "AMOUNT") };
    case "forge_if_money":
      return { type: "money", amount: int(b, "AMOUNT") };
  }
  return null;
}
