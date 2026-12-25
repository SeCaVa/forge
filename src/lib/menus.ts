// «Menús»: what is worked out from what the person chooses, apart from how it is asked.
import type { MenuIssue, MenuRoom, Menus, MenusView, MenuWord } from "./api";

/** The things the stage changes; the person picks which ones to go through. */
export type MenuPart = "first" | "pause" | "options" | "screen" | "battle" | "tones";
export const PARTS: MenuPart[] = ["first", "pause", "options", "screen", "battle", "tones"];
/** The ones that come ticked the first time. */
export const USUAL: MenuPart[] = ["first", "pause", "options"];

const PART_OF: Record<MenuWord["group"], MenuPart> = { main: "first", saved: "first", pause: "pause", lines: "screen", answers: "screen", battle: "battle", safari: "battle" };

/**
 * Colours to pick with one click; any other comes from the colour box. They are as the game shows them, with 32
 * steps of red, green and blue, so the one picked is still the one marked after saving.
 */
export const COLOURS = ["#101841", "#18395a", "#296ab4", "#6abdf6", "#209494", "#185a39", "#5aac6a", "#deb431", "#ee8331", "#c53129", "#6a1829", "#ee73a4", "#6a4a94", "#313131", "#000000"];

/** The menus with nothing of the person's: the original game. */
export function plainMenus(format: number): Menus {
  return { format, words: {}, backdrop: null, pokedex: "story", pokenav: "story", frame: null, text_speed: null, stereo: false, battle_set: false, no_battle_scene: false, tints: {} };
}

/** The parts this game has. */
export function partsOf(view: MenusView): MenuPart[] {
  const has = (p: MenuPart) => view.words.some((w) => PART_OF[w.group] === p);
  return PARTS.filter((p) => USUAL.includes(p) || (p === "tones" ? view.rooms.length > 0 : has(p)));
}

/** The parts of the menus that are not as the original game has them. */
export function changedParts(view: MenusView, s: Menus = view.settings): MenuPart[] {
  const worded = new Set(view.words.filter((w) => w.id in s.words).map((w) => PART_OF[w.group]));
  const more: Record<MenuPart, boolean> = {
    first: s.backdrop !== null,
    pause: s.pokedex !== "story" || s.pokenav !== "story",
    options: s.frame !== null || s.text_speed !== null || s.stereo || s.battle_set || s.no_battle_scene,
    screen: false,
    battle: false,
    tones: Object.keys(s.tints).length > 0,
  };
  return PARTS.filter((p) => more[p] || worded.has(p));
}

/** The menus with what was chosen for some of their parts, and the others as they were kept before. */
export function partly(view: MenusView, parts: MenuPart[], chosen: Menus): Menus {
  const had = view.settings;
  const of = (p: MenuPart) => (parts.includes(p) ? chosen : had);
  const { pokedex, pokenav } = of("pause");
  const { frame, text_speed, stereo, battle_set, no_battle_scene } = of("options");
  const words = Object.fromEntries(
    view.words.flatMap(({ id, group }) => {
      const word = of(PART_OF[group]).words[id];
      return word === undefined ? [] : [[id, word]];
    }),
  );
  // The words of a menu that is not there today stay as they were kept: nobody has been asked about them.
  const unseen = Object.entries(had.words).filter(([id]) => !view.words.some((w) => w.id === id));
  return { format: chosen.format, words: { ...words, ...Object.fromEntries(unseen) }, backdrop: of("first").backdrop, pokedex, pokenav, frame, text_speed, stereo, battle_set, no_battle_scene, tints: of("tones").tints };
}

/** What a word says if nobody rewrites it: the game's own, or what the words of the world make of it. */
export const unwritten = (w: MenuWord) => w.said ?? w.game;

/** The words of a screen that would read better another way and are still as the game has them. */
export const improvable = (list: MenuWord[], typed: Record<string, string>) => list.filter((w) => w.better !== null && ["", unwritten(w)].includes(typed[w.id].trim()));

/** What the menu of the START button calls the bag, if the one of the battles calls it another way. */
export function bagName(view: MenusView, typed: Record<string, string>): string | null {
  const of = (id: string) => view.words.find((w) => w.id === id);
  const [pause, battle] = [of("bag"), of("battle_bag")];
  if (!pause || !battle) return null;
  const said = typed.bag.trim() || unwritten(pause);
  const now = typed.battle_bag.trim() || unwritten(battle);
  // The same word in capitals is not another name.
  return said.toLowerCase() === unwritten(pause).toLowerCase() || said === now ? null : said;
}

/** The colours of the screens after picking one for all of them or for one; `null`, the game's. */
export function dyed(tints: Menus["tints"], rooms: MenuRoom[], colour: string | null): Menus["tints"] {
  const rest = Object.fromEntries(Object.entries(tints).filter(([id]) => !rooms.includes(id as MenuRoom)));
  return colour === null ? rest : { ...rest, ...Object.fromEntries(rooms.map((r) => [r, colour])) };
}

/** The colour some screens share, `null` if they are all as in the game, or `undefined` if each has its own. */
export function shared(tints: Menus["tints"], rooms: MenuRoom[]): string | null | undefined {
  const all = new Set(rooms.map((r) => tints[r] ?? null));
  return all.size === 1 ? [...all][0] : undefined;
}

/** The lines of a screen where some words do not fit together. */
export const tight = (issues: MenuIssue[], list: MenuWord[]) => issues.filter((i) => i.code === "menus_line_tight" && i.words.some((id) => list.some((w) => w.id === id)));
