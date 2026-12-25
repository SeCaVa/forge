import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { WordsView } from "./api";
import { has } from "../i18n";
import { answersOf, asTitle, soundsFeminine, wordProblem, wordsLine, wordsOf, wordSteps } from "./words";

const view = (words: WordsView["words"] = {}): WordsView => ({
  words,
  known: [
    { kind: "pokemon", name: "Pokémon", feminine: false, letters: 7 },
    { kind: "trainer", name: "Entrenador", feminine: false, letters: 10 },
    { kind: "region", name: "Hoenn", feminine: false, letters: 5 },
  ],
  spanish: true,
  title: "POKEMON EMER",
  most: 20,
  most_title: 12,
  available: true,
});

const CANDELA: WordsView["words"] = {
  words: { pokemon: { one: "Lumen", many: "Lumen" }, trainer: { one: "Farolero", her: "Farolera" }, region: { one: "Valle de Candela", article: true } },
  others: [{ from: "Mudkip", to: "Charquito" }],
  title: "CANDELA",
};

describe("las palabras del mundo", () => {
  it("lo que se abre y se guarda sin tocar nada es lo mismo", () => {
    expect(wordsOf(answersOf(view(CANDELA)), view())).toEqual(CANDELA);
    expect(wordsOf(answersOf(view()), view())).toEqual({});
  });

  it("solo pregunta por lo marcado, y lo que se desmarca vuelve a ser lo del juego", () => {
    const a = answersOf(view(CANDELA));
    expect(wordSteps(a, view())).toEqual(["what", "pokemon", "trainer", "region", "title", "others", "look"]);
    a.topics = new Set(["title"]);
    expect(wordSteps(a, view())).toEqual(["what", "title", "look"]);
    expect(wordsOf(a, view())).toEqual({ title: "CANDELA" });
  });

  it("no deja seguir con algo que falta, que no cabe o que el juego leería como una orden", () => {
    const a = answersOf(view(CANDELA));
    expect(wordProblem("pokemon", a, view())).toBeNull();
    const typed = (one: string) => ({ ...a, words: { ...a.words, pokemon: { ...a.words.pokemon, one } } });
    expect(wordProblem("pokemon", typed("  "), view())).toBe("empty");
    expect(wordProblem("pokemon", typed("{PLAYER}"), view())).toBe("letter");
    expect(wordProblem("pokemon", typed("a".repeat(21)), view())).toBe("long");
    expect(wordProblem("title", { ...a, title: "" }, view())).toBe("title");
    expect(wordProblem("title", { ...a, title: "ABCDEFGHIJKLM" }, view())).toBe("title");
    expect(wordProblem("others", { ...a, others: [] }, view())).toBe("empty");
  });

  it("el nombre de dentro queda como cabe en el archivo del juego", () => {
    expect(asTitle("Candela, ñandú 2")).toBe("CANDELA NANDU 2");
  });

  it("sabe si una palabra se dice con «la», igual que el núcleo", () => {
    expect(["Posada", "Lucerna", "Estación", "Luz de día"].map(soundsFeminine)).toEqual([true, true, true, false]);
    const rust = readFileSync(join(__dirname, "../../crates/forge-core/src/words/list.rs"), "utf8");
    const ends = /fn sounds_feminine[\s\S]*?\[([^\]]+)\]/.exec(rust)?.[1];
    expect(readFileSync(join(__dirname, "words.ts"), "utf8")).toContain(`[${ends}]`);
  });

  it("lo cuenta en una línea", () => {
    expect(wordsLine(view())).toBe("Como el juego original.");
    expect(wordsLine(view({ words: { pokemon: { one: "Lumen" } } }))).toBe("«Pokémon» es «Lumen».");
    expect(wordsLine(view({ words: { pokemon: { one: "Lumen" } }, title: "CANDELA" }))).toBe("«Pokémon» es «Lumen» y el juego se llama CANDELA.");
  });

  it("tiene escrito todo lo que pregunta y todo lo que puede ir mal", () => {
    const rust = readFileSync(join(__dirname, "../../crates/forge-core/src/words.rs"), "utf8");
    const kinds = [...(/pub enum Kind \{([^}]+)\}/.exec(rust)?.[1] ?? "").matchAll(/(\w+),/g)].map((m) => m[1].toLowerCase());
    expect(kinds).toHaveLength(13);
    for (const kind of kinds) for (const key of [`${kind}Ask`, `what.${kind}Help`]) expect(has(`mundo.words.${key}`), key).toBe(true);
    const codes = [...rust.matchAll(/(?:say\(|code: |\.\w+", )"(\w+)"/g)].map((m) => m[1]);
    expect(codes).toEqual(expect.arrayContaining(["empty", "letter", "long", "many", "title", "item", "decoration", "category", "alone"]));
    for (const code of codes) expect(has(`mundo.words.issue.${code}`), code).toBe(true);
    const wizard = readFileSync(join(__dirname, "../screens/WordsWizard.tsx"), "utf8");
    for (const [, key] of wizard.matchAll(/"(mundo\.[\w.]+)"/g)) expect(has(key), key).toBe(true);
  });
});
