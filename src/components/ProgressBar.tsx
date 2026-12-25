import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { percent } from "../lib/format";
import { doing, downloaded, shown, stepName, steps, type Task, type Track } from "../lib/progress";
import { useProgress } from "../lib/useProgress";
import { t } from "../i18n";

interface Props {
  task: Task;
  /** Of which project, if it is of one. */
  root?: string;
  /** What is being done, in a few words. */
  title: string;
  /** What the person has to know while it lasts. */
  note?: string;
  /** What it says while nothing is known of how it goes. */
  start?: string;
  /** For the menu, inside of the button of its screen: only how much. */
  small?: boolean;
  children?: ReactNode;
}

/** How something that takes long goes. It is only on screen while it lasts. */
export default function ProgressBar({ task, root, title, note, start, small, children }: Props) {
  const label = useId();
  // The last thing it said stays until whoever asked for it takes the bar away.
  const last = useRef<Track | null>(null);
  const track = useProgress(task, root) ?? last.current;
  last.current = track;
  const n = shown(track);

  // When nothing comes nobody says so: it has to be looked at.
  const [now, setNow] = useState(Date.now);
  const fetching = track?.stage === "fetch";
  useEffect(() => {
    if (!fetching || small) return;
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [fetching, small]);

  const bar = (
    <span className={`bar ${n === null ? "unknown" : track?.blind ? "blind" : ""}`}>
      <i style={n === null ? undefined : { width: `${Math.max(track!.percent!, 1.5)}%` }} />
    </span>
  );
  if (small) {
    return (
      <span className="progress-small">
        {bar}
        {n !== null && <small>{percent(n)}</small>}
      </span>
    );
  }

  const what = track ? doing(track) : (start ?? t("progress.start"));
  return (
    <section className="progress">
      <header>
        <strong id={label}>{title}</strong>
        {n !== null && <b aria-hidden>{percent(n)}</b>}
      </header>
      <div role="progressbar" aria-labelledby={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={n ?? undefined} aria-valuetext={n === null ? what : `${percent(n)}, ${what}`}>
        {bar}
      </div>
      {/* It is read aloud when the stage changes, and not each time the numbers do. */}
      <p role="status">{what}</p>
      {fetching && <p className="muted small">{downloaded(track!, Math.max(now, track!.said)) || "\u00a0"}</p>}
      {children}
      {track && (
        <ol>
          {steps(track).map(({ stage, state }, i) => (
            <li key={stage} className={state} aria-current={state === "now" ? "step" : undefined}>
              <span className="mark" aria-hidden>{state === "done" ? "✓" : i + 1}</span>
              {stepName(task, stage)}
              {state === "done" && <span className="unseen">{t("progress.done")}</span>}
            </li>
          ))}
        </ol>
      )}
      {note && <p className="muted small">{note}</p>}
    </section>
  );
}
