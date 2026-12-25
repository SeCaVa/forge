// The one place where what comes from the core is put in the language of Forge.
//
// The core tells the names of the things of the game in Spanish, and next to a field that is another in English it
// tells that one too: `name` and `name_en`. With Forge in English the second goes in the place of the first, and
// nobody else has to know. What goes back to the core is always the id, or what the person has written, so nothing
// has to be put back but the words between braces of the texts, that are the same in another language: `{JUGADOR}` is
// `{PLAYER}`. In both languages, what a thing is called in the other one is remembered, to look for it by both.
import { gameLanguage, inLanguage, language, t, type Language } from "../i18n";

/** The words that stand for what the game fills in, as the core knows them and as they are said in English. */
export const TAGS: Record<string, string> = {
  JUGADOR: "PLAYER",
  RIVAL: "RIVAL",
  PKMN: "PKMN",
  POKÉCUBO: "POKÉBLOCK",
  MÁS: "PLUS",
  "FLECHA IZQUIERDA": "LEFT ARROW",
  "FLECHA DERECHA": "RIGHT ARROW",
  "FLECHA ARRIBA": "UP ARROW",
  "FLECHA ABAJO": "DOWN ARROW",
  AZUL: "BLUE",
  "AZUL CLARO": "LIGHT BLUE",
  ROJO: "RED",
  "ROJO CLARO": "LIGHT RED",
  VERDE: "GREEN",
  "VERDE CLARO": "LIGHT GREEN",
  BLANCO: "WHITE",
  "GRIS CLARO": "LIGHT GRAY",
  "COLOR NORMAL": "NORMAL COLOR",
  COLOR: "COLOR",
  "LETRA AZUL": "BLUE LETTERS",
  "LETRA ROJA": "RED LETTERS",
  "LETRA NORMAL": "NORMAL LETTERS",
  "LETRA PEQUEÑA": "SMALL LETTERS",
  PAUSA: "PAUSE",
  "ESPERAR BOTÓN": "WAIT FOR BUTTON",
  "PARAR MÚSICA": "STOP MUSIC",
  "SEGUIR MÚSICA": "RESUME MUSIC",
  MÚSICA: "MUSIC",
  SONIDO: "SOUND",
  HUECO: "GAP",
  REGIÓN: "REGION",
  DATO: "DATA",
  OBJETO: "ITEM",
  POKÉMON: "POKÉMON",
  MOTE: "NICKNAME",
  MOVIMIENTO: "MOVE",
  NÚMERO: "NUMBER",
  ENTRENADOR: "TRAINER",
  "TIPO DE ENTRENADOR": "TRAINER CLASS",
  ADORNO: "DECORATION",
  CAJA: "BOX",
  PALABRA: "WORD",
};
const BACK: Record<string, string> = Object.fromEntries(Object.entries(TAGS).map(([es, en]) => [en, es]));

/** `{OBJETO 2}` → `{ITEM 2}`, or the other way round. */
const retag = (text: string, tags: Record<string, string>): string =>
  text.includes("{") ? text.replace(/\{([\p{Lu} ]*\p{Lu})( \d+)?\}/gu, (whole, tag: string, n?: string) => (tag in tags ? `{${tags[tag]}${n ?? ""}}` : whole)) : text;

/** What the person writes where the player's name goes. */
export const playerTag = (): string => (language() === "en" ? "{PLAYER}" : "{JUGADOR}");

/**
 * Like `t`, for what Forge puts inside of the game for the person to change: it is said in the language of the game,
 * and not in that of Forge.
 */
export const tGame = (key: string, vars: Record<string, string | number> = {}): string =>
  retag(inLanguage(gameLanguage(), () => t(key, vars)), language() === "en" ? TAGS : BACK);

const others = new Map<string, Set<string>>();

/** `shown` is what is on screen, and `other` what it is called in the other language or in the game. */
export function alsoCalled(shown: string, other: string) {
  if (shown === other || !shown || !other) return;
  const known = others.get(shown);
  if (known) known.add(other);
  else others.set(shown, new Set([other]));
}

/** What else something on screen is called. */
export const otherNames = (shown: string): string[] => [...(others.get(shown) ?? [])];

/** What something of the core is called in the game, when what is shown is another thing. */
export const inGame = (it: { name: string; game?: string }): string => it.game ?? it.name;

type Json = Record<string, unknown>;

/** What the core answers, in the language of Forge. It is not changed: whoever has it may keep it for another time. */
export function told<T>(answer: T, lang: Language = language()): T {
  return change(answer, lang === "en") as T;
}

function change(x: unknown, en: boolean): unknown {
  if (typeof x === "string") return en && !x.startsWith("data:") ? retag(x, TAGS) : x;
  if (typeof x !== "object" || x === null) return x;
  if (Array.isArray(x)) {
    // The drawings and the maps are lists of thousands of numbers.
    if (typeof x[0] === "number") return x;
    let same = true;
    const out = x.map((one) => {
      const now = change(one, en);
      same &&= now === one;
      return now;
    });
    return same ? x : out;
  }
  const it = x as Json;
  let out: Json | null = null;
  for (const key of Object.keys(it)) {
    const now = change(it[key], en);
    if (now !== it[key]) (out ??= { ...it })[key] = now;
  }
  const twice = Object.keys(it).filter((key) => key.endsWith("_en") && key.slice(0, -3) in it);
  if (twice.length === 0 && !("english_en" in it)) return out ?? x;
  out ??= { ...it };
  for (const key of twice) {
    const [es, now] = [out[key.slice(0, -3)], out[key]];
    if (typeof es === "string" && typeof now === "string" && (key === "name_en" || key === "place_en")) {
      const [shown, other] = en ? [now, es] : [es, now];
      alsoCalled(shown, other);
      if (en && typeof out.english === "string" && key === "name_en") alsoCalled(shown, out.english);
    }
    if (en && key !== "english_en") out[key.slice(0, -3)] = now;
    delete out[key];
  }
  // `english` is the name in the game when it is not the one that is shown: in English, that of a game in Spanish.
  const game = it.english ?? it.name;
  if (twice.includes("name_en") && typeof game === "string" && game !== out.name) out.game = game;
  if (en) out.english = it.english_en;
  delete out.english_en;
  return out;
}

/** What is sent to the core, that knows the words between braces in Spanish. */
export function sent<T>(args: T, lang: Language = language()): T {
  return (lang === "en" ? back(args) : args) as T;
}

function back(x: unknown): unknown {
  if (typeof x === "string") return x.startsWith("data:") ? x : retag(x, BACK);
  if (typeof x !== "object" || x === null || ArrayBuffer.isView(x) || (Array.isArray(x) && typeof x[0] === "number")) return x;
  if (Array.isArray(x)) return x.map(back);
  return Object.fromEntries(Object.entries(x).map(([key, one]) => [key, back(one)]));
}

/** What `say` answers with Forge in its other language. */
export const inTheOther = <T,>(say: () => T): T => inLanguage(language() === "es" ? "en" : "es", say);
