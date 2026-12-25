import { describe, expect, it } from "vitest";
import type { WildSeen } from "./api";
import { another, faces, nobody, now, ratesFor, rocksFor, stepsFor, toDrafts, toRows, wrongLevels } from "./wild";

const row = (species: string, common = 3) => ({ species, min: 3, max: 5, common });

describe("Pokémon salvajes", () => {
  it("dice cada cuántos pasos sale uno", () => {
    expect([36, 20, 10, 4, 180].map(stepsFor)).toEqual([5, 9, 18, 45, 1]);
    expect([180, 90, 45, 20].map(rocksFor)).toEqual([100, 50, 25, 11]);
  });

  it("ofrece lo de siempre y lo que tenga el juego, sin repetir lo que se diría igual", () => {
    expect(ratesFor("land", 20)).toEqual([36, 20, 10, 4]);
    expect(ratesFor("land", 7)).toEqual([36, 20, 10, 7, 4]);
    // 21 y 20 son «uno cada 9 pasos» los dos: se queda el del juego.
    expect(ratesFor("land", 21)).toEqual([36, 21, 10, 4]);
    expect(ratesFor("land", 0)).toEqual([36, 20, 10, 4]);
    expect(ratesFor("rocks", 50, 90)).toEqual([180, 90, 50, 45, 20]);
  });

  it("enseña lo de la persona si lo ha cambiado, y si no lo del juego", () => {
    const game = { rate: 20, lists: [[row("A"), row("B")]] };
    const seen: WildSeen = { kind: "land", spots: 9, floor: false, rates: [[60, 40]], game, game_shares: [[60, 40]], own: null, own_shares: [] };
    expect(now(seen).zone).toBe(game);
    const own = { rate: 4, lists: [[]] };
    expect(nobody(now({ ...seen, own, own_shares: [[]] }).zone)).toBe(true);
  });

  it("enseña primero a los más comunes", () => {
    expect(faces([row("A"), row("B")], [20, 80])).toEqual([
      { species: "B", share: 80 },
      { species: "A", share: 20 },
    ]);
  });

  it("los niveles van del 1 al 100 y el primero es el más bajo", () => {
    const of = (min: string, max: string) => wrongLevels({ species: "A", min, max, common: 3 });
    expect([of("3", "5"), of("5", "5"), of("", "5"), of("0", "5"), of("3", "101"), of("9", "5")]).toEqual([null, null, "limit", "limit", "limit", "order"]);
  });

  it("el siguiente empieza con los niveles del anterior", () => {
    const list = toDrafts([[{ ...row("A"), min: 20, max: 22 }]]);
    expect(another("B", list[0], [])).toEqual({ species: "B", min: "20", max: "22", common: 3 });
    expect(another("B", [], list)).toMatchObject({ min: "20" });
    expect(another("B", [], [])).toMatchObject({ min: "3", max: "5" });
    expect(toRows(list)).toEqual([[{ ...row("A"), min: 20, max: 22 }]]);
  });
});
