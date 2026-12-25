import type { ChangedThing, ProjectCopy, Touched } from "./api";
import { has, t } from "../i18n";
import { pieceName, placeName } from "./places";
import { hourOf, typedNumber } from "./format";

/** Letters of the name of a copy. */
export const COPY_NAME_MAX = 60;

const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

/** «hoy a las 12:40», «ayer a las 9:05», «el lunes a la 1:30», «el 3 de mayo a las 18:00». */
export function when(at: number, now: number = Date.now()): string {
  const d = new Date(at);
  const hour = t(d.getHours() === 1 ? "copias.cuando.laUna" : "copias.cuando.lasHoras", { ...hourOf(d) });
  // Days apart by the calendar; a change of the hour in between makes one of them an hour longer or shorter.
  const days = Math.round((day(new Date(now)) - day(d)) / 86_400_000);
  if (days === 0) return t("copias.cuando.hoy", { hora: hour });
  if (days === 1) return t("copias.cuando.ayer", { hora: hour });
  if (days > 1 && days < 7) return t("copias.cuando.dia", { dia: t(`copias.cuando.dias.${d.getDay()}`), hora: hour });
  const date = { n: d.getDate(), mes: t(`copias.cuando.meses.${d.getMonth()}`), ano: d.getFullYear(), hora: hour };
  return t(d.getFullYear() === new Date(now).getFullYear() ? "copias.cuando.fecha" : "copias.cuando.fechaAno", date);
}

/** What a copy is called: its name, or why Forge made it. */
export function copyTitle(c: ProjectCopy, now?: number): string {
  if (c.name) return c.name;
  if (c.why === "back" && (c.about || c.to)) {
    return t("copias.porque.backTo", { cual: c.about ? t("copias.comillas", { nombre: c.about }) : t("copias.laDe", { cuando: when(c.to!, now) }) });
  }
  if (c.why === "before" && c.about && has(`copias.antes.${c.about}`)) return t(`copias.antes.${c.about}`);
  return t(`copias.porque.${c.why}`);
}

/** «a, b y c». */
export function listed(parts: string[]): string {
  return parts.length < 2 ? parts.join("") : t("copias.y", { lista: parts.slice(0, -1).join(", "), ultimo: parts[parts.length - 1] });
}

/** A kind of thing that has changed, in words. */
export function thingName(kind: string, count = 0): string {
  const key = `copias.cosas.${has(`copias.cosas.${kind}`) ? kind : "game"}`;
  if (count > 0 && has(`${key}Una`)) return t(count === 1 ? `${key}Una` : `${key}Varias`, { n: count });
  return t(key);
}

/** What has changed since a copy, in one line. */
export function touchedLine(c: Pick<ProjectCopy, "same" | "touched">): string {
  if (c.same) return t("copias.igual");
  if (c.touched.length === 0) return t("copias.cambiadoPoco");
  return t("copias.cambiado", { lista: listed(c.touched.map((one: Touched) => thingName(one.kind, one.count))) });
}

export interface Change {
  title: string;
  /** What going back does with each: it goes, it comes back, or it is as it was then. */
  lines: { what: "va" | "vuelve" | "queda"; names: string }[];
}

/** How many names are said before «y 12 más». */
const SAID = 8;

function said(names: string[]): string {
  if (names.length <= SAID + 1) return listed(names);
  return listed([...names.slice(0, SAID), t("copias.mas", { n: names.length - SAID })]);
}

/** A map that is not in the project now has no name on screen: the one of its folder is told, word by word. */
const mapName = (folder: string) => (placeName(folder) === folder ? pieceName(folder) : placeName(folder));

/** What going back to a copy would do, thing by thing. */
export function changesOf(things: ChangedThing[]): Change[] {
  return things.map((one) => {
    const name = one.kind === "maps" ? mapName : (n: string) => n;
    const lines = ([["va", one.new], ["vuelve", one.gone], ["queda", one.changed]] as const)
      .filter(([, names]) => names.length > 0)
      .map(([what, names]) => ({ what, names: said(names.map(name)) }));
    const title = one.place ? t("copias.cosas.peopleDe", { lugar: mapName(one.place) }) : thingName(one.kind);
    return { title: title.charAt(0).toUpperCase() + title.slice(1), lines };
  });
}

export function size(bytes: number): string {
  const mb = bytes / 1024 / 1024;
  if (mb < 0.1) return t("copias.kb", { n: Math.max(1, Math.round(bytes / 1024)) });
  return t("copias.mb", { n: typedNumber(mb.toFixed(mb < 10 ? 1 : 0)) });
}

/** What to say on the screen of the project once it has been opened again: going back changes all there was on it. */
let note: string | null = null;
export const leaveNote = (text: string) => void (note = text);
export const readNote = () => note;
export const clearNote = () => void (note = null);
