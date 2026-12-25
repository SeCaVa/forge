import { useEffect, useRef, useState } from "react";
import GuidePart from "../components/GuidePart";
import { chapters, chapterTitle, look, partTitle, type ChapterId, type PartId, type Place, wordsOf } from "../lib/guide";
import { t } from "../i18n";

/** What is open in the guide. It is kept outside, to find it as it was left. */
export interface Reading {
  chapter: ChapterId;
  /** The part to go to. */
  part?: PartId;
}

interface Props {
  at: Reading;
  onAt: (at: Reading) => void;
  /** The name of the open project, that waits behind as it was. */
  project: string | null;
  onVisit: (place: Place) => void;
  /** Back to the project. */
  onBack: () => void;
}

/** «Guía»: how a game is made, in chapters that follow the order in which it is. It can be read with no project. */
export default function Guide({ at, onAt, project, onVisit, onBack }: Props) {
  const [typed, setTyped] = useState("");
  const top = useRef<HTMLDivElement>(null);
  const all = chapters;
  const n = Math.max(0, all.findIndex((c) => c.id === at.chapter));
  const chapter = all[n];
  const looking = typed.trim() !== "";
  const found = looking ? look(typed) : [];

  // The part that was asked for is in sight; with a chapter, its beginning.
  useEffect(() => {
    const it = at.part ? top.current?.querySelector(`[data-part="${at.part}"]`) : top.current;
    it?.scrollIntoView({ block: "start" });
  }, [at]);

  const go = (to: Reading) => {
    setTyped("");
    onAt({ ...to });
  };

  return (
    <div className="page guide" ref={top}>
      <header className="guide-head">
        <div>
          <h1>{t("guia.ui.title")}</h1>
          <p className="lead">{t("guia.ui.lead")}</p>
        </div>
        {project !== null && (
          <button id="guide-back" onClick={onBack}>
            ← {t("guia.ui.back", { name: project })}
          </button>
        )}
      </header>
      <div className="guide-search">
        <input id="guide-search" type="search" aria-label={t("guia.ui.searchName")} placeholder={t("guia.ui.search")} value={typed} onChange={(e) => setTyped(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setTyped("")} />
        {looking && (
          <button className="ghost" onClick={() => setTyped("")}>
            {t("guia.ui.clear")}
          </button>
        )}
      </div>

      <div className="guide-cols">
        <nav className="guide-index" aria-label={t("guia.ui.index")}>
          {all.map((c, i) => (
            <button key={c.id} className={!looking && c.id === chapter.id ? "active" : ""} aria-current={!looking && c.id === chapter.id ? "page" : undefined} data-chapter={c.id} onClick={() => go({ chapter: c.id })}>
              <span aria-hidden>{i + 1}</span> {chapterTitle(c.id)}
            </button>
          ))}
        </nav>

        {looking ? (
          <div className="guide-found" role="status">
            <p className="muted">{found.length === 0 ? t("guia.ui.none", { typed: typed.trim() }) : t(found.length === 1 ? "guia.ui.foundOne" : "guia.ui.found", { n: found.length })}</p>
            {found.map((f) => (
              <button key={f.part} className="choice" data-found={f.part} onClick={() => go({ chapter: f.chapter, part: f.part })}>
                <strong>{partTitle(f.chapter, f.part)}</strong>
                <small className="muted">{f.bit}</small>
                <small className="muted from">{chapterTitle(f.chapter)}</small>
              </button>
            ))}
          </div>
        ) : (
          <article className="guide-chapter" data-chapter-open={chapter.id}>
            <h2>
              {chapter.icon} {chapterTitle(chapter.id)}
            </h2>
            <p className="lead">{t(`${wordsOf(chapter.id)}.lead`)}</p>
            {project === null && <p className="muted small">{t("guia.ui.noProject")}</p>}
            {chapter.parts.map((p) => (
              <GuidePart key={p.id} chapter={chapter.id} part={p} open={project !== null} onVisit={onVisit} />
            ))}
            <footer>
              {n > 0 && (
                <button className="ghost" id="guide-previous" onClick={() => go({ chapter: all[n - 1].id })}>
                  ← {t("guia.ui.previous", { chapter: chapterTitle(all[n - 1].id) })}
                </button>
              )}
              {n < all.length - 1 && (
                <button className="primary" id="guide-next" onClick={() => go({ chapter: all[n + 1].id })}>
                  {t("guia.ui.next", { chapter: chapterTitle(all[n + 1].id) })} →
                </button>
              )}
            </footer>
          </article>
        )}
      </div>
    </div>
  );
}
