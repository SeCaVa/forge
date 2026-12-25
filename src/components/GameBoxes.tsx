import type { Preview } from "../scene/model";
import { t } from "../i18n";
import { playerTag } from "../lib/tongue";

/** A text in the game's message boxes, with a name of example where the player's own will be. */
export default function GameBoxes({ preview, small }: { preview: Preview | null; small?: boolean }) {
  const name = t("text.someName");
  const player = playerTag();
  return (
    <div className={small ? "gba-boxes small" : "gba-boxes"} aria-label={t("text.preview")}>
      {preview?.boxes.map((lines, i) => (
        <div key={i} className="gba-box">
          {lines.map((l, j) => (
            <div key={j} className={j >= 2 ? "scrolled" : ""}>
              {l.replaceAll(player, name) || "\u00a0"}
            </div>
          ))}
        </div>
      ))}
      {preview?.boxes.some((lines) => lines.some((l) => l.includes(player))) && <p className="muted small">{t("text.someNameHelp", { name })}</p>}
    </div>
  );
}
