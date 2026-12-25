// «Guía»: which chapters there are, in the order in which a game is made, and where each step takes. The words
// are in src/locales/guia.<language>.json, that says the buttons as [[key]]: whoever reads sees the button as it
// is called on screen, whatever it is called by then.
import { has, t } from "../i18n";
import { plain } from "./search";
import type { Section } from "./sections";

/**
 * Where «Llévame allí» goes: a screen of Forge or one of the open project and, there, what is pointed at: the first
 * of `point` that is on screen. The ones after it are what has to be done before (a chapter, for somebody to be put
 * in it). `map`: with a map open, one of the person's if none is; and if it is `menu`, with «Este mapa» open too.
 */
export type Going = { point: readonly string[] } & ({ screen: "home" | "setup" | "settings" } | { section: Section; map?: true | "menu" });

const inStory = (first: string): Going => ({ section: "story", point: [first, "[data-add-place]", "#chapter-first"] });
const inMap = (first: string, map: true | "menu" = true): Going => ({ section: "maps", map, point: [first, "#map-find"] });
const stage = (id: string): Going => ({ section: "route", point: [`[data-stage="${id}"] .primary`, `[data-stage="${id}"]`] });

export const PLACES = {
  home: { screen: "home", point: ["#project-new"] },
  setup: { screen: "setup", point: ["#setup-go", "#setup-look"] },
  settings: { screen: "settings", point: [] },
  emulator: { screen: "settings", point: ['[data-setting="emulator_path"]'] },
  log: { screen: "settings", point: ['[data-setting="log"]'] },
  route: { section: "route", point: [] },
  cover: stage("title"),
  menus: stage("menus"),
  rules: stage("rules"),
  speech: stage("speech"),
  start: stage("start"),
  trainers: { section: "route", point: ["#open-trainers"] },
  share: { section: "route", point: ['[data-stage="share"]'] },
  words: { section: "route", point: ["#open-words"] },
  trainerClass: { section: "route", point: ["#open-class"] },
  backdrop: { section: "route", point: ["#open-backdrop"] },
  worldArt: { section: "route", point: ["#open-world-drawings"] },
  copies: { section: "route", point: ["#open-copies"] },
  chapter: { section: "story", point: ["#chapter-first", "#chapter-add"] },
  person: inStory("[data-add-person]"),
  auto: inStory("[data-add-auto]"),
  thing: inStory("[data-add-thing]"),
  newMap: { section: "maps", point: ["#map-new"] },
  doors: inMap("#door-open", "menu"),
  connect: inMap("#connect-open", "menu"),
  resize: inMap("#resize-open", "menu"),
  wild: inMap("#wild-open", "menu"),
  place: inMap("#place-open", "menu"),
  base: inMap("#base-open", "menu"),
  paint: inMap("#paint-open"),
  testHere: inMap("#test-here"),
  mon: { section: "mons", point: ["#mon-new"] },
  gameMon: { section: "mons", point: ["#game-mon-change"] },
  dexOrder: { section: "mons", point: ["#dex-order"] },
  move: { section: "things", point: ["#move-new"] },
  item: { section: "things", point: ["#item-new"] },
  drawing: { section: "drawings", point: ["#draw-new"] },
  motion: { section: "drawings", point: ["#motion-new"] },
  loop: { section: "drawings", point: ["#loop-new"] },
  drawn: { section: "drawings", point: [] },
  song: { section: "sounds", point: ["#song-new"] },
  battleMusic: { section: "sounds", point: ["#battle-music"] },
  cry: { section: "sounds", point: ["#cry-new"] },
} satisfies Record<string, Going>;

export type Place = keyof typeof PLACES;

/** The name of its words and, if it can be done somewhere, where. */
type Step = string | readonly [string, Place];

interface PartShape {
  id: string;
  /** A drawing before the steps. */
  figure?: "patch" | "squares";
  /** Its steps are things to choose from, and not one after another. */
  list?: true;
  steps?: readonly Step[];
}
interface ChapterShape {
  id: string;
  icon: string;
  parts: readonly PartShape[];
}

