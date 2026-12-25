import { useRef, useState } from "react";
import { api } from "../lib/api";
import { missing, whenText, type BaseLine, type From } from "../lib/base";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import { errorText } from "./ErrorBox";
import GameBoxes from "./GameBoxes";
import { told, useChecked, type Told } from "./useChecked";
import { quoted } from "../lib/format";
import { playerTag } from "../lib/tongue";

/** Other maps where the same is said, told by their name. */
const FEW = 4;

/** Who else says the same: a change is for all of them. */
export function sharedText({ here, maps }: Pick<BaseLine, "here" | "maps">): string | null {
  const said = maps.slice(0, FEW).map(placeName).join("; ");
  const places = maps.length > FEW ? t("base.andMore", { list: said, n: maps.length - FEW }) : said;
  const both = here > 1 && maps.length > 0;
  if (both) return t("base.text.sharedBoth", { n: here - 1, places });
  if (maps.length > 0) return t("base.text.sharedMaps", { places });
  return here > 1 ? t(here === 2 ? "base.text.sharedHereOne" : "base.text.sharedHere", { n: here - 1 }) : null;
}

/** Whether something typed in place of a text of the game can go into it. */
export function useBaseText(root: string, label: string, text: string) {
  const { found, settled } = useChecked(JSON.stringify([label, text]), () => api.baseShow(root, label, text));
  const state: Told = text.trim() === "" ? "wrong" : told(settled, !!found?.problem);
  return { shown: found, state };
}

interface Props {
  line: BaseLine;
  value: string;
  shown: ReturnType<typeof useBaseText>["shown"];
  onChange: (text: string) => void;
  /** What a thing is called. */
  item: (id: string) => string;
  from: From;
}

/** Something the game says, to be changed: it is typed as it is spoken, with a word for what the game fills in. */
export default function BaseTalk({ line, value, shown, onChange, item, from }: Props) {
  const area = useRef<HTMLTextAreaElement>(null);
  const [touched, setTouched] = useState(false);
  const it = line.text;
  if (!it) return null;
  const player = playerTag();
  const tags = it.tags.some((g) => g.tag === player) ? it.tags : [...it.tags, { tag: player, kind: "player" }];
  /** What the game fills in is seen without its braces, but for the player's name, that has one of example. */
  const seen = (l: string) => l.replace(/\{[^{}]+\}/g, (tag) => (tag === player ? tag : tag.slice(1, -1)));
  const lost = missing(value, it.tags);
  const shared = sharedText(line);

  const insert = (tag: string) => {
    const el = area.current;
    const [a, b] = el ? [el.selectionStart, el.selectionEnd] : [value.length, value.length];
    setTouched(true);
    onChange(value.slice(0, a) + tag + value.slice(b));
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(a + tag.length, a + tag.length);
    });
  };

  return (
    <>
      <p className="muted small">{whenText(line.when, item, from)}</p>
      {shared && <div className="banner warn">{shared}</div>}
      <div className="talk-field">
        <div className="talk-pair">
          <div className="talk-type">
            <textarea
              id="base-text"
              ref={area}
              rows={it.word ? 1 : 6}
              autoFocus
              aria-label={t("base.text.ask")}
              value={value}
              onChange={(e) => {
                setTouched(true);
                onChange(e.target.value);
              }}
            />
            <p className="muted small">{t(it.word ? "base.text.wordHelp" : "base.text.help")}</p>
            <div className="base-tags">
              <span className="label small">{t("base.text.tags")}</span>
              {tags.map((g) => (
                <button key={g.tag} className="small" data-tag={g.tag} onClick={() => insert(g.tag)} title={t("base.text.tagHelp")}>
                  <code>{g.tag}</code> {t(`base.tags.${g.kind}`)}
                </button>
              ))}
            </div>
          </div>
          <GameBoxes preview={shown && shown.boxes.length > 0 ? { boxes: shown.boxes.map((lines) => lines.map(seen)), width: 0, bytes: 0, max_bytes: 0, bad_char: null } : null} small />
        </div>
        {value.trim() === "" && <p className="error-text small">{t("talk.empty")}</p>}
        {shown?.problem && value.trim() !== "" && (
          <p className="error-text small">
            {errorText({ code: shown.problem[0], detail: "" })}
            {["base_text_tag", "base_text_char"].includes(shown.problem[0]) && ` ${quoted(shown.problem[1])}`}
          </p>
        )}
        {touched && lost.length > 0 && <p className="muted small">{t("base.text.lost", { list: lost.map((g) => g.tag).join(", ") })}</p>}
      </div>
      {it.changed && (
        <details className="base-was">
          <summary>{t("base.text.was")}</summary>
          <p>{it.original}</p>
        </details>
      )}
    </>
  );
}
