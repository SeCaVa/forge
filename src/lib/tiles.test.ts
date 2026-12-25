import { describe, expect, it } from "vitest";
import { ground } from "./tiles";

describe("qué es una casilla para quien la pisa", () => {
  // Tres casillas de ancho y dos de alto: suelo, pared y agua; y debajo agua cerrada al paso, suelo alto y agua honda.
  const view = { width: 3, walk: [0x03, 0x10, 0x01, 0x11, 0x04, 0x00], water: [0, 0, 1, 1, 0, 1] };

  it("distingue suelo, pared y agua", () => {
    expect([0, 1, 2].map((x) => ground(view, { x, y: 0 }))).toEqual(["land", "wall", "water"]);
    // Lo que no deja pasar es pared aunque sea agua, y la altura no dice si algo es agua.
    expect([0, 1, 2].map((x) => ground(view, { x, y: 1 }))).toEqual(["wall", "land", "water"]);
  });

  it("un mapa sin agua no trae la lista", () => {
    expect(ground({ ...view, water: [] }, { x: 2, y: 0 })).toBe("land");
  });
});
