import { describe, expect, it } from "vitest";
import type { Monster, MonUses } from "./api";
import { breaksSaves, fromTenths, HEAVIEST, isNeeded, movesOf, movesProblem, partsOf, pressType, sameWords, sizeReady, stepOfIssue, stepsOf, strength, TALLEST, toTenths, turnMade, turnOf, turnReady, usesLine, whole } from "./pokemon";

const mon = (slot: number, more: Partial<Monster> = {}): Monster => ({ id: `P${slot}`, slot, name: "Pebblit", base: "SPECIES_X", look: { kind: "same" }, ...more });

describe("Pokémon nuevo", () => {
  it("solo pregunta por lo que se quiere cambiar", () => {
    expect(stepsOf("same", new Set())).toEqual(["name", "base", "look", "parts", "summary"]);
    expect(stepsOf("dyed", new Set(["dex", "types"]))).toEqual(["name", "base", "look", "tint", "shiny", "parts", "types", "dex", "summary"]);
    expect(stepsOf("own", new Set(["evolution"]))).toEqual(["name", "base", "look", "drawing", "behind", "shiny", "parts", "evolves", "from", "summary"]);
  });

  it("al cambiar uno guardado, marca lo que tiene suyo", () => {
    expect([...partsOf(mon(0))]).toEqual([]);
    expect([...partsOf(mon(0, { stats: [1, 1, 1, 1, 1, 1], evolves: [], from: { species: "SPECIES_Y", how: { kind: "trade" } } }))]).toEqual(["stats", "evolution"]);
  });

  it("lee alturas y pesos con coma o con punto", () => {
    expect(["0,5", "0.5", "12", " 1,0 ", "3,20"].map(toTenths)).toEqual([5, 5, 120, 10, 32]);
    expect(["", "a", "1,25", "-1", "1,", "99999"].map(toTenths)).toEqual([null, null, null, null, null, null]);
    expect([5, 120, 12345].map(fromTenths)).toEqual(["0,5", "12", "1234,5"]);
  });

  it("deja la altura y el peso que ya tenía, aunque sean los de un gigante", () => {
    // Eternatus Eternamax is a hundred metres tall, and all the giant ones weigh nothing.
    expect([sizeReady(1000, TALLEST, 1000), sizeReady(0, HEAVIEST, 0)]).toEqual([true, true]);
    expect([sizeReady(1000, TALLEST, 7), sizeReady(1000, TALLEST), sizeReady(0, HEAVIEST, 60), sizeReady(null, HEAVIEST, 0)]).toEqual([false, false, false, false]);
    expect([sizeReady(1, TALLEST), sizeReady(999, TALLEST), sizeReady(9999, HEAVIEST, 0)]).toEqual([true, true, true]);
  });

  it("sabe si el texto de la Pokédex es el que ya tenía, aunque no quepa", () => {
    expect([sameWords("Vive en\nun charco. ", "Vive en un charco."), sameWords("Vive en un lago.", "Vive en un charco."), sameWords("", undefined)]).toEqual([true, false, false]);
  });

  it("dice cómo de fuerte es", () => {
    expect([310, 405, 530, 600].map(strength)).toEqual(["start", "middle", "late", "legend"]);
  });

  it("mira los movimientos antes de seguir y los ordena", () => {
    const row = (level: string, move = "MOVE_A") => ({ level, move });
    expect(movesProblem([row("1"), row("5", "")])).toBe("empty");
    expect(movesProblem([row("1"), row("101")])).toBe("level");
    expect(movesProblem([row("5")])).toBe("first");
    expect(movesProblem([])).toBe("first");
    expect(movesProblem([row("9"), row("1")])).toBeNull();
    expect(movesOf([row("9"), row("1", "MOVE_B")]).map((m) => m.level)).toEqual([1, 9]);
  });

  it("guarda la evolución tal como se eligió", () => {
    for (const how of [{ kind: "level", level: 20 }, { kind: "item", item: "ITEM_S" }, { kind: "friendship" }, { kind: "trade" }] as const) {
      const e = { species: "SPECIES_Y", how };
      expect(turnReady(turnOf(e))).toBe(true);
      expect(turnMade(turnOf(e))).toEqual(e);
    }
    expect(turnReady({ species: "SPECIES_Y", kind: "level", level: "1", item: "" })).toBe(false);
    expect(turnReady({ species: "SPECIES_Y", kind: "item", level: "16", item: "" })).toBe(false);
    expect(whole("07", 1, 100)).toBe(7);
  });

  it("avisa una sola vez de las partidas guardadas", () => {
    const with_ = (...slots: number[]) => ({ pokemon: slots.map((n) => mon(n)), save_room: 3 });
    expect(breaksSaves(with_())).toBe(false);
    expect(breaksSaves(with_(0, 1))).toBe(false);
    expect(breaksSaves(with_(0, 1, 2))).toBe(true);
    // Un hueco de uno que se quitó se vuelve a usar, y con el cuarto ya puesto no hay más que avisar.
    expect(breaksSaves(with_(0, 2))).toBe(false);
    expect(breaksSaves(with_(0, 1, 2, 3))).toBe(false);
  });

  it("deja uno o dos tipos", () => {
    expect(pressType(["A"], "B")).toEqual(["A", "B"]);
    expect(pressType(["A", "B"], "C")).toEqual(["B", "C"]);
    expect(pressType(["A", "B"], "A")).toEqual(["B"]);
    expect(pressType(["A"], "A")).toEqual(["A"]);
  });

  it("lleva cada problema a su pregunta", () => {
    expect(["name_long", "text_long", "ability_first", "moves_first", "types"].map((c) => stepOfIssue(c, false))).toEqual(["name", "dex", "abilities", "moves", "types"]);
    expect(stepOfIssue("evolves_unknown", true)).toBe("from");
  });
});

