import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import es from "../locales/es.json";
import guia from "../locales/guia.es.json";
import { has, inLanguage, t } from "../i18n";
import { STAGE_GUIDE } from "../screens/Journey";
import { bitsOf, CHAPTERS, citedIn, look, partOf, PLACES, said, stepsOf, wordsOf, type Part, type PartId, type Place } from "./guide";

const src = join(__dirname, "..");
const code = readdirSync(src, { recursive: true, encoding: "utf8" })
  .filter((f) => f.endsWith(".tsx"))
  .map((f) => ({ file: f, text: readFileSync(join(src, f), "utf8") }));
const screens = code.map((c) => c.text).join("\n");

const parts = CHAPTERS.flatMap((c) => (c.parts as readonly Part[]).map((part) => ({ chapter: c.id, part, at: wordsOf(c.id, part.id) })));
/** Every text of a part that is read, by its key. */
const textsOf = ({ part, at }: (typeof parts)[number]) => ["text", ...stepsOf(part).map((s) => `steps.${s.id}`), "tip"].map((k) => `${at}.${k}`).filter(has);

/** All the keys of a catalogue. */
const flat = (d: object, before = ""): string[] => Object.entries(d).flatMap(([k, v]) => (typeof v === "string" ? [before + k] : flat(v, `${before}${k}.`)));

