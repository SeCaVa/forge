// Questions that the wizards of moves, items, rules and the game's Pokémon share.
import { useMemo, useState, type ReactNode } from "react";
import type { DexText } from "../lib/api";
import { enterPicks, finder } from "../lib/search";
import type { Told } from "./useChecked";
import { t } from "../i18n";
import { quoted } from "../lib/format";

export interface Listed {
  id: string;
  name: string;
  hint?: string;
  /** Its name in English, to look for it. */
  english?: string;
  image?: string;
}

const LIMIT = 200;

/** One of a list, with a box to look for it, and at its side what it is like. */
export function ListAsk({ id, items, value, onPick, children }: { id: string; items: Listed[]; value: string; onPick: (id: string) => void; children?: ReactNode }) {
  const [query, setQuery] = useState("");
  const found = useMemo(() => {
    const is = finder(query);
    return items.filter((i) => is(i.name, i.hint, i.english, i.id));
  }, [items, query]);
  return (
    <div className="mon-base">
      <div>
        <input id={id} data-browse autoFocus value={query} placeholder={t("datos.search")} onChange={(e) => setQuery(e.target.value)} onKeyDown={enterPicks(query, found[0]?.id, value, onPick)} />
        <div className="pick-list">
          {found.slice(0, LIMIT).map((i) => (
            <button key={i.id} className={i.id === value ? "active" : ""} data-id={i.id} onClick={() => onPick(i.id)}>
              {i.image !== undefined && <span className="datos-icon">{i.image && <img className="pixel" src={i.image} alt="" />}</span>}
              <span>{i.name}</span>
              {i.hint && <small className="muted">{i.hint}</small>}
            </button>
          ))}
          {found.length === 0 && <p className="muted small">{t("datos.nothing")}</p>}
        </div>
        {found.length > LIMIT && <p className="muted small">{t("datos.more", { n: found.length })}</p>}
      </div>
      <div className="mon-card">{value ? children : <span className="muted small">{t("datos.pickOne")}</span>}</div>
    </div>
  );
}

export interface Answer<T extends string> {
  id: T;
  name: string;
  help?: string;
}

/** One answer out of a few. */
export function OneAsk<T extends string>({ list, value, onPick }: { list: Answer<T>[]; value: T; onPick: (id: T) => void }) {
  return (
    <div className="choices">
      {list.map((c) => (
        <button key={c.id} className={c.id === value ? "choice active" : "choice"} data-answer={c.id} aria-pressed={c.id === value} onClick={() => onPick(c.id)}>
          <strong>{c.name}</strong>
          {c.help && <small className="muted">{c.help}</small>}
        </button>
      ))}
    </div>
  );
}

/** As many as one wants out of a few. */
export function TickAsk<T extends string>({ list, value, onChange }: { list: Answer<T>[]; value: ReadonlySet<T>; onChange: (all: Set<T>) => void }) {
  return (
    <div className="choices">
      {list.map((c) => (
        <button
          key={c.id}
          className={value.has(c.id) ? "choice active" : "choice"}
          data-tick={c.id}
          aria-pressed={value.has(c.id)}
          onClick={() => onChange(new Set(value.has(c.id) ? [...value].filter((x) => x !== c.id) : [...value, c.id]))}
        >
          <strong>
            {value.has(c.id) ? "✓ " : ""}
            {c.name}
          </strong>
          {c.help && <small className="muted">{c.help}</small>}
        </button>
      ))}
    </div>
  );
}

interface NumberProps {
  id: string;
  label: string;
  value: string;
  onChange: (typed: string) => void;
  least: number;
  most: number;
  step?: number;
  /** What it is in the game, to go back to it. */
  was?: number;
  /** What is after the number (`%`). */
  unit?: string;
  /** Without the bar: there are too many of them for one. */
  bare?: boolean;
}

/** A number: a bar to drag, the box to type it, and the one the game has. */
export function NumberAsk({ id, label, value, onChange, least, most, step, was, unit, bare }: NumberProps) {
  const ok = /^-?\d+$/.test(value.trim()) && Number(value) >= least && Number(value) <= most;
  return (
    <>
      <div className="datos-number">
        {!bare && <input type="range" aria-label={label} min={step ?? least} max={most} step={step} value={ok ? Number(value) : least} onChange={(e) => onChange(e.target.value)} />}
        <input id={id} className="amount" aria-label={label} inputMode="numeric" value={value} onChange={(e) => onChange(e.target.value)} />
        {unit && <span>{unit}</span>}
        {was !== undefined && String(was) !== value.trim() && (
          <button className="small" onClick={() => onChange(String(was))}>
            {t("datos.asGame", { n: `${was}${unit ? ` ${unit}` : ""}` })}
          </button>
        )}
      </div>
      {!ok && <p className="warn-text small">{t("datos.between", { least, most })}</p>}
    </>
  );
}

/** What is wrong with a text, or how to write it. */
export function textTold(shown: DexText | null, settled: boolean, text: string): Told {
  if (text.trim() === "") return "wrong";
  if (!settled) return "checking";
  return shown && (shown.bad_char || shown.lines.length > shown.most) ? "wrong" : "fine";
}

/** A text of the game, with the lines it will take in it. */
export function TextAsk({ id, value, onChange, shown, was, help }: { id: string; value: string; onChange: (typed: string) => void; shown: DexText | null; was?: string; help: string }) {
  return (
    <>
      <textarea id={id} rows={3} value={value} onChange={(e) => onChange(e.target.value)} />
      {shown && shown.lines.length > 0 && (
        <div className="dex-page datos-text" aria-label={t("datos.preview")}>
          {shown.lines.map((l, i) => (
            <span key={i} className={i >= shown.most ? "over" : ""}>
              {l}
            </span>
          ))}
        </div>
      )}
      {shown?.bad_char ? (
        <p className="warn-text small">{t("datos.oddLetter", { letter: shown.bad_char })}</p>
      ) : shown && shown.lines.length > shown.most ? (
        <p className="warn-text small">{t("datos.textLong", { most: shown.most })}</p>
      ) : (
        <p className="muted small">{help}</p>
      )}
      {was !== undefined && was !== value && (
        <div className="row">
          <button className="small" onClick={() => onChange(was)}>
            {t("datos.textAsGame")}
          </button>
        </div>
      )}
    </>
  );
}

/** A name of the game. */
export function NameAsk({ id, value, onChange, most, odd, was, help }: { id: string; value: string; onChange: (typed: string) => void; most: number; odd: string | null; was?: string; help?: string }) {
  return (
    <>
      <input id={id} autoFocus value={value} maxLength={most} onChange={(e) => onChange(e.target.value)} />
      {odd ? <p className="warn-text small">{t("datos.oddLetter", { letter: odd })}</p> : <p className="muted small">{help ?? t("datos.nameHelp", { max: most })}</p>}
      {was !== undefined && was !== value && (
        <div className="row">
          <button className="small" onClick={() => onChange(was)}>
            {t("datos.asGame", { n: quoted(was) })}
          </button>
        </div>
      )}
    </>
  );
}

/** What has been chosen, thing by thing. */
export function Summary({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <dl className="summary">
      {rows.map(([k, v]) => (
        <div key={k} className="datos-row">
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

const MARKS = /["\\{}$]/;

/** The letter of a name the game cannot write, if any. */
export const oddIn = (name: string, found: string | null | undefined): string | null => (name.trim() === "" ? null : (MARKS.exec(name)?.[0] ?? found ?? null));
