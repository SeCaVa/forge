// Interface texts live in src/locales/<language>.json. To add a language, copy es.json, translate the values, do the
// same with the guide and register both in `catalogs`; `src/languages.test.ts` says what is missing.
import es from "./locales/es.json";
import en from "./locales/en.json";
// The words of the guide are apart, in a file of their own for each language: `t("guia.…")`.
import guiaEs from "./locales/guia.es.json";
import guiaEn from "./locales/guia.en.json";

type Catalog = { [key: string]: string | Catalog };

/** The languages of Forge, each with its own name. */
export const LANGUAGES = { es: "Español", en: "English" } as const;
export type Language = keyof typeof LANGUAGES;

const catalogs: Record<Language, Catalog> = { es: { ...es, guia: guiaEs }, en: { ...en, guia: guiaEn } };
let current: Language = "es";
/** The language of the game of the project that is open. */
let game: Language | null = null;
const following = new Set<() => void>();

export const language = (): Language => current;

/** Everything on screen is said in that language from now on: whoever draws it has to follow with `onLanguage`. */
export function setLanguage(lang: Language) {
  if (typeof document !== "undefined") document.documentElement.lang = lang;
  if (lang === current) return;
  current = lang;
  for (const tell of following) tell();
}

export function onLanguage(tell: () => void): () => void {
  following.add(tell);
  return () => void following.delete(tell);
}

/** The language Forge has when nobody has chosen one: that of the system if it is Spanish, and English if not. */
export const languageOf = (system: string | undefined): Language => (/^es\b/i.test(system ?? "") ? "es" : "en");
export const systemLanguage = (): Language => languageOf(navigator.languages?.[0] ?? navigator.language);

/** What somebody has chosen, or the one of the system. */
export const chosenLanguage = (chosen: string | null | undefined): Language => (chosen && chosen in LANGUAGES ? (chosen as Language) : systemLanguage());

/** What `say` answers with Forge in another language. */
export function inLanguage<T>(lang: Language, say: () => T): T {
  const before = current;
  current = lang;
  try {
    return say();
  } finally {
    current = before;
  }
}

/** The project that is open has a game in this language. */
export const setGameLanguage = (lang: Language) => void (game = lang);
export const gameLanguage = (): Language => game ?? current;

function lookup(cat: Catalog, key: string): string | undefined {
  let node: string | Catalog | undefined = cat;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null) return undefined;
    node = node[part];
  }
  return typeof node === "string" ? node : undefined;
}

/** Translates `key`, filling `{name}` placeholders. Missing keys show the key itself. */
export function t(key: string, vars: Record<string, string | number> = {}): string {
  const text = lookup(catalogs[current], key) ?? lookup(catalogs.es, key) ?? key;
  return text.replace(/\{(\w+)\}/g, (_, name) => String(vars[name] ?? `{${name}}`));
}

export function has(key: string): boolean {
  return lookup(catalogs[current], key) !== undefined;
}
