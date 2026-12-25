import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { has } from "../i18n";
import type { MovieScene, ShownScene } from "./api";
import { best, BLANK, CROSSINGS, HOWS, INTRO, LENGTHS, LONGEST, MOTIONS, move, moved, nearestOf, newMovie, newPictures, reel, sceneSteps, seconds, SHORTEST, sided, signOf, SWAY, tidy, TREMOR, TURNS, withSign } from "./movieDraft";
import { sizeFor } from "./moviePicture";

const front = { who: { kind: "pokemon", id: "SPECIES_X", which: "battle" }, how: "stay", from: "left", x: 120, y: 128 } as const;
const scene = (what: Partial<MovieScene> = {}): MovieScene => ({ ...BLANK, ...what });
const shown = (what: Partial<ShownScene> = {}): ShownScene => ({
  enter: 32, stay: 100, leave: 32, wait: false, enters: "black", leaves: "black", pictures: [""], width: 240, height: 160, left: 0, above: 0, every: 60,
  way: [[0, 0], [0, 0]], shake: 0, words: null, arrow: null, figure: null, bytes: 1000, took: [], fewer_colours: false, apart: false, hard_to_read: false, floor: 128, covered: false, ...what,
});

describe("una escena de una película", () => {
  it("solo pregunta lo que cambia algo", () => {
    expect(sceneSteps(scene())).toEqual(["behind", "text", "time", "enter", "leave", "front"]);
    expect(sceneSteps(scene({ text: "Hola", pictures: ["a"], front }))).toEqual(["behind", "text", "letters", "time", "enter", "leave", "motion", "front", "act"]);
    // Only spaces are no words.
    expect(sceneSteps(scene({ text: "  \n " }))).not.toContain("letters");
  });

  it("se mueve lo mismo hacia otro lado, y tiembla con sus propias medidas", () => {
    expect(moved(scene(), "left")).toMatchObject({ motion: "left", points: SWAY[0] });
    expect(moved(scene({ motion: "left", points: 40 }), "up")).toMatchObject({ motion: "up", points: 40 });
    expect(moved(scene({ motion: "left", points: 40 }), "shake")).toMatchObject({ motion: "shake", points: TREMOR[1] });
    expect(moved(scene({ motion: "shake", points: 4 }), "down")).toMatchObject({ motion: "down", points: SWAY[0] });
    expect(moved(scene({ motion: "down", points: 4 }), "still").points).toBe(0);
    expect(nearestOf(SWAY, 28)).toBe(20);
  });

  it("no guarda lo que ya no se ve", () => {
    expect(tidy(scene({ pictures: ["a"], colour: "#ffffff", text: " Hola \n", motion: "left", points: 8 }))).toMatchObject({ colour: null, text: "Hola", motion: "left" });
    expect(tidy(scene({ pictures: [], colour: null, motion: "left", points: 8 }))).toMatchObject({ colour: "#000000", motion: "still", points: 0 });
  });

  it("se enseña en su mejor momento", () => {
    expect(best(shown()).at).toBe(131);
    const figure = (x: [number, number], when: [number, number]) => shown({ figure: { poses: [""], width: 16, height: 32, walk: [], still: [{ pose: 0, flip: false, frames: 60 }], x, top: 0, when, appears: false } });
    expect(best(figure([-16, 240], [40, 120])).at).toBe(80);
    expect(best(figure([-16, 100], [16, 90])).at).toBe(90);
    expect(best(figure([100, 240], [50, 164])).at).toBe(50);
  });
});