export const CHAPTERS = [
  {
    id: "start",
    icon: "🌱",
    parts: [
      { id: "hackrom", figure: "patch" },
      { id: "need", steps: [["pc", "setup"], ["emulator", "emulator"], ["rom", "settings"]] },
      { id: "project", steps: [["new", "home"], "ask", "wait"] },
      { id: "around", steps: [["route", "route"], "sections", "top", "wizard", "asGame", "help"], list: true },
    ],
  },
  {
    id: "town",
    icon: "🏡",
    parts: [
      { id: "town", steps: [["chapter", "chapter"], "where", "name", "tiles", "copy", "make"] },
      { id: "begin", steps: [["open", "start"], "where", "carry", "save"] },
      { id: "firstTry", steps: [["test", "share"], "play"] },
      { id: "paint", steps: [["open", "paint"], "piece", "put", "undo"] },
      { id: "doors", steps: [["inside", "newMap"], ["join", "doors"], "press"] },
      { id: "road", steps: [["make", "newMap"], ["join", "connect"], "place"] },
      { id: "name", steps: [["open", "place"], "what"] },
      { id: "map", list: true, steps: [["paint", "paint"], "put", ["test", "testHere"], ["doors", "doors"], ["connect", "connect"], ["resize", "resize"], ["wild", "wild"], ["place", "place"], ["base", "base"], "remove"] },
    ],
  },
  {
    id: "people",
    icon: "💬",
    parts: [
      { id: "talk", steps: [["open", "person"], "where", "name", "does", "write", "save"] },
      { id: "gifts", list: true, steps: ["item", "pokemon", "heal"] },
      { id: "alone", steps: [["open", "auto"], "when", "what", "save"] },
      { id: "theirs", steps: [["open", "base"], "pick", "change"] },
      { id: "scenes", steps: [["open", "person"], "drag", "order", "once", "check"] },
      { id: "story", steps: [["chapter", "chapter"], "place", "order"] },
    ],
  },
  {
    id: "fights",
    icon: "⚔️",
    parts: [
      { id: "trainer", steps: [["open", "person"], "does", "team", "words", "when"] },
      { id: "leader", steps: [["make", "person"], "prize", "badge"] },
      { id: "guard", steps: [["open", "person"], "needs", "spot"] },
      { id: "wild", steps: [["open", "wild"], "where", "who"] },
      { id: "gameTrainers", steps: [["open", "trainers"], "pick"] },
    ],
  },
  {
    id: "shops",
    icon: "🛒",
    parts: [
      { id: "shop", steps: [["open", "person"], "goods", "when"] },
      { id: "things", steps: [["open", "thing"], "what", "where"] },
      { id: "item", steps: [["open", "item"], "does", "rest", "use"] },
      { id: "move", steps: [["open", "move"], "like", "parts", "teach"] },
    ],
  },
  {
    id: "creatures",
    icon: "✨",
    parts: [
      { id: "mon", steps: [["open", "mon"], "base", "look", "parts", "make"] },
      { id: "meet", list: true, steps: [["wild", "wild"], ["gift", "person"], ["team", "person"], ["first", "start"]] },
      { id: "gameMon", steps: [["open", "gameMon"], "pick", "back"] },
      { id: "dexOrder", steps: [["open", "dexOrder"], "who", "list"] },
    ],
  },
  {
    id: "drawing",
    icon: "🎨",
    parts: [
      { id: "draw", steps: [["open", "drawing"], "what", "who", "paint", "save"] },
      { id: "motion", steps: [["open", "motion"], "poses", "does", "wait", "back"] },
      { id: "loop", steps: [["open", "loop"], "count", "draw", "pace", "put"] },
      { id: "inPlace", list: true, steps: [["piece", "paint"], ["cover", "cover"], ["scene", "cover"]] },
      { id: "bring", steps: ["bring", "poses", "out"] },
      { id: "back", steps: [["open", "drawn"], "original"] },
    ],
  },
  {
    id: "ownMaps",
    icon: "🗺",
    parts: [
      { id: "piece", figure: "squares", steps: [["open", "paint"], "pick", "walk", "add"] },
      { id: "whole", steps: [["new", "newMap"], "kind", "name", "floor"] },
      { id: "alive", list: true, steps: ["moves", "edges", "does"] },
      { id: "border", steps: [["open", "paint"], "pick", "put"] },
    ],
  },
  {
    id: "opening",
    icon: "🎬",
    parts: [
      { id: "cover", steps: [["open", "cover"], "how", "each"] },
      { id: "intro", steps: [["open", "cover"], "scenes", "scene", "see"] },
      { id: "ending", steps: [["scene", "person"], "block", "new", "after"] },
      { id: "speech", steps: [["open", "speech"], "how", "none"] },
      { id: "menus", steps: [["open", "menus"], "what", "words", "tones"] },
    ],
  },
  {
    id: "music",
    icon: "🎵",
    parts: [
      { id: "song", steps: [["open", "song"], "file", "repeat", "loud", "save"] },
      { id: "midi", list: true, steps: ["midi", "audio", "half"] },
      { id: "plays", list: true, steps: [["place", "place"], ["cover", "cover"], ["battles", "battleMusic"], "scene"] },
      { id: "cry", steps: [["open", "cry"], "how"] },
    ],
  },
  {
    id: "rules",
    icon: "⚖️",
    parts: [
      { id: "rules", steps: [["open", "rules"], "mark", "ask"] },
      { id: "ideas", list: true, steps: ["easy", "hard", "quick"] },
    ],
  },
  {
    id: "world",
    icon: "🌍",
    parts: [
      { id: "words", steps: [["open", "words"], "mark", "write", "look"] },
      { id: "noPokemon", list: true, steps: [["words", "words"], ["mons", "mon"], ["cover", "cover"], ["drawn", "worldArt"]] },
      { id: "trainerClass", steps: [["open", "trainerClass"], "ask", "use"] },
      { id: "backdrop", steps: [["open", "backdrop"], "from", "where", "touch"] },
      { id: "worldArt", steps: [["open", "worldArt"], "which", "draw"] },
    ],
  },
  {
    id: "testing",
    icon: "▶️",
    parts: [
      { id: "test", steps: [["test", "share"], "wait", "play"] },
      { id: "here", steps: [["open", "testHere"], "press", "how"] },
      { id: "moment", steps: [["open", "testHere"], "steps", "story", "keep"] },
    ],
  },
  {
    id: "copies",
    icon: "🕘",
    parts: [
      { id: "copy", steps: [["open", "copies"], "name"] },
      { id: "goBack", steps: [["open", "copies"], "pick", "sure"] },
      { id: "file", steps: [["open", "copies"], "who", "other"] },
    ],
  },
  {
    id: "share",
    icon: "📦",
    parts: [
      { id: "patch", steps: [["rom", "settings"], ["export", "share"], "wait"] },
      { id: "legal", list: true, steps: ["patch", "rom", "project", "money", "others", "fans"] },
      { id: "players", steps: ["say", "apply", "check"] },
    ],
  },
  {
    id: "trouble",
    icon: "🛟",
    parts: [
      { id: "build", steps: ["read", "last", "room", ["copy", "copies"]] },
      { id: "stuck", steps: ["seen", "last", ["here", "testHere"], ["copy", "copies"]] },
      { id: "half", steps: ["again", "why", "leave"] },
      { id: "pc", steps: [["again", "setup"], "windows"] },
      { id: "emulator", steps: [["open", "emulator"]] },
      { id: "log", steps: [["open", "log"], "tell", ["project", "copies"]] },
    ],
  },
] as const satisfies readonly ChapterShape[];

