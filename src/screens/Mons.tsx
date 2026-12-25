import type { ReactNode } from "react";
import type { Choice, GameData, MonIssue, Monster, MonsView } from "../lib/api";
import { partsOf, usesLine } from "../lib/pokemon";
import { t } from "../i18n";

interface Props {
  /** `null` while it is being read. */
  mons: MonsView | null;
  data: GameData | null;
  onNew: () => void;
  /** `fix`: the problem it is changed for. */
  onEdit: (which: Monster, fix?: string) => void;
  onRemove: (which: Monster) => void;
  /** To draw it by hand. */
  onDraw: (which: Monster) => void;
  /** To say how it moves. */
  onMotion: (which: Monster) => void;
  /** The game's, after the person's. */
  children?: ReactNode;
}

/** What the project does now in «Pokémon nuevos», in words. */
export function monsLine(mons: MonsView): string {
  if (!mons.available) return t("journey.monsMissing");
  const names = mons.pokemon.map((m) => m.name);
  if (names.length === 0) return t("journey.monsNone");
  if (names.length === 1) return t("journey.monsOne", { name: names[0] });
  const said = names.length <= 6 ? names : [...names.slice(0, 5), t("journey.monsMore", { n: names.length - 5 })];
  return t("journey.mons", { n: names.length, list: t("journey.coverAnd", { list: said.slice(0, -1).join(", "), last: said[said.length - 1] }) });
}

const named = (list: Choice[] | undefined, id: string) => list?.find((c) => c.id === id)?.name ?? "";

/** What is wrong with one of the person's Pokémon, in words. */
export const monIssueText = (i: MonIssue): string => t(`pokemon.issue.${i.code}`, { detail: i.detail });

/** The person's own Pokémon: how each looks, what it has of its own, and the way to make one more. */
export default function Mons({ mons, data, onNew, onEdit, onRemove, onDraw, onMotion, children }: Props) {
  if (!mons || !data) return <p className="muted mons">{t("journey.loading")}</p>;
  const full = mons.pokemon.length >= mons.room;
  return (
    <section className="mons">
      <header>
        <div>
          <h2>{t("mons.title")}</h2>
          <p className="lead">{t(mons.pokemon.length === 0 ? "mons.introEmpty" : "mons.intro")}</p>
        </div>
        <button className="primary" id="mon-new" onClick={onNew} disabled={!mons.available || full}>
          + {t("mons.add")}
        </button>
      </header>
      {full && <p className="warn-text">{t("mons.full", { n: mons.room })}</p>}
      <ul className="mon-list">
        {mons.pokemon.map((m) => {
          const face = mons.faces[m.id];
          const wrong = mons.issues.filter((i) => i.id === m.id);
          const parts = [...[...partsOf(m)].map((p) => t(`mons.parts.${p}`)), ...(m.motion ? [t("motion.part")] : [])];
          return (
            <li key={m.id} data-mon={m.id}>
              {face ? <img className="pixel" src={face.front} width={128} height={128} alt="" /> : <span className="mon-blank" />}
              <div>
                <h3>{m.name}</h3>
                <p className="muted small">
                  {t("mons.like", { base: named(data.species, m.base) || t("mons.likeGone") })}
                  {parts.length > 0 && ` ${t("mons.own", { list: parts.length === 1 ? parts[0] : t("journey.coverAnd", { list: parts.slice(0, -1).join(", "), last: parts[parts.length - 1] }) })}`}
                </p>
                <p className="small">
                  {usesLine(mons.uses[m.id], (id) => named(data.species, id))}
                </p>
                {wrong.map((i, n) => (
                  <button key={n} className="link warn-text small" onClick={() => onEdit(m, i.code)}>
                    {monIssueText(i)}
                  </button>
                ))}
              </div>
              <div className="actions">
                <button onClick={() => onEdit(m)}>{t("journey.change")}</button>
                <button data-draw onClick={() => onDraw(m)}>
                  {t("mons.draw")}
                </button>
                <button data-motion onClick={() => onMotion(m)}>
                  {t("motion.open")}
                </button>
                <button className="ghost danger" onClick={() => onRemove(m)}>
                  {t("mons.remove")}
                </button>
              </div>
            </li>
          );
        })}
      </ul>
      {children}
    </section>
  );
}
