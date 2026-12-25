import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { condOf, needsOf } from "../components/NeedsField";
import { goodsOk, usualGoods } from "../components/GoodsField";
import { has } from "../i18n";
import es from "../locales/es.json";
import { goodsOf, goodsText } from "../scene/goods";
import type { Auto, Cond, Npc, Thing } from "../scene/model";
import { clashAt, stepOfThingIssue } from "../screens/ThingWizard";
import type { GameData } from "./api";
import { badgeBrings, counted, countsText, goodsLine, madeText, marksOf, needsText, prizeText, roomText, thingAt, thingLine } from "./things";

const names = { ITEM_POTION: "Poción", ITEM_ANTIDOTE: "Antídoto", ITEM_POKE_BALL: "Poké Ball", ITEM_GREAT_BALL: "Super Ball", ITEM_TM39: "MT39" };
const data = { items: Object.entries(names).map(([id, name]) => ({ id, name })) } as unknown as GameData;
const thing = (id: string, x: number, does: Thing["does"]): Thing => ({ id, x, y: 1, does });
const npc = (does: Npc["does"], rest: Partial<Npc> = {}): Npc => ({ id: "ana", sprite: "", x: 0, y: 0, movement: "still", facing: "down", face_player: true, does, scene: [], ...rest });

const sign = thing("cartel_1", 2, { kind: "sign", text: "Aquí huele\na mar." });
const ball = thing("objeto_1", 3, { kind: "item", item: "ITEM_POTION", amount: 2, hidden: false });
const buried = thing("objeto_2", 4, { kind: "item", item: "ITEM_TM39", amount: 1, hidden: true });
const shop = npc({ kind: "shop", goods: [{ item: "ITEM_POTION" }], before: "", after: "" });

describe("las cosas de un mapa, dichas con palabras", () => {
  it("cada una dice qué es, dónde está y qué lleva", () => {
    expect(thingAt(sign)).toBe("Cartel (casilla 2, 1)");
    expect(thingLine(sign, data)).toBe("Pone: «Aquí huele a mar.»");
    expect(thingLine(ball, data)).toBe("2 × Poción");
    expect(`${thingAt(buried)}: ${thingLine(buried, data)}`).toBe("Objeto escondido (casilla 4, 1): MT39");
    expect(thingLine(thing("cosa_1", 0, null), data)).toBe("Todavía no pasa nada al mirarlo");
  });

  it("se cuentan por lo que son, con las tiendas de su gente", () => {
    expect(countsText(counted([sign, ball, buried, thing("cartel_2", 5, sign.does)], [shop, npc(null)]))).toBe("2 carteles, 1 objeto a la vista, 1 objeto escondido y 1 tienda");
    expect(countsText(counted([], [npc(null)]))).toBe("");
  });

  it("y todo lo que se ha puesto en un sitio, con su gente y lo que pasa solo", () => {
    const auto: Auto = { id: "e", when: { kind: "arrive" }, once: true, scene: [] };
    expect(madeText({ npcs: [npc(null), shop, npc(null)], autos: [auto], things: [sign] })).toBe("2 personajes, 1 cartel, 1 tienda y 1 escena que empieza sola");
    expect(madeText({ npcs: [], autos: [], things: [] })).toBe("");
  });

  it("una tienda larga no se dice entera", () => {
    const goods = (...items: string[]) => goodsLine(items.map((item) => ({ item })), data);
    expect(goods("ITEM_POTION")).toBe("Poción");
    expect(goods("ITEM_POTION", "ITEM_ANTIDOTE")).toBe("Poción y Antídoto");
    expect(goods("ITEM_POTION", "ITEM_ANTIDOTE", "ITEM_POKE_BALL", "ITEM_GREAT_BALL", "ITEM_TM39")).toBe("Poción, Antídoto, Poké Ball y 2 más");
  });

  it("lo que hace falta para pasar sigue a «hasta que»", () => {
    const said = (c: Cond) => needsText(c, data);
    expect(said({ type: "badge", badge: 3 })).toBe("tengas la medalla 3");
    expect(said({ type: "badges", count: 1 })).toBe("tengas una medalla");
    expect(said({ type: "has_item", item: "ITEM_POTION", amount: 1 })).toBe("lleves Poción");
    expect(said({ type: "money", amount: 12500 })).toBe("tengas 12.500¥");
    expect(said({ type: "flag", flag: "el puente está abierto", set: true })).toBe("haya pasado «el puente está abierto»");
    expect(prizeText({ badge: 1, item: "ITEM_TM39", amount: 1, words: "" }, data)).toBe("la medalla 1 y MT39");
  });

  it("una medalla cuenta lo que trae en este juego", () => {
    expect(badgeBrings({ number: 1, imagen: "", moves: ["CUT"] })).toEqual(["Se puede usar Corte fuera del combate.", "Obedecen los Pokémon atrapados hasta el nivel 20."]);
    expect(badgeBrings({ number: 7, imagen: "", moves: ["WATERFALL", "DIVE"] })[0]).toBe("Se pueden usar Cascada y Buceo fuera del combate.");
    expect(badgeBrings({ number: 8, imagen: "", moves: [] })).toEqual(["Obedecen todos los Pokémon."]);
  });

  it("solo se habla del sitio que queda cuando queda poco", () => {
    expect(roomText({ marks: 300, hidden: 90 })).toBe("");
    expect(roomText({ marks: 1, hidden: 1 })).toContain("una cosa más");
    expect(roomText({ marks: 12, hidden: 3 })).toContain("12 cosas más");
    expect(roomText({ marks: 300, hidden: 0 })).toContain("escondidos");
    expect(roomText({ marks: 0, hidden: 0 })).toContain("no le cabe nada más");
  });
});

