// The drawings of the game in the sprite editor: what each thing is called and which questions are asked for it.
// Nothing here draws or asks for anything, so it can be tested alone.
import type { Choice, DrawingsView, InFilm, MonPart, NewDrawn, OpenedSheet, Reel, Sheet, SheetMove, SheetPose, Subject } from "./api";
import { nearest, onConsole, ROW, sameColour, type Colour, type Drawing } from "./pixels";
import { has, t } from "../i18n";

/** How the core writes the number of a colour: a letter for each point. */
const DIGITS = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
const NUMBERS = new Map([...DIGITS].map((digit, n) => [digit, n]));
/** What the engine puts before the name of one of the person's own Pokémon. */
const OWN_MON = "SPECIES_FORGE_";

/** A drawing as the core gives it, to draw in it. */
export function fromSheet(s: Sheet): Drawing {
  return {
    width: s.width,
    height: s.height,
    poses: s.poses.map((p) => Uint8Array.from(p, (digit) => NUMBERS.get(digit) ?? 0)),
    // They are shown as the console shows them, and what the person picks is too: only then two that look the same are.
    colours: s.colours.map(onConsole),
    shiny: s.shiny?.map(onConsole) ?? null,
    looks: (s.looks ?? []).map((l) => l.map(onConsole)),
  };
}

/** Which of these lists the drawing is painted with, or -1. */
export const listOf = (d: Drawing, lists: Colour[][]): number => lists.findIndex((l) => sameList(l, d.colours));

const sameList = (a: Colour[], b: Colour[]) => a.length === b.length && a.every((c, i) => i % ROW === 0 || sameColour(onConsole(c), onConsole(b[i])));

/** The drawing as the core takes it. `lists`: the ones its colours have to come from, if it is not free to choose. */
export function toSheet(d: Drawing, lists: Colour[][] = []): Sheet {
  const list = listOf(d, lists);
  return {
    width: d.width,
    height: d.height,
    poses: d.poses.map((p) => Array.from(p, (c) => DIGITS[c]).join("")),
    colours: d.colours,
    ...(d.shiny ? { shiny: d.shiny } : {}),
    ...(d.looks.length > 0 ? { looks: d.looks } : {}),
    ...(list >= 0 ? { list } : {}),
  };
}

/** The drawing with the colours of another list: each point takes the one that is most like the one it had. */
export function inList(d: Drawing, list: Colour[]): Drawing {
  const colours = list.map(onConsole);
  if (sameList(colours, d.colours)) return d;
  const turn = d.colours.map((c, i) => (i === 0 ? 0 : nearest(colours, c)));
  return { ...d, colours, poses: d.poses.map((p) => p.map((c) => turn[c] ?? c)) };
}

/** Whether its colours are not the ones there were. One nobody uses here counts too: another with the same may use it. */
export function repainted(was: Drawing, now: Drawing): boolean {
  const lists: [Colour[] | null, Colour[] | null][] = [
    [was.colours, now.colours],
    [was.shiny, now.shiny],
    ...was.looks.map((l, n): [Colour[], Colour[] | null] => [l, now.looks[n] ?? null]),
  ];
  return lists.some(([a, b]) => !!a && !!b && !sameList(a, b));
}

/** Whether one of these colours is another one, any of the times it is seen. */
export function dyed(was: Drawing, now: Drawing, these: number[]): boolean {
  const all = (d: Drawing) => [d.colours, ...(d.shiny ? [d.shiny] : []), ...d.looks];
  const seen = all(now);
  return all(was).some((list, n) => these.some((i) => !!list[i] && !!seen[n]?.[i] && !sameColour(list[i], seen[n][i])));
}

/** The same thing always gives the same text, to tell one from another. */
export function subjectKey(s: Subject): string {
  if (s.kind === "head" || s.kind === "speech") return `${s.kind}:${s.girl ? "girl" : "boy"}`;
  return `${s.kind}:${s.id}${s.kind === "trainer" && s.behind ? ":behind" : ""}${s.kind === "pokemon" ? `:${s.which}` : ""}`;
}

export const isOwnMon = (id: string) => id.startsWith(OWN_MON);
export const ownMon = (id: string) => OWN_MON + id;

/** They go about on something: they do not walk. */
const RIDING = /_(MACH_BIKE|ACRO_BIKE|BIKE|SURFING|SURF|UNDERWATER)$/;

function doing(p: Pick<SheetPose, "key" | "side">, riding: boolean): string {
  const key = riding && p.key === "go" ? "ride" : p.key;
  const what = has(`draw.pose.${key}`) ? t(`draw.pose.${key}`) : t("draw.pose.other");
  return p.side && has(`draw.side.${p.side}`) ? `${what} ${t(`draw.side.${p.side}`)}` : what;
}

