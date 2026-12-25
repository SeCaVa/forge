import { bitsOf, partTitle, PLACES, stepsOf, wordsOf, type ChapterId, type Part, type Place } from "../lib/guide";
import { has, t } from "../i18n";
import { PatchFigure, SquaresFigure } from "./GuideFigures";

interface Props {
  chapter: ChapterId;
  part: Part;
  /** There is a project open: its places can be gone to. */
  open: boolean;
  /** «Llévame allí». Not given where going would lose what is being done. */
  onVisit?: (place: Place) => void;
  /** Where its title is said already. */
  bare?: boolean;
}

/** Words with the names of the buttons as they are on screen. */
function Said({ text }: { text: string }) {
  return (
    <>
      {bitsOf(text).map((b, n) =>
        b.button ? (
          <b key={n} className="said-button">
            {b.text}
          </b>
        ) : (
          b.text
        ),
      )}
    </>
  );
}

/** One thing that can be done, told step by step. */
export default function GuidePart({ chapter, part, open, onVisit, bare }: Props) {
  const at = wordsOf(chapter, part.id);
  const steps = stepsOf(part);
  const List = part.list ? "ul" : "ol";
  const text = has(`${at}.text`) ? t(`${at}.text`).split("\n\n") : [];
  return (
    <section className="guide-part" data-part={part.id}>
      {!bare && <h3>{partTitle(chapter, part.id)}</h3>}
      {text.map((p, n) => (
        <p key={n}>
          <Said text={p} />
        </p>
      ))}
      {part.figure === "patch" && <PatchFigure />}
      {part.figure === "squares" && <SquaresFigure />}
      {steps.length > 0 && (
        <List className="guide-steps">
          {steps.map((s) => (
            <li key={s.id} data-step={s.id}>
              <span>
                <Said text={t(`${at}.steps.${s.id}`)} />
              </span>
              {s.go && onVisit && (open || "screen" in PLACES[s.go]) && (
                <button className="small go" data-go={s.go} title={t("guia.ui.goHelp")} onClick={() => onVisit(s.go!)}>
                  {t("guia.ui.go")} →
                </button>
              )}
            </li>
          ))}
        </List>
      )}
      {has(`${at}.tip`) && (
        <p className="guide-tip">
          <strong>{t("guia.ui.tip")}.</strong> <Said text={t(`${at}.tip`)} />
        </p>
      )}
    </section>
  );
}