type Chapters = (typeof CHAPTERS)[number];
export type ChapterId = Chapters["id"];
/** The parts have names of their own: each one is in one chapter only. */
export type PartId = Chapters["parts"][number]["id"];

export type Part = PartShape & { id: PartId };
export interface Chapter {
  id: ChapterId;
  icon: string;
  parts: readonly Part[];
}

export const chapters: readonly Chapter[] = CHAPTERS;

const byPart = new Map(chapters.flatMap((chapter) => chapter.parts.map((part) => [part.id, { chapter, part }] as const)));
/** A part with its chapter. */
export const partOf = (id: PartId): { chapter: Chapter; part: Part } => byPart.get(id)!;

/** Where the words of a chapter, or of one of its parts, are. */
export const wordsOf = (chapter: string, part?: string) => `guia.chapters.${chapter}${part ? `.parts.${part}` : ""}`;
export const chapterTitle = (c: ChapterId) => t(`${wordsOf(c)}.title`);
export const partTitle = (c: ChapterId, p: PartId) => t(`${wordsOf(c, p)}.title`);

/** The steps of a part, with where each one takes. */
export const stepsOf = (p: Part): { id: string; go?: Place }[] => (p.steps ?? []).map((s) => (typeof s === "string" ? { id: s } : { id: s[0], go: s[1] }));

/** What a button says, without the holes that a block has in it. */
export const said = (key: string) => t(key).replace(/\s*%\d+/g, "").trim();

/** A text of the guide in bits: what is only words, and what is read on screen. */
export function bitsOf(text: string): { text: string; button?: true }[] {
  return text
    .split(/\[\[|\]\]/)
    .map((text, n) => (n % 2 ? { text: said(text), button: true as const } : { text }))
    .filter((b) => b.text !== "");
}
/** The keys of the buttons that a text says. */
export const citedIn = (text: string): string[] => [...text.matchAll(/\[\[([^\]]*)\]\]/g)].map((m) => m[1]);

/** The words of a part, as they are read. */
function readOf(c: ChapterId, p: Part): string {
  const at = wordsOf(c, p.id);
  const keys = [`${at}.text`, ...stepsOf(p).map((s) => `${at}.steps.${s.id}`), `${at}.tip`].filter(has);
  return keys.map((k) => bitsOf(t(k)).map((b) => b.text).join("")).join(" ");
}