/** What each pose is, in words: «Andando de frente 2». */
export function poseNames(poses: SheetPose[], about?: Subject): string[] {
  const riding = about?.kind === "person" && RIDING.test(about.id);
  const said = poses.map((p) => doing(p, riding));
  // Two that would be called the same are told apart by their order.
  return poses.map((p, i) => {
    const alike = said.filter((s) => s === said[i]).length;
    const n = p.n || (alike > 1 ? said.slice(0, i + 1).filter((s) => s === said[i]).length : 0);
    return n ? `${said[i]} ${n}` : said[i];
  });
}

export function moveNames(moves: SheetMove[], about?: Subject): { name: string; steps: SheetMove["steps"] }[] {
  const riding = about?.kind === "person" && RIDING.test(about.id);
  return moves.map((m) => ({ name: doing(m, riding), steps: m.steps }));
}

const WITH_FEET: ReadonlySet<MonPart> = new Set<MonPart>(["battle", "female", "follow", "follow_female"]);
/** The drawings of the females. */
const HERS: ReadonlySet<MonPart> = new Set<MonPart>(["female", "icon_female", "follow_female"]);

/** Whether what is brought to it stands on the ground, as the rest of its kind do. */
export const stands = (kind: Subject["kind"], which?: MonPart): boolean => kind === "person" || kind === "trainer" || kind === "berry" || (kind === "pokemon" && !!which && WITH_FEET.has(which));

/** Some names, without repeating any: «Bulbasaur, Ivysaur y 3 más». */
export function some(names: string[], most = 4): string {
  const all = [...new Set(names.filter(Boolean))];
  if (all.length <= 1) return all[0] ?? "";
  const [said, left] = all.length <= most ? [all.slice(0, -1), all[all.length - 1]] : [all.slice(0, most), t("drawWizard.more", { n: all.length - most })];
  return t("journey.coverAnd", { list: said.join(", "), last: left });
}

/** What happens to the colors of these: «de el sol» is said «del sol». */
export const coloursOf = (key: string, names: string[]): string => t(key, { list: some(names) }).replace(/ de el /, " del ");

type Named = Pick<Choice, "id" | "name"> & { english?: string | null };

/** Where the names of what can be drawn are. */
export interface Names {
  sprites: Named[];
  species: Named[];
  items: Named[];
  /** The trainers are only known once they have been asked for. */
  trainers: Named[];
  /** The person's own backdrops of the battles. */
  backdrops?: Named[];
}

/** What something with one of these constants is called. Empty if nobody knows. */
export function nameOf(kind: Subject["kind"], id: string, names: Names): string {
  const list: Named[] = { person: names.sprites, trainer: names.trainers, pokemon: names.species, item: names.items, berry: names.items, backdrop: names.backdrops ?? [], film: [], head: [], speech: [] }[kind];
  const known = `drawings.${kind === "film" ? "film" : kind === "berry" ? "berry" : "known"}.${id}`;
  return list.find((c) => c.id === id)?.name ?? (has(known) ? t(known) : "");
}

/** The names of these, without the one that is being drawn: the male and the female of a Pokémon go by the same one. */
export function othersOf(s: Subject, ids: string[], names: Names): string[] {
  const mine = "id" in s ? nameOf(s.kind, s.id, names) : "";
  const its = s.kind === "pokemon" && ids.includes(s.id) ? [t(HERS.has(s.which) ? "drawWizard.draw.itsMale" : "drawWizard.draw.itsFemale")] : [];
  const others = ids.map((id) => nameOf(s.kind, id, names)).filter((n) => n && n !== mine);
  // The ones of the films are not proper names: «Las hojas» in the middle of a sentence is «las hojas», and so it is
  // in English.
  return [...its, ...new Set(s.kind === "film" ? others.map((n) => n.replace(/^(El|La|Los|Las|Lo|The|What) /, (the) => the.toLowerCase())) : others)];
}

/** Whether its colours can be only for it when others share them: then each one goes back on its own too. */
export const asks = (s: Subject): boolean => s.kind === "person" || (s.kind === "pokemon" && WITH_FEET.has(s.which));

/** The rows an image brought for a pose has to have below, to stand where the pose does. */
export function floorOf(d: Drawing, pose: number, o: Pick<OpenedSheet, "poses" | "floors">): number {
  if (o.floors.length > 0) return o.floors[pose] ?? 0;
  const below = (points = new Uint8Array()) => {
    let last = points.length - 1;
    while (last >= 0 && points[last] === 0) last--;
    return last < 0 ? null : d.height - 1 - Math.floor(last / d.width);
  };
  // With nothing drawn in it yet, where another of the same side does.
  const like = o.poses.findIndex((p, n) => p.key === o.poses[pose]?.key && below(d.poses[n]) !== null);
  return below(d.poses[pose]) ?? below(d.poses[like]) ?? 0;
}

