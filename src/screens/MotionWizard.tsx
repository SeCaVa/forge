import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type MonMoves, type Moving, type Subject } from "../lib/api";
import { fromSheet } from "../lib/drawings";
import { BACKS, chosen, GROUPS, KINDS, kindOf, lasts, LATEST, longer, LONGEST, QUIET, RHYTHMS, roomFor, sameBeats, seconds, ticksOf, timed, usual, WHOLE, type Group, type Kind, type Way } from "../lib/motion";
import type { Drawing, Pose } from "../lib/pixels";
import { enterPicks, finder } from "../lib/search";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import MonMoving from "../components/MonMoving";
import { PosePicture } from "../components/PixelEditor";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  /** Whose movement it is. Without one, it is asked. */
  species: string | null;
  onClose: () => void;
  onSaved: (species: string) => void;
  /** To draw its poses. */
  onDraw: (species: string) => void;
}

type Step = "who" | "poses" | "front" | "wait" | "back";

const LIMIT = 200;
/** What it waits, to choose from. */
const WAITS = [0, 15, 30, 60];
/** What each press adds to a pose, or takes from it. */
const PACE = 5;

interface Loaded {
  species: string;
  moving: Moving;
  drawing: Drawing;
  front: Pose[];
  back: Pose[];
}

const said = (ticks: number) => seconds(ticks, t("motion.comma"));
/** What a movement is called, with its way if there are several. */
function nameOf(id: string): string {
  if (id === QUIET) return t("motion.quiet");
  const it = kindOf(id);
  if (!it) return t("motion.unknown");
  const name = t(`motion.kind.${it.kind.id}`);
  return it.way === "one" || it.way === "normal" ? name : t("motion.named", { name, way: t(`motion.way.${it.way}`).toLowerCase() });
}
/** From behind there are three of each: the one in the middle tells what it is like. */
const backLike = (id: string): string => (id === QUIET ? QUIET : (BACKS[id]?.[1] ?? ""));

