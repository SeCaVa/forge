import type { Issue } from "../scene/model";
import { issueText, stepText } from "../lib/issues";
import { placeName } from "../lib/places";

/** What is wrong in the scenes, each with where it is. `name`: how the author calls whoever's scene it is. */
export default function IssueList({ issues, name, onOpen }: { issues: Issue[]; name: (i: Issue) => string; onOpen: (i: Issue) => void }) {
  return (
    <ul className="issues">
      {issues.map((i, n) => (
        <li key={n}>
          <button className="link" onClick={() => onOpen(i)}>
            {placeName(i.map)}
            {i.npc || i.auto || i.thing ? ` · ${name(i)}` : ""}
            {i.step ? ` · ${stepText(i.step)}` : ""}: {issueText(i)}
          </button>
        </li>
      ))}
    </ul>
  );
}
