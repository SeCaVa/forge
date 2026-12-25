import { describe, expect, it } from "vitest";
import type { Moment, MomentsView, PlayedStory } from "./api";
import { AS_IT_IS, amountOk, counterOk, draftOf, levelOk, momentOf, moneyOk, playedLine, playedOf, somethingGone, told } from "./moments";

const played = (more: Partial<PlayedStory>): PlayedStory => ({ flags: {}, vars: {}, items: {}, mons: [], badges: [], money: 0, beaten: [], marks: {}, ...more });
const view: MomentsView = {
  last: null,
  saved: [],
  chapters: [
    { id: "c1", name: "El comienzo", played: played({ flags: { carta: true }, vars: { pasos: 2 }, marks: { "@visto:A/a": true, "@dado:A/b": true, "@dado:A/c": true, "@oculto:A/d": true }, beaten: ["TRAINER_X"] }) },
    { id: "c2", name: "La cueva", played: played({}) },
  ],
  flags: ["carta", "puerta"],
  vars: ["pasos"],
  money: 3000,
  first: null,
  game_saved: null,
};
const known = { species: [{ id: "SPECIES_MUDKIP", name: "Mudkip" }], items: [{ id: "ITEM_POTION", name: "Poción" }] };
const full: Moment = {
  team: { kind: "own", mons: [{ species: "SPECIES_MUDKIP", level: 12, moves: ["MOVE_SURF"] }, { species: "SPECIES_MUDKIP", level: 5 }] },
  badges: 0,
  money: 0,
  items: [{ item: "ITEM_POTION", amount: 5 }],
  until: "c1",
  flags: { carta: false, puerta: true },
  vars: { pasos: 9 },
};

describe("situaciones para probar", () => {
  it("lo que se contesta y lo que se guarda son lo mismo, de ida y de vuelta", () => {
    for (const m of [AS_IT_IS, full, { team: { kind: "none" } } as Moment]) expect(momentOf(draftOf(m), view)).toEqual(m);
  });

  it("solo guarda las marcas que no están como las dejan los capítulos", () => {
    const d = { ...draftOf(full), flags: { carta: true, puerta: false }, vars: { pasos: "2" } };
    const { flags, vars, ...rest } = momentOf(d, view);
    expect([flags, vars]).toEqual([undefined, undefined]);
    expect(rest.until).toBe("c1");
    // Con otro capítulo, lo mismo pasa a ser un cambio.
    expect(momentOf({ ...d, until: "c2" }, view)).toMatchObject({ flags: { carta: true }, vars: { pasos: 2 } });
  });

  it("sabe si falta algo que ya no está en el proyecto", () => {
    expect(somethingGone(full, view, known)).toBe(false);
    expect(somethingGone({ ...full, until: "c9" }, view, known)).toBe(true);
    expect(somethingGone(full, view, { ...known, species: [] })).toBe(true);
    expect(somethingGone(full, view, { ...known, items: [] })).toBe(true);
    expect(somethingGone(AS_IT_IS, view, { species: [], items: [] })).toBe(false);
  });

  it("cuenta con palabras lo que dejan los capítulos", () => {
    expect(playedLine(playedOf(view, "c1"))).toBe("una escena vista, 2 regalos recogidos, un entrenador vencido y una marca puesta");
    expect(playedLine(playedOf(view, "c2"))).toBe("En sus lugares no hay nada que recordar.");
  });

  it("cuenta una situación parte por parte, y en corto solo lo que cambia", () => {
    expect(told(full, view, known, true).map((p) => p.text)).toEqual([
      "Mudkip (nivel 12) y Mudkip (nivel 5)",
      "Ninguna",
      "sin dinero",
      "Poción ×5",
      "Después de «El comienzo»",
      "3 cosas cambiadas por ti",
    ]);
    expect(told(AS_IT_IS, view, known, true)).toEqual([]);
    expect(told(AS_IT_IS, view, known)).toHaveLength(6);
    const gifts = { ...view, chapters: view.chapters.map((c) => ({ ...c, played: { ...c.played, items: { ITEM_NUGGET: 1 } } })) };
    const bag = (m: Moment) => told(m, gifts, known).find((p) => p.part === "objetos")?.text;
    expect([bag(full), bag({ ...full, items: [] }), bag(AS_IT_IS)]).toEqual(["Poción ×5 y lo que te dan los capítulos", "Lo que te dan los capítulos", "Nada"]);
    // Sin marcas en las escenas no se habla de ellas, y lo que ya no está no se enseña con su nombre de dentro.
    expect(told(AS_IT_IS, { ...view, flags: [], vars: [] }, known).some((p) => p.part === "marcas")).toBe(false);
    expect(JSON.stringify(told({ ...full, until: "c9" }, view, { species: [], items: [] }))).not.toMatch(/SPECIES|ITEM|c9/);
  });

  it("solo admite los números que caben en el juego", () => {
    expect(["1", "100", "0", "101", "", "a", "1.5", "-3"].map(levelOk)).toEqual([true, true, false, false, false, false, false, false]);
    expect([amountOk("999"), amountOk("1000"), counterOk("65535"), counterOk("65536"), moneyOk(null), moneyOk("0"), moneyOk("1000000")]).toEqual([true, false, true, false, true, true, false]);
  });
});