export interface Found {
  chapter: ChapterId;
  part: PartId;
  /** Where it is told, to know whether it is what was being looked for. */
  bit: string;
}

/** The root of a word, more or less: «tiendas» finds «tienda». */
const root = (w: string) => (w.length > 4 ? w.replace(/(es|s)$/, "") : w);

/**
 * The parts that talk about what is typed, the ones that are about it first. A whole question can be typed: what
 * every question has («cómo», «pongo», «una») says nothing of what it is about. With no part that has every word,
 * the ones that have the most.
 */
export function look(typed: string): Found[] {
  const nothing = new Set(plain(t("guia.ui.skip")).split(" "));
  const all = plain(typed.replace(/[¿?¡!%]/g, " ")).split(" ").filter(Boolean);
  const words = (all.some((w) => !nothing.has(w)) ? all.filter((w) => !nothing.has(w)) : all).map(root);
  if (words.length === 0) return [];
  const found = chapters.flatMap((c) =>
    c.parts.map((p) => {
      const at = wordsOf(c.id, p.id);
      const title = plain(partTitle(c.id, p.id));
      // Other ways to call it, that are not read anywhere.
      const also = has(`${at}.also`) ? plain(t(`${at}.also`)) : "";
      const read = readOf(c.id, p);
      const body = plain(read);
      const chapter = plain(chapterTitle(c.id));
      const worth = words.map((w) => (title.includes(w) ? 8 : also.includes(w) ? 6 : 0) + (chapter.includes(w) ? 2 : 0) + (body.includes(w) ? 1 : 0));
      return { chapter: c.id, part: p.id, bit: around(read, words), hits: worth.filter(Boolean).length, worth: worth.reduce((a, b) => a + b, 0) };
    }),
  );
  const most = Math.max(...found.map((f) => f.hits));
  if (most === 0) return [];
  return found
    .filter((f) => f.hits === most)
    .sort((a, b) => b.worth - a.worth)
    .map(({ chapter, part, bit }) => ({ chapter, part, bit }));
}

const BIT = 130;
/** The sentence of a text where one of the words is, or the first one. */
function around(text: string, words: string[]): string {
  const has = (s: string) => words.some((w) => plain(s).includes(w));
  const said = text.replace(/…\.(?=\s|$)/g, "…").split(/(?<=[.?!…])\s+/);
  const one = said.find(has) ?? said[0] ?? "";
  if (one.length <= BIT) return one;
  const cut = one.slice(0, BIT).replace(/\s+\S*$/, "");
  // With the word further on, from the bit of the sentence that has it.
  if (has(one) && !has(cut)) return `…${one.split(/(?<=[:;,])\s+/).slice(1).find(has) ?? one.slice(-BIT)}`;
  return `${cut}…`;
}

/** Sent to the window to read a part over what is being done, that waits behind; and to open the whole guide. */
export const HELP = "forge:ayuda";
export const GUIDE = "forge:guia";
export const askHelp = (part: PartId) => window.dispatchEvent(new CustomEvent<PartId>(HELP, { detail: part }));
export const openGuide = (part?: PartId) => window.dispatchEvent(new CustomEvent<PartId | undefined>(GUIDE, { detail: part }));

/** What is being pointed at now, and how to stop. */
let pointed: (() => void) | null = null;

const TRIES = 60;
/** How many of them wait only for the first: the screen may still be changing, and the others are for want of it. */
const FIRST = 8;

/** Points for a moment at the first of these that is on screen, that may still be being drawn. */
export function pointAt(list: readonly string[], tries = TRIES) {
  pointed?.();
  if (list.length === 0) return;
  const now = tries > TRIES - FIRST ? list.slice(0, 1) : list;
  const it = now.map((s) => [...document.querySelectorAll<HTMLElement>(s)].find((e) => e.offsetParent !== null)).find(Boolean);
  if (!it) {
    if (tries > 0) {
      const again = setTimeout(() => pointAt(list, tries - 1), 50);
      pointed = () => clearTimeout(again);
    }
    return;
  }
  it.scrollIntoView({ block: "center", inline: "nearest" });
  it.classList.add("pointed");
  if (it.matches("button, input")) it.focus({ preventScroll: true });
  const stop = () => {
    clearTimeout(end);
    it.classList.remove("pointed");
    it.removeEventListener("click", stop);
    pointed = null;
  };
  const end = setTimeout(stop, 6000);
  it.addEventListener("click", stop);
  pointed = stop;
}