/** What each pose is part of: the ones with the same word are one thing that moves. */
export const poseGroups = (poses: SheetPose[]): string[] => poses.map((p) => `${p.key}/${p.side ?? ""}`);

/** The colours that have to stay as they are when these poses are painted anew: the ones of the other poses, the ones the
 * game sets by itself and the ones of whoever shares them. */
export function heldColours(d: Drawing, these: number[], film?: Pick<InFilm, "fixed" | "theirs">): number[] {
  const held = new Set([...(film?.fixed ?? []), ...Object.values(film?.theirs ?? {}).flat()]);
  d.poses.forEach((p, n) => these.includes(n) || p.forEach((c) => held.add(c)));
  return [...held].filter((c) => c > 0).sort((a, b) => a - b);
}

/** What else goes back to how the game came when this one does, in words: the colours it shares. Empty if nothing. */
export function backTakes(s: Subject, o: Pick<OpenedSheet, "recoloured" | "tinted" | "film">, names: Names): string {
  const list = asks(s) || !o.recoloured ? [] : othersOf(s, o.film?.back ?? o.tinted, names);
  if (list.length === 0) return "";
  return coloursOf(isOne(s, list) ? "drawWizard.backTintedOne" : "drawWizard.backTinted", list);
}

/** Who else changes with the colours that are different now, for the ones that cannot have them apart. */
export function alsoDyed(was: Drawing, now: Drawing, o: Pick<OpenedSheet, "tinted" | "film">): string[] {
  const film = o.film;
  if (!film) return repainted(was, now) ? o.tinted : [];
  return o.tinted.filter((id) => dyed(was, now, film.theirs[id] ?? []));
}

/** They are spoken of as one. A single drawing of a film can be of many things: «los rayos», «las hojas grandes». */
export const isOne = (s: Subject, list: string[]): boolean => list.length === 1 && !(s.kind === "film" && /^(los|las) /.test(list[0]));

/** What everything that is planted looks like at first, whatever the berry. */
export const isShared = (id: string) => id === "soil" || id === "sprout";

/** The ones of the films, and the ones of the battles, the menus and the maps. */
export const reelsOf = (view: Pick<DrawingsView, "films">, what: "film" | "world"): Reel[] => view.films.filter((r) => (r.film === "world") === (what === "world"));

/** What is seen first of each part of the films, to know which one it is. */
const FACES: Record<string, string> = {
  pond: "s1_plants",
  ride: "manectric",
  legends: "groudon",
  rayquaza: "rayquaza",
  sea: "sea",
  city: "city_houses",
  game_freak: "gf_logo",
  faces: "s2_gengar",
  duel: "s3_nidorino",
  pokemon: "cr_charizard_1",
  card: "card_front",
};
export const faceOf = (r: Reel): Subject => r.pictures.find((p) => p.id === FACES[r.scene]) ?? r.pictures[0];
export const reelKey = (r: Pick<Reel, "film" | "scene">) => `${r.film}/${r.scene}`;
export const reelName = (r: Pick<Reel, "film" | "scene">) => t(`drawings.scene.${r.film}.${r.scene}`);

/** What the colours of a drawing are called each time it is seen. Empty if they are always the same. */
export function lookNames(d: Drawing, film?: InFilm): string[] {
  if (d.shiny) return [t("draw.usual"), `★ ${t("draw.shiny")}`];
  return d.looks.length > 0 ? (film?.looks ?? []).map((k) => t(`draw.look.${k}`)) : [];
}

/** Which of the drawings of the hero it is, if it is one. */
export function heroPart(s: Subject, view: Pick<DrawingsView, "heroes">): { girl: boolean; key: string } | null {
  const key = subjectKey(s);
  for (const girl of [false, true]) {
    const part = view.heroes[girl ? 1 : 0].find((p) => subjectKey(p.subject) === key);
    if (part) return { girl, key: part.key };
  }
  return null;
}

