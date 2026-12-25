// What a shop sells, as the text a block's field can hold: `ITEM_POTION ITEM_SUPER_POTION@2` is a potion always and
// a super potion from the second badge on.
import type { Good } from "./model";

/** The most money the game lets the player have. */
export const MONEY_MAX = 999_999;
/** What one shop can sell: what the check of the scenes takes. */
export const GOODS_MAX = 40;

export function goodsText(goods: Good[]): string {
  return goods.map((g) => (g.from ? `${g.item}@${g.from}` : g.item)).join(" ");
}

export function goodsOf(text: string): Good[] {
  return text
    .split(" ")
    .filter(Boolean)
    .map((one) => {
      const [item, from] = one.split("@");
      return from ? { item, from: Number(from) } : { item };
    });
}

/** The same without the step a good is sold from when it is always sold: as the file keeps it. */
export function tidyGoods(goods: Good[]): Good[] {
  return goodsOf(goodsText(goods));
}
