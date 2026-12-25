import HelpMark from "../components/HelpMark";
import type { MapEntry, StoryView } from "../lib/api";
import { doneOf, FIRST_STEPS } from "../lib/firstSteps";
import { openGuide, type Place } from "../lib/guide";
import { t } from "../i18n";

interface Props {
  maps: MapEntry[];
  story: StoryView | null;
  /** The game has been tried once, and it started. */
  tried: boolean;
  onVisit: (place: Place) => void;
  /** Never to be seen again. */
  onClose: () => void;
}

/** «Empieza por aquí», on top of the route of the first project. */
export default function FirstSteps({ maps, story, tried, onVisit, onClose }: Props) {
  const done = doneOf(maps, story, tried);
  const n = FIRST_STEPS.filter((s) => done[s.id]).length;
  const all = n === FIRST_STEPS.length;
  /** The first that is still to be done: the one that stands out. */
  const next = FIRST_STEPS.find((s) => !done[s.id])?.id;
  return (
    <section className="first-steps" aria-label={t("guia.first.title")}>
      <header>
        <div>
          <h2>{t(all ? "guia.first.all" : "guia.first.title")}</h2>
          <p className="muted">{t(all ? "guia.first.allHelp" : "guia.first.lead")}</p>
        </div>
        <span className="muted small">{t("guia.first.count", { n, total: FIRST_STEPS.length })}</span>
        <button className="ghost small" id="first-close" onClick={onClose}>
          {t(all ? "guia.first.finish" : "guia.first.close")}
        </button>
      </header>
      <ol>
        {FIRST_STEPS.map((s, i) => (
          <li key={s.id} className={done[s.id] ? "done" : s.id === next ? "now" : ""} data-first={s.id} data-done={done[s.id]}>
            <span className="first-mark" role="img" aria-label={t(done[s.id] ? "guia.first.done" : "guia.first.todo")}>
              {done[s.id] ? "✓" : i + 1}
            </span>
            <div>
              <strong>
                {t(`guia.first.steps.${s.id}.name`)} <HelpMark about={s.part} />
              </strong>
              <small className="muted">{t(`guia.first.steps.${s.id}.help`)}</small>
            </div>
            {!done[s.id] && (
              <button className={s.id === next ? "primary small" : "small"} data-go={s.place} onClick={() => onVisit(s.place)}>
                {t("guia.ui.go")} →
              </button>
            )}
          </li>
        ))}
      </ol>
      {all && (
        <button className="primary" onClick={() => openGuide()}>
          {t("guia.first.guide")}
        </button>
      )}
    </section>
  );
}
