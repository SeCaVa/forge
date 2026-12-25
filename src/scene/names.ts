// Apart from the blocks, which weigh a lot: this is asked for from screens that have none.
import type { Step } from "./model";

/** Texts and names used by a scene, to suggest them again. */
export function namesIn(steps: Step[], kind: "flag" | "var", out = new Set<string>()): Set<string> {
  for (const s of steps) {
    if (kind === "flag" && s.type === "set_flag") out.add(s.flag);
    if (kind === "var" && s.type === "set_var") out.add(s.var);
    if (s.type === "if") {
      if (kind === "flag" && s.cond.type === "flag") out.add(s.cond.flag);
      if (kind === "var" && s.cond.type === "var") out.add(s.cond.var);
      namesIn(s.then, kind, out);
      namesIn(s.otherwise, kind, out);
    }
    if (s.type === "ask") {
      namesIn(s.yes, kind, out);
      namesIn(s.no, kind, out);
    }
    if (s.type === "choose") for (const o of s.options) namesIn(o.steps, kind, out);
  }
  out.delete("");
  return out;
}
