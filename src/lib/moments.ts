import type { Choice, Moment, MomentsView, PlayedStory } from "./api";
import { t } from "../i18n";
import { listed } from "./copies";

export const TEAM_MAX = 6;
export const MOVES_MAX = 4;
export const BADGES = 8;
export const AMOUNT_MAX = 999;
export const ITEMS_MAX = 30;
export const MOMENT_NAME_MAX = 40;
export const MONEY_MAX = 999_999;
const COUNTER_MAX = 65_535;

/** The game just as it starts. */
export const AS_IT_IS: Moment = { team: { kind: "usual" } };

const NOTHING: PlayedStory = { flags: {}, vars: {}, items: {}, mons: [], badges: [], money: 0, beaten: [], marks: {} };

/** How the game is after the chapters of a moment. */
export function playedOf(view: MomentsView, until: string | undefined): PlayedStory {
  return view.chapters.find((c) => c.id === until)?.played ?? NOTHING;
}

/** The answers of the steps, with the numbers as they are typed. */
export interface Draft {
  team: "usual" | "none" | "own";
  mates: { species: string; level: string; moves: string[] }[];
  badges: number | null;
  /** `null`: the money the player would have. */
  money: string | null;
  items: { item: string; amount: string }[];
  until: string | null;
  flags: Record<string, boolean>;
  vars: Record<string, string>;
}

export function draftOf(m: Moment): Draft {
  return {
    team: m.team.kind,
    mates: m.team.kind === "own" ? m.team.mons.map((x) => ({ species: x.species, level: String(x.level), moves: x.moves ?? [] })) : [],
    badges: m.badges ?? null,
    money: m.money === undefined || m.money === null ? null : String(m.money),
    items: (m.items ?? []).map((i) => ({ item: i.item, amount: String(i.amount) })),
    until: m.until ?? null,
    flags: m.flags ?? {},
    vars: Object.fromEntries(Object.entries(m.vars ?? {}).map(([name, n]) => [name, String(n)])),
  };
}

const whole = (text: string, min: number, max: number) => /^\d+$/.test(text.trim()) && Number(text) >= min && Number(text) <= max;
export const levelOk = (text: string) => whole(text, 1, 100);
export const amountOk = (text: string) => whole(text, 1, AMOUNT_MAX);
export const moneyOk = (text: string | null) => text === null || whole(text, 0, MONEY_MAX);
export const counterOk = (text: string) => whole(text, 0, COUNTER_MAX);

/** The moment of some answers that are all right. Of the marks and counters, only what is not as the chapters leave it. */
export function momentOf(d: Draft, view: MomentsView): Moment {
  const played = playedOf(view, d.until ?? undefined);
  const flags = Object.entries(d.flags).filter(([name, on]) => on !== (played.flags[name] ?? false));
  const vars = Object.entries(d.vars)
    .map(([name, text]): [string, number] => [name, Number(text)])
    .filter(([name, n]) => n !== (played.vars[name] ?? 0));
  return {
    team: d.team === "own" ? { kind: "own", mons: d.mates.map((m) => ({ species: m.species, level: Number(m.level), ...(m.moves.length ? { moves: m.moves } : {}) })) } : { kind: d.team },
    ...(d.badges === null ? {} : { badges: d.badges }),
    ...(d.money === null ? {} : { money: Number(d.money) }),
    ...(d.items.length ? { items: d.items.map((i) => ({ item: i.item, amount: Number(i.amount) })) } : {}),
    ...(d.until === null ? {} : { until: d.until }),
    ...(flags.length ? { flags: Object.fromEntries(flags) } : {}),
    ...(vars.length ? { vars: Object.fromEntries(vars) } : {}),
  };
}

/** What there is in the project to know the names of things by. */
export interface Known {
  species: Choice[];
  items: Choice[];
}

const nameIn = (list: Choice[], id: string) => list.find((c) => c.id === id)?.name ?? null;

/** A Pokémon, an object or a chapter of the moment is not in the project any more. */
export function somethingGone(m: Moment, view: MomentsView, known: Known): boolean {
  if (m.until && !view.chapters.some((c) => c.id === m.until)) return true;
  if (m.team.kind === "own" && m.team.mons.some((x) => nameIn(known.species, x.species) === null)) return true;
  return (m.items ?? []).some((i) => nameIn(known.items, i.item) === null);
}

const counted = (key: string, n: number) => (n === 0 ? [] : [t(`copias.probar.historia.hecho.${key}${n === 1 ? "Una" : ""}`, { n })]);

/** «2 escenas vistas, un regalo recogido y 3 entrenadores vencidos». */
export function playedLine(p: PlayedStory): string {
  const marks = (kind: string) => Object.entries(p.marks).filter(([name, on]) => on && name.startsWith(`@${kind}:`)).length;
  const flags = Object.values(p.flags).filter(Boolean).length;
  const parts = [...counted("escenas", marks("visto")), ...counted("regalos", marks("dado") + marks("cogido")), ...counted("vencidos", p.beaten.length), ...counted("marcas", flags)];
  return parts.length ? listed(parts) : t("copias.probar.historia.nada");
}

export type Part = "equipo" | "medallas" | "dinero" | "objetos" | "historia" | "marcas";

/** A moment in words, part by part. What is as the game has it is said too, unless `short`. */
export function told(m: Moment, view: MomentsView, known: Known, short = false): { part: Part; text: string }[] {
  const out: { part: Part; text: string }[] = [];
  const say = (part: Part, own: boolean, text: string) => {
    if (own || !short) out.push({ part, text });
  };
  const k = "copias.probar";
  const team = m.team;
  const mates = team.kind === "own" ? team.mons.map((x) => t(`${k}.equipo.uno`, { nombre: nameIn(known.species, x.species) ?? t(`${k}.equipo.yaNo`), n: x.level })) : [];
  say("equipo", team.kind !== "usual", team.kind === "own" ? listed(mates) : t(`${k}.equipo.${team.kind === "none" ? "ninguno" : "toca"}`));
  const n = m.badges;
  say("medallas", n !== undefined, n === undefined ? t(`${k}.medallas.tocan`) : n === 0 ? t(`${k}.medallas.ninguna`) : t(`${k}.medallas.${n === 1 ? "una" : "varias"}`, { n }));
  say("dinero", m.money !== undefined, m.money === undefined ? t(`${k}.bolsa.dineroToca`) : m.money === 0 ? t("journey.noMoney") : t("journey.money", { n: m.money }));
  const items = (m.items ?? []).map((i) => t(`${k}.bolsa.uno`, { nombre: nameIn(known.items, i.item) ?? t(`${k}.equipo.yaNo`), n: i.amount }));
  const given = Object.keys(playedOf(view, m.until).items).length > 0;
  say("objetos", items.length > 0, items.length ? listed(given ? [...items, t(`${k}.bolsa.capitulos`)] : items) : t(`${k}.bolsa.${given ? "soloCapitulos" : "nada"}`));
  const chapter = view.chapters.find((c) => c.id === m.until);
  say("historia", !!m.until, !m.until ? t(`${k}.historia.principio`) : chapter ? t(`${k}.historia.despues`, { nombre: chapter.name }) : t(`${k}.historia.yaNo`));
  const hand = Object.keys(m.flags ?? {}).length + Object.keys(m.vars ?? {}).length;
  if (view.flags.length + view.vars.length > 0) say("marcas", hand > 0, hand === 0 ? t(`${k}.marcas.ninguna`) : t(`${k}.marcas.${hand === 1 ? "una" : "varias"}`, { n: hand }));
  return out;
}
