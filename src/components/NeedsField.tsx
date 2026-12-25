import { useState } from "react";
import { api, type GameData } from "../lib/api";
import { itemName } from "../lib/things";
import { MONEY_MAX } from "../scene/goods";
import type { Cond } from "../scene/model";
import { t } from "../i18n";
import BadgePick from "./BadgePick";
import Picker from "./Picker";
import { useRead } from "./useRead";
import { number } from "../lib/format";

/** What can be asked for before letting somebody through. `other`: something only a file written by hand asks for. */
const ASKS = ["badge", "badges", "has_item", "money", "flag"] as const;
export type Ask = (typeof ASKS)[number] | "other";

const ICON: Record<Ask, string> = { badge: "🏅", badges: "🎖", has_item: "🎒", money: "💰", flag: "📖", other: "·" };

/** The answers as they are being given: each kind keeps its own while another one is looked at. */
export interface Needs {
  ask: Ask;
  badge: number;
  count: number;
  item: string;
  amount: string;
  money: string;
  mark: string;
  /** What it asked for to begin with. */
  had: Cond | null;
}

export function needsOf(had: Cond | null): Needs {
  const known = had?.type === "flag" ? had.set : had !== null && (ASKS as readonly string[]).includes(had.type);
  return {
    ask: had === null ? "badge" : known ? (had.type as Ask) : "other",
    badge: had?.type === "badge" ? had.badge : 1,
    count: had?.type === "badges" ? had.count : 1,
    item: had?.type === "has_item" ? had.item : "",
    amount: String(had?.type === "has_item" ? had.amount : 1),
    money: String(had?.type === "money" ? had.amount : 500),
    mark: had?.type === "flag" ? had.flag : "",
    had,
  };
}

const whole = (text: string, most: number) => (/^\d+$/.test(text.trim()) && Number(text) >= 1 && Number(text) <= most ? Number(text) : null);

/** What is asked for, or nothing while the answer is not whole. */
export function condOf(n: Needs): Cond | null {
  switch (n.ask) {
    case "badge":
      return { type: "badge", badge: n.badge };
    case "badges":
      return { type: "badges", count: n.count };
    case "has_item": {
      const amount = whole(n.amount, 99);
      return n.item && amount ? { type: "has_item", item: n.item, amount } : null;
    }
    case "money": {
      const amount = whole(n.money, MONEY_MAX);
      return amount ? { type: "money", amount } : null;
    }
    case "flag":
      return n.mark ? { type: "flag", flag: n.mark, set: true } : null;
    case "other":
      return n.had;
  }
}

/** Whether what is asked for can be kept by whoever asks for it. */
export const canTake = (n: Needs) => n.ask === "has_item" || n.ask === "money";

interface Props {
  root: string;
  data: GameData;
  needs: Needs;
  onChange: (needs: Needs) => void;
  /** The marks the author's scenes put. */
  marks: string[];
  onError: (e: unknown) => void;
}

/** What has to be so to be let through. */
export default function NeedsField({ root, data, needs, onChange, marks, onError }: Props) {
  const badges = useRead(() => api.badges(root), onError);
  const [picking, setPicking] = useState(false);
  const set = (part: Partial<Needs>) => onChange({ ...needs, ...part });
  const asks: Ask[] = [...ASKS.filter((a) => a !== "flag" || marks.length > 0 || needs.ask === "flag"), ...(needsOf(needs.had).ask === "other" ? (["other"] as const) : [])];
  const known = needs.mark && !marks.includes(needs.mark) ? [needs.mark, ...marks] : marks;

  return (
    <>
      <div className="choices needs">
        {asks.map((a) => (
          <button key={a} className={needs.ask === a ? "choice active" : "choice"} data-ask={a} onClick={() => set({ ask: a })}>
            <strong>
              {ICON[a]} {t(`cosas.needs.${a}`)}
            </strong>
            <small className="muted">{t(`cosas.needs.${a}Help`)}</small>
          </button>
        ))}
      </div>
      {needs.ask === "badge" && <BadgePick badges={badges} value={needs.badge} onPick={(badge) => set({ badge })} />}
      {needs.ask === "badges" && (
        <div className="row">
          <span className="label">{t("cosas.needs.count")}</span>
          <div className="seg">
            {[1, 2, 3, 4, 5, 6, 7, 8].map((n) => (
              <button key={n} className={needs.count === n ? "active" : ""} data-count={n} onClick={() => set({ count: n })}>
                {n}
              </button>
            ))}
          </div>
        </div>
      )}
      {needs.ask === "has_item" && (
        <div className="row">
          <button id="needs-item" className={needs.item ? "" : "primary"} onClick={() => setPicking(true)}>
            {needs.item ? itemName(data, needs.item) : t("personWizard.pickItem")}
          </button>
          <label>
            {t("personWizard.amount")} <input className="amount" inputMode="numeric" value={needs.amount} onChange={(e) => set({ amount: e.target.value })} />
          </label>
          {whole(needs.amount, 99) === null && <span className="error-text small">{t("personWizard.amountLimit")}</span>}
        </div>
      )}
      {needs.ask === "money" && (
        <div className="row">
          <label>
            {t("cosas.needs.howMuch")} <input id="needs-money" className="amount money" inputMode="numeric" value={needs.money} onChange={(e) => set({ money: e.target.value })} />
          </label>
          {whole(needs.money, MONEY_MAX) === null && <span className="error-text small">{t("cosas.moneyLimit", { max: number(MONEY_MAX) })}</span>}
        </div>
      )}
      {needs.ask === "flag" && (
        <div className="row">
          <span className="label">{t("cosas.needs.which")}</span>
          <div className="seg">
            {known.map((m) => (
              <button key={m} className={needs.mark === m ? "active" : ""} data-mark={m} onClick={() => set({ mark: m })}>
                {m}
              </button>
            ))}
          </div>
        </div>
      )}
      {picking && (
        <Picker
          title={t("personWizard.pickItem")}
          items={data.items.map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value={needs.item}
          onPick={(item) => {
            set({ item });
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}
