import { useState } from "react";
import { api, isForgeError, type GameMove, type MoveSaid, type MovesView, type OwnMove } from "../lib/api";
import { MAX_POWER, MAX_PP, moveHint, moveNow, partsOfMove, saidOf, wholeOf, type MovePart } from "../lib/said";
import { ListAsk, NameAsk, NumberAsk, oddIn, OneAsk, Summary, TextAsk, textTold, TickAsk } from "../components/Asks";
import { useChecked, useTextCheck } from "../components/useChecked";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";
import { percent } from "../lib/format";
import { inGame } from "../lib/tongue";

/** A move of the game that is changed (`id`: which one), or one of the person's own (`own`: the one there is). */
export type MoveJob = { kind: "game"; id?: string } | { kind: "own"; own?: OwnMove };

interface Props {
  root: string;
  view: MovesView;
  job: MoveJob;
  onClose: () => void;
  onSaved: () => void;
}

type Step = "which" | "like" | "parts" | MovePart | "summary";

/** The answers, as they are typed. */
interface Row {
  name: string;
  type: string;
  category: string;
  power: string;
  accuracy: string;
  pp: string;
  text: string;
}
const rowOf = (m: GameMove): Row => ({ name: inGame(m), type: m.type, category: m.category, power: String(m.power), accuracy: String(m.accuracy), pp: String(m.pp), text: m.text });

