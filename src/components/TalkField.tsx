import { useEffect, useRef } from "react";
import { t } from "../i18n";
import GameBoxes from "./GameBoxes";
import { told, useTextCheck, type Told } from "./useChecked";
import { playerTag } from "../lib/tongue";

interface Props {
  root: string;
  id: string;
  label: string;
  help?: string;
  value: string;
  onChange: (text: string) => void;
  /** Told whether the text can go into the game as it is. */
  onTold: (id: string, state: Told) => void;
  autoFocus?: boolean;
  /** Something to do with this text, next to «nombre del jugador» (remove it, for instance). */
  extra?: React.ReactNode;
}

/** Something a person says: you type it as it is spoken and see the game's message boxes as you go. */
export default function TalkField({ root, id, label, help, value, onChange, onTold, autoFocus, extra }: Props) {
  const { found: preview, settled } = useTextCheck(root, value);
  const area = useRef<HTMLTextAreaElement>(null);
  const report = useRef(onTold);
  report.current = onTold;
  const empty = value.trim() === "";
  const tooLong = preview !== null && preview.bytes > preview.max_bytes;
  const state = empty ? "wrong" : told(settled, preview !== null && (preview.bad_char !== null || tooLong));

  useEffect(() => report.current(id, state), [id, state]);

  // A field that goes away has no problems left.
  useEffect(() => () => report.current(id, "fine"), [id]);

  const insertPlayer = () => {
    const el = area.current;
    const [a, b] = el ? [el.selectionStart, el.selectionEnd] : [value.length, value.length];
    const tag = playerTag();
    onChange(value.slice(0, a) + tag + value.slice(b));
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(a + tag.length, a + tag.length);
    });
  };

  return (
    <div className="talk-field">
      <label htmlFor={id}>{label}</label>
      {help && <p className="muted small">{help}</p>}
      <div className="talk-pair">
        <div className="talk-type">
          <textarea id={id} ref={area} rows={3} autoFocus={autoFocus} value={value} onChange={(e) => onChange(e.target.value)} />
          <div className="talk-tools">
            <button className="small" onClick={insertPlayer}>
              {t("text.player")}
            </button>
            {extra}
          </div>
        </div>
        <GameBoxes preview={preview} small />
      </div>
      {empty && <p className="error-text small">{t("talk.empty")}</p>}
      {preview?.bad_char && <p className="error-text small">{t("text.bad", { c: preview.bad_char })}</p>}
      {tooLong && <p className="error-text small">{t("talk.long")}</p>}
    </div>
  );
}
