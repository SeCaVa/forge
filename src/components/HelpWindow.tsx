import { useState } from "react";
import { createPortal } from "react-dom";
import { chapterTitle, partOf, partTitle, type PartId, type Place } from "../lib/guide";
import { t } from "../i18n";
import GuidePart from "./GuidePart";
import { useModal } from "./useModal";

interface Props {
  about: PartId;
  /** There is a project open. */
  open: boolean;
  /** Not given with a window behind: going anywhere would lose what is being done in it. */
  onVisit?: (place: Place) => void;
  onClose: () => void;
}

/** The bit of the guide that a «?» asked for, on top of what is being done, that waits behind as it was. */
export default function HelpWindow({ about, open, onVisit, onClose }: Props) {
  const back = useModal(onClose);
  const [whole, setWhole] = useState(false);
  const { chapter, part } = partOf(about);
  const title = whole ? chapterTitle(chapter.id) : partTitle(chapter.id, part.id);
  return createPortal(
    <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal help-window" role="dialog" aria-modal="true" aria-label={title} tabIndex={-1}>
        <header>
          <div>
            <small className="muted">
              {chapter.icon} {whole ? t("guia.ui.title") : chapterTitle(chapter.id)}
            </small>
            <h2>{title}</h2>
          </div>
          <button className="ghost" onClick={onClose} aria-label={t("guia.ui.close")}>
            ✕
          </button>
        </header>
        <div className="help-body" key={String(whole)}>
          {(whole ? chapter.parts : [part]).map((p) => (
            <GuidePart key={p.id} chapter={chapter.id} part={p} open={open} onVisit={onVisit} bare={!whole} />
          ))}
        </div>
        <footer>
          {chapter.parts.length > 1 && (
            <button className="ghost" id="help-whole" onClick={() => setWhole(!whole)}>
              {t(whole ? "guia.ui.less" : "guia.ui.whole")}
            </button>
          )}
          <button className="primary" id="help-close" onClick={onClose}>
            {t("guia.ui.close")}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