describe("lo que vende una tienda", () => {
  it("cabe en un bloque y vuelve igual", () => {
    const goods = [{ item: "ITEM_POTION" }, { item: "ITEM_GREAT_BALL", from: 1 }];
    expect(goodsText(goods)).toBe("ITEM_POTION ITEM_GREAT_BALL@1");
    expect(goodsOf(goodsText(goods))).toEqual(goods);
    expect(goodsOf("")).toEqual([]);
  });

  it("necesita algo desde el principio y nada repetido", () => {
    expect(goodsOk([])).toBe(false);
    expect(goodsOk([{ item: "ITEM_POTION", from: 1 }])).toBe(false);
    expect(goodsOk([{ item: "ITEM_POTION" }, { item: "ITEM_POTION", from: 2 }])).toBe(false);
    expect(goodsOk([{ item: "ITEM_POTION" }, { item: "ITEM_GREAT_BALL", from: 2 }])).toBe(true);
  });

  it("la de siempre solo ofrece objetos que el juego tiene", () => {
    expect(usualGoods(data, false)).toEqual([{ item: "ITEM_POKE_BALL" }, { item: "ITEM_POTION" }, { item: "ITEM_ANTIDOTE" }]);
    expect(usualGoods(data, true)).toContainEqual({ item: "ITEM_GREAT_BALL", from: 1 });
    expect(goodsOk(usualGoods(data, true))).toBe(true);
  });
});

describe("lo que hace falta para pasar", () => {
  it("se responde y vuelve igual", () => {
    const all: Cond[] = [
      { type: "badge", badge: 4 },
      { type: "badges", count: 2 },
      { type: "has_item", item: "ITEM_POTION", amount: 3 },
      { type: "money", amount: 900 },
      { type: "flag", flag: "puente", set: true },
      // What none of the questions asks for is left as it was.
      { type: "flag", flag: "puente", set: false },
      { type: "defeated", trainer: "TRAINER_ROXANNE_1" },
    ];
    for (const c of all) expect(condOf(needsOf(c))).toEqual(c);
    expect(needsOf(all[5]).ask).toBe("other");
  });

  it("a medio responder no vale", () => {
    const none = needsOf(null);
    expect(condOf(none)).toEqual({ type: "badge", badge: 1 });
    expect(condOf({ ...none, ask: "has_item" })).toBeNull();
    expect(condOf({ ...none, ask: "money", money: "0" })).toBeNull();
    expect(condOf({ ...none, ask: "money", money: "1000000" })).toBeNull();
    expect(condOf({ ...none, ask: "flag" })).toBeNull();
  });

  it("ofrece las marcas de todas las escenas", () => {
    const mark = (flag: string) => ({ type: "set_flag" as const, flag, value: true });
    expect(marksOf({ npcs: [npc(null, { scene: [mark("b")] })], autos: [], things: [{ ...sign, scene: [mark("á"), mark("b")] }] })).toEqual(["á", "b"]);
  });
});