/** «¿Cómo se mueve?»: its two poses one after another, what it does when it comes out, when, and what it does from behind. */
export default function MotionWizard({ root, data, species, onClose, onSaved, onDraw }: Props) {
  const [at, setAt] = useState(0);
  const [who, setWho] = useState(species);
  const [query, setQuery] = useState("");
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [now, setNow] = useState<MonMoves | null>(null);
  const [group, setGroup] = useState<Group>("jumps");
  const [run, setRun] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  useEffect(() => {
    if (!who || loaded?.species === who) return;
    let live = true;
    const drawn: Subject = { kind: "pokemon", id: who, which: "battle" };
    setError(null);
    Promise.all([api.readMotion(root, who), api.openDrawing(root, drawn)])
      .then(([moving, opened]) => {
        if (!live) return;
        const drawing = fromSheet(opened.sheet);
        const of = (key: string) => drawing.poses.filter((_, i) => opened.poses[i]?.key === key);
        const front = of("front");
        setLoaded({ species: who, moving, drawing, front: front.length ? front : drawing.poses, back: of("back") });
        setNow(moving.now);
        setGroup(kindOf(moving.now.front)?.kind.group ?? "jumps");
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, who, loaded]);

  const its = loaded?.species === who ? loaded : null;
  const moving = its?.moving;
  const steps: Step[] = [...(species ? [] : (["who"] as const)), ...(moving && (moving.two || moving.can) ? (["poses"] as const) : []), "front", ...(now?.front === QUIET ? [] : (["wait"] as const)), "back"];
  const step = steps[Math.min(at, steps.length - 1)];
  const name = data.species.find((c) => c.id === who)?.name ?? "";
  const found = useMemo(() => {
    const is = finder(query);
    const all = data.species.filter((c) => is(c.name, c.english, c.id));
    return { list: all.slice(0, LIMIT), total: all.length };
  }, [data.species, query]);

  const change = (what: Partial<MonMoves>) => {
    setNow((m) => m && { ...m, ...what });
    setRun((n) => n + 1);
  };
  const next = async () => {
    setError(null);
    if (at < steps.length - 1) return setAt(at + 1);
    if (!who || !now || !moving) return;
    setBusy(true);
    try {
      const kept = await api.setMotion(root, who, chosen(now, moving.first));
      setLoaded((l) => l && { ...l, moving: kept });
      setNow(kept.now);
      setDone(true);
      onSaved(who);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  /** It leaves this window, and what has been chosen in it with it. */
  const toDraw = async () => {
    const [had, has] = [moving && JSON.stringify(chosen(moving.now, moving.first)), moving && now && JSON.stringify(chosen(now, moving.first))];
    if (had !== has && !(await confirmAsk(t("wizard.leaveAsk")))) return;
    if (who) onDraw(who);
  };
  const another = () => {
    setDone(false);
    setWho(null);
    setLoaded(null);
    setNow(null);
    setQuery("");
    setAt(0);
  };

  const seen = its && now && (
    <MonMoving poses={its.front} colours={its.drawing.colours} beats={now.beats} front={now.front} wait={now.wait} scale={step === "who" || done ? 2 : 3} run={run} />
  );
  const behind = its && now && its.back.length > 0 && <MonMoving poses={its.back} colours={its.drawing.colours} front={backLike(now.back)} scale={done ? 2 : 3} run={run} />;

  if (done && now) {
    return (
      <Wizard
        guide="motion"
        title={t("motion.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {!species && (
              <button id="motion-again" onClick={another}>
                {t("motion.another")}
              </button>
            )}
            <button id="motion-draw" onClick={() => who && onDraw(who)}>
              {t("motion.draw")}
            </button>
            <button className="primary" onClick={onClose}>
              {t("drawWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("motion.done", { name })}</div>
        <div className="motion-seen both">
          {seen}
          {behind}
        </div>
        <p>{t("motion.doneNote")}</p>
      </Wizard>
    );
  }

  /** What this question is about is not as it came. */
  const other =
    !!now && !!moving && (step === "poses" ? now.beats.length > 0 && !sameBeats(now.beats, moving.first.beats) : step === "front" ? now.front !== moving.first.front : step === "wait" ? now.wait !== moving.first.wait : step === "back" && now.back !== moving.first.back);
  const giveBack = () => {
    if (!moving) return;
    const { beats, front, wait, back } = moving.first;
    change(step === "poses" ? { beats } : step === "front" ? { front } : step === "wait" ? { wait } : { back });
    if (step === "front") setGroup(kindOf(front)?.kind.group ?? group);
  };

  return (
    <Wizard
      guide="motion"
      title={who && step !== "who" ? t("motion.titleOf", { name }) : t("motion.title")}
      step={at}
      total={steps.length}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={() => void next()}
      nextLabel={at === steps.length - 1 && step !== "who" ? t("motion.keep") : undefined}
      nextDisabled={!its}
      busy={busy}
      wide="extra"
    >
      <div className="motion">
        <aside className="motion-side" data-browse>
          <div className="motion-seen">{(step === "back" ? behind : seen) || <span className="muted small">{who ? t("drawWizard.loading") : t("motion.nobody")}</span>}</div>
          {its && now && (
            <>
              <button className="small" id="motion-run" onClick={() => setRun((n) => n + 1)}>
                ▶ {t("motion.again")}
              </button>
              <p className="muted small">
                {step === "back" ? nameOf(backLike(now.back)) : t("motion.sum", { name: nameOf(now.front), time: said(lasts(now)) })}
              </p>
            </>
          )}
        </aside>
        <div className="motion-ask">
          {step === "who" && (
            <>
              <h3>{t("motion.who")}</h3>
              <input id="motion-search" data-browse autoFocus value={query} placeholder={t("monWizard.base.search")} onChange={(e) => setQuery(e.target.value)} onKeyDown={enterPicks(query, found.list[0]?.id, who ?? "", setWho)} />
              <div className="pick-list">
                {found.list.map((c) => (
                  <button key={c.id} className={c.id === who ? "active" : ""} data-species={c.id} onClick={() => setWho(c.id)}>
                    <span>{c.name}</span>
                    <small className="muted">{c.english}</small>
                  </button>
                ))}
              </div>
              {found.total > LIMIT && <p className="muted small">{t("monWizard.base.more", { n: found.total })}</p>}
            </>
          )}
          {its && now && moving && step !== "who" && (
            <>
              <div className="draw-head">
                <h3>{t(`motion.ask.${step}`, { name })}</h3>
                {other && (
                  <button className="small ghost" id="motion-back" onClick={giveBack}>
                    ↺ {t("drawings.original")}
                  </button>
                )}
              </div>
              {step === "poses" && (moving.two ? <Poses its={its} now={now} onChange={(beats) => change({ beats })} /> : <NoPose onDraw={() => void toDraw()} />)}
              {step === "front" && <Fronts its={its} now={now} known={moving.fronts} group={group} onGroup={setGroup} onChange={(front) => change({ front })} />}
              {step === "wait" && <Wait now={now} onChange={(wait) => change({ wait })} />}
              {step === "back" && <Backs its={its} now={now} known={moving.backs} onChange={(back) => change({ back })} />}
            </>
          )}
          <ErrorBox error={error} />
        </div>
      </div>
    </Wizard>
  );
}

/** It has only one picture from the front: another one can be drawn. */
function NoPose({ onDraw }: { onDraw: () => void }) {
  return (
    <>
      <p>{t("motion.one")}</p>
      <div className="choices one">
        <button className="choice" id="motion-second" onClick={onDraw}>
          <strong>✏ {t("motion.second")}</strong>
          <small className="muted">{t("motion.secondHelp")}</small>
        </button>
      </div>
      <p className="muted small">{t("motion.without")}</p>
    </>
  );
}

function Poses({ its, now, onChange }: { its: Loaded; now: MonMoves; onChange: (beats: MonMoves["beats"]) => void }) {
  const { drawing, front, moving } = its;
  const [mine, setMine] = useState(false);
  const all = [{ id: "first", beats: moving.first.beats }, ...RHYTHMS.filter((r) => !sameBeats(r.beats, moving.first.beats))];
  const own = !all.some((r) => sameBeats(r.beats, now.beats));
  return (
    <>
      <p className="muted small">{t("motion.posesHelp")}</p>
      <div className="choices motion-cards">
        {all.map((r) => (
          <button key={r.id} className={sameBeats(r.beats, now.beats) ? "choice active" : "choice"} data-rhythm={r.id} aria-pressed={sameBeats(r.beats, now.beats)} onClick={() => onChange(r.beats)}>
            <MonMoving poses={front} colours={drawing.colours} beats={r.beats} front={QUIET} />
            <strong>{t(`motion.rhythm.${r.id}`)}</strong>
          </button>
        ))}
      </div>
      <button className="link" id="motion-mine" data-browse aria-expanded={mine || own} onClick={() => setMine(!mine)}>
        {mine || own ? "▾" : "▸"} {t("motion.mine")}
      </button>
      {(mine || own) && (
        <>
          <ol className="motion-beats">
            {now.beats.map((b, i) => (
              <li key={i} data-beat={i}>
                <button className="beat-pose" aria-label={t("motion.swap")} title={t("motion.swap")} onClick={() => onChange(now.beats.map((x, j) => (j === i ? { ...x, pose: 1 - x.pose } : x)))}>
                  <PosePicture drawing={drawing} pose={front[b.pose] ?? front[0]} scale={1} />
                </button>
                <span className="row">
                  <button className="small" aria-label={t("motion.less")} disabled={b.ticks <= 1} onClick={() => onChange(timed(now.beats, i, b.ticks <= PACE ? 1 : b.ticks - PACE))}>
                    −
                  </button>
                  <b>{said(b.ticks)}</b>
                  <button className="small" aria-label={t("motion.more")} disabled={b.ticks >= LONGEST || ticksOf(now.beats) >= WHOLE} onClick={() => onChange(timed(now.beats, i, b.ticks < PACE ? PACE : b.ticks + PACE))}>
                    +
                  </button>
                </span>
                <button className="small ghost" disabled={now.beats.length < 2} onClick={() => onChange(now.beats.filter((_, j) => j !== i))}>
                  {t("motion.drop")}
                </button>
              </li>
            ))}
            <li className="beat-more">
              <button id="motion-longer" disabled={!roomFor(now.beats)} onClick={() => onChange(longer(now.beats))}>
                + {t("motion.longer")}
              </button>
            </li>
          </ol>
          <p className="muted small">{t("motion.mineHelp")}</p>
        </>
      )}
    </>
  );
}

function Fronts({ its, now, known, group, onGroup, onChange }: { its: Loaded; now: MonMoves; known: string[]; group: Group; onGroup: (g: Group) => void; onChange: (front: string) => void }) {
  const { drawing, front } = its;
  // Only the ones this engine has.
  const kinds = useMemo(() => KINDS.map((k): Kind => ({ ...k, ways: k.ways.filter(([, id]) => known.includes(id)) })).filter((k) => k.ways.length > 0), [known]);
  const mine = kinds.find((k) => k.ways.some(([, id]) => id === now.front));
  const quiet = now.front === QUIET;
  return (
    <>
      <div className="seg" data-browse>
        {GROUPS.map((g) => (
          <button key={g} className={g === group ? "active" : ""} data-group={g} aria-pressed={g === group} onClick={() => onGroup(g)}>
            {t(`motion.group.${g}`)}
          </button>
        ))}
      </div>
      <div className="choices motion-cards">
        <button className={quiet ? "choice active" : "choice"} data-kind="quiet" aria-pressed={quiet} onClick={() => onChange(QUIET)}>
          <MonMoving poses={front} colours={drawing.colours} beats={now.beats} front={QUIET} />
          <strong>{t("motion.quiet")}</strong>
        </button>
        {kinds
          .filter((k) => k.group === group)
          .map((k) => (
            <button key={k.id} className={k === mine ? "choice active" : "choice"} data-kind={k.id} aria-pressed={k === mine} onClick={() => k !== mine && onChange(usual(k))}>
              <MonMoving poses={front} colours={drawing.colours} front={k === mine ? now.front : usual(k)} />
              <strong>{t(`motion.kind.${k.id}`)}</strong>
            </button>
          ))}
      </div>
      {mine && mine.ways.length > 1 && (
        <div className="motion-ways">
          <span className="label">{t("motion.how", { name: t(`motion.kind.${mine.id}`) })}</span>
          <div className="seg">
            {mine.ways.map(([way, id]: [Way, string]) => (
              <button key={id} className={id === now.front ? "active" : ""} data-way={way} aria-pressed={id === now.front} onClick={() => onChange(id)}>
                {t(`motion.way.${way}`)}
              </button>
            ))}
          </div>
        </div>
      )}
    </>
  );
}

function Wait({ now, onChange }: { now: MonMoves; onChange: (wait: number) => void }) {
  const after = ticksOf(now.beats);
  const all: [string, number][] = [...WAITS.map((w): [string, number] => [String(w), w]), ...(after > 0 && after <= LATEST && !WAITS.includes(after) ? ([["after", after]] as [string, number][]) : [])];
  return (
    <>
      <p className="muted small">{t("motion.waitHelp")}</p>
      <div className="choices">
        {all.map(([key, w]) => (
          <button key={key} className={now.wait === w ? "choice active" : "choice"} data-wait={key} aria-pressed={now.wait === w} onClick={() => onChange(w)}>
            <strong>{t(`motion.wait.${key}`)}</strong>
            <small className="muted">{w === 0 ? t("motion.wait.none") : said(w)}</small>
          </button>
        ))}
      </div>
      <label className="motion-slide">
        <span>{t("motion.wait.mine", { time: said(now.wait) })}</span>
        <input type="range" min={0} max={LATEST} step={1} value={now.wait} onChange={(e) => onChange(Number(e.target.value))} />
      </label>
    </>
  );
}

function Backs({ its, now, known, onChange }: { its: Loaded; now: MonMoves; known: string[]; onChange: (back: string) => void }) {
  const poses = its.back.length > 0 ? its.back : its.front;
  return (
    <>
      <p className="muted small">{t("motion.backHelp")}</p>
      <div className="choices motion-cards">
        {[QUIET, ...known.filter((id) => BACKS[id])].map((id) => (
          <button key={id} className={id === now.back ? "choice active" : "choice"} data-behind={id} aria-pressed={id === now.back} onClick={() => onChange(id)}>
            <MonMoving poses={poses} colours={its.drawing.colours} front={backLike(id)} />
            <strong>{nameOf(backLike(id))}</strong>
          </button>
        ))}
      </div>
    </>
  );
}
