import { useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { finder } from "../lib/search";
import { t } from "../i18n";
import Listen from "./Listen";
import { useModal } from "./useModal";
import { quoted } from "../lib/format";

export interface PickItem {
  id: string;
  name: string;
  hint?: string;
  image?: string;
}

interface Props {
  title: string;
  items: PickItem[];
  value: string;
  onPick: (id: string) => void;
  onClose: () => void;
  /** Lets the user type a new value (names of marks and counters). */
  free?: { help: string };
  /** What can be heard before choosing it: brings the sound of one of them. */
  listen?: (id: string) => Promise<string>;
  /** Grid of pictures instead of a list (sprites). */
  grid?: boolean;
}

const LIMIT = 300;

/** Searchable list in a modal window. */
export default function Picker({ title, items, value, onPick, onClose, free, listen, grid }: Props) {
  const [query, setQuery] = useState("");
  const back = useModal(onClose);

  const shown = useMemo(() => {
    const found = finder(query);
    const all = items.filter((i) => found(i.name, i.hint, i.id));
    return { list: all.slice(0, LIMIT), total: all.length };
  }, [items, query]);

  const typed = query.trim();
  const canCreate = free && typed !== "" && !items.some((i) => i.id === typed);

  return createPortal(
    <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal picker" role="dialog" aria-modal="true" aria-label={title} tabIndex={-1}>
        <header>
          <h2>{title}</h2>
          <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        {free && <p className="muted small">{free.help}</p>}
        <input
          autoFocus
          placeholder={free ? t("picker.newName") : t("picker.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            // The key ends here: what takes the keyboard when this closes would be pressed with it.
            e.preventDefault();
            if (canCreate) onPick(typed);
            // Without anything typed, the first one is nobody's choice.
            else if (typed !== "" && shown.list.length > 0) onPick(shown.list[0].id);
          }}
        />
        {canCreate && (
          <button className="primary create" onClick={() => onPick(typed)}>
            {t("picker.use")} {quoted(typed)}
          </button>
        )}
        <div className={grid ? "pick-grid" : "pick-list"}>
          {shown.list.map((i) => {
            const choose = (
              <button key={i.id} className={i.id === value ? "active" : ""} onClick={() => onPick(i.id)} title={i.hint ? `${i.name} · ${i.hint}` : i.name}>
                {i.image && <img className="pixel" src={i.image} alt="" />}
                <span>{i.name}</span>
                {!grid && i.hint && <small className="muted">{i.hint}</small>}
              </button>
            );
            if (!listen) return choose;
            return (
              <div key={i.id} className="pick-heard">
                {i.id !== "" ? <Listen id={i.id} name={i.name} get={() => listen(i.id)} /> : <span className="listen-gap" />}
                {choose}
              </div>
            );
          })}
        </div>
        <p className="muted small">
          {t(shown.total === 1 ? "picker.one" : "picker.count", { n: shown.total })}
          {shown.total > LIMIT && ` · ${t("picker.more")}`}
        </p>
      </div>
    </div>,
    document.body,
  );
}
