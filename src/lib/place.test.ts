import { describe, expect, it } from "vitest";
import type { PlaceView } from "./api";
import { apart, asksWho, draftOf, framesFor, frameShown, placeChange, placeSteps, reachesOthers } from "./place";

const view = (what: Partial<PlaceView> = {}): PlaceView => ({
  name: "VILLA UNO",
  place: "MAPSEC_A",
  same: ["VillaUno_Casa"],
  sign: true,
  frame: "wood",
  frames: ["wood", "marble", "stone"],
  new_frame: "wood",
  near: null,
  music: "MUS_A",
  weather: "WEATHER_SUNNY",
  weathers: ["WEATHER_SUNNY", "WEATHER_RAIN"],
  bike: true,
  escape: false,
  dark: false,
  changed: false,
  place_changed: false,
  places: [
    { id: "MAPSEC_A", name: "Villa Uno", own: false, frame: "wood" },
    { id: "MAPSEC_B", name: "Ruta Dos", own: false, frame: "stone" },
    { id: "MAPSEC_FORGE_1", name: "Mi Sitio", own: true, frame: "marble" },
  ],
  free: 43,
  name_length: 16,
  ...what,
});

describe("cómo es un lugar", () => {
  it("sin tocar nada no cambia nada", () => {
    for (const part of ["name", "music", "weather", "can"] as const) expect(placeChange(view(), { ...draftOf(view(), false), part })).toEqual({});
  });

  it("solo pregunta dónde cuando el nombre es también de otros mapas", () => {
    const typed = { ...draftOf(view(), false), text: "Pueblo  Brisa " };
    expect(placeSteps(view(), typed)).toEqual(["what", "name", "who", "sign", "summary"]);
    expect(placeSteps(view({ same: [] }), typed)).toEqual(["what", "name", "sign", "summary"]);
    expect(placeSteps(view(), draftOf(view(), false))).toEqual(["what", "name", "sign", "summary"]);
    expect(placeChange(view(), typed)).toEqual({ name: { kind: "written", text: "Pueblo Brisa", everywhere: true } });
    expect(reachesOthers(view(), typed, placeChange(view(), typed))).toBe(true);
  });

  it("un nombre solo para este mapa lo hace un lugar aparte, que se pone donde se quiera", () => {
    const typed = { ...draftOf(view(), false), text: "Pueblo Brisa", everywhere: false, frame: "stone", near: "MAPSEC_B" };
    expect(apart(view(), typed)).toBe(true);
    expect(placeSteps(view(), typed)).toEqual(["what", "name", "who", "sign", "near", "summary"]);
    expect(placeChange(view(), typed)).toEqual({ name: { kind: "written", text: "Pueblo Brisa", everywhere: false }, frame: "stone", near: "MAPSEC_B" });
    expect(reachesOthers(view(), typed, placeChange(view(), typed))).toBe(false);
  });

  it("en un mapa hecho en Forge, lo normal es que el nombre sea solo suyo", () => {
    const typed = { ...draftOf(view(), true), text: "Pueblo Brisa" };
    expect(asksWho(view(), typed)).toBe(true);
    expect(placeChange(view(), typed).name).toEqual({ kind: "written", text: "Pueblo Brisa", everywhere: false });
  });

  it("un lugar sin nombre se lleva el suyo sin preguntar", () => {
    const boat = view({ name: "", place: "MAPSEC_DYNAMIC", same: [], frame: null });
    const typed = { ...draftOf(boat, false), text: "Barco" };
    expect(placeSteps(boat, typed)).toEqual(["what", "name", "sign", "near", "summary"]);
    expect(placeChange(boat, typed).name).toEqual({ kind: "written", text: "Barco", everywhere: false });
    expect(frameShown(boat, typed)).toBe("wood");
  });

  it("el nombre de otro lugar trae su dibujo, que no se cambia desde aquí", () => {
    const other = { ...draftOf(view(), false), of: "MAPSEC_B", frame: "marble" };
    expect(framesFor(view(), other)).toEqual([]);
    expect(frameShown(view(), other)).toBe("stone");
    expect(placeChange(view(), other)).toEqual({ name: { kind: "of", place: "MAPSEC_B" } });
    expect(placeSteps(view(), other)).toEqual(["what", "name", "sign", "summary"]);
  });

  it("donde el juego usa siempre el mismo dibujo no se ofrece ninguno", () => {
    const kanto = view({ frame: null, new_frame: null });
    expect(framesFor(kanto, draftOf(kanto, false))).toEqual([]);
    expect(frameShown(kanto, draftOf(kanto, false))).toBe("wood");
    expect(placeChange(kanto, { ...draftOf(kanto, false), frame: "stone" })).toEqual({});
  });

  it("sin rótulo no se guarda qué dibujo tendría", () => {
    expect(placeChange(view(), { ...draftOf(view(), false), sign: false, frame: "stone" })).toEqual({ sign: false });
  });

  it("cada parte guarda solo lo suyo", () => {
    const all = { ...draftOf(view(), false), text: "Otro", music: "MUS_B", weather: "WEATHER_RAIN", dark: true };
    expect(placeChange(view(), { ...all, part: "music" })).toEqual({ music: "MUS_B" });
    expect(placeChange(view(), { ...all, part: "weather" })).toEqual({ weather: "WEATHER_RAIN" });
    expect(placeChange(view(), { ...all, part: "can" })).toEqual({ dark: true });
  });
});