describe("dónde sale cada uno", () => {
  const nowhere: MonUses = { scenes: 0, start: false, wild: 0, teams: 0, grows: [], films: [] };
  const name = (id: string) => ({ SPECIES_FORGE_MECHIN: "Mechín", SPECIES_EEVEE: "Eevee" })[id] ?? "";
  const says = (more: Partial<MonUses>) => usesLine({ ...nowhere, ...more }, name);

  it("cuenta también a quien evoluciona en él y a los entrenadores del juego que lo llevan", () => {
    expect(says({ grows: ["SPECIES_FORGE_MECHIN"] })).toBe("Sale al evolucionar Mechín.");
    expect(says({ grows: ["SPECIES_FORGE_MECHIN", "SPECIES_EEVEE"] })).toBe("Sale al evolucionar Mechín y Eevee.");
    expect(says({ teams: 1 })).toBe("Lo lleva 1 entrenador del juego.");
    expect(says({ films: [""] })).toBe("Se ve en tu intro.");
    expect(says({ grows: ["SPECIES_EEVEE"], films: ["", "El final"] })).toBe("Sale al evolucionar Eevee. Se ve en tu intro y «El final».");
    expect(says({ start: true, wild: 2, scenes: 1, teams: 3 })).toBe("La partida empieza con él. Sale salvaje en 2 lugares. Sale en 1 escena. Lo llevan 3 entrenadores del juego.");
  });

  it("solo dice que no sale cuando no sale", () => {
    expect(says({})).toMatch(/^Todavía no sale en tu juego/);
    expect(usesLine(undefined, name)).toMatch(/^Todavía no sale en tu juego/);
  });

  it("al quitarlo avisa si alguien lo lleva puesto", () => {
    expect([{}, { wild: 1 }, { grows: ["SPECIES_EEVEE"] }, { scenes: 1 }, { teams: 1 }, { start: true }, { films: [""] }].map((u) => isNeeded({ ...nowhere, ...u }))).toEqual([false, false, false, true, true, true, true]);
    expect(isNeeded(undefined)).toBe(false);
  });
});
