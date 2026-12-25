import { createPortal } from "react-dom";
import { THING_ICON, type ThingKind } from "../lib/things";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import HelpMark from "./HelpMark";
import { useModal } from "./useModal";

export type Addable = "person" | "thing" | ThingKind;

interface Props {
  map: string;
  /** Somebody can be put too: not where there is a button for that already. */
  person?: boolean;
  /** Something that moves by itself, drawn by the person. */
  moving?: boolean;
  onPick: (what: Addable) => void;
  onClose: () => void;
}

/** «¿Qué quieres poner aquí?»: the first question of anything that is put on a map. */
export default function AddAsk({ map, person, moving, onPick, onClose }: Props) {
  const back = useModal(onClose);
  const all: [Addable, string][] = [...(person ? ([["person", "🧍"]] as [Addable, string][]) : []), ...(["sign", "item", "pc", "look"] as ThingKind[]).map((k): [Addable, string] => [k, THING_ICON[k]]), ...(moving ? ([["thing", "🎏"]] as [Addable, string][]) : [])];
  return createPortal(
    <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal add-ask" role="dialog" aria-modal="true" aria-label={t("cosas.add.ask", { map: placeName(map) })} tabIndex={-1}>
        <header>
          <h2>{t("cosas.add.ask", { map: placeName(map) })}</h2>
          <HelpMark about="things" />
          <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        <div className="choices">
          {all.map(([what, icon]) => (
            <button key={what} className="choice" data-add={what} onClick={() => onPick(what)}>
              <strong>
                {icon} {t(`cosas.add.${what}`)}
              </strong>
              <small className="muted">{t(`cosas.add.${what}Help`)}</small>
            </button>
          ))}
        </div>
      </div>
    </div>,
    document.body,
  );
}
