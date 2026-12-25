import { describe, expect, it } from "vitest";
import type { GameMon, MonChange } from "./api";
import { changeOf, gameMonsLine, gamePartsOf, gameRows, gameStepOf, gameSteps, GAME_PARTS, type GamePart } from "./gameMon";

const was: GameMon = {
  name: "Poliwhirl",
  types: ["TYPE_WATER"],
  stats: [65, 65, 65, 50, 50, 90],
  abilities: ["ABILITY_A", "ABILITY_B", "ABILITY_NONE"],
  moves: [{ level: 1, move: "MOVE_A" }],
  dex: { category: "Renacuajo", height: 10, weight: 200, text: "Vive en el agua." },
  evolves: ["SPECIES_POLIWRATH", "SPECIES_POLITOED"],
  turns: [{ species: "SPECIES_POLIWRATH", how: { kind: "item", item: "ITEM_WATER_STONE" } }, { species: "SPECIES_POLITOED" }],
  catch: 120,
  exp: 135,
};
const every: MonChange = {
  name: "Poli",
  types: ["TYPE_ICE"],
  stats: [1, 2, 3, 4, 5, 6],
  abilities: ["ABILITY_B", "ABILITY_NONE", "ABILITY_NONE"],
  moves: [{ level: 5, move: "MOVE_B" }],
  dex: { category: "Rana", height: 12, weight: 210, text: "Salta." },
  evolves: [{ species: "SPECIES_POLITOED" }],
  catch: 3,
  exp: 300,
};

describe("un Pokémon del juego", () => {
  it("se guarda solo lo que se ha marcado", () => {
    const rows = gameRows({ id: "SPECIES_POLIWHIRL", was, now: {} });
    expect(changeOf(new Set(), rows)).toEqual({});
    expect(changeOf(new Set<GamePart>(["catch", "evolution"]), rows)).toEqual({ catch: 120, evolves: was.turns });
    const again = gameRows({ id: "SPECIES_POLIWHIRL", was, now: every });
    expect(gamePartsOf(every)).toEqual(new Set(GAME_PARTS));
    expect(changeOf(gamePartsOf(every), again)).toEqual(every);
  });

  it("pregunta cada cosa marcada, y ninguna de las de un Pokémon nuevo", () => {
    expect(gameSteps(new Set())).toEqual(["parts", "summary"]);
    expect(gameSteps(new Set(GAME_PARTS))).toEqual(["parts", "name", "types", "stats", "abilities", "moves", "evolves", "dex", "catch", "exp", "summary"]);
    expect([gameStepOf("catch"), gameStepOf("exp"), gameStepOf("name_long"), gameStepOf("evolves_itself")]).toEqual(["catch", "exp", "name", "evolves"]);
  });

  it("dice cuántos se han cambiado", () => {
    const view = (changed: Record<string, MonChange>) => ({ available: true, changed, issues: [] });
    expect(gameMonsLine(null)).toBe("");
    expect(gameMonsLine(view({}))).toBe("");
    expect(gameMonsLine(view({ A: { catch: 3 } }))).toBe("Has cambiado 1 de los del juego.");
    expect(gameMonsLine(view({ A: { catch: 3 }, B: { catch: 3 } }))).toBe("Has cambiado 2 de los del juego.");
  });
});
