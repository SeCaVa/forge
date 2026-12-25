// What is seen behind the ones who fight: where each one comes out, asked in two questions and said in words.
import type { Backdrop, Ground, Spot } from "./api";
import { placeName } from "./places";
import { t } from "../i18n";

export const NAME_MAX = 30;

export interface Where {
  /** None: on any ground. */
  grounds: ReadonlySet<Ground>;
  /** None: in the whole game. */
  places: string[];
}

export const NOWHERE: Where = { grounds: new Set(), places: [] };

/** Each of the grounds in each of the places. */
export function spotsOf({ grounds, places }: Where): Spot[] {
  const on = grounds.size > 0 ? [...grounds].map((ground) => ({ ground })) : [{}];
  return places.length > 0 ? places.flatMap((map) => on.map((g) => ({ map, ...g }))) : on;
}

const key = (s: Spot) => `${s.map ?? ""}/${s.ground ?? ""}`;

/** The names of these, as one says them: «hierba alta, arena y cuevas». */
function list(all: string[]): string {
  return all.length < 2 ? (all[0] ?? "") : t("journey.coverAnd", { list: all.slice(0, -1).join(", "), last: all[all.length - 1] });
}

export const groundName = (g: Ground) => t(`mundo.backdrops.ground.${g}`);

/** Where one comes out, place by place. */
export function whereLines(spots: Spot[]): string[] {
  const places = new Map<string, Spot[]>();
  for (const s of spots) places.set(s.map ?? "", [...(places.get(s.map ?? "") ?? []), s]);
  // The same grounds in several places are said once.
  const said = new Map<string, string[]>();
  for (const [map, its] of places) {
    const grounds = its.some((s) => !s.ground) ? "" : list(its.map((s) => groundName(s.ground!)));
    said.set(`${map ? "in" : "all"}|${grounds}`, [...(said.get(`${map ? "in" : "all"}|${grounds}`) ?? []), map]);
  }
  return [...said].map(([how, maps]) => {
    const [place, grounds] = how.split("|");
    if (place === "all") return grounds ? t("mundo.backdrops.where.ground", { grounds }) : t("mundo.backdrops.where.any");
    const names = maps.length > 4 ? t("mundo.backdrops.where.many", { n: maps.length }) : list(maps.map(placeName));
    return grounds ? t("mundo.backdrops.where.both", { places: names, grounds }) : t("mundo.backdrops.where.place", { places: names });
  });
}

/** The others that would stop coming out somewhere, because this one does from now on. */
export function losers(spots: Spot[], others: Backdrop[]): string[] {
  const mine = new Set(spots.map(key));
  return others.filter((b) => b.spots.some((s) => mine.has(key(s)))).map((b) => b.name);
}
