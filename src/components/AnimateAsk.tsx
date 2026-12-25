import { useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { animated, drawnApart, EFFECTS, FORCES, withPosesAt, type Effect, type Force } from "../lib/animate";
import { oneList, type Drawing, type Pose } from "../lib/pixels";
import { t } from "../i18n";
import { Between, doing, type Moving } from "./MoveTools";
import { Playing, scaleFor } from "./PixelEditor";
import { useModal } from "./useModal";

interface Props extends Moving {
  /** The one the others are made of. */
  first: Pose;
  onUse: (d: Drawing) => void;
  onClose: () => void;
}

/** Room for each one, in screen pixels. */
const ROOM: [number, number] = [128, 128];

/** «Animar»: every way of moving there is, already moving with what the person has drawn. */
export default function AnimateAsk({ now, these, names, moves, look, behind, first, onUse, onClose }: Props) {
  const [force, setForce] = useState<Force>("medium");
  const [effect, setEffect] = useState<Effect | null>(null);
  const back = useModal(onClose);
  const move = useMemo(() => doing(moves, these), [moves, these]);
  const made = useMemo(() => {
    const one = (e: Effect) => animated(now, first, e, force, these.length).map((p, n) => oneList(now, now.poses[these[n]], p));
    return Object.fromEntries(EFFECTS.map((e) => [e, withPosesAt(now, these, one(e))])) as Record<Effect, Drawing>;
  }, [now, these, first, force]);

  return createPortal(
    <div className="modal-back" ref={back} data-browse onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal animate-ask" role="dialog" aria-modal="true" aria-label={t("draw.animate.open")} tabIndex={-1}>
        <header>
          <h2>{t("draw.animate.ask")}</h2>
          <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        <div className="seg" role="group" aria-label={t("draw.animate.force")}>
          {FORCES.map((f) => (
            <button key={f} className={force === f ? "active" : ""} aria-pressed={force === f} data-force={f} onClick={() => setForce(f)}>
              {t(`draw.animate.forces.${f}`)}
            </button>
          ))}
        </div>
        <div className="part-grid effects">
          {EFFECTS.map((e) => (
            <button key={e} className={effect === e ? "active" : ""} aria-pressed={effect === e} data-effect={e} title={t(`draw.animate.effectHelp.${e}`)} onClick={() => setEffect(e)}>
              <span style={{ background: behind }}>
                <Playing drawing={made[e]} move={move} look={look} scale={scaleFor(now, ROOM)} />
              </span>
              <strong>{t(`draw.animate.effect.${e}`)}</strong>
            </button>
          ))}
        </div>
        <Between move={move} these={these} names={names} />
        {drawnApart(now, these, first) && <p className="draw-note small">{t(these.length === 2 ? "draw.animate.replacesOne" : "draw.animate.replaces")}</p>}
        <footer>
          <button className="ghost" onClick={onClose}>
            {t("common.cancel")}
          </button>
          <button className="primary" id="animate-use" disabled={!effect} onClick={() => effect && onUse(made[effect])}>
            {t("draw.animate.use")}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
