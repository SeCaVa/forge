import { describe, expect, it } from "vitest";
import type { DrawingsView, Sheet, Subject } from "./api";
import { alsoDyed, backTakes, coloursOf, dyed, faceOf, fixedColours, floorOf, fromSheet, heldColours, heroPart, inList, isOne, listOf, lookNames, moveNames, nameOf, othersOf, poseGroups, poseNames, repainted, some, stands, stepsOf, subjectKey, subjectName, toSheet, whatsOf, type Asked, type Names } from "./drawings";
import { onConsole, sameDrawing, withColour, type Colour } from "./pixels";
import { has, inLanguage } from "../i18n";

const grey = (n: number): Colour => [n * 16, n * 16, n * 16].map((v) => (v >> 3 << 3) | (v >> 5)) as Colour;
const list: Colour[] = Array.from({ length: 16 }, (_, i) => grey(i));
const back: Colour[] = [list[0], ...list.slice(1).reverse()];
const sheet: Sheet = { width: 2, height: 2, poses: ["01af", "0000"], colours: list, shiny: back };

const asked = (more: Partial<Asked>): Asked => ({ start: "any", what: null, fresh: false, parts: 0, sized: false, shared: false, ...more });
const person: Subject = { kind: "person", id: "OBJ_EVENT_GFX_ANA" };
const view: Pick<DrawingsView, "heroes" | "films" | "berries"> = {
  berries: ["soil", "ITEM_X_BERRY"],
  films: [
    { film: "intro", scene: "ride", pictures: [{ kind: "film", id: "torchic" }, { kind: "film", id: "manectric" }] },
    { film: "credits", scene: "heroes", pictures: [{ kind: "film", id: "torchic" }, { kind: "film", id: "the_end" }] },
  ],
  heroes: [
    [{ key: "walk", subject: { kind: "person", id: "OBJ_EVENT_GFX_EL" } }],
    [{ key: "walk", subject: { kind: "person", id: "OBJ_EVENT_GFX_ELLA" } }, { key: "head", subject: { kind: "head", girl: true } }],
  ],
};
const names: Names = { sprites: [{ id: "OBJ_EVENT_GFX_ANA", name: "Ana" }], species: [{ id: "SPECIES_UNO", name: "Uno" }], items: [], trainers: [] };

describe("un dibujo del núcleo en el lienzo", () => {
  it("va y vuelve igual", () => {
    const d = fromSheet(sheet);
    expect([...d.poses[0]]).toEqual([0, 1, 10, 15]);
    expect(toSheet(d)).toEqual(sheet);
    expect(sameDrawing(fromSheet(toSheet(d)), d)).toBe(true);
  });

  it("también con muchos colores y con los de cada momento", () => {
    const many: Colour[] = [...list, ...list, ...list, ...list];
    const big: Sheet = { width: 2, height: 2, poses: ["0f_-"], colours: many, looks: [many, [...many].reverse()] };
    const d = fromSheet(big);
    expect([...d.poses[0]]).toEqual([0, 15, 63, 62]);
    expect(toSheet(d)).toEqual(big);
    expect(repainted(d, withColour(d, 2, 3, [255, 0, 0]))).toBe(true);
    expect(lookNames(d, { looks: ["day", "sunset"], fixed: [], after: [], theirs: {}, back: [], twins: [], squares: null, mon: null, whole: true })).toEqual(["De día", "Al atardecer"]);
    expect(lookNames({ ...d, looks: [] })).toEqual([]);
  });

  it("dice de qué lista son sus colores", () => {
    const d = fromSheet({ ...sheet, shiny: undefined });
    expect(toSheet(d, [back, list]).list).toBe(1);
    expect(toSheet(d, [back]).list).toBeUndefined();
    expect(toSheet(d)).not.toHaveProperty("shiny");
  });

  it("al cambiar de lista cada punto coge el color más parecido", () => {
    const d = fromSheet({ ...sheet, shiny: undefined });
    const other = inList(d, back);
    expect(listOf(other, [list, back])).toBe(1);
    // Los mismos colores en otro orden: se ve igual.
    expect([...other.poses[0]].map((c) => other.colours[c])).toEqual([...d.poses[0]].map((c) => d.colours[c]));
    expect(inList(d, list)).toBe(d);
  });

  it("sabe si se han cambiado los colores, también los de variocolor", () => {
    const d = fromSheet(sheet);
    expect(repainted(d, { ...d, poses: [d.poses[1], d.poses[1]] })).toBe(false);
    expect(repainted(d, withColour(d, 0, 3, [255, 0, 0]))).toBe(true);
    expect(repainted(d, withColour(d, 1, 3, [255, 0, 0]))).toBe(true);
  });
});

