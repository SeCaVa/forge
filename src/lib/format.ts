// How each language writes the numbers, the hours and the quotes that go in its texts, and how it puts names in order.
import { language, t } from "../i18n";

const place = () => (language() === "es" ? "es-ES" : "en-US");

/** `12500` → `12.500` or `12,500`; with up to `decimals` decimals, `2.5` → `2,5` or `2.5`. */
export const number = (n: number, decimals = 0): string =>
  // In Spanish four digits go together.
  n.toLocaleString(place(), { maximumFractionDigits: decimals, useGrouping: language() !== "es" || n >= 10_000 });

/** A number to be typed over, `2.5` → `2,5`: only the comma changes, so that it can be read back. */
export const typedNumber = (n: number | string): string => (language() === "es" ? String(n).replace(".", ",") : String(n));

/** `30` → `30 %` or `30%`. */
export const percent = (n: number | string): string => t("format.percent", { n });

/** The beginning of a text, if it is longer than `most` letters: whole words, if any fits. */
export function excerpt(text: string, most = 48): string {
  if (text.length <= most) return text;
  const cut = text.slice(0, most);
  const space = cut.lastIndexOf(" ");
  return `${cut.slice(0, space > most / 2 ? space : most - 1).replace(/[\s,;:]+$/, "")}…`;
}

/** What somebody has written, or the name of something, inside of a sentence: «así» or “like this”. */
export const quoted = (text: string): string => t("format.quoted", { text });

/** `14:05`, that in English is `2:05 PM`: the hour and what follows it. */
export function hourOf(d: Date): { h: number; m: string } {
  const [h, m] = [d.getHours(), String(d.getMinutes()).padStart(2, "0")];
  return language() === "es" ? { h, m } : { h: h % 12 || 12, m: `${m} ${h < 12 ? "AM" : "PM"}` };
}

/** For `sort`: the order of the dictionary. */
export const inOrder = (a: string, b: string): number => a.localeCompare(b, language());
