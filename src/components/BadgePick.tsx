import { badgeBrings } from "../lib/things";
import type { Badge } from "../lib/api";
import { t } from "../i18n";

interface Props {
  badges: Badge[] | null;
  value: number;
  onPick: (n: number) => void;
  /** Who gives each badge already, by its number. */
  given?: Record<number, string>;
  /** Tells what the chosen one lets the player do. */
  brings?: boolean;
}

/** The eight badges of the game, as its trainer card shows them. */
export default function BadgePick({ badges, value, onPick, given = {}, brings }: Props) {
  const chosen = badges?.find((b) => b.number === value);
  return (
    <>
      <div className="badges">
        {[1, 2, 3, 4, 5, 6, 7, 8].map((n) => {
          const picture = badges?.find((b) => b.number === n)?.imagen;
          return (
            <button key={n} className={n === value ? "active" : ""} data-badge={n} onClick={() => onPick(n)} title={given[n] && t("cosas.badge.given", { n, name: given[n] })}>
              {picture ? <img className="pixel" src={picture} alt="" /> : <span aria-hidden>🏅</span>}
              <span>{t("cosas.badge.one", { n })}</span>
              {given[n] && <small className="muted">{given[n]}</small>}
            </button>
          );
        })}
      </div>
      {brings && chosen && (
        <div className="banner info badge-brings">
          <strong>{t("cosas.badge.brings", { n: value })}</strong>
          <ul className="issues">
            {badgeBrings(chosen).map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </div>
      )}
      {given[value] && <div className="banner warn">{t("cosas.badge.given", { n: value, name: given[value] })}</div>}
    </>
  );
}
