import { useEffect, useMemo, useState } from "react";
import type { MonBeat } from "../lib/api";
import { beatsOf, COUNTS, LONGEST, MOST, paceOf, RESTS, SPEEDS, stepsOf, unseen, USUAL, WHOLE, type Order, type Pace } from "../lib/loops";
import { seconds, ticksOf } from "../lib/motion";
import type { Drawing } from "../lib/pixels";
import { Playing, PosePicture, scaleFor } from "./PixelEditor";
import { t } from "../i18n";

/** What each press adds to the time of a drawing, or takes from it. */
const PACE = 5;
const said = (ticks: number) => seconds(ticks, t("motion.comma"));

/** A thing going through its drawings, over and over, over the ground of a map. */
function Going({ drawing, beats, room }: { drawing: Drawing; beats: MonBeat[]; room: [number, number] }) {
  const move = useMemo(() => ({ name: "", steps: stepsOf(beats) }), [beats]);
  return <Playing drawing={drawing} move={move} scale={scaleFor(drawing, room)} />;
}

/** «¿Cuántos dibujos tiene su movimiento?»: a pinwheel shows what each number is good for. */
export function CountAsk({ count, onChange }: { count: number; onChange: (count: number) => void }) {
  return (
    <>
      <h3>{t("loop.count.ask")}</h3>
      <p className="muted small">{t("loop.count.help")}</p>
      <div className="choices loop-counts">
        {COUNTS.map((n) => (
          <button key={n} className={n === count ? "choice active" : "choice"} data-count={n} aria-pressed={n === count} onClick={() => onChange(n)}>
            <Pinwheel count={n} />
            <strong>{t(n === 1 ? "loop.count.one" : "loop.count.many", { n })}</strong>
            <small className="muted">{t(`loop.count.for.${n}`)}</small>
          </button>
        ))}
      </div>
    </>
  );
}

/** Four sails that turn in that many steps. */
function Pinwheel({ count }: { count: number }) {
  const [at, setAt] = useState(0);
  useEffect(() => {
    if (count < 2) return;
    const turn = window.setInterval(() => setAt((n) => (n + 1) % count), 720 / count);
    return () => window.clearInterval(turn);
  }, [count]);
  return (
    <svg className="pinwheel" viewBox="-12 -12 24 34" aria-hidden>
      <path d="M-1 0h2v20h-2z" fill="#8a6a4a" />
      <g transform={`rotate(${((at % count) * 90) / count})`}>
        {["#e4572e", "#f2b134", "#4aa3a2", "#5b7fc7"].map((colour, n) => (
          <path key={n} d="M0 0L0 -11L6 -6Z" fill={colour} transform={`rotate(${n * 90})`} />
        ))}
      </g>
      <circle r="1.6" fill="#40352c" />
    </svg>
  );
}

interface Props {
  drawing: Drawing;
  beats: MonBeat[];
  /** Another number of drawings, or the same ones in another order. */
  onChange: (beats: MonBeat[]) => void;
}

