import type { Issue } from "../scene/model";
import { has, t } from "../i18n";

/** What is wrong, in words. */
export function issueText(i: Issue): string {
  // What is wrong with shops, badges and things has its words apart.
  const key = has(`cosas.issue.${i.code}`) ? `cosas.issue.${i.code}` : `scene.issue.${i.code}`;
  return t(key, { detail: i.detail });
}

/** "3.yes.1" → "Paso 3 › sí › 1"; in someone made step by step, "texts.2" → "lo que dice › 2". */
export function stepText(path: string): string {
  const parts = path.split(".").map((p) => (/^\d+$/.test(p) ? p : t(has(`cosas.path.${p}`) ? `cosas.path.${p}` : `scene.path.${p}`)));
  return /^\d/.test(path) ? t("scene.step", { n: parts.join(" › ") }) : parts.join(" › ");
}
