import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import { t } from "../i18n";
import type { Preview } from "../scene/model";
import GameBoxes from "./GameBoxes";
import { useModal } from "./useModal";
import { playerTag } from "../lib/tongue";

interface Props {
  root: string;
  value: string;
  onDone: (text: string) => void;
  onClose: () => void;
}

/** Dialogue editor with a live view of the game's message boxes. */
export default function TextEditor({ root, value, onDone, onClose }: Props) {
  const [text, setText] = useState(value);
  const [preview, setPreview] = useState<Preview | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const asking = useRef(false);

  /** Closes without «Cancelar» having been pressed: it may have been by mistake. */
  const leave = async () => {
    if (asking.current) return;
    asking.current = true;
    const sure = text === value || (await confirmAsk(t("text.leaveAsk")));
    asking.current = false;
    if (sure) onClose();
  };
  const back = useModal(() => void leave());

  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      api
        .textPreview(root, text)
        .then((p) => live && setPreview(p))
        .catch(() => live && setPreview(null));
    }, 200);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [root, text]);

  const insertPlayer = () => {
    const el = area.current;
    const [a, b] = el ? [el.selectionStart, el.selectionEnd] : [text.length, text.length];
    const tag = playerTag();
    setText(text.slice(0, a) + tag + text.slice(b));
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(a + tag.length, a + tag.length);
    });
  };

  const tooLong = preview !== null && preview.bytes > preview.max_bytes;

  return createPortal(
    <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && leave()}>
      <div className="modal text-editor" role="dialog" aria-modal="true" aria-label={t("text.title")} tabIndex={-1}>
        <header>
          <h2>{t("text.title")}</h2>
          <button className="ghost" onClick={leave} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        <p className="muted small">{t("text.help")}</p>
        <textarea
          ref={area}
          rows={5}
          autoFocus
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
            e.preventDefault();
            onDone(text);
          }}
        />
        <div className="row">
          <button onClick={insertPlayer}>{t("text.player")}</button>
          {preview && (
            <span className={tooLong ? "error-text" : "muted"}>
              {t(preview.boxes.length === 1 ? "text.box" : "text.boxes", { n: preview.boxes.length })} · {t("text.bytes", { n: preview.bytes, max: preview.max_bytes })}
            </span>
          )}
        </div>
        {preview?.bad_char && <p className="error-text">{t("text.bad", { c: preview.bad_char })}</p>}
        <h3>{t("text.preview")}</h3>
        <GameBoxes preview={preview} />
        <footer>
          <button className="ghost" onClick={onClose}>
            {t("common.cancel")}
          </button>
          <button className="primary" onClick={() => onDone(text)}>
            {t("text.ok")}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