describe("cómo se llama cada cosa", () => {
  it("las posturas, sin repetir ninguna", () => {
    const poses = [{ key: "face", side: "south", n: 0 }, { key: "go", side: "south", n: 1 }, { key: "go", side: "south", n: 2 }, { key: "stay_still", n: 0 }, { key: "still", n: 0 }];
    expect(poseNames(poses)).toEqual(["Quieto de frente", "Andando de frente 1", "Andando de frente 2", "Quieto 1", "Quieto 2"]);
    expect(poseNames([{ key: "go", side: "west", n: 1 }], { kind: "person", id: "OBJ_EVENT_GFX_X_MACH_BIKE" })).toEqual(["En marcha de lado 1"]);
    expect(poseNames([{ key: "algo_nuevo", n: 0 }])).toEqual(["Otra postura"]);
    expect(moveNames([{ key: "run", side: "north", steps: [] }])[0].name).toBe("Corriendo de espaldas");
  });

  it("todo lo que se puede dibujar", () => {
    expect(subjectName(person, view, names)).toBe("Ana");
    expect(subjectName({ kind: "person", id: "OBJ_EVENT_GFX_ELLA" }, view, names)).toBe("La protagonista (andando y corriendo)");
    expect(subjectName({ kind: "head", girl: false }, view, names)).toBe("El protagonista (su cabecita en el mapa de la región)");
    expect(subjectName({ kind: "pokemon", id: "SPECIES_UNO", which: "icon_female" }, view, names)).toBe("Uno (el icono de la hembra)");
    expect(subjectName({ kind: "item", id: "ITEM_X" }, view, names)).toBe("Uno del juego");
    expect(nameOf("trainer", "TRAINER_PIC_OLD_MAN", names)).toMatch(/anciano/);
    expect(subjectName({ kind: "pokemon", id: "SPECIES_UNO", which: "follow" }, view, names)).toBe("Uno (siguiéndote por el mapa)");
    expect(subjectName({ kind: "berry", id: "soil" }, view, names)).not.toMatch(/\(/);
    expect(subjectName({ kind: "berry", id: "ITEM_X" }, view, { ...names, items: [{ id: "ITEM_X", name: "Baya Equis" }] })).toBe("Baya Equis (creciendo)");
    // Lo que sale en las dos películas no se llama como lo de una sola.
    const film = (id: string) => subjectName({ kind: "film", id }, view, names).replace(/.*\(/, "(");
    expect(new Set([film("torchic"), film("manectric"), film("the_end")]).size).toBe(3);
    expect(faceOf(view.films[0]).kind === "film" && faceOf(view.films[0])).toEqual({ kind: "film", id: "manectric" });
    expect(faceOf(view.films[1])).toEqual({ kind: "film", id: "torchic" });
    expect(heroPart({ kind: "head", girl: true }, view)).toEqual({ girl: true, key: "head" });
  });

  it("no confunde una cosa con otra", () => {
    const all: Subject[] = [person, { kind: "trainer", id: "X" }, { kind: "trainer", id: "X", behind: true }, { kind: "pokemon", id: "X", which: "battle" }, { kind: "pokemon", id: "X", which: "icon" }, { kind: "item", id: "X" }, { kind: "head", girl: true }, { kind: "head", girl: false }, { kind: "speech", girl: true }, { kind: "berry", id: "X" }, { kind: "film", id: "X" }, { kind: "pokemon", id: "X", which: "follow" }, { kind: "pokemon", id: "X", which: "follow_female" }];
    expect(new Set(all.map(subjectKey)).size).toBe(all.length);
  });

  it("dice unos cuantos nombres y cuántos quedan", () => {
    expect(some(["Uno"])).toBe("Uno");
    expect(some(["Uno", "Dos", "Uno"])).toBe("Uno y Dos");
    expect(some(["A", "B", "C", "D", "E", "F"])).toBe("A, B, C, D y 2 más");
  });

  it("al volver al original avisa de quién pierde también los colores", () => {
    const more: Names = { ...names, species: [...names.species, { id: "SPECIES_DOS", name: "Dos" }, { id: "SPECIES_TRES", name: "Tres" }] };
    const one = (which: "battle" | "female"): Subject => ({ kind: "pokemon", id: "SPECIES_UNO", which });
    expect(othersOf(one("battle"), ["SPECIES_UNO", "SPECIES_DOS"], more)).toEqual(["su hembra", "Dos"]);
    expect(othersOf(one("female"), ["SPECIES_UNO"], more)).toEqual(["su macho"]);
    const items: Names = { ...more, items: ["UNA", "DOS", "TRES"].map((n) => ({ id: `ITEM_${n}`, name: n })) };
    const said = (tinted: string[], recoloured = true) => backTakes({ kind: "item", id: "ITEM_UNA" }, { recoloured, tinted }, items);
    expect(said(["ITEM_DOS"])).toBe("También vuelven los colores de DOS, que usa los mismos.");
    expect(said(["ITEM_DOS", "ITEM_TRES"])).toBe("También vuelven los colores de DOS y TRES, que usan los mismos.");
    // De la gente y de los Pokémon, cada uno vuelve por su cuenta.
    const alone = [backTakes(person, { recoloured: true, tinted: ["OBJ_EVENT_GFX_EVA"] }, more), backTakes(one("battle"), { recoloured: true, tinted: ["SPECIES_UNO"] }, more)];
    expect([said([]), said(["ITEM_DOS"], false), ...alone]).toEqual(["", "", "", ""]);
  });

  it("una imagen traída pisa donde pisaba el dibujo", () => {
    const poses = [{ key: "front", n: 1 }, { key: "front", n: 2 }, { key: "back", n: 0 }];
    const row = (y: number) => Uint8Array.from({ length: 16 }, (_, i) => (Math.floor(i / 4) === y ? 3 : 0));
    const d = { ...fromSheet({ width: 4, height: 4, poses: ["0".repeat(16)], colours: [] }), poses: [row(1), row(9), row(3)] };
    expect([0, 1, 2].map((n) => floorOf(d, n, { poses, floors: [] }))).toEqual([2, 2, 0]);
    expect(floorOf({ ...d, poses: [row(9), row(9), row(9)] }, 0, { poses, floors: [] })).toBe(0);
    // El macho y la hembra pisan a la misma altura, esté como esté dibujado.
    expect([0, 1, 2].map((n) => floorOf(d, n, { poses, floors: [9, 9, 1] }))).toEqual([9, 9, 1]);
  });

  it("tiene palabras para todo lo que da el núcleo", () => {
    const keys = "face go run get_on_off_pokemon bunny_hop_back_wheel bunny_hop_front_wheel standing_wheelie_back_wheel standing_wheelie_front_wheel moving_wheelie field_move take_out_rod put_away_rod hooked_pokemon nurse_bow stay_still remove_obstacle seeker still front back throw item head speech icon footprint";
    for (const k of keys.split(" ")) expect(has(`draw.pose.${k}`), k).toBe(true);
    for (const k of "battle behind walk mach_bike acro_bike bike surf underwater fish field_move water decorate seeker seeker_bike head speech".split(" ")) expect(has(`drawings.hero.${k}`), k).toBe(true);
  });

  it("la gente y los Pokémon en combate pisan el suelo", () => {
    expect([stands("person"), stands("trainer"), stands("pokemon", "battle"), stands("pokemon", "female")]).toEqual([true, true, true, true]);
    expect([stands("berry"), stands("pokemon", "follow"), stands("pokemon", "follow_female"), stands("film")]).toEqual([true, true, true, false]);
    expect([stands("pokemon", "icon"), stands("pokemon", "footprint"), stands("item"), stands("head"), stands("speech")]).not.toContain(true);
  });
});

describe("lo que se mueve", () => {
  it("son una misma cosa las posturas que hacen lo mismo hacia el mismo lado", () => {
    const groups = poseGroups([{ key: "face", side: "south", n: 0 }, { key: "go", side: "south", n: 1 }, { key: "go", side: "south", n: 2 }, { key: "go", side: "north", n: 1 }, { key: "front", n: 1 }, { key: "front", n: 2 }]);
    expect(groups[1]).toBe(groups[2]);
    expect(groups[4]).toBe(groups[5]);
    expect(new Set(groups).size).toBe(4);
  });

  it("al pintarlo de nuevo se quedan los colores de las otras posturas, los del juego y los de los demás", () => {
    const d = { ...fromSheet(sheet), poses: [[0, 1, 1, 2], [3, 0, 0, 9], [9, 4, 0, 0]].map((p) => Uint8Array.from(p)) };
    expect(heldColours(d, [0])).toEqual([3, 4, 9]);
    expect(heldColours(d, [0, 1])).toEqual([4, 9]);
    expect(heldColours(d, [0, 1, 2])).toEqual([]);
    expect(heldColours(d, [0, 1, 2], { fixed: [12, 0], theirs: { torchic: [5, 2], volbeat: [2] } })).toEqual([2, 5, 12]);
  });
});

describe("las preguntas", () => {
  it("de algo del juego", () => {
    expect(stepsOf(asked({}))).toEqual(["what", "fresh", "who", "part", "draw"]);
    expect(stepsOf(asked({ what: "person", parts: 1 }))).toEqual(["what", "fresh", "who", "draw"]);
    expect(stepsOf(asked({ what: "person", parts: 1, shared: true }))).toEqual(["what", "fresh", "who", "draw", "colours"]);
    expect(stepsOf(asked({ what: "hero" }))).toEqual(["what", "who", "part", "draw"]);
    expect(stepsOf(asked({ what: "item", parts: 1 }))).toEqual(["what", "who", "draw"]);
  });

  it("de alguien nuevo", () => {
    expect(stepsOf(asked({ what: "person", fresh: true }))).toEqual(["what", "fresh", "from", "draw", "name"]);
    expect(stepsOf(asked({ what: "person", fresh: true, sized: true }))).toEqual(["what", "fresh", "from", "size", "draw", "name"]);
    // Un Pokémon nuevo tiene su propia ventana.
    expect(stepsOf(asked({ what: "pokemon", fresh: true }))).toEqual(["what", "fresh"]);
    // Y lo que se mueve solo, también.
    expect(stepsOf(asked({ what: "thing" }))).toEqual(["what"]);
    // De un objeto no hay nuevos, aunque antes se hubiera dicho que sí.
    expect(stepsOf(asked({ what: "item", fresh: true, parts: 1 }))).toEqual(["what", "who", "draw"]);
  });

  it("de lo que crece y de la intro, que no pueden ser nuevos", () => {
    expect(stepsOf(asked({ what: "berry", parts: 1 }))).toEqual(["what", "who", "draw"]);
    expect(stepsOf(asked({ what: "film", fresh: true, parts: 12 }))).toEqual(["what", "who", "part", "draw"]);
    expect(whatsOf({ ...view, available: true })).toEqual(["pokemon", "person", "thing", "trainer", "hero", "item", "berry", "film"]);
    // Rojo Fuego no tiene bayas plantadas.
    expect(whatsOf({ available: false, berries: [], films: [] })).toEqual(["pokemon", "person", "trainer", "hero", "item"]);
  });

  it("avisa de los demás solo si cambia un color que también es suyo", () => {
    const d = { ...fromSheet({ ...sheet, shiny: undefined }), looks: [list.map(onConsole)] };
    const [mine, theirs] = [withColour(d, 0, 5, [255, 0, 0]), withColour(d, 1, 3, [255, 0, 0])];
    expect([dyed(d, d, [3]), dyed(d, mine, [3]), dyed(d, theirs, [3]), dyed(d, theirs, [])]).toEqual([false, false, true, false]);
    const film: Subject = { kind: "film", id: "s1_plants" };
    expect(othersOf(film, ["s1_plants", "s1_bushes", "s1_leaves"], names)).toEqual(["los arbustos", "las hojas grandes"]);
    expect(inLanguage("en", () => othersOf(film, ["s1_plants", "s1_bushes"], names))).toEqual(["the bushes"]);
    expect(othersOf(film, ["map_surfacing"], names)).toEqual(["lo que se mueve bajo el agua"]);
    expect(inLanguage("en", () => othersOf(film, ["map_surfacing"], names))).toEqual(["what moves underwater"]);
    expect(coloursOf("drawWizard.draw.tintedOne", ["el sol"])).toBe("También cambiarán los colores del sol, que usa los mismos.");
    // Cada uno de los demás solo pinta con algunos.
    const tinted = ["s1_bushes", "s1_leaves"];
    const own = { looks: [], fixed: [], after: [], theirs: { s1_bushes: [3], s1_leaves: [3, 5] }, back: ["s1_leaves"], twins: [], squares: null, mon: null, whole: true };
    expect([d, mine, theirs, withColour(d, 0, 9, [255, 0, 0])].map((now) => alsoDyed(d, now, { tinted, film: own }))).toEqual([[], ["s1_leaves"], tinted, []]);
    expect([alsoDyed(d, mine, { tinted }), alsoDyed(d, d, { tinted })]).toEqual([tinted, []]);
    // Uno solo puede llamarse en plural: «las hojas grandes, que usan los mismos».
    expect([isOne(film, ["las hojas grandes"]), isOne(film, ["la hierba"]), isOne(film, ["la hierba", "el sol"]), isOne(person, ["Los gemelos"])]).toEqual([false, true, false, true]);
    expect(backTakes(film, { recoloured: true, tinted, film: own }, names)).toBe("También vuelven los colores de las hojas grandes, que usan los mismos.");
    expect(backTakes(film, { recoloured: true, tinted, film: { ...own, back: [] } }, names)).toBe("");
  });

  it("dice por qué no se pueden cambiar los colores", () => {
    const film = { looks: [], fixed: [], after: [], theirs: {}, back: [], twins: [], squares: null, mon: "SPECIES_UNO", whole: false };
    expect(fixedColours({ colours: "print", film }, names)).toMatch(/Uno/);
    expect(fixedColours({ colours: "free", film: { ...film, mon: null } }, names)).toBeUndefined();
    expect(fixedColours({ colours: "free" }, names)).toBeUndefined();
  });

  it("desde otras ventanas", () => {
    expect(stepsOf(asked({ start: "subject" }))).toEqual(["draw"]);
    expect(stepsOf(asked({ start: "mon", parts: 3 }))).toEqual(["part", "draw"]);
    expect(stepsOf(asked({ start: "make" }))).toEqual(["from", "draw", "name"]);
    expect(stepsOf(asked({ start: "films", what: "film", parts: 12 }))).toEqual(["who", "part", "draw"]);
  });
});