/** What it is, in words: «Bulbasaur (el icono)», «La protagonista (pescando)». */
export function subjectName(s: Subject, view: Pick<DrawingsView, "heroes" | "films">, names: Names): string {
  const hero = heroPart(s, view);
  if (hero) return t("drawings.partOf", { who: t(hero.girl ? "drawings.girl" : "drawings.boy"), part: t(`drawings.hero.${hero.key}`) });
  if (s.kind === "head" || s.kind === "speech") return t("drawings.partOf", { who: t(s.girl ? "drawings.girl" : "drawings.boy"), part: t(`drawings.hero.${s.kind}`) });
  const name = nameOf(s.kind, s.id, names) || t("drawings.nameless");
  if (s.kind === "pokemon") return t("drawings.partOf", { who: name, part: t(`drawings.mon.${s.which}`) });
  if (s.kind === "berry") return isShared(s.id) ? name : t("drawings.partOf", { who: name, part: t("drawings.growing") });
  if (s.kind === "backdrop") return t("drawings.partOf", { who: name, part: t("drawings.inWorld.backdrops") });
  if (s.kind === "film") {
    const its = view.films.filter((r) => r.pictures.some((p) => p.id === s.id));
    if (its[0]?.film === "world") return t("drawings.partOf", { who: name, part: t(`drawings.inWorld.${its[0].scene}`) });
    const films = new Set(its.map((r) => r.film));
    return t("drawings.partOf", { who: name, part: t(`drawings.inFilm.${films.size > 1 ? "both" : ([...films][0] ?? "intro")}`) });
  }
  return s.kind === "trainer" && s.behind ? t("drawings.partOf", { who: name, part: t("drawings.behind") }) : name;
}

// ---------------------------------------------------------------- the questions

export type What = "pokemon" | "person" | "thing" | "trainer" | "hero" | "item" | "berry" | "film" | "world";
export const WHATS: What[] = ["pokemon", "person", "thing", "trainer", "hero", "item", "berry", "film", "world"];
/** The ones there are in this game. */
export const whatsOf = (view: Pick<DrawingsView, "available" | "berries" | "films">): What[] => WHATS.filter((w) => (w === "thing" ? view.available : w === "berry" ? view.berries.length > 0 : w === "film" || w === "world" ? reelsOf(view, w).length > 0 : true));
/** The ones there can be new ones of. */
export const CAN_BE_NEW: ReadonlySet<What> = new Set<What>(["pokemon", "person", "trainer"]);

export type SpriteStep = "what" | "fresh" | "who" | "part" | "from" | "size" | "draw" | "colours" | "name";

/** Where the editor is opened from. */
export type Start =
  | { kind: "any" }
  /** Straight to the drawing of something. */
  | { kind: "subject"; subject: Subject }
  /** Something of the opening movie or of the credits, or of what is seen in the battles, in the menus and on the maps. */
  | { kind: "films"; what?: "world" }
  /** One of the drawings of this Pokémon. */
  | { kind: "mon"; id: string }
  /** Somebody new. */
  | { kind: "make"; make: NewDrawn };

export interface Asked {
  start: Start["kind"];
  what: What | null;
  fresh: boolean;
  /** How many drawings there are of what has been chosen; 0 if it is not known yet. */
  parts: number;
  /** Somebody new who starts from nothing, and can be of several sizes. */
  sized: boolean;
  /** Its colours have changed, and others have the same ones. */
  shared: boolean;
}

/** The questions, in order. The ones that depend on what has not been answered yet come as they are for most. */
export function stepsOf(a: Asked): SpriteStep[] {
  const fresh = a.start === "make" || (a.start === "any" && a.fresh && !!a.what && CAN_BE_NEW.has(a.what));
  const end: SpriteStep[] = fresh ? ["draw", "name"] : a.shared ? ["draw", "colours"] : ["draw"];
  const from: SpriteStep[] = a.sized ? ["from", "size"] : ["from"];
  const one: SpriteStep[] = a.parts === 1 ? ["who"] : ["who", "part"];
  switch (a.start) {
    case "subject":
      return end;
    case "mon":
      return ["part", ...end];
    case "films":
      return [...one, ...end];
    case "make":
      return [...from, ...end];
    case "any": {
      // What moves by itself has a window of its own.
      if (a.what === "thing") return ["what"];
      const first: SpriteStep[] = a.what && !CAN_BE_NEW.has(a.what) ? ["what"] : ["what", "fresh"];
      // A new Pokémon has a window of its own.
      if (fresh && a.what === "pokemon") return first;
      return fresh ? [...first, ...from, ...end] : [...first, ...one, ...end];
    }
  }
}

/** The colours there are to choose from, said by the editor: none if any will do. */
export function fixedColours(o: Pick<OpenedSheet, "colours" | "film">, names: Names): string | undefined {
  if (o.film?.mon) return t("drawWizard.fixed.mon", { name: nameOf("pokemon", o.film.mon, names) });
  return o.colours === "free" ? undefined : t(`drawWizard.fixed.${o.colours}`);
}
