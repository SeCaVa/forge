// What `mock.ts` answers about the words of the options screen and of the battles, and about the colours of the game's
// screens, without an engine: only for `npm run dev`. Words, shapes and colours are made up.
import type { MenuIssue, MenuRoom, Menus, MenuWord } from "./api";

type Wide = (text: string) => number;

const word = (group: MenuWord["group"], max_width: number, max_letters: number | null = null) => ([id, game, better]: string[]): MenuWord => ({ id, group, game, said: null, better: better ?? null, max_width, max_letters });

export const MORE_WORDS: MenuWord[] = [
  ...[["opt_title", "PREFERENCES"], ["opt_speed", "TEXT RUNS"], ["opt_scene", "FIGHT SHOW"], ["opt_style", "FIGHT WAY"], ["opt_sound", "NOISE"], ["opt_buttons", "KEYS"], ["opt_frame", "BORDER"], ["opt_exit", "LEAVE"]].map(word("lines", 92)),
  ...[["opt_slow", "CRAWL", "Baja"], ["opt_mid", "WALK", "Media"], ["opt_fast", "RUN", "Alta"], ["opt_scene_on", "YEP"], ["opt_scene_off", "NOPE"], ["opt_shift", "SWAP"], ["opt_set", "STAY"], ["opt_mono", "ONE"], ["opt_stereo", "TWO"], ["opt_normal", "PLAIN"], ["opt_lr", "LR"], ["opt_la", "L=A"], ["opt_type", "KIND"]].map(word("answers", 94, 9)),
  ...[["battle_fight", "HIT"], ["battle_bag", "PACK"], ["battle_pokemon", "TEAM"], ["battle_run", "FLEE"]].map(word("battle", 44)),
  ...[["safari_ball", "THROW"], ["safari_block", "FEED"], ["safari_near", "CREEP"], ["safari_run", "FLEE"]].map(word("safari", 44)),
];

const LINES = [["opt_slow", "opt_mid", "opt_fast"], ["opt_scene_on", "opt_scene_off"], ["opt_shift", "opt_set"], ["opt_mono", "opt_stereo"], ["opt_normal", "opt_lr", "opt_la"]];

export const saidIn = (m: Pick<Menus, "words">, id: string) => m.words[id]?.trim() || MORE_WORDS.find((w) => w.id === id)?.game || "";

/** The lines of the options screen where one of the person's words runs into the next. */
export function crowdedLines(m: Pick<Menus, "words">, wide: Wide): MenuIssue[] {
  return LINES.filter((line) => line.some((id) => m.words[id]?.trim())).flatMap((words) => {
    const [now, most] = [words.reduce((sum, id) => sum + wide(saidIn(m, id)), 0), 94 - (words.length === 3 ? 10 : 6)];
    return now > most ? [{ code: "menus_line_tight", words, now, most, sign: null }] : [];
  });
}

export const ROOMS: { id: MenuRoom; colour: string }[] = [
  { id: "options", colour: "#7088d0" },
  { id: "party", colour: "#8c9c4a" },
  { id: "summary", colour: "#a078c8" },
  { id: "bag", colour: "#5a7ad0" },
  { id: "shop", colour: "#d8a060" },
  { id: "pokedex", colour: "#4a9c5a" },
  { id: "storage", colour: "#7a9cc0" },
  { id: "naming", colour: "#5a9cb8" },
];

/** A made-up screen of a colour: a background with a board and some lines. */
export function room(id: MenuRoom, tint: string | undefined): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [240, 160];
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = tint ?? ROOMS.find((r) => r.id === id)?.colour ?? "#808080";
    g.fillRect(0, 0, 240, 160);
    g.fillStyle = "rgba(255, 255, 255, 0.75)";
    const left = 16 + ROOMS.findIndex((r) => r.id === id) * 12;
    g.fillRect(left, 16, 224 - left, 128);
  }
  return c.toDataURL("image/png");
}

/** The answers of the options screen and the four orders of a battle, drawn plainly. */
export function wordyScreen(g: CanvasRenderingContext2D, m: Menus, which: string) {
  const write = (id: string, x: number, y: number) => g.fillText(saidIn(m, id), x, y);
  const battle = which !== "options";
  g.fillStyle = m.tints.options ?? "#7088d0";
  if (!battle) g.fillRect(0, 0, 240, 160);
  g.fillStyle = "#ffffff";
  for (const [x, y, w, h] of battle ? [[128, 116, 104, 40]] : [[16, 8, 208, 16], [16, 40, 208, 112]]) g.fillRect(x, y, w, h);
  g.fillStyle = "#606060";
  if (battle) {
    const ids = MORE_WORDS.filter((w) => w.group === which).map((w) => w.id);
    ids.forEach((id, i) => write(id, 136 + (i % 2) * 48, 122 + (i >> 1) * 16));
    return;
  }
  write("opt_title", 24, 11);
  ["opt_speed", "opt_scene", "opt_style", "opt_sound", "opt_buttons", "opt_frame", "opt_exit"].forEach((id, i) => write(id, 24, 43 + i * 16));
  LINES.forEach((line, i) => line.forEach((id, n) => write(id, 120 + (n * 80) / line.length, 43 + i * 16)));
}
