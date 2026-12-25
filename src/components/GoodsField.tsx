import { useState } from "react";
import { api, type GameData } from "../lib/api";
import { itemName, priceText } from "../lib/things";
import { GOODS_MAX } from "../scene/goods";
import type { Good } from "../scene/model";
import { t } from "../i18n";
import Picker, { type PickItem } from "./Picker";
import { useRead } from "./useRead";

/** What the shops of these games usually sell, each from the badge it turns up with: a start that is easy to change. */
const USUAL: [number, string[]][] = [
  [0, ["ITEM_POKE_BALL", "ITEM_POTION", "ITEM_ANTIDOTE", "ITEM_PARALYZE_HEAL", "ITEM_REPEL"]],
  [1, ["ITEM_GREAT_BALL", "ITEM_SUPER_POTION"]],
  [3, ["ITEM_HYPER_POTION", "ITEM_SUPER_REPEL", "ITEM_REVIVE"]],
  [5, ["ITEM_ULTRA_BALL", "ITEM_FULL_HEAL", "ITEM_MAX_REPEL"]],
  [7, ["ITEM_MAX_POTION"]],
];

/** The usual shop with the objects this game has. `grows`: with what turns up later too. */
export function usualGoods(data: GameData, grows: boolean): Good[] {
  const has = new Set(data.items.map((c) => c.id));
  return USUAL.filter(([from]) => grows || from === 0).flatMap(([from, items]) => items.filter((id) => has.has(id)).map((item) => (from ? { item, from } : { item })));
}

export const goodsOk = (goods: Good[]) => goods.length > 0 && goods.length <= GOODS_MAX && goods.some((g) => !g.from) && new Set(goods.map((g) => g.item)).size === goods.length;

interface Props {
  root: string;
  data: GameData;
  goods: Good[];
  onChange: (goods: Good[]) => void;
  onError: (e: unknown) => void;
}

/** What a shop sells: each thing with its picture, what it costs and since when it is there. */
export default function GoodsField({ root, data, goods, onChange, onError }: Props) {
  const pictures = useRead(() => api.drawingItems(root), onError);
  const prices = useRead(() => api.prices(root), onError);
  /** The place of the list that is being chosen: past the end, one more. */
  const [picking, setPicking] = useState<number | null>(null);

  const cost = (id: string) => {
    const n = prices?.[id];
    return n === undefined ? "" : n === 0 ? t("cosas.goods.free") : priceText(n);
  };
  const move = (i: number) => {
    const list = [...goods];
    [list[i - 1], list[i]] = [list[i], list[i - 1]];
    onChange(list);
  };
  const items = (): PickItem[] => {
    const there = new Set(goods.map((g) => g.item));
    const free = data.items.filter((c) => c.id === goods[picking ?? -1]?.item || !there.has(c.id));
    // What the shops of the games do not sell has no price: it comes last.
    const priced = (id: string) => (prices?.[id] ?? 0) > 0;
    return [...free.filter((c) => priced(c.id)), ...free.filter((c) => !priced(c.id))].map((c) => ({ id: c.id, name: c.name, hint: [cost(c.id), c.english].filter(Boolean).join(" · "), image: pictures?.[c.id] }));
  };

  return (
    <>
      {goods.length === 0 ? (
        <div className="goods-start">
          <button id="goods-basic" onClick={() => onChange(usualGoods(data, false))}>
            {t("cosas.goods.basic")}
          </button>
          <button id="goods-grows" onClick={() => onChange(usualGoods(data, true))}>
            {t("cosas.goods.grows")}
          </button>
        </div>
      ) : (
        <ol className="goods">
          {goods.map((g, i) => (
            <li key={g.item} data-good={g.item}>
              <span className="goods-pic">{pictures?.[g.item] && <img className="pixel" src={pictures[g.item]} alt="" />}</span>
              <button className="goods-name" onClick={() => setPicking(i)}>
                {itemName(data, g.item)}
              </button>
              <span className="muted goods-price">{cost(g.item)}</span>
              <select aria-label={t("cosas.goods.from")} title={t("cosas.goods.from")} value={g.from ?? 0} onChange={(e) => onChange(goods.map((x, j) => (j === i ? (Number(e.target.value) ? { ...x, from: Number(e.target.value) } : { item: x.item }) : x)))}>
                {[0, 1, 2, 3, 4, 5, 6, 7, 8].map((n) => (
                  <option key={n} value={n}>
                    {t(n === 0 ? "cosas.goods.always" : n === 1 ? "cosas.goods.fromOne" : "cosas.goods.fromMany", { n })}
                  </option>
                ))}
              </select>
              <button className="small ghost" disabled={i === 0} onClick={() => move(i)} title={t("cosas.goods.up")} aria-label={t("cosas.goods.up")}>
                ↑
              </button>
              <button className="small ghost" onClick={() => onChange(goods.filter((_, j) => j !== i))}>
                {t("cosas.remove")}
              </button>
            </li>
          ))}
        </ol>
      )}
      {goods.length < GOODS_MAX && (
        <div>
          <button className={goods.length === 0 ? "primary" : "small"} id="goods-add" onClick={() => setPicking(goods.length)}>
            + {t("cosas.goods.add")}
          </button>
        </div>
      )}
      {goods.length > 0 && goods.every((g) => g.from) && <div className="banner error">{t("cosas.goods.nothingFirst")}</div>}
      {goods.some((g) => prices?.[g.item] === 0) && <div className="banner warn">{t("cosas.goods.freeWarn")}</div>}
      <p className="muted small">{t("cosas.goods.priceNote")}</p>
      {picking !== null && (
        <Picker
          title={t("cosas.goods.pick")}
          items={items()}
          value={goods[picking]?.item ?? ""}
          onPick={(item) => {
            onChange(picking < goods.length ? goods.map((g, i) => (i === picking ? { ...g, item } : g)) : [...goods, { item }]);
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
