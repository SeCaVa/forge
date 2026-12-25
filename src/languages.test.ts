// The two languages of Forge: that each text is in both, and that none of one is left in the other.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";
import { describe, expect, it } from "vitest";
import { has } from "./i18n";
import en from "./locales/en.json";
import es from "./locales/es.json";
import guiaEn from "./locales/guia.en.json";
import guiaEs from "./locales/guia.es.json";
import { TAGS } from "./lib/tongue";

const flat = (d: object, before = ""): [string, string][] => Object.entries(d).flatMap(([k, v]) => (typeof v === "string" ? [[before + k, v] as [string, string]] : flat(v, `${before}${k}.`)));
const spanish = new Map(flat({ ...es, guia: guiaEs }));
const english = new Map(flat({ ...en, guia: guiaEn }));

/** What a text has that is not words: what is filled in, the holes of a block and the buttons it names. */
const holes = (text: string): string[] => [...new Set((text.match(/\{\w+\}|%\d|\[\[[^\]]+\]\]/g) ?? []).map((h) => TAGS[h.slice(1, -1)] ? `{${TAGS[h.slice(1, -1)]}}` : h))].sort();

/** With Forge in English they are not seen: the articles of a game in Spanish, and the words it can be given. */
const OF_A_SPANISH_GAME = /^(mundo\.words\.one\.(el|la|bare|withEl|withLa)|menusWizard\.suggest\..+)$/;

/** The same word in both languages, or the name of something. */
const SAME = [
  ...["Pokémon", "Pokédex", "PokéNav", "Flygon", "Volbeat", "Torchic", "Manectric", "Groudon", "Kyogre", "Rayquaza", "Gengar", "Nidorino"],
  ...["SeCaVa Forge", "Python 3", "MIDI", "PC", "KB", "MB", "Surf", "LEO", "Pebblit"],
  ...["No", "Normal", "Color", "Original", "Rival", "Intro", "Logo", "Base", "Hotel", "Interior", "Exterior", "Mono", "Audio"],
].map((w) => w.toLowerCase());

describe("los dos idiomas de Forge", () => {
  it("tienen los mismos textos, en el mismo orden", () => {
    expect(spanish.size).toBeGreaterThan(4000);
    // The ones that are left to be translated, with what they say, and the ones that are left over.
    expect([...spanish].filter(([k]) => !english.has(k)), "faltan en en.json o guia.en.json").toEqual([]);
    expect([...english].filter(([k]) => !spanish.has(k)), "sobran en en.json o guia.en.json").toEqual([]);
    expect([...english.keys()]).toEqual([...spanish.keys()]);
    for (const [k, text] of english) expect(text.trim() === "" && spanish.get(k)!.trim() !== "", k).toBe(false);
  });

  it("se guardan con el mismo formato", () => {
    // Some of the keys are numbers, that come out of the parser in another order.
    const lines = (text: string) => text.split("\n").map((l) => l.replace(/,$/, "")).sort();
    for (const [file, what] of Object.entries({ "es.json": es, "en.json": en, "guia.es.json": guiaEs, "guia.en.json": guiaEn })) {
      expect(lines(readFileSync(join(__dirname, "locales", file), "utf8")), file).toEqual(lines(`${JSON.stringify(what, null, 2)}\n`));
    }
  });

  it("rellenan lo mismo en cada texto y nombran los mismos botones", () => {
    // Each language recommends the game that is in it.
    const own = ["guia.chapters.start.parts.project.tip"];
    for (const [k, text] of english) if (!own.includes(k)) expect(holes(text), k).toEqual(holes(spanish.get(k)!));
    for (const k of own) expect(holes(english.get(k)!)).not.toEqual(holes(spanish.get(k)!));
  });

  it("no dejan ningún texto sin traducir", () => {
    const left = [...english].filter(([k, text]) => {
      const words = text.replace(/\{\w+\}|%\d|\[\[[^\]]+\]\]/g, " ").replace(/[^\p{L}\d]+/gu, " ").trim().toLowerCase();
      return text === spanish.get(k) && /\p{L}{2}/u.test(words) && !SAME.includes(words) && !OF_A_SPANISH_GAME.test(k);
    });
    expect(left).toEqual([]);
  });

  it("no dejan castellano en el inglés, ni inglés en el castellano", () => {
    const [signs, words] = [/[áéíóúüñ¿¡«»]/i, /(?<![\p{L}’'-])(el|la|los|las|una?|que|con|para|del|de|tu|tus|está|como|pero|sin|por|y|se)(?![\p{L}’'-])/iu];
    // The one that asks about a game in Spanish, and the one that tells which letters can be drawn.
    const known = ["mundo.words.one.region_said", "errors.cover_letter"];
    const clean = (text: string) => text.replace(/\{[^}]+\}|\[\[[^\]]+\]\]|pok[ée]\p{L}*/giu, " ");
    const left = [...english].filter(([k, text]) => !known.includes(k) && !OF_A_SPANISH_GAME.test(k) && (signs.test(clean(text)) || words.test(clean(text))));
    expect(left).toEqual([]);
    const other = [...spanish].filter(([k, text]) => !k.endsWith(".also") && (/[“”]/.test(text) || /(?<!\p{L})([Tt]he|[Yy]our?|[Ww]ith|[Tt]his|[Tt]hat|[Ff]rom|is|are|of)(?!\p{L})/u.test(clean(text))));
    expect(other).toEqual([]);
  });

  it("escriben el dinero igual que el juego", () => {
    for (const [k, text] of [...spanish, ...english]) expect(text, k).not.toMatch(/₽|\$|¥\{/);
  });

  it("en inglés tampoco se usan palabras de dentro", () => {
    const inner = /\b(scripts?|flags?|warps?|tilesets?|metatiles?|sprites?|npcs?|variables?|commits?|decomp|coordinates?)\b/i;
    // «also» is what the search of the guide knows and nobody reads; one flag there is of cloth.
    for (const [k, text] of english) if (!/^guia\..*\.also$/.test(k)) expect(text.replace(/\[\[.*?\]\]/g, "").replace("A windmill, a flag,", ""), k).not.toMatch(inner);
  });
});