/** «Cambiar un movimiento» and «Movimiento nuevo»: which one, what of it is another, and each of those things. */
export default function MoveWizard({ root, view, job, onClose, onSaved }: Props) {
  const mine = job.kind === "own";
  const had = mine ? job.own : undefined;
  const start = mine ? (had?.base ?? "") : (job.id ?? "");
  const saidAt = (id: string): MoveSaid | undefined => (mine ? had : view.changed[id]);
  const find = (id: string) => view.moves.find((m) => m.id === id);
  const first = find(start);

  const [at, setAt] = useState(0);
  const [id, setId] = useState(first ? start : "");
  const [parts, setParts] = useState<Set<MovePart>>(() => saidOf(saidAt(start), first ? partsOfMove(first) : []));
  const [row, setRow] = useState<Row | null>(() => (first ? rowOf(moveNow(first, saidAt(start))) : null));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);

  const base = find(id);
  const offered = base ? partsOfMove(base).filter((p) => !mine || p !== "name") : [];
  const asked = offered.filter((p) => parts.has(p));
  const steps: Step[] = mine ? [...(had && first ? [] : ["like" as const]), "name", "parts", ...asked, "summary"] : [...(job.id && first ? [] : ["which" as const]), "parts", ...asked, "summary"];
  const step = steps[Math.min(at, steps.length - 1)];
  const goTo = (s: Step) => setAt(Math.max(0, steps.indexOf(s)));
  const set = (more: Partial<Row>) => setRow((r) => r && { ...r, ...more });

  /** Another one: what is asked starts out as it is now. A new one keeps the name it has been given. */
  const pick = (now: string) => {
    const m = find(now);
    if (!m) return;
    setId(now);
    setParts(mine ? new Set() : saidOf(view.changed[now], partsOfMove(m)));
    setRow({ ...rowOf(moveNow(m, mine ? undefined : view.changed[now])), ...(mine ? { name: row?.name ?? "" } : {}) });
  };

  const name = row?.name ?? "";
  const nameCheck = useTextCheck(root, name);
  const odd = oddIn(name, nameCheck.found?.bad_char);
  const text = row?.text ?? "";
  const lines = useChecked(text, () => api.moveText(root, text));
  const told = textTold(lines.found, lines.settled, text);

  const said = (): MoveSaid => {
    if (!row) return {};
    const has = (p: MovePart) => asked.includes(p);
    return {
      ...(mine || has("name") ? { name: row.name.trim() } : {}),
      ...(has("type") ? { type: row.type } : {}),
      ...(has("category") ? { category: row.category as MoveSaid["category"] } : {}),
      ...(has("power") ? { power: Number(row.power) } : {}),
      ...(has("accuracy") ? { accuracy: Number(row.accuracy) } : {}),
      ...(has("pp") ? { pp: Number(row.pp) } : {}),
      ...(has("text") ? { text: row.text.trim().replace(/\s+/g, " ") } : {}),
    };
  };

  const ready = ((): boolean => {
    if (step === "which" || step === "like") return !!base;
    if (step === "name") return name.trim() !== "" && !odd;
    if (step === "power") return wholeOf(row?.power ?? "", 2, MAX_POWER) !== null;
    if (step === "accuracy") return wholeOf(row?.accuracy ?? "", 0, 100) !== null;
    if (step === "pp") return wholeOf(row?.pp ?? "", 1, MAX_PP) !== null;
    if (step === "text") return told !== "wrong";
    return true;
  })();
  const original = !mine && asked.length === 0;
  const shown = mine ? name.trim() || t("datos.moves.new") : base ? moveNow(base, view.changed[id]).name : "";

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    if (!base) return;
    setBusy(true);
    try {
      const all = said();
      if (mine) await api.saveMove(root, { ...all, id: had?.id ?? "", slot: had?.slot ?? 0, base: id });
      else await api.changeMove(root, id, all);
      onSaved();
      setDone(all.name ?? base.name);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = mine ? (had ? t("datos.moves.titleOwn", { name: had.name ?? "" }) : t("datos.moves.titleNew")) : t("datos.moves.title");
  if (done !== null) {
    return (
      <Wizard
        guide="move"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("datos.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(mine ? (had ? "datos.moves.doneOwn" : "datos.moves.doneNew") : original ? "datos.moves.doneOriginal" : "datos.moves.done", { name: done })}</div>
        <p>{t(mine ? "datos.moves.whereNow" : "datos.moves.everywhere")}</p>
      </Wizard>
    );
  }

  const type = (which: string) => view.types.find((x) => x.id === which)?.name ?? "";
  const misses = (n: string) => (Number(n) === 0 ? t("datos.moves.accuracy.never") : percent(n));
  const word = (p: MovePart, r: Row): string => ({ name: r.name.trim(), type: type(r.type), category: t(`datos.moves.category.${r.category}`), power: r.power, accuracy: misses(r.accuracy), pp: r.pp, text: r.text })[p];
  const refused = isForgeError(error) && error.code === "move_invalid" ? /^(\S+) ?(.*)$/.exec(error.detail) : null;

  return (
    <Wizard
      guide="move"
      title={title}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t(mine && !had ? "datos.create" : "datos.save") : undefined}
      nextDisabled={!ready}
      checking={(step === "name" && name.trim() !== "" && !odd && !nameCheck.settled) || (step === "text" && told === "checking")}
      busy={busy}
    >
      <h3>{t(`datos.moves.${step}.ask`, { name: shown })}</h3>
      {step !== "summary" && <p className="muted small">{t(`datos.moves.${step}.help`)}</p>}

      {(step === "which" || step === "like") && (
        <ListAsk
          id="move-search"
          value={id}
          onPick={pick}
          items={view.moves.map((m) => {
            const now = mine ? m : moveNow(m, view.changed[m.id]);
            return { id: m.id, name: now.name, english: now.english, hint: `${moveHint(now, view.types)}${!mine && view.changed[m.id] ? ` · ${t("datos.changedMark")}` : ""}` };
          })}
        >
          {base && row && (
            <>
              <strong>{mine ? base.name : shown}</strong>
              <span className="type-chip" data-type={row.type}>
                {type(row.type)}
              </span>
              <small className="muted">{moveHint({ ...base, ...(mine ? {} : view.changed[id]) }, view.types)}</small>
              <small>{row.text}</small>
            </>
          )}
        </ListAsk>
      )}

      {step === "parts" && (
        <>
          <TickAsk<MovePart> list={offered.map((p) => ({ id: p, name: t(`datos.moves.part.${p}`), help: base ? t("datos.now", { what: word(p, rowOf(base)) }) : "" }))} value={parts} onChange={setParts} />
          {original && <p className="muted small">{t(view.changed[id] ? "datos.backToGame" : "datos.nothingYet")}</p>}
        </>
      )}

      {step === "name" && row && <NameAsk id="move-name" value={row.name} onChange={(v) => set({ name: v })} most={view.name_length} odd={odd} was={mine || !base ? undefined : inGame(base)} />}

      {step === "type" && row && (
        <>
          <div className="type-grid">
            {view.types.map((x) => (
              <button key={x.id} className={x.id === row.type ? "type-chip active" : "type-chip"} data-type={x.id} aria-pressed={x.id === row.type} onClick={() => set({ type: x.id })}>
                {x.name}
              </button>
            ))}
          </div>
          <p>{t("datos.now", { what: type(row.type) })}</p>
        </>
      )}

      {step === "category" && row && (
        <OneAsk list={(["physical", "special"] as const).map((c) => ({ id: c, name: t(`datos.moves.category.${c}`), help: t(`datos.moves.category.${c}Help`) }))} value={row.category as "physical" | "special"} onPick={(category) => set({ category })} />
      )}

      {step === "power" && row && base && (
        <>
          <NumberAsk id="move-power" label={t("datos.moves.part.power")} value={row.power} onChange={(power) => set({ power })} least={2} most={MAX_POWER} was={base.power} />
          <p className="muted small">{t("datos.moves.power.scale")}</p>
        </>
      )}

      {step === "accuracy" && row && base && (
        <>
          <OneAsk
            list={(["can", "never"] as const).map((c) => ({ id: c, name: t(`datos.moves.accuracy.${c}`), help: t(`datos.moves.accuracy.${c}Help`) }))}
            value={Number(row.accuracy) === 0 ? "never" : "can"}
            onPick={(c) => set({ accuracy: c === "never" ? "0" : Number(row.accuracy) === 0 ? String(base.accuracy || 100) : row.accuracy })}
          />
          {Number(row.accuracy) !== 0 && <NumberAsk id="move-accuracy" label={t("datos.moves.part.accuracy")} value={row.accuracy} onChange={(accuracy) => set({ accuracy })} least={1} most={100} step={5} unit="%" was={base.accuracy || undefined} />}
        </>
      )}

      {step === "pp" && row && base && <NumberAsk id="move-pp" label={t("datos.moves.part.pp")} value={row.pp} onChange={(pp) => set({ pp })} least={1} most={MAX_PP} was={base.pp} />}

      {step === "text" && row && <TextAsk id="move-text" value={row.text} onChange={(v) => set({ text: v })} shown={lines.found} was={base?.text} help={t("datos.moves.text.lines", { n: view.lines })} />}

      {step === "summary" && row && base && (
        <>
          <Summary rows={[...(mine ? ([[t("datos.moves.summary.like"), base.name]] as [string, string][]) : []), ...asked.map((p): [string, string] => [t(`datos.moves.part.${p}`), word(p, row)])]} />
          <p className="muted small">{t(original ? "datos.moves.summary.original" : mine ? "datos.moves.summary.restOwn" : "datos.moves.summary.rest", { name: base.name })}</p>
          {refused ? (
            <div className="banner error" role="alert">
              <strong>{t(`datos.moves.issue.${refused[1]}`, { detail: refused[2] })}</strong>
              {steps.includes((refused[1].split("_")[0] === "char" ? "name" : refused[1].split("_")[0]) as Step) && (
                <button className="link" onClick={() => goTo((refused[1].split("_")[0] === "char" ? "name" : refused[1].split("_")[0]) as Step)}>
                  {t("datos.fix")}
                </button>
              )}
            </div>
          ) : (
            <ErrorBox error={error} />
          )}
        </>
      )}
    </Wizard>
  );
}
