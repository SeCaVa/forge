import { describe, expect, it } from "vitest";
import type { MapEntry } from "./api";
import { fitsGame, internalName, tallestFor, templateFor, validSide } from "./mapNames";

const map = (name: string): MapEntry => ({ group: "", name, id: "", layout: "", region: null, place: "", own: false });

describe("nombres de mapas", () => {
  it("convierte lo que escribe la gente en el nombre que pide el motor", () => {
    expect(internalName("Mi pueblo del norte 2")).toBe("MiPuebloDelNorte2");
    expect(internalName("  cañón  ÁRIDO ")).toBe("CanonARIDO");
    expect(internalName("3 islas")).toBe("Mapa3Islas");
    expect(internalName("¡¿?!")).toBe("");
    expect(internalName("a".repeat(60)).length).toBe(40);
  });

  it("elige el mapa de partida del propio juego", () => {
    const maps = ["PetalburgCity", "LittlerootTown", "Route103", "Route101", "OldaleTown_House1", "RusturfTunnel", "PalletTown_Frlg", "Route1_Frlg"].map(map);
    expect(templateFor("town", maps, "emerald")).toBe("LittlerootTown");
    expect(templateFor("route", maps, "emerald")).toBe("Route101");
    expect(templateFor("house", maps, "emerald")).toBe("OldaleTown_House1");
    expect(templateFor("cave", maps, "emerald")).toBe("RusturfTunnel");
    expect(templateFor("town", maps, "firered")).toBe("PalletTown_Frlg");
    expect(templateFor("route", maps, "firered")).toBe("Route1_Frlg");
    // nothing of that kind in the game's own maps: any map of the project will do
    expect(templateFor("cave", maps, "firered")).toBe("RusturfTunnel");
    expect(templateFor("cave", [map("LittlerootTown")], "emerald")).toBeNull();
  });

  it("limita el tamaño", () => {
    expect(validSide(4) && validSide(100)).toBe(true);
    expect(validSide(3) || validSide(101) || validSide(7.5) || validSide(NaN)).toBe(false);
  });

  it("sabe qué mapas caben en el juego", () => {
    // the tallest map of the game itself fits: Route 119 (40×140)
    expect(fitsGame(40, 140) && fitsGame(1, 1) && fitsGame(100, 75)).toBe(true);
    // 100×100 is within the sides but not within the total
    expect(fitsGame(100, 100) || fitsGame(100, 76) || fitsGame(0, 10) || fitsGame(256, 1) || fitsGame(10.5, 10)).toBe(false);
    expect([tallestFor(100), tallestFor(20), tallestFor(1)]).toEqual([75, 255, 255]);
    expect(fitsGame(100, tallestFor(100)) && !fitsGame(100, tallestFor(100) + 1)).toBe(true);
  });
});
