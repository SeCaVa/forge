import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type Moment, type MomentsView, type MonKit, type NamedMoment } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { confirmAsk } from "../lib/ask";
import { when } from "../lib/copies";
import {
  amountOk,
  AMOUNT_MAX,
  AS_IT_IS,
  BADGES,
  counterOk,
  draftOf,
  ITEMS_MAX,
  levelOk,
  MOMENT_NAME_MAX,
  momentOf,
  MONEY_MAX,
  moneyOk,
  MOVES_MAX,
  playedLine,
  playedOf,
  somethingGone,
  TEAM_MAX,
  told,
  type Draft,
} from "../lib/moments";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  onClose: () => void;
  /** Builds the test and plays it from that moment. */
  onTest: (moment: Moment) => void;
  /** Plays the game as it is, where the player goes on with their saved game. */
  onContinue: () => void;
}

type Step = "how" | "team" | "badges" | "bag" | "story" | "marks" | "summary";
/** What is being chosen from a list, for which row and, if it is a move, for which of its four. */
type Picking = { what: "species" | "item" | "move"; at: number; slot?: number } | null;

const k = "copias.probar";

/** «Probar aquí»: from which moment of the game. The usual ones are one click away; the rest is asked step by step. */
export default function TestWizard({ root, data, onClose, onTest, onContinue }: Props) {
  const [view, setView] = useState<MomentsView | null>(null);
  const [error, setError] = useState<unknown>(null);
  /** What is chosen in the first question: `usual`, `last`, `steps`, `continue` or the id of one with a name. */
  const [how, setHow] = useState("usual");
  const [draft, setDraft] = useState<Draft>(draftOf(AS_IT_IS));
  /** Being answered step by step; the first question is before it. */
  const [at, setAt] = useState(0);
  const [name, setName] = useState("");
  /** What the answers of the steps began from: back at the first question, they are still there. */
  const [from, setFrom] = useState<string | null>(null);
  /** The one with a name that is being changed. */
  const [changing, setChanging] = useState<NamedMoment | null>(null);
  const [kit, setKit] = useState<MonKit | null>(null);
  const [picking, setPicking] = useState<Picking>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    api
      .moments(root)
      .then((v) => {
        if (!live) return;
        setView(v);
        if (v.last) {
          setHow(somethingGone(v.last, v, data) ? "steps" : "last");
          setDraft(draftOf(v.last));
        }
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, data]);

  // The moves have names of their own, and only who chooses them needs those.
  const needsKit = picking?.what === "move" || (at > 0 && draft.mates.some((m) => m.moves.length > 0));
  useEffect(() => {
    if (needsKit && !kit) api.monKit(root).then(setKit).catch(setError);
  }, [root, needsKit, kit]);

  const played = useMemo(() => (view ? playedOf(view, draft.until ?? undefined) : null), [view, draft.until]);

  if (!view || !played) {
    return (
      <Wizard guide="moment" title={t(`${k}.titulo`)} step={0} total={1} onClose={onClose} nextLabel={t(`${k}.probar`)} nextDisabled>
        {error ? <ErrorBox error={error} /> : <p className="muted">{t(`${k}.cargando`)}</p>}
      </Wizard>
    );
  }

  const steps: Step[] = ["how", "team", "badges", "bag", "story", ...(view.flags.length + view.vars.length > 0 ? (["marks"] as Step[]) : []), "summary"];
  const step = steps[at];
  const change = (more: Partial<Draft>) => setDraft((d) => ({ ...d, ...more }));
  const mate = (i: number, more: Partial<Draft["mates"][number]>) => change({ mates: draft.mates.map((m, j) => (j === i ? { ...m, ...more } : m)) });
  const item = (i: number, more: Partial<Draft["items"][number]>) => change({ items: draft.items.map((m, j) => (j === i ? { ...m, ...more } : m)) });
  const speciesName = (id: string) => data.species.find((c) => c.id === id)?.name;
  const itemName = (id: string) => data.items.find((c) => c.id === id)?.name;
  const moveName = (id: string) => kit?.moves.find((c) => c.id === id)?.name;

  const saved = view.saved.find((s) => s.id === how) ?? null;
  const lastGone = !!view.last && somethingGone(view.last, view, data);
  const chapterGone = draft.until !== null && !view.chapters.some((c) => c.id === draft.until);
  const ready: Record<Step, boolean> = {
    how: !saved || !somethingGone(saved.moment, view, data),
    team: draft.team !== "own" || (draft.mates.length > 0 && draft.mates.every((m) => speciesName(m.species) && levelOk(m.level) && (!kit || m.moves.every(moveName)))),
    badges: true,
    bag: moneyOk(draft.money) && draft.items.every((i) => itemName(i.item) && amountOk(i.amount)),
    story: !chapterGone,
    marks: Object.values(draft.vars).every(counterOk),
    summary: name.trim().length <= MOMENT_NAME_MAX,
  };

  const start = (m: Moment, named: NamedMoment | null) => {
    const source = named?.id ?? "steps";
    if (from !== source) {
      setFrom(source);
      setDraft(draftOf(m));
      setChanging(named);
      setName(named?.name ?? "");
    }
    setError(null);
    setAt(1);
  };

  const next = async () => {
    setError(null);
    if (step === "how") {
      if (how === "steps") return start(view.last ?? AS_IT_IS, null);
      if (how === "continue") return onContinue();
      return onTest(saved?.moment ?? (how === "last" && view.last ? view.last : AS_IT_IS));
    }
    if (step !== "summary") return setAt(at + 1);
    const moment = momentOf(draft, view);
    if (!name.trim()) return onTest(moment);
    setBusy(true);
    try {
      await api.saveMoment(root, { id: changing?.id ?? "", name: name.trim(), moment });
      onTest(moment);
    } catch (e) {
      setError(e);
      setBusy(false);
    }
  };

  const remove = async (s: NamedMoment) => {
    if (!(await confirmAsk(t(`${k}.como.borrarSeguro`, { nombre: s.name })))) return;
    setError(null);
    try {
      const left = await api.removeMoment(root, s.id);
      if (from === s.id) setFrom(null);
      setView({ ...view, saved: left });
      setHow("usual");
    } catch (e) {
      setError(e);
    }
  };

  const choice = (on: boolean, pick: () => void, title: string, help?: string, key?: string) => (
    <button key={key ?? title} className={on ? "choice active" : "choice"} aria-pressed={on} onClick={pick}>
      <strong>{title}</strong>
      {help && <small className="muted">{help}</small>}
    </button>
  );
  const short = (m: Moment) => {
    const parts = told(m, view, data, true).map((p) => p.text);
    return parts.length ? parts.join(" · ") : t(`${k}.como.normal`);
  };
  const replaced = name.trim() !== "" && view.saved.some((s) => s.id !== changing?.id && s.name.toLowerCase() === name.trim().toLowerCase());

  const lists = {
    species: { title: t(`${k}.equipo.cual`), items: data.species.map((c) => ({ id: c.id, name: c.name, hint: c.english })) },
    item: { title: t(`${k}.bolsa.cual`), items: data.items.map((c) => ({ id: c.id, name: c.name, hint: c.english })) },
    move: { title: t(`${k}.equipo.cualMovimiento`), items: (kit?.moves ?? []).map((c) => ({ id: c.id, name: c.name, hint: c.english })) },
  };
  const picked = (id: string) => {
    if (!picking) return;
    const { what, at: i, slot = 0 } = picking;
    // A new row is there only once something is chosen for it.
    if (what === "species") {
      if (i < draft.mates.length) mate(i, { species: id });
      else change({ mates: [...draft.mates, { species: id, level: draft.mates[i - 1]?.level ?? "5", moves: [] }] });
    } else if (what === "item") {
      if (i < draft.items.length) item(i, { item: id });
      else change({ items: [...draft.items, { item: id, amount: "1" }] });
    } else {
      const moves = draft.mates[i].moves.filter((m, n) => n === slot || m !== id);
      moves[Math.min(slot, moves.length)] = id;
      mate(i, { moves });
    }
    setPicking(null);
  };

  return (
    <>
      <Wizard
        guide="moment"
        title={t(`${k}.titulo`)}
        step={at}
        total={at === 0 && how !== "steps" ? 1 : steps.length}
        // Escape closes the list first, not the whole wizard.
        onClose={picking ? () => setPicking(null) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" || (step === "how" && how !== "steps") ? t(`${k}.probar`) : undefined}
        nextDisabled={!ready[step]}
        busy={busy}
      >
        {step === "how" && (
          <>
            <h3>{t(`${k}.como.pregunta`)}</h3>
            <p className="muted small">{t(`${k}.como.ayuda`)}</p>
            <div className="choices" data-browse>
              {view.last && !lastGone && choice(how === "last", () => setHow("last"), t(`${k}.como.ultima`), short(view.last))}
              {choice(how === "usual", () => setHow("usual"), t(`${k}.como.normal`), t(`${k}.como.normalAyuda`))}
              {choice(how === "steps", () => setHow("steps"), t(`${k}.como.pasos`), t(`${k}.como.pasosAyuda`))}
              {view.game_saved !== null && choice(how === "continue", () => setHow("continue"), t(`${k}.como.seguir`), t(`${k}.como.seguirAyuda`, { cuando: when(view.game_saved) }))}
            </div>
            {lastGone && <div className="banner warn">{t(`${k}.como.faltaUltima`)}</div>}
            {view.saved.length > 0 && (
              <>
                <h4>{t(`${k}.como.guardadas`)}</h4>
                <div className="choices" data-browse>
                  {view.saved.map((s) => choice(how === s.id, () => setHow(s.id), s.name, short(s.moment), s.id))}
                </div>
              </>
            )}
            {saved && (
              <div className="row" data-browse>
                <button onClick={() => start(saved.moment, saved)}>{t(`${k}.como.cambiar`)}</button>
                <button className="ghost" onClick={() => void remove(saved)}>
                  {t(`${k}.como.borrar`)}
                </button>
              </div>
            )}
            {saved && !ready.how && <div className="banner warn">{t(`${k}.como.falta`)}</div>}
            {view.game_saved === null && <p className="muted small">{t(`${k}.como.sinPartida`)}</p>}
          </>
        )}

        {step === "team" && (
          <>
            <h3>{t(`${k}.equipo.pregunta`)}</h3>
            <div className="choices">
              {choice(draft.team === "usual", () => change({ team: "usual" }), t(`${k}.equipo.toca`), t(`${k}.equipo.tocaAyuda`))}
              {choice(draft.team === "none", () => change({ team: "none" }), t(`${k}.equipo.ninguno`), t(`${k}.equipo.ningunoAyuda`))}
              {choice(draft.team === "own", () => change({ team: "own" }), t(`${k}.equipo.propio`), t(`${k}.equipo.propioAyuda`))}
            </div>
            {draft.team === "own" && (
              <>
                <ol className="test-team">
                  {draft.mates.map((m, i) => (
                    <li key={i}>
                      <div className="row test-row">
                        <button className="who" onClick={() => setPicking({ what: "species", at: i })}>
                          {speciesName(m.species) ?? <span className="error-text">{t(`${k}.equipo.yaNo`)}</span>}
                        </button>
                        <label>
                          {t(`${k}.equipo.nivel`)} <input className="level" inputMode="numeric" value={m.level} onChange={(e) => mate(i, { level: e.target.value })} />
                        </label>
                        <button className="small ghost" onClick={() => change({ mates: draft.mates.filter((_, j) => j !== i) })}>
                          {t(`${k}.equipo.quitar`)}
                        </button>
                        {!levelOk(m.level) && <span className="error-text small">{t(`${k}.equipo.nivelMal`)}</span>}
                      </div>
                      <div className="row moves">
                        <span className="muted small">
                          {t(`${k}.equipo.${m.moves.length === 0 ? "deSuNivel" : "movimientos"}`)}
                        </span>
                        {m.moves.map((id, slot) => (
                          <span key={id} className="move">
                            <button className="small" onClick={() => setPicking({ what: "move", at: i, slot })}>
                              {moveName(id) ?? (kit ? <span className="error-text">{t(`${k}.equipo.yaNo`)}</span> : "…")}
                            </button>
                            <button
                              className="small ghost"
                              aria-label={t(`${k}.equipo.quitarMovimiento`, { nombre: moveName(id) ?? "" })}
                              onClick={() => mate(i, { moves: m.moves.filter((x) => x !== id) })}
                            >
                              ✕
                            </button>
                          </span>
                        ))}
                        {m.moves.length < MOVES_MAX && (
                          <button className="small ghost" onClick={() => setPicking({ what: "move", at: i, slot: m.moves.length })}>
                            {t(`${k}.equipo.${m.moves.length === 0 ? "elegirMovimientos" : "otroMovimiento"}`)}
                          </button>
                        )}
                      </div>
                    </li>
                  ))}
                </ol>
                {draft.mates.length < TEAM_MAX && (
                  <button onClick={() => setPicking({ what: "species", at: draft.mates.length })}>{t(`${k}.equipo.${draft.mates.length === 0 ? "cual" : "otro"}`)}</button>
                )}
              </>
            )}
          </>
        )}

        {step === "badges" && (
          <>
            <h3>{t(`${k}.medallas.pregunta`)}</h3>
            <div className="choices">{choice(draft.badges === null, () => change({ badges: null }), t(`${k}.medallas.tocan`), t(`${k}.medallas.tocanAyuda`))}</div>
            <div className="choices small-ones">
              {Array.from({ length: BADGES + 1 }, (_, n) =>
                choice(draft.badges === n, () => change({ badges: n }), n === 0 ? t(`${k}.medallas.ninguna`) : t(`${k}.medallas.${n === 1 ? "una" : "varias"}`, { n })),
              )}
            </div>
          </>
        )}

        {step === "bag" && (
          <>
            <h3>{t(`${k}.bolsa.pregunta`)}</h3>
            <div className="choices">
              {choice(draft.money === null, () => change({ money: null }), t(`${k}.bolsa.dineroToca`), t(`${k}.bolsa.dineroTocaAyuda`, { dinero: view.money === 0 ? t("journey.noMoney") : t("journey.money", { n: view.money }) }))}
              {choice(draft.money !== null, () => change({ money: draft.money ?? "10000" }), t(`${k}.bolsa.dineroOtro`), t(`${k}.bolsa.dineroOtroAyuda`))}
            </div>
            {draft.money !== null && (
              <div className="row test-row">
                <label>
                  {t(`${k}.bolsa.dinero`)} <input className="amount" inputMode="numeric" value={draft.money} onChange={(e) => change({ money: e.target.value })} />
                </label>
                {!moneyOk(draft.money) && <span className="error-text small">{t(`${k}.bolsa.dineroMal`, { max: MONEY_MAX })}</span>}
              </div>
            )}
            <p className="label">{t(`${k}.bolsa.objetos`)}</p>
            {draft.items.map((i, n) => (
              <div className="row test-row" key={n}>
                <button className="who" onClick={() => setPicking({ what: "item", at: n })}>
                  {itemName(i.item) ?? <span className="error-text">{t(`${k}.equipo.yaNo`)}</span>}
                </button>
                <label>
                  {t(`${k}.bolsa.cuantos`)} <input className="level" inputMode="numeric" value={i.amount} onChange={(e) => item(n, { amount: e.target.value })} />
                </label>
                <button className="small ghost" onClick={() => change({ items: draft.items.filter((_, j) => j !== n) })}>
                  {t(`${k}.equipo.quitar`)}
                </button>
                {!amountOk(i.amount) && <span className="error-text small">{t(`${k}.bolsa.cuantosMal`, { max: AMOUNT_MAX })}</span>}
              </div>
            ))}
            {draft.items.length < ITEMS_MAX && <button onClick={() => setPicking({ what: "item", at: draft.items.length })}>{t(`${k}.bolsa.otro`)}</button>}
          </>
        )}

        {step === "story" && (
          <>
            <h3>{t(`${k}.historia.pregunta`)}</h3>
            <p className="muted small">{t(`${k}.historia.${view.chapters.length ? "ayuda" : "sinCapitulos"}`)}</p>
            <div className="choices one-below">
              {choice(draft.until === null, () => change({ until: null }), t(`${k}.historia.principio`), t(`${k}.historia.principioAyuda`))}
              {view.chapters.map((c) => choice(draft.until === c.id, () => change({ until: c.id }), t(`${k}.historia.despues`, { nombre: c.name }), playedLine(c.played), c.id))}
            </div>
            {chapterGone && <div className="banner warn">{t("errors.moment_chapter")}</div>}
            {view.chapters.length > 0 && <p className="muted small">{t(`${k}.historia.soloTuyo`)}</p>}
          </>
        )}

        {step === "marks" && (
          <>
            <h3>{t(`${k}.marcas.pregunta`)}</h3>
            <p className="muted small">{t(`${k}.marcas.ayuda`)}</p>
            {view.flags.length > 0 && <h4>{t(`${k}.marcas.marcas`)}</h4>}
            {view.flags.map((flag) => {
              const left = played.flags[flag] ?? false;
              const on = draft.flags[flag] ?? left;
              return (
                <div className="row mark" key={flag}>
                  <span className="its-name">{flag}</span>
                  <span className="two">
                    {[true, false].map((v) => (
                      <button key={String(v)} className={on === v ? "small active" : "small"} aria-pressed={on === v} onClick={() => change({ flags: { ...draft.flags, [flag]: v } })}>
                        {t(`${k}.marcas.${v ? "puesta" : "quitada"}`)}
                      </button>
                    ))}
                  </span>
                  {on !== left && <span className="muted small">{t(`${k}.marcas.aMano`)}</span>}
                </div>
              );
            })}
            {view.vars.length > 0 && <h4>{t(`${k}.marcas.contadores`)}</h4>}
            {view.vars.map((counter) => {
              const left = String(played.vars[counter] ?? 0);
              const now = draft.vars[counter] ?? left;
              return (
                <div className="row mark" key={counter}>
                  <span className="its-name">{counter}</span>
                  <input className="level" inputMode="numeric" aria-label={counter} value={now} onChange={(e) => change({ vars: { ...draft.vars, [counter]: e.target.value } })} />
                  {!counterOk(now) ? <span className="error-text small">{t(`${k}.marcas.mal`)}</span> : now.trim() !== left && <span className="muted small">{t(`${k}.marcas.aMano`)}</span>}
                </div>
              );
            })}
          </>
        )}

        {step === "summary" && (
          <>
            <h3>{t(`${k}.resumen.pregunta`)}</h3>
            <dl className="summary">
              {told(momentOf(draft, view), view, data).map(({ part, text }) => (
                <div key={part} className="pair">
                  <dt>{t(`${k}.resumen.${part}`)}</dt>
                  <dd>{text}</dd>
                </div>
              ))}
            </dl>
            <label className="field">
              <span>{t(`${k}.resumen.guardar`)}</span>
              <input type="text" maxLength={MOMENT_NAME_MAX} placeholder={t(`${k}.resumen.ejemplo`)} value={name} onChange={(e) => setName(e.target.value)} />
            </label>
            {replaced && <div className="banner warn">{t(`${k}.resumen.reemplaza`)}</div>}
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && (picking.what !== "move" || kit) && (
        <Picker
          title={lists[picking.what].title}
          items={lists[picking.what].items}
          value={picking.what === "species" ? (draft.mates[picking.at]?.species ?? "") : picking.what === "item" ? (draft.items[picking.at]?.item ?? "") : (draft.mates[picking.at]?.moves[picking.slot ?? 0] ?? "")}
          onPick={picked}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
