import { describe, expect, it } from "vitest";
import type { Backdrop, Ground } from "./api";
import { losers, NOWHERE, spotsOf, whereLines } from "./backdrops";

const on = (...g: Ground[]) => new Set(g);

describe("where a backdrop comes out", () => {
  it("is each of the grounds in each of the places", () => {
    expect(spotsOf(NOWHERE)).toEqual([{}]);
    expect(spotsOf({ grounds: on("grass", "sand"), places: [] })).toEqual([{ ground: "grass" }, { ground: "sand" }]);
    expect(spotsOf({ grounds: on(), places: ["Bosque"] })).toEqual([{ map: "Bosque" }]);
    expect(spotsOf({ grounds: on("grass", "cave"), places: ["A", "B"] })).toHaveLength(4);
  });

  it("is said place by place, once for the ones that are the same", () => {
    expect(whereLines([{}])).toEqual(["En todos los combates"]);
    expect(whereLines(spotsOf({ grounds: on("grass", "sand", "cave"), places: [] }))).toEqual(["Todo el juego: hierba alta, arena y cuevas"]);
    expect(whereLines([{ map: "A" }, { map: "B" }, { map: "C", ground: "cave" }, { ground: "gym" }])).toEqual(["A y B: todos los combates", "C: cuevas", "Todo el juego: gimnasios"]);
    expect(whereLines(["A", "B", "C", "D", "E"].map((map) => ({ map })))).toEqual(["5 lugares: todos los combates"]);
  });

  it("knows who comes out there now", () => {
    const one = (name: string, spots: Backdrop["spots"]): Backdrop => ({ id: name, name, spots });
    const all = [one("Prado", [{ ground: "grass" }]), one("Bosque", [{ map: "A", ground: "grass" }]), one("Mar", [])];
    expect(losers([{ ground: "grass" }], all)).toEqual(["Prado"]);
    expect(losers([{ map: "A" }], all)).toEqual([]);
  });
});