describe("la guía", () => {
  it("tiene los capítulos en orden, cada trozo con un nombre que no se repite", () => {
    expect(CHAPTERS.length).toBe(16);
    expect(parts.length).toBeGreaterThan(50);
    expect(new Set(parts.map((p) => p.part.id)).size).toBe(parts.length);
    for (const c of CHAPTERS) for (const k of ["title", "lead"]) expect(has(`${wordsOf(c.id)}.${k}`), `${c.id}.${k}`).toBe(true);
  });

  it("no le falta ni le sobra ningún texto", () => {
    const wanted = new Set<string>();
    for (const c of CHAPTERS) for (const k of ["title", "lead"]) wanted.add(`${wordsOf(c.id)}.${k}`);
    for (const { part, at } of parts) {
      expect(has(`${at}.title`), at).toBe(true);
      for (const s of stepsOf(part)) expect(has(`${at}.steps.${s.id}`), `${at}.steps.${s.id}`).toBe(true);
      expect(stepsOf(part).length, at).toBeGreaterThan(part.id === "hackrom" ? -1 : 0);
      for (const k of ["title", "text", "tip", "also", ...stepsOf(part).map((s) => `steps.${s.id}`)]) wanted.add(`${at}.${k}`);
    }
    for (const k of flat(guia.chapters, "guia.chapters.")) expect(wanted.has(k), k).toBe(true);
  });

  it("cada botón que nombra está en la interfaz, y se lee como en ella", () => {
    let cited = 0;
    for (const p of parts) {
      for (const k of textsOf(p)) {
        for (const key of citedIn(t(k))) {
          expect(has(key), `${k}: ${key}`).toBe(true);
          expect(said(key), `${k}: ${key}`).not.toMatch(/[{}%[\]]/);
          cited++;
        }
        expect(bitsOf(t(k)).map((b) => b.text).join(""), k).not.toMatch(/\[|\]|[{}]/);
      }
    }
    expect(cited).toBeGreaterThan(150);
    expect(bitsOf("Pulsa [[newMap.open]], arriba.")).toEqual([{ text: "Pulsa " }, { text: es.newMap.open, button: true }, { text: ", arriba." }]);
    expect(said("blocks.movie.m0")).toBe("Poner una película");
  });

  it("lo que se escribe entre comillas no es el nombre de un botón que se pueda quedar viejo", () => {
    // Anything in quotes that is a text of the interface has to be said by its key.
    const buttons = new Set(flat(es).map((k) => t(k)));
    for (const k of flat(guia, "guia.")) for (const [, words] of t(k).matchAll(/«([^»{]+)»/g)) expect(buttons.has(words), `${k}: «${words}»`).toBe(false);
  });

  it("cada «Llévame allí» señala algo que está en la pantalla", () => {
    const used = new Set(parts.flatMap((p) => stepsOf(p.part).flatMap((s) => (s.go ? [s.go] : []))));
    expect(used.size).toBeGreaterThan(28);
    for (const place of used) {
      for (const sel of PLACES[place].point as readonly string[]) {
        const id = /^#([\w-]+)$/.exec(sel)?.[1];
        const mark = /^\[(data-[\w-]+)\]$/.exec(sel)?.[1];
        const stage = /^\[data-stage="(\w+)"\]( \.primary)?$/.exec(sel)?.[1];
        const setting = /^\[data-setting="(\w+)"\]$/.exec(sel)?.[1];
        if (id) expect(screens.includes(`id="${id}"`), sel).toBe(true);
        else if (mark) expect(screens.includes(`${mark}={`), sel).toBe(true);
        else if (setting) expect(screens.includes(`data-setting="${setting}"`) || screens.includes(`field("${setting}"`), sel).toBe(true);
        else expect(new RegExp(`<Stage\\s[^>]*id="${stage}"`).test(screens), sel).toBe(true);
      }
    }
    // None is there that nobody goes to.
    const all = new Set<string>(parts.flatMap((p) => stepsOf(p.part).flatMap((s) => (s.go ? [s.go] : []))));
    expect((Object.keys(PLACES) as Place[]).filter((p) => !all.has(p))).toEqual([]);
  });

  it("cada etapa de «Paso a paso» y cada asistente dice qué trozo de la guía le toca", () => {
    const stages = [...screens.matchAll(/<Stage\s[^>]*id="(\w+)"/g)].map((m) => m[1]);
    expect(stages.length).toBeGreaterThan(10);
    for (const s of stages) expect(parts.some((p) => p.part.id === STAGE_GUIDE[s]), s).toBe(true);
    const wizards = code.flatMap(({ file, text }) => [...text.matchAll(/<Wizard\s+(?!\{)([^>]{0,60})/g)].map((m) => ({ file, start: m[1] })));
    expect(wizards.length).toBeGreaterThan(55);
    for (const w of wizards) expect(w.start, `${w.file}: a <Wizard> starts with guide="…", the part of the guide that tells about it`).toMatch(/^guide=/);
  });

  it("cada trozo se encuentra por su nombre, con su capítulo", () => {
    for (const { chapter, part } of parts) expect(partOf(part.id).chapter.id, part.id).toBe(chapter);
  });
});

describe("el buscador de la guía", () => {
  const first = (typed: string) => look(typed)[0]?.part;

  it("encuentra lo que se pregunta como se pregunta", () => {
    const asked: [string, PartId][] = [
      ["tienda", "shop"],
      ["¿Cómo pongo una tienda?", "shop"],
      ["TIENDAS", "shop"],
      ["quiero que un personaje hable", "talk"],
      ["cambiar la musica de los combates", "plays"],
      ["fakemon", "mon"],
      ["portada", "cover"],
      ["líder de gimnasio", "leader"],
      ["hacer una puerta", "doors"],
      ["exportar", "patch"],
      ["puedo cobrar dinero", "legal"],
      ["pantalla negra", "stuck"],
      ["npc", "talk"],
    ];
    for (const [typed, part] of asked) expect(first(typed), typed).toBe(part);
  });

  it("en inglés también", () => {
    const asked: [string, PartId][] = [
      ["shop", "shop"],
      ["How do I add a shop?", "shop"],
      ["I want a character to talk", "talk"],
      ["change the battle music", "plays"],
      ["fakemon", "mon"],
      ["title screen", "cover"],
      ["gym leader", "leader"],
      ["make a door", "doors"],
      ["export", "patch"],
      ["black screen", "stuck"],
      ["npc", "talk"],
    ];
    for (const [typed, part] of asked) expect(inLanguage("en", () => first(typed)), typed).toBe(part);
    // And back in Spanish it is Spanish that it looks through.
    expect(first("tienda")).toBe("shop");
  });

  it("sin ningún trozo con todas las palabras, enseña los que más tienen", () => {
    expect(look("tienda zzzz").map((f) => f.part)).toContain("shop");
    expect(look("zzzz qqqq")).toEqual([]);
    expect(look("   ")).toEqual([]);
    // Only words that every question has: looked for as they are.
    expect(() => look("como")).not.toThrow();
  });

  it("enseña dónde lo dice, con los botones por su nombre", () => {
    const shop = look("tienda").find((f) => f.part === "shop")!;
    expect(shop.chapter).toBe("shops");
    for (const f of look("tienda")) expect(f.bit).not.toMatch(/\[\[|\]\]/);
  });
});

describe("los textos de la guía", () => {
  it("se guardan con el mismo formato que los demás", () => {
    const text = readFileSync(join(src, "locales/guia.es.json"), "utf8");
    expect(text).toBe(`${JSON.stringify(guia, null, 2)}\n`);
  });

  it("están todos los que piden sus pantallas", () => {
    const keys = [...new Set([...screens.matchAll(/"(guia\.[A-Za-z.]+)"/g)].map((m) => m[1]))];
    expect(keys.length).toBeGreaterThan(25);
    for (const k of keys) expect(has(k), k).toBe(true);
  });

  it("no usan palabras de dentro", () => {
    // «also» is what the search knows and nobody reads.
    const inner = /\b(script|flag|warp|tile|tileset|metatile|sprite|npc|variable|commit|decomp|coordenad)/i;
    for (const k of flat(guia, "guia.").filter((k) => !k.endsWith(".also") && k !== "guia.ui.skip")) expect(t(k).replace(/\[\[.*?\]\]/g, ""), k).not.toMatch(inner);
  });
});
