import { afterEach, describe, expect, it } from "vitest";
import type { MapEntry } from "./api";
import { describe as nameOf, groupName, insideOf, learnPlaces, looksFor, namePlaces, pieceName, placeName, placeOfId } from "./places";

const map = (name: string, place = "", own = false): MapEntry => ({ group: "", name, id: "MAP_" + name.toUpperCase(), layout: "", region: null, place, own });

afterEach(() => learnPlaces([]));

describe("nombres de los mapas", () => {
  it("dice las partes del nombre de la carpeta con palabras", () => {
    const said = { "1F": "planta 1", B2F: "sótano 2", "3R": "sala 3", "4P": "4 jugadores", House: "Casa", House3: "Casa 3", Mart: "Tienda Pokémon", PokemonCenter: "Centro Pokémon" };
    for (const [piece, text] of Object.entries(said)) expect(pieceName(piece), piece).toBe(text);
    // One the game does not have: its own words, apart.
    expect(pieceName("SecretGarden2")).toBe("Secret garden 2");
  });

  it("nombra cada mapa por su sitio y por lo que hay dentro", () => {
    expect(nameOf(map("OldaleTown", "Pueblo Escaso"))).toBe("Pueblo Escaso");
    expect(nameOf(map("OldaleTown_PokemonCenter_1F", "Pueblo Escaso"))).toBe("Pueblo Escaso · Centro Pokémon, planta 1");
    expect(nameOf(map("ViridianCity_House_Frlg", "Ciudad Verde"))).toBe("Ciudad Verde · Casa");
    // The place already says it.
    expect(nameOf(map("FiveIsland_Meadow_Frlg", "Prado Isla Inta"))).toBe("Prado Isla Inta");
    // In no place: by what it is.
    expect(nameOf(map("BattleColosseum_2P"))).toBe("Coliseo, 2 jugadores");
    // Made here: as the person called it, even inside a place of the game.
    expect(nameOf(map("PuebloSecreto_1F", "Villa Raíz", true))).toBe("PuebloSecreto_1F");
    expect(nameOf({ ...map("CanonDeInigo", "Villa Raíz", true), title: "Cañón de Íñigo" })).toBe("Cañón de Íñigo");
  });

  it("no hay dos mapas con el mismo nombre", () => {
    const names = namePlaces([map("Uno_House", "Pueblo"), map("Dos_House", "Pueblo"), map("Tres", "Ruta")]);
    expect([...names.values()]).toEqual(["Pueblo · Casa (Uno_House)", "Pueblo · Casa (Dos_House)", "Ruta"]);
  });

  it("encuentra un mapa por su nombre en pantalla, sin tildes, o por el de su carpeta", () => {
    const maps = [map("LittlerootTown", "Villa Raíz"), map("OldaleTown_PokemonCenter_1F", "Pueblo Escaso"), map("MiPueblo", "", true)];
    learnPlaces(maps);
    const found = (typed: string) => maps.filter(looksFor(typed)).map((m) => m.name);
    expect(found("")).toHaveLength(3);
    expect(found("raiz")).toEqual(["LittlerootTown"]);
    expect(found("centro escaso")).toEqual(["OldaleTown_PokemonCenter_1F"]);
    expect(found("oldaletown_pokemon")).toEqual(["OldaleTown_PokemonCenter_1F"]);
    expect(found("map_littleroottown")).toEqual(["LittlerootTown"]);
    expect(found("mi pueblo")).toEqual(["MiPueblo"]);
    expect(found("no existe")).toEqual([]);
  });

  it("solo sabe los nombres del proyecto abierto", () => {
    learnPlaces([map("LittlerootTown", "Villa Raíz")]);
    expect(placeName("LittlerootTown")).toBe("Villa Raíz");
    expect(placeOfId("MAP_LITTLEROOTTOWN")).toBe("Villa Raíz");
    expect(placeName("Otro")).toBe("Otro");
    expect(placeOfId("MAP_OTRO")).toBeUndefined();
  });

  it("nombra los grupos, y dentro de uno no repite el sitio", () => {
    const house = map("OldaleTown_House1", "Pueblo Escaso");
    learnPlaces([house]);
    expect(groupName("TownsAndRoutes", [])).toBe("Pueblos y rutas");
    expect(groupName("TownsAndRoutes_Frlg", [])).toBe("Pueblos y rutas");
    expect(groupName("IndoorOldale", [house])).toBe("Interiores · Pueblo Escaso");
    expect(groupName("MiGrupo", [house])).toBe("MiGrupo");
    expect(insideOf("Interiores · Pueblo Escaso", house)).toBe("Casa 1");
    expect(insideOf("Pueblos y rutas", house)).toBe("Pueblo Escaso · Casa 1");
  });
});