/** «¿A qué ritmo se mueve?»: in which order its drawings go, how fast, and whether it rests; or one by one, by hand. */
export default function PaceAsk({ drawing, beats, onChange }: Props) {
  const count = drawing.poses.length;
  const pace = paceOf(beats, count);
  const [mine, setMine] = useState(false);
  const now = pace ?? USUAL;
  const put = (what: Partial<Pace>) => onChange(beatsOf(count, { ...now, ...what }));
  const left = unseen(beats, count);
  const orders: Order[] = ["round", "back"];
  const byHand = mine || !pace;
  return (
    <div className="motion loop">
      <aside className="motion-side">
        <div className="motion-seen">
          <Going drawing={drawing} beats={beats} room={[256, 256]} />
        </div>
        <p className="muted small">{t("loop.pace.sum", { time: said(ticksOf(beats)) })}</p>
      </aside>
      <div className="motion-ask">
        <h3>{t("loop.pace.ask")}</h3>
        <p className="muted small">{t("loop.pace.help")}</p>
        {count > 2 && (
          <div className="motion-ways">
            <span className="label">{t("loop.order.label")}</span>
            <div className="seg">
              {orders.map((o) => (
                <button key={o} className={pace?.order === o ? "active" : ""} data-order={o} aria-pressed={pace?.order === o} onClick={() => put({ order: o })}>
                  {t(`loop.order.${o}`)}
                </button>
              ))}
            </div>
          </div>
        )}
        <div className="choices motion-cards">
          {SPEEDS.map(({ id, ticks }) => (
            <button key={id} className={pace?.ticks === ticks ? "choice active" : "choice"} data-speed={id} aria-pressed={pace?.ticks === ticks} onClick={() => put({ ticks })}>
              <span className="loop-look">
                <Going drawing={drawing} beats={beatsOf(count, { ...now, ticks, rest: 0 })} room={[96, 96]} />
              </span>
              <strong>{t(`loop.speed.${id}`)}</strong>
            </button>
          ))}
        </div>
        <div className="motion-ways">
          <span className="label">{t("loop.rest.label")}</span>
          <div className="seg">
            {RESTS.map(({ id, ticks }) => (
              <button key={id} className={pace?.rest === ticks ? "active" : ""} data-rest={id} aria-pressed={pace?.rest === ticks} onClick={() => put({ rest: ticks })}>
                {t(`loop.rest.${id}`)}
              </button>
            ))}
          </div>
        </div>
        <button className="link" id="loop-mine" data-browse aria-expanded={byHand} onClick={() => setMine(!mine)}>
          {byHand ? "▾" : "▸"} {t("loop.mine")}
        </button>
        {byHand && (
          <>
            <ol className="motion-beats">
              {beats.map((b, i) => (
                <li key={i} data-beat={i}>
                  <button className="beat-pose" aria-label={t("loop.swap")} title={t("loop.swap")} onClick={() => onChange(beats.map((x, j) => (j === i ? { ...x, pose: (x.pose + 1) % count } : x)))}>
                    <PosePicture drawing={drawing} pose={drawing.poses[b.pose]} scale={scaleFor(drawing, [64, 64])} />
                  </button>
                  <small>{t("loop.nth", { n: b.pose + 1 })}</small>
                  <span className="row">
                    <button className="small" aria-label={t("motion.less")} disabled={b.ticks <= 1} onClick={() => onChange(timed(beats, i, b.ticks <= PACE ? 1 : b.ticks - PACE))}>
                      −
                    </button>
                    <b>{said(b.ticks)}</b>
                    <button className="small" aria-label={t("motion.more")} disabled={b.ticks >= LONGEST || ticksOf(beats) >= WHOLE} onClick={() => onChange(timed(beats, i, b.ticks < PACE ? PACE : b.ticks + PACE))}>
                      +
                    </button>
                  </span>
                  <button className="small ghost" disabled={beats.length < 2} onClick={() => onChange(beats.filter((_, j) => j !== i))}>
                    {t("motion.drop")}
                  </button>
                </li>
              ))}
              <li className="beat-more">
                <button id="loop-longer" disabled={beats.length >= MOST || ticksOf(beats) >= WHOLE - 10} onClick={() => onChange([...beats, { pose: left[0] ?? 0, ticks: 10 }])}>
                  + {t("motion.longer")}
                </button>
              </li>
            </ol>
            <p className="muted small">{t("loop.mineHelp")}</p>
          </>
        )}
        {left.length > 0 && <div className="banner warn">{t(left.length === 1 ? "loop.unseenOne" : "loop.unseen", { list: left.map((n) => n + 1).join(", ") })}</div>}
      </div>
    </div>
  );
}

const timed = (beats: MonBeat[], at: number, ticks: number): MonBeat[] => beats.map((b, i) => (i === at ? { ...b, ticks: Math.min(LONGEST, ticks) } : b));
