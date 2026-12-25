import { personName, type Auto, type Issue } from "../scene/model";
import type { GameData } from "../lib/api";
import { needsText } from "../lib/things";
import { excerpt } from "../lib/format";
import { t } from "../i18n";

/** What happens in a scene that starts by itself, in a few words. */
export function whatLine(a: Pick<Auto, "does" | "scene">, data: GameData | null = null): string {
  const d = a.does;
  if (!d) return t(a.scene.length > 0 ? "auto.line.blocks" : "auto.line.nothing");
  if (d.kind === "hero") return t(d.name ? "auto.line.heroName" : "auto.line.hero");
  if (d.kind === "stop") return t("cosas.auto.line", { needs: needsText(d.needs, data) });
  const first = d.texts[0]?.replace(/\s+/g, " ").trim() ?? "";
  return t(d.texts.length > 1 ? "auto.line.tellMore" : "auto.line.tell", { text: excerpt(first) });
}

/** When a scene that starts by itself starts, in a few words. */
export function whenLine(a: Pick<Auto, "when" | "once">): string {
  if (a.when.kind === "arrive") return t("auto.line.arrive");
  const times = t(a.once ? "auto.line.once" : "auto.line.always");
  return t(a.when.tiles.length === 1 ? "auto.line.tilesOne" : "auto.line.tiles", { n: a.when.tiles.length, times });
}

/** When it starts and what happens: for the lists of what happens by itself in a place. */
export function autoLine(a: Auto, data: GameData | null = null): string {
  return t("auto.line.whole", { when: whenLine(a), what: whatLine(a, data) });
}

interface Props {
  place: string;
  autos: Auto[];
  data?: GameData | null;
  /** What the last check found wrong in the scenes. */
  issues: Issue[];
  /** What a problem says, in words. */
  issueText: (i: Issue) => string;
  /** `fix`: what is wrong in it, to open where it is mended. */
  onEdit: (auto: Auto, fix?: Issue) => void;
  /** On with one made block by block. */
  onBlocks: (auto: Auto) => void;
  onRemove: (auto: Auto) => void;
}

/** What happens by itself in a place: each thing with when it starts, what it does and what is wrong in it. */
export default function AutoList({ place, autos, data, issues, issueText, onEdit, onBlocks, onRemove }: Props) {
  if (autos.length === 0) return null;
  return (
    <>
      <p className="muted small autos-title">{t("story.autosTitle")}</p>
      <ul className="people autos">
        {autos.map((a) => {
          const wrong = issues.filter((i) => i.map === place && i.auto === a.id);
          return (
            <li key={a.id} className={wrong.length > 0 ? "person wrong" : "person"} data-auto={a.id}>
              <span className="auto-pic" aria-hidden>
                ⚡
              </span>
              <div className="person-text">
                <strong>{personName(a)}</strong>
                <span className="muted">{autoLine(a, data)}</span>
                {wrong.map((i, k) => (
                  <span key={k} className="error-text small">
                    ⚠ {issueText(i)}
                  </span>
                ))}
              </div>
              {!a.does && (
                <button className="small" data-auto-blocks={a.id} onClick={() => onBlocks(a)}>
                  🧩 {t("npc.edit")}
                </button>
              )}
              <button className="small" onClick={() => onEdit(a, wrong[0])}>
                {t("journey.change")}
              </button>
              <button className="small ghost danger" onClick={() => onRemove(a)}>
                {t("story.remove")}
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