describe("poner una cosa en una casilla", () => {
  const view = { events: [{ kind: "sign" as const, x: 9, y: 1, label: "" }, { kind: "warp" as const, x: 8, y: 1, label: "" }] };
  const people = [npc(null, { name: "Ana", x: 1, y: 1 })];
  const on = (x: number, seen = false) => clashAt({ x, y: 1 }, seen, people, [sign], view);

  it("no va donde ya hay alguien, algo suyo o algo que mirar del juego", () => {
    expect(on(1)).toEqual({ by: "person", name: "Ana" });
    expect(on(2)).toEqual({ by: "thing", name: "Cartel" });
    expect(on(9)).toEqual({ by: "game" });
    expect(on(8)).toBeNull();
    // What stands on the map answers before what the game has there.
    expect(on(9, true)).toBeNull();
  });

  it("un problema lleva a la pregunta que lo arregla", () => {
    const at = (code: string, step: string | null = null) => stepOfThingIssue({ code, step });
    for (const code of ["thing_outside", "thing_on_person", "thing_same_tile", "thing_taken"]) expect(at(code)).toBe("spot");
    expect(at("text_bad_char", "text")).toBe("words");
    expect(at("item_unknown", "item")).toBe("item");
    expect(at("sprite_unknown", "sprite")).toBe("look");
    expect(at("hidden_full")).toBe("how");
    expect(at("scene_empty")).toBeNull();
  });
});

describe("los textos de las cosas", () => {
  const src = join(__dirname, "..");
  const code = readdirSync(src, { recursive: true, encoding: "utf8" })
    .filter((f) => /\.tsx?$/.test(f) && !f.includes(".test.") && !f.includes("mock"))
    .map((f) => readFileSync(join(src, f), "utf8"))
    .join("\n");

  it("cada texto que usan está escrito", () => {
    const keys = new Set([...code.matchAll(/"(cosas(?:\.\w+)+)"/g)].map((m) => m[1]));
    expect(keys.size).toBeGreaterThan(100);
    // The first part of one that is finished with what is being said.
    const half = new Set(["cosas.person", "cosas.person.words"]);
    for (const key of keys) expect(half.has(key) || has(key), key).toBe(true);
  });

  it("y los que se eligen por lo que se cuenta, también", () => {
    const every = (pre: string, ...keys: string[]) => keys.forEach((k) => expect(has(`cosas.${pre}${k}`), `${pre}${k}`).toBe(true));
    for (const kind of ["person", "sign", "item", "pc", "look"]) every("add.", kind, `${kind}Help`);
    for (const kind of ["sign", "item", "pc", "look"]) every("wizard.", `spotHelp.${kind}`, `after.${kind}`);
    for (const kind of ["sign", "pc"]) every("wizard.", `askDrawing.${kind}`, `noDrawing.${kind}`, `paintOne.${kind}`);
    for (const ask of ["badge", "badges", "has_item", "money", "flag", "other"]) every("needs.", ask, `${ask}Help`);
    for (const p of ["none", "badge", "item", "both"]) every("prize.", p, `${p}Help`);
    for (const kind of ["shop", "guard"]) every("person.", `does.${kind}`, `does.${kind}Help`, `words.before.${kind}`, `words.after.${kind}`, `words.afterHelp.${kind}`);
    every("cut.", "own_sign", "own_item", "own_pc", "own_look");
    every("wizard.after.", "hidden");
    // Every move the game lets a badge open.
    every("move.", "CUT", "FLASH", "ROCK_SMASH", "STRENGTH", "SURF", "FLY", "DIVE", "WATERFALL");
    for (let n = 1; n <= 8; n++) every("badge.nth.", String(n));
  });

  it("y cada texto escrito se usa", () => {
    const leaves = (o: object, pre: string): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === "string" ? [`${pre}${k}`] : leaves(v, `${pre}${k}.`)));
    const made =
      /^cosas\.(add|name|count|move|badge\.nth|issue|path|cut|blocks|person\.(does|words)|needs\.(badge|badges|has_item|money|flag|other)(Help)?$|prize\.(none|badge|item|both)(Help)?$|wizard\.(spotHelp|askDrawing|noDrawing|paintOne|after))\b/;
    for (const key of leaves(es.cosas, "cosas.")) expect(made.test(key) || code.includes(`"${key}"`), key).toBe(true);
  });
});
