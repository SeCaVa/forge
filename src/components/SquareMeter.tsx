import { useEffect, useRef, useState } from "react";
import { api, type Sheet } from "../lib/api";
import { fromSheet, toSheet } from "../lib/drawings";
import type { Drawing } from "../lib/pixels";
import ErrorBox from "./ErrorBox";
import { t } from "../i18n";

interface Props {
  root: string;
  /** Which of the pictures of the films. */
  id: string;
  now: Drawing;
  /** The drawing as it was opened. */
  was: Drawing;
  /** The squares it takes as it was opened, and the ones that fit. */
  first: [number, number];
  /** The drawing from then on, as one more step. */
  onChange: (d: Drawing) => void;
  /** Whether it fits by now. */
  onFits: (fits: boolean) => void;
}

/** A big picture is made of squares of 8×8, and only so many different ones fit: how many there are, and a way out. */
export default function SquareMeter({ root, id, now, was, first, onChange, onFits }: Props) {
  const [[used, most], setCount] = useState(first);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const told = useRef(onFits);
  told.current = onFits;

  // Once the hand stops: a stroke is not worth a count.
  useEffect(() => {
    const known = (count: [number, number]) => {
      setError(null);
      setCount(count);
      told.current(count[0] <= count[1]);
    };
    if (now === was) return known(first);
    let live = true;
    const wait = window.setTimeout(() => {
      api
        .filmSquares(root, id, toSheet(now))
        .then((count) => live && known(count))
        .catch((e) => live && setError(e));
    }, 350);
    return () => {
      live = false;
      window.clearTimeout(wait);
    };
  }, [root, id, now, was, first]);
  const over = used > most;

  const simplify = async () => {
    setBusy(true);
    setError(null);
    try {
      const made: Sheet = await api.simplifyFilm(root, id, toSheet(now));
      onChange(fromSheet(made));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={over ? "squares over" : "squares"} data-squares={`${used}/${most}`}>
      <h4>{t("draw.squares")}</h4>
      <div className="meter" role="meter" aria-label={t("draw.squares")} aria-valuemin={0} aria-valuemax={most} aria-valuenow={Math.min(used, most)}>
        <i style={{ width: `${Math.min(100, (used / most) * 100)}%` }} />
      </div>
      <p className="small">{t(over ? "draw.squaresOver" : "draw.squaresUsed", { used, most })}</p>
      {over && (
        <button className="small primary" id="draw-simplify" disabled={busy} onClick={() => void simplify()}>
          {t("draw.simplify")}
        </button>
      )}
      <p className="muted small">{t("draw.squaresHelp")}</p>
      <ErrorBox error={error} />
    </div>
  );
}
