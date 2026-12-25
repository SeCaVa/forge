import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import texts from "../locales/es.json";
import type { MenuIssue, Menus, MenusView, MenuWord } from "./api";
import { bagName, changedParts, COLOURS, dyed, improvable, partly, partsOf, plainMenus, shared, tight, unwritten, USUAL } from "./menus";

const word = (id: string, group: MenuWord["group"], more: Partial<MenuWord> = {}): MenuWord => ({ id, group, game: id.toUpperCase(), said: null, better: null, max_width: 80, max_letters: null, ...more });

describe("lo que se guarda de los menús", () => {
  const view = {
    settings: { ...plainMenus(1), words: { bag: "MOCHILA" }, backdrop: "#101841", tints: { shop: "#c53129" } },
    words: [word("continue", "main"), word("time", "saved"), word("bag", "pause"), word("opt_slow", "answers"), word("battle_bag", "battle")],
    rooms: [{ id: "shop", colour: "#102030" }],
  } as unknown as MenusView;
  const chosen: Menus = { ...plainMenus(1), words: { continue: "UNA PALABRA QUE NO CABE", time: "HORA" }, pokedex: "start" as const, stereo: true };

  it("lo que no se marca se queda como estaba, aunque se haya tocado", () => {
    expect(partly(view, ["pause", "options"], chosen)).toEqual({ ...chosen, words: {}, backdrop: "#101841", tints: { shop: "#c53129" } });
    expect(partly(view, ["first"], chosen)).toEqual({ ...plainMenus(1), words: { ...chosen.words, bag: "MOCHILA" }, tints: { shop: "#c53129" } });
    expect(partly(view, ["first", "pause", "options", "tones"], chosen)).toEqual(chosen);
    const more = { ...chosen, words: { opt_slow: "Baja", battle_bag: "Zurrón" } };
    expect(partly(view, ["screen"], more).words).toEqual({ opt_slow: "Baja", bag: "MOCHILA" });
    expect(partly(view, ["battle"], more).words).toEqual({ battle_bag: "Zurrón", bag: "MOCHILA" });
  });

  it("las palabras de un menú que hoy no se puede ver no se pierden al guardar otras", () => {
    const hidden = { ...view, words: view.words.filter((w) => w.group !== "battle"), settings: { ...view.settings, words: { bag: "MOCHILA", battle_bag: "Zurrón" } } };
    expect(partly(hidden, ["pause", "battle"], { ...chosen, words: { bag: "Bolsa" } }).words).toEqual({ bag: "Bolsa", battle_bag: "Zurrón" });
  });

  it("dice qué partes tiene cambiadas y cuáles tiene el juego", () => {
    expect(changedParts(view)).toEqual(["first", "pause", "tones"]);
    expect(changedParts(view, plainMenus(1))).toEqual([]);
    expect(changedParts(view, { ...plainMenus(1), words: { opt_slow: "Baja", battle_bag: "Zurrón" } })).toEqual(["screen", "battle"]);
    expect(partsOf(view)).toEqual([...USUAL, "screen", "battle", "tones"]);
    expect(partsOf({ ...view, rooms: [], words: view.words.slice(0, 3) })).toEqual(USUAL);
  });

  it("los colores que se ofrecen son de los que tiene el juego", () => {
    const asGame = (c: string) => "#" + [1, 3, 5].map((i) => Math.floor(((parseInt(c.slice(i, i + 2), 16) >> 3) * 255) / 31).toString(16).padStart(2, "0")).join("");
    expect(COLOURS.map(asGame)).toEqual(COLOURS);
  });
});

describe("las propuestas de palabras", () => {
  const list = [word("on", "answers", { game: "en", better: "Sí" }), word("off", "answers", { game: "fuera", better: "No" }), word("set", "answers")];

  it("solo se propone lo que sigue como en el juego", () => {
    expect(improvable(list, { on: "en", off: "Nunca", set: "SET" }).map((w) => w.id)).toEqual(["on"]);
    expect(improvable(list, { on: " ", off: "fuera", set: "" }).map((w) => w.id)).toEqual(["on", "off"]);
  });

  it("la mochila de los combates se llama como la del menú de pausa, si tiene un nombre propio", () => {
    const view = { words: [word("bag", "pause", { game: "Mochila" }), word("battle_bag", "battle", { game: "Mochila" })] } as MenusView;
    expect(bagName(view, { bag: "Zurrón", battle_bag: "Mochila" })).toBe("Zurrón");
    expect(bagName(view, { bag: "Zurrón", battle_bag: "Zurrón" })).toBeNull();
    expect(bagName(view, { bag: "MOCHILA", battle_bag: "Mochila" })).toBeNull();
    // Con «Tu mundo» ya cambian las dos.
    const told = { words: view.words.map((w) => ({ ...w, said: "Zurrón" })) } as MenusView;
    expect(unwritten(told.words[0])).toBe("Zurrón");
    expect(bagName(told, { bag: "Zurrón", battle_bag: "Zurrón" })).toBeNull();
    expect(bagName({ words: view.words.slice(1) } as MenusView, { battle_bag: "Mochila" })).toBeNull();
  });

  it("solo cuenta lo que se pisa en las líneas de esa pantalla", () => {
    const issue = (code: string, words: string[]): MenuIssue => ({ code, words, now: 1, most: 1, sign: null });
    const all = [issue("menus_line_tight", ["on", "off"]), issue("menus_word_wide", ["on"]), issue("menus_line_tight", ["mono"])];
    expect(tight(all, list)).toEqual([all[0]]);
  });
});

describe("los colores de las pantallas", () => {
  it("se ponen y se quitan de una en una o todos a la vez", () => {
    const one = dyed({}, ["bag"], "#c53129");
    expect(one).toEqual({ bag: "#c53129" });
    expect(shared(one, ["bag"])).toBe("#c53129");
    expect(shared(one, ["shop"])).toBeNull();
    expect(shared(one, ["bag", "shop"])).toBeUndefined();
    const all = dyed(one, ["bag", "shop"], "#5aac6a");
    expect(shared(all, ["bag", "shop"])).toBe("#5aac6a");
    expect(dyed(all, ["bag"], null)).toEqual({ shop: "#5aac6a" });
    expect(dyed(all, ["bag", "shop"], null)).toEqual({});
  });
});

describe("los textos de los menús", () => {
  const rust = (file: string) => readFileSync(join(__dirname, `../../crates/forge-core/src/menus/${file}`), "utf8");

  it("cada palabra tiene escrito para qué es y cómo se diría en castellano", () => {
    const ids = [...rust("wording.rs").matchAll(/^ {4}(?:main|pause|line|answer|fight|safari|def)\(\s*"(\w+)"/gm)].map((m) => m[1]);
    expect(ids).toHaveLength(49);
    for (const id of ids) for (const list of [texts.menusWizard.words, texts.menusWizard.suggest]) expect(list, id).toHaveProperty(id);
  });

  it("cada pantalla tiene su nombre", () => {
    const rooms = /pub enum Room \{([^}]+)\}/.exec(rust("tones.rs"))?.[1].match(/\w+/g) ?? [];
    expect(rooms).toHaveLength(8);
    for (const room of rooms) expect(texts.menusWizard.rooms).toHaveProperty(room.toLowerCase());
  });
});
