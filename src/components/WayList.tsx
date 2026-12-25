import type { MapIssue } from "../lib/api";
import { placeName } from "../lib/places";
import { has, t } from "../i18n";

/** What is wrong with a door or a connection, said by where it is and where it leads. */
export function wayText({ code, x, y, side, to }: MapIssue): string {
  const where = side && has(`map_issues.side.${side}`) ? t(`map_issues.side.${side}`) : "";
  return t(`map_issues.${code}`, { x: x ?? "?", y: y ?? "?", side: where, to: placeName(to) });
}

/** The doors and connections of the project that lead nowhere, each with the way to its map. */
export default function WayList({ ways, onOpen }: { ways: MapIssue[]; onOpen: (i: MapIssue) => void }) {
  return (
    <ul className="issues">
      {ways.map((i, n) => (
        <li key={n}>
          <button className="link" onClick={() => onOpen(i)}>
            {placeName(i.map)}: {wayText(i)}
          </button>
        </li>
      ))}
    </ul>
  );
}