describe("una película", () => {
  it("empieza vacía, o con su letrero", () => {
    expect(newMovie(INTRO)).toMatchObject({ id: "intro", skip: true, scenes: [], music: null });
    expect(newMovie("").skip).toBe(false);
    expect(signOf("Ana presenta")).toMatchObject({ text: "Ana presenta", place: "middle", colour: "#000000", pictures: [] });
  });

  it("lleva en su letrero lo último que se ha contestado, y no toca lo demás", () => {
    let made = 0;
    const item = (one: MovieScene) => ({ key: made++, scene: one });
    const said = (what: { items: { scene: MovieScene }[] }) => what.items.map((i) => i.scene.text);
    const first = withSign([], null, "Pepito", item);
    expect(said(first)).toEqual(["Pepito"]);
    // The person has given it a colour and has put another scene before it.
    const items = [item(scene({ text: "Hace años" })), { ...first.items[0], scene: { ...first.items[0].scene, colour: "#101010" } }];
    const second = withSign(items, first.signed, "Pepita", item);
    expect(second.items[1]).toEqual({ key: 0, scene: { ...signOf("Pepita"), colour: "#101010" } });
    expect(withSign(second.items, second.signed, "Pepita", item).items).toBe(second.items);
    const third = withSign(second.items, second.signed, null, item);
    expect(said(third)).toEqual(["Hace años"]);
    // Changing one's mind twice loses nothing: it comes back as it was, where it was.
    const back = withSign(third.items, withSign(third.items, third.signed, null, item).signed, "Pepa", item);
    expect(back.items.map((i) => i.scene)).toEqual([items[0].scene, { ...signOf("Pepa"), colour: "#101010" }]);
    expect(said(withSign([], third.signed, "Pepa", item))).toEqual(["Pepa"]);
    // One that was taken away by hand does not come back by itself, but where nothing is left there would be no movie.
    const without = [second.items[0]];
    expect(withSign(without, second.signed, "Pepita", item).items).toBe(without);
    expect(said(withSign([], second.signed, "Pepita", item))).toEqual(["Pepita"]);
  });

  it("cambia de orden, suma lo que dura y solo manda las imágenes que usa", () => {
    expect(move(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(move(["a", "b", "c"], 0, 1)).toEqual(["b", "a", "c"]);
    expect(reel([shown(), null, shown({ stay: 36 })], true, false)).toMatchObject({ frames: 264, bytes: 2000, skip: true });
    expect(newPictures([scene({ pictures: ["n1", "0123456789abcdef.png"] })], { n1: "uno", n2: "dos" })).toEqual({ n1: "uno" });
    expect(seconds(150)).toBe("2,5");
  });

  it("encoge las fotos, pero no lo que está hecho punto a punto para la pantalla", () => {
    expect([sizeFor(240, 160), sizeFor(960, 640), sizeFor(300, 200)]).toEqual([[240, 160], [960, 640], [300, 200]]);
    expect(sizeFor(4000, 3000)).toEqual([560, 420]);
    expect(sizeFor(4000, 500)).toEqual([3200, 400]);
  });

  it("tiene palabras para todo lo que se puede elegir, que es lo que el núcleo conoce", () => {
    const core = readFileSync(join(__dirname, "../../crates/forge-core/src/movie.rs"), "utf8");
    const names = (what: string) => {
      const body = core.slice(core.indexOf(`pub enum ${what} {`));
      return [...body.slice(0, body.indexOf("\n}")).matchAll(/^ {4}(\w+),/gm)].map((m) => m[1].toLowerCase());
    };
    expect(names("Crossing")).toEqual(CROSSINGS);
    expect(names("Motion")).toEqual(MOTIONS);
    expect(names("How")).toEqual(HOWS);
    const said = [
      ...CROSSINGS.flatMap((c) => [`enter.${c}`, `enter.${c}Help`, `leave.${c}`, `leave.${c}Help`]),
      ...MOTIONS.flatMap((m) => [`motion.${m}`, `motion.${m}Help`]),
      ...HOWS.flatMap((h) => [`act.${h}`, `act.${h}Help`, ...(sided(h) ? [`act.side.${h}`] : [])]),
      ...TURNS.map((_, i) => `behind.turns.${i}`),
    ];
    for (const key of said) expect(has(`movie.scene.${key}`), key).toBe(true);
    for (const a of names("After")) expect(has(`movie.after.${a}Help`), a).toBe(true);
    // What the core takes.
    const range = /const SECONDS: .* = ([\d.]+)\.\.=([\d.]+);/.exec(core)!;
    expect([SHORTEST, LONGEST]).toEqual([Number(range[1]), Number(range[2])]);
    expect(Math.max(...SWAY)).toBe(Number(/MOST_POINTS: u32 = (\d+)/.exec(core)![1]));
    expect(Math.max(...TREMOR)).toBe(Number(/MOST_SHAKE: u32 = (\d+)/.exec(core)![1]));
    expect(LENGTHS.every((s) => s >= SHORTEST && s <= LONGEST)).toBe(true);
  });
});
