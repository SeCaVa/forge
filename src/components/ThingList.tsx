import type { GameData } from "../lib/api";
import { BALL, countsText, counted, stands, thingAt, thingKind, thingLine, THING_ICON } from "../lib/things";
import type { Issue, Npc, Thing } from "../scene/model";
import { t } from "../i18n";

interface Props {
  place: string;
  /** How much there is of everything is already said above. */
  untitled?: boolean;
  things: Thing[];
  /** The people of the place: shops are counted among them. */
  people: Npc[];
  data: GameData | null;
  /** Pictures of what stands on the maps, by sprite. */
  pictures: Record<string, string>;
  /** What the last check found wrong in the scenes. */
  issues: Issue[];
  issueText: (i: Issue) => string;
  /** `fix`: what is wrong in it, to open where it is mended. */
  onEdit: (it: Thing, fix?: Issue) => void;
  /** On with one that is made block by block. */
  onBlocks: (it: Thing) => void;
  onRemove: (it: Thing) => void;
}

/** What there is to look at and to pick up in a place, with what is wrong in it, and how much of everything there is. */
export default function ThingList({ place, untitled, things, people, data, pictures, issues, issueText, onEdit, onBlocks, onRemove }: Props) {
  const counts = countsText(counted(things, people));
  if (!counts) return null;
  return (
    <>
      {!untitled && (
        <p className="muted small autos-title" data-counts={place}>
          {t("cosas.count.here", { what: counts })}
        </p>
      )}
      {things.length > 0 && (
        <ul className="people autos things">
          {things.map((it) => {
            const wrong = issues.filter((i) => i.map === place && i.thing === it.id);
            return (
              <li key={it.id} className={wrong.length > 0 ? "person wrong" : "person"} data-thing={it.id}>
                <ThingPicture it={it} pictures={pictures} />
                <div className="person-text">
                  <strong>{thingAt(it)}</strong>
                  <span className="muted">{thingLine(it, data)}</span>
                  {wrong.map((i, k) => (
                    <span key={k} className="error-text small">
                      ⚠ {issueText(i)}
                    </span>
                  ))}
                </div>
                {!it.does && (
                  <button className="small" data-thing-blocks={it.id} onClick={() => onBlocks(it)}>
                    🧩 {t("npc.edit")}
                  </button>
                )}
                <button className="small" onClick={() => onEdit(it, wrong[0])}>
                  {t("journey.change")}
                </button>
                <button className="small ghost danger" onClick={() => onRemove(it)}>
                  {t("story.remove")}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

/** How a thing is seen: as the drawing it stands on the map with, or as a sign of what it is. */
function ThingPicture({ it, pictures }: { it: Thing; pictures: Record<string, string> }) {
  const seen = stands(it) ? pictures[spriteOf(it)] : undefined;
  return (
    <span className={seen ? "person-pic" : "auto-pic"} aria-hidden>
      {seen ? <img className="pixel" src={seen} alt="" /> : THING_ICON[thingKind(it)]}
    </span>
  );
}

/** The drawing of an object that is seen. */
export function spriteOf(it: Pick<Thing, "does">): string {
  return (it.does?.kind === "item" && it.does.sprite) || BALL;
}