describe("el código de las pantallas", () => {
  const files = readdirSync(__dirname, { recursive: true, encoding: "utf8" }).filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$|(^|\/)mock\w*\.ts$|\.d\.ts$/.test(f));
  const told = (each: (node: ts.Node, say: (text: string) => void) => void): string[] =>
    files.flatMap((file) => {
      const source = ts.createSourceFile(file, readFileSync(join(__dirname, file), "utf8"), ts.ScriptTarget.Latest, true, file.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
      const found: string[] = [];
      const visit = (node: ts.Node) => {
        each(node, (text) => found.push(`${file}: ${text.trim()}`));
        ts.forEachChild(node, visit);
      };
      visit(source);
      return found;
    });

  it("solo pide textos que existen", () => {
    const asked = told((node, say) => {
      if (!ts.isCallExpression(node) || node.expression.getText() !== "t" || !node.arguments[0]) return;
      const all = (what: ts.Expression): string[] => (ts.isStringLiteralLike(what) ? [what.text] : ts.isParenthesizedExpression(what) ? all(what.expression) : ts.isConditionalExpression(what) ? [...all(what.whenTrue), ...all(what.whenFalse)] : []);
      all(node.arguments[0]).forEach(say);
    });
    expect(asked.length).toBeGreaterThan(1500);
    expect(asked.filter((one) => !has(one.split(": ")[1]))).toEqual([]);
  });

  it("no tiene ningún texto a la vista fuera de los idiomas", () => {
    expect(files.length).toBeGreaterThan(90);
    const seen = ["title", "alt", "placeholder", "aria-label", "label", "help", "hint"];
    const fixed = told((node, say) => {
      if (ts.isJsxText(node) && /\p{L}/u.test(node.text)) say(node.text);
      if (ts.isJsxExpression(node) && node.expression && ts.isStringLiteralLike(node.expression) && !ts.isJsxAttribute(node.parent) && /\p{L}/u.test(node.expression.text)) say(node.expression.text);
      // What the window to choose a file calls the ones it shows.
      if (ts.isObjectLiteralExpression(node) && node.properties.some((p) => p.name?.getText() === "extensions")) {
        for (const p of node.properties) if (ts.isPropertyAssignment(p) && p.name.getText() === "name" && ts.isStringLiteralLike(p.initializer)) say(p.initializer.text);
      }
      if (ts.isJsxAttribute(node) && seen.includes(node.name.getText()) && node.initializer) {
        const value = ts.isJsxExpression(node.initializer) ? node.initializer.expression : node.initializer;
        if (value && ts.isStringLiteralLike(value) && /\p{L}/u.test(value.text)) say(value.text);
      }
    });
    // The names of some places, the keys to press, a name of example and what a file takes up.
    const known = /^(App\.tsx: (Ko-fi|Patreon|GitHub Sponsors)|(components|screens)\/\w+\.tsx: (Ctrl\+[A-Z]|MB)|screens\/ClassWizard\.tsx: Marina)$/;
    expect(fixed.filter((one) => !known.test(one))).toEqual([]);
  });

  it("no tiene castellano escrito en ningún otro sitio", () => {
    const text = (node: ts.Node): string | null => (ts.isStringLiteralLike(node) || ts.isTemplateHead(node) || ts.isTemplateMiddle(node) || ts.isTemplateTail(node) ? node.text : null);
    const left = told((node, say) => {
      const words = text(node);
      if (words && /[áéíóúüñ¿¡«»]|(?<![\p{L}._-])(el|los|las|una|que|con|para|del|pero|más)(?![\p{L}._-])/iu.test(words)) say(words);
    });
    // Its own name for the language, the words between braces of the texts, how the words of Spanish end, and pieces of keys.
    const known = /^(i18n\.ts: Español|lib\/drawings\.ts: del|lib\/tongue\.ts: [\p{Lu} ]+|lib\/words\.ts: (ción|sión)|(lib|screens)\/(copies|moments|TestWizard)\.tsx?: [Uu]na)$/u;
    expect(left.filter((one) => !known.test(one))).toEqual([]);
  });
});
