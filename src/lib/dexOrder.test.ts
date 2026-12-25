import { describe, expect, it } from "vitest";
import type { DexOrderView } from "./api";
import { after, byAdventure, forgotten, isOwn, moved, numbered, orderLine, outOfReach, placeOf } from "./dexOrder";
import { t } from "../i18n";

const view = (more: Partial<DexOrderView> = {}): DexOrderView => ({
  available: true,
  order: { kind: "game", list: [] },
  proposed: { mine_first: ["SPECIES_FORGE_A", "SPECIES_FORGE_B"], only: ["SPECIES_X", "SPECIES_FORGE_A", "SPECIES_Y", "SPECIES_FORGE_B"] },
  game: ["SPECIES_X", "SPECIES_Y", "SPECIES_Z"],
  choices: ["SPECIES_X", "SPECIES_Y", "SPECIES_Z", "SPECIES_W"],
  met: ["SPECIES_X", "SPECIES_Y"],
  asked: [10, 60],
  ...more,
});

describe("el orden de la Pokédex", () => {
  it("lleva a uno a otro sitio y los demás se apartan", () => {
    expect(moved(["a", "b", "c", "d"], 3, 0)).toEqual(["d", "a", "b", "c"]);
    expect(moved(["a", "b", "c", "d"], 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(moved(["a", "b"], 5, 0)).toEqual(["a", "b"]);
  });

  it("entiende el número que se escribe", () => {
    expect(placeOf("1", 5)).toBe(0);
    expect(placeOf(" 004 ", 5)).toBe(3);
    // One too big is the last one.
    expect(placeOf("99", 5)).toBe(4);
    for (const no of ["", "0", "-2", "1.5", "dos"]) expect(placeOf(no, 5), no).toBeNull();
    expect(numbered(7)).toBe("007");
    expect(numbered(1025)).toBe("1025");
  });

  it("sabe quién se queda fuera y quién va detrás", () => {
    expect(forgotten(view(), { kind: "only", list: ["SPECIES_Y"] })).toEqual(["SPECIES_X"]);
    expect(forgotten(view(), { kind: "mine_first", list: [] })).toEqual([]);
    expect(after(view(), { kind: "mine_first", list: ["SPECIES_Z", "SPECIES_W", "SPECIES_FORGE_A"] })).toBe(2);
    expect(after(view(), { kind: "only", list: [] })).toBe(0);
    expect(outOfReach(view(), { kind: "only", list: Array.from({ length: 10 }, (_, i) => `S${i}`) })).toEqual([60]);
    expect(outOfReach(view(), { kind: "mine_first", list: [] })).toEqual([]);
    expect([isOwn("SPECIES_FORGE_A"), isOwn("SPECIES_A")]).toEqual([true, false]);
  });

  it("vuelve al orden de la aventura sin perder a los que se han añadido", () => {
    const { proposed } = view();
    expect(byAdventure(proposed, "only", ["SPECIES_W", "SPECIES_FORGE_B", "SPECIES_X"])).toEqual([...proposed.only, "SPECIES_W"]);
    // One of the game's that is met goes where it is met, among the person's.
    expect(byAdventure(proposed, "mine_first", ["SPECIES_FORGE_B", "SPECIES_Y", "SPECIES_W", "SPECIES_FORGE_A"])).toEqual(["SPECIES_FORGE_A", "SPECIES_Y", "SPECIES_FORGE_B", "SPECIES_W"]);
    expect(byAdventure(proposed, "mine_first", [])).toEqual(proposed.mine_first);
  });

  it("dice cómo es ahora en una línea", () => {
    const name = (id: string) => id.replace("SPECIES_", "");
    expect(orderLine(view(), 0, name)).toBe(t("dexOrder.line.game"));
    expect(orderLine(view(), 2, name)).toBe(t("dexOrder.line.gameOwn"));
    expect(orderLine(view({ order: { kind: "only", list: ["SPECIES_X"] } }), 0, name)).toBe("Solo el que has puesto: X.");
    expect(orderLine(view({ order: { kind: "only", list: ["SPECIES_X", "SPECIES_Y"] } }), 0, name)).toBe("Solo los 2 que has puesto: X y Y.");
    expect(orderLine(view({ order: { kind: "mine_first", list: ["SPECIES_A", "SPECIES_B", "SPECIES_C", "SPECIES_D", "SPECIES_E"] } }), 5, name)).toBe("Primero, A, B, C y 2 más. Después, los del juego.");
  });
});
