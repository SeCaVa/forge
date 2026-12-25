import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { setGameLanguage, setLanguage } from "../i18n";
import { finder } from "./search";
import { inGame, playerTag, sent, TAGS, tGame, told } from "./tongue";

afterEach(() => {
  setLanguage("es");
  setGameLanguage("es");
});

describe("los nombres que vienen del núcleo", () => {
  const potion = { id: "ITEM_POTION", name: "Poción", name_en: "Potion", english: "Potion", english_en: "Poción" };

  it("salen en el idioma de Forge, y nadie más ve los del otro", () => {
    expect(told(potion, "es")).toEqual({ id: "ITEM_POTION", name: "Poción", english: "Potion", game: "Potion" });
    // In English the hint is what a game in Spanish calls it, and that is its name in the game.
    expect(told({ ...potion, english: undefined }, "en")).toEqual({ id: "ITEM_POTION", name: "Potion", english: "Poción", game: "Poción" });
  });

  it("de un juego en inglés no hay nada que contar del otro idioma", () => {
    expect(told({ id: "X", name: "Poción", name_en: "Potion", english: "Potion" }, "en")).toEqual({ id: "X", name: "Potion", english: undefined });
  });

  it("se cambian en listas y dentro de otras cosas, y lo que no tiene otro nombre se queda igual", () => {
    const answer = { place: "Villa Raíz", place_en: "Littleroot Town", list: [potion, { id: "OWN", name: "Mi poción" }], px: [1, 2, 3], none: null };
    const said = told(answer, "en") as unknown as { place: string; list: { name: string }[]; px: number[]; none: null };
    expect(said.place).toBe("Littleroot Town");
    expect(said.list.map((x) => x.name)).toEqual(["Potion", "Mi poción"]);
    expect(said.px).toBe(answer.px);
    // What the core said is not touched: the example of the browser keeps its own.
    expect(answer.list[0].name).toBe("Poción");
    expect(answer).toHaveProperty("place_en");
  });

  it("a un nombre que ha puesto la persona no le toca nadie, aunque sea igual que uno del juego", () => {
    const own = { id: "OWN", name: "Poción", title: "Poción", text: "Una Poción para {ANA}" };
    expect(told(own, "en")).toBe(own);
    expect(told([own], "en")).toEqual([own]);
  });

  it("se encuentran por los dos nombres en los dos idiomas", () => {
    told([{ id: "A", name: "Baya Aranja", name_en: "Oran Berry" }], "es");
    expect(finder("oran")("Baya Aranja")).toBe(true);
    expect(finder("berry")("Baya Aranja")).toBe(true);
    expect(finder("sitrus")("Baya Aranja")).toBe(false);
    told([{ id: "B", name: "Baya Zidra", name_en: "Sitrus Berry" }], "en");
    expect(finder("zidra")("Sitrus Berry")).toBe(true);
    // One of the person's own, called like nothing else, is only found by its name.
    expect(finder("oran")("Baya de Ana")).toBe(false);
  });

  it("dentro del juego se escribe el nombre que tiene en él", () => {
    const [spanish, english] = [{ name: "Poción", name_en: "Potion", english_en: "Poción" }, { name: "Poción", name_en: "Potion", english: "Potion" }];
    for (const lang of ["es", "en"] as const) expect([inGame(told(spanish, lang)), inGame(told(english, lang))]).toEqual(["Poción", "Potion"]);
    expect(inGame({ name: "Potion", game: "Poción" })).toBe("Poción");
    expect(inGame({ name: "Poción" })).toBe("Poción");
  });
});

describe("las palabras entre llaves de los textos", () => {
  it("son todas las que dice el núcleo", () => {
    const words = readFileSync(join(__dirname, "../../crates/forge-core/src/base/words.rs"), "utf8").split("#[cfg(test)]")[0];
    const known = [...words.matchAll(/=> \("([^"]+)", "[a-z_]+", \d+\)/g)].map((m) => m[1]);
    // The colours go by themselves, in a list of their own.
    const colours = [...words.matchAll(/=> "([\p{Lu} ]+)",/gu)].map((m) => m[1]);
    expect(known.length).toBeGreaterThan(30);
    expect([...new Set([...known, ...colours])].filter((tag) => !(tag in TAGS))).toEqual([]);
    // Each has its own, or it could not be told which it was on the way back.
    expect(new Set(Object.values(TAGS)).size).toBe(Object.keys(TAGS).length);
  });

  it("en inglés se leen y se escriben en inglés, y al núcleo le llegan las suyas", () => {
    const text = "¡{JUGADOR} recibe {NÚMERO} {OBJETO 2}!{ESPERAR BOTÓN}";
    const read = told({ text }, "en").text;
    expect(read).toBe("¡{PLAYER} recibe {NUMBER} {ITEM 2}!{WAIT FOR BUTTON}");
    expect(sent({ text: read }, "en")).toEqual({ text });
    // In Spanish nothing changes, and what is not one of them is left as it was typed.
    expect(sent({ text }, "es")).toEqual({ text });
    expect(sent({ text: "{Ana} {FOO} {" }, "en")).toEqual({ text: "{Ana} {FOO} {" });
  });

  it("al núcleo le llega lo demás tal cual", () => {
    const px = new Uint8Array([1, 2]);
    const args = { id: "ITEM_POTION", name: "Potion", n: 3, none: null, on: true, px, list: [1, 2], people: [{ text: "Hi, {PLAYER}!" }], picture: "data:image/png;base64,{PLAYER}" };
    expect(sent(args, "en")).toEqual({ ...args, people: [{ text: "Hi, {JUGADOR}!" }] });
    expect((sent(args, "en") as typeof args).px).toBe(px);
  });
});

describe("lo que Forge escribe dentro del juego", () => {
  it("va en el idioma del juego, con las llaves del de Forge", () => {
    const said = () => tGame("cosas.sample.got", { n: 1 });
    expect(said()).toContain("{JUGADOR} ha conseguido");
    setGameLanguage("en");
    expect(said()).toContain("{JUGADOR} earned");
    setLanguage("en");
    expect(said()).toContain("{PLAYER} earned");
    expect(playerTag()).toBe("{PLAYER}");
    setGameLanguage("es");
    expect(said()).toContain("{PLAYER} ha conseguido");
  });
});
