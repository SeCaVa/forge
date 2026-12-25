import { describe, expect, it } from "vitest";
import { cleanId, doesToSteps, happensToSteps, personId, personName, type Cond, type Does } from "./model";

describe("personas", () => {
  it("se llaman como las llama quien las crea", () => {
    expect(personName({ id: "abuela_rosa", name: "Abuela Rosa" })).toBe("Abuela Rosa");
    // Someone from before names existed, or with a name left blank.
    expect(personName({ id: "persona1" })).toBe("persona1");
    expect(personName({ id: "persona1", name: "  " })).toBe("persona1");
  });

  it("reciben un nombre interno que el juego acepta y que nadie más tiene", () => {
    expect(personId("Abuela Rosa", [])).toBe("abuela_rosa");
    expect(personId("Abuela Rosa", ["abuela_rosa"])).toBe("abuela_rosa_2");
    expect(personId("Abuela Rosa", ["abuela_rosa", "abuela_rosa_2"])).toBe("abuela_rosa_3");
    expect(personId("¡¿…?!", [])).toBe("persona");
    // A scene that starts by itself is named the same way, with its own word when nothing can be kept.
    expect(personId("¡¿…?!", ["escena"], "escena")).toBe("escena_2");
    expect(personId("3 hermanos", [])).toBe("p3_hermanos");
    // Never longer than the game takes, and never ending in the middle of a gap.
    expect(personId("Un nombre larguísimo de verdad", [])).toBe("un_nombre_larguisimo_de");
    const second = personId("Un nombre larguísimo de verdad", ["un_nombre_larguisimo_de"]);
    expect(second).toBe("un_nombre_larguisimo_d_2");
    expect(second.length).toBe(24);
    expect(cleanId(second)).toBe(second);
  });
});

describe("de lo guiado a los bloques", () => {
  const steps = (does: Does) => doesToSteps(does, "marca");

  it("lo que dice son mensajes", () => {
    expect(steps({ kind: "say", texts: ["Uno", "Dos"] })).toEqual([
      { type: "say", speaker: null, text: "Uno" },
      { type: "say", speaker: null, text: "Dos" },
    ]);
  });

  it("un regalo se da una vez y se recuerda con una marca", () => {
    const [s] = steps({ kind: "item", item: "ITEM_POTION", amount: 2, before: "Toma", after: "Ya te lo di" });
    expect(s).toEqual({
      type: "if",
      cond: { type: "flag", flag: "marca", set: true },
      then: [{ type: "say", speaker: null, text: "Ya te lo di" }],
      otherwise: [
        { type: "say", speaker: null, text: "Toma" },
        { type: "give_item", item: "ITEM_POTION", amount: 2 },
        { type: "set_flag", flag: "marca", value: true },
      ],
    });
    const [p] = steps({ kind: "pokemon", species: "SPECIES_RALTS", level: 7, before: "a", after: "b" });
    expect(p.type === "if" && p.otherwise[1]).toEqual({ type: "give_pokemon", species: "SPECIES_RALTS", level: 7 });
  });

  it("curar oscurece la pantalla, cura y vuelve", () => {
    expect(steps({ kind: "heal", before: "a", after: "b" }).map((s) => s.type)).toEqual(["say", "fade", "heal", "fade", "say"]);
    expect(steps({ kind: "heal", before: "a", after: "b", home: true }).map((s) => s.type)).toEqual(["say", "fade", "heal", "set_home", "fade", "say"]);
  });

  it("una tienda saluda, se abre y se despide", () => {
    const goods = [{ item: "ITEM_POTION" }, { item: "ITEM_SUPER_POTION", from: 1 }];
    expect(steps({ kind: "shop", goods, before: "Hola", after: "Adiós" })).toEqual([
      { type: "say", speaker: null, text: "Hola" },
      { type: "shop", goods },
      { type: "say", speaker: null, text: "Adiós" },
    ]);
  });

  it("quien no deja pasar pregunta por lo que pide, se lo queda si hay que dárselo y se aparta", () => {
    const guard = (needs: Cond, take: boolean) => doesToSteps({ kind: "guard", needs, take, before: "No", after: "Pasa" }, "marca", "guardia")[0];
    const drink = guard({ type: "has_item", item: "ITEM_POTION", amount: 1 }, true);
    expect(drink.type === "if" && drink.then.map((s) => s.type)).toEqual(["say", "take_item", "fade", "hide", "fade"]);
    expect(drink.type === "if" && drink.then[3]).toEqual({ type: "hide", npc: "guardia" });
    expect(drink.type === "if" && drink.otherwise).toEqual([{ type: "say", speaker: null, text: "No" }]);
    const toll = guard({ type: "money", amount: 500 }, true);
    expect(toll.type === "if" && toll.then[1]).toEqual({ type: "money", op: "take", amount: 500 });
    // A badge is nothing one can keep.
    const badge = guard({ type: "badge", badge: 2 }, true);
    expect(badge.type === "if" && badge.then.map((s) => s.type)).toEqual(["say", "fade", "hide", "fade"]);
  });

  it("una casilla que no deja pasar dice por qué y aparta a quien juega", () => {
    const needs: Cond = { type: "badges", count: 2 };
    expect(happensToSteps({ kind: "stop", needs, text: "Aún no" })).toEqual([
      { type: "if", cond: needs, then: [], otherwise: [{ type: "say", speaker: null, text: "Aún no" }, { type: "move", who: "player", path: [{ kind: "walk", dir: "down", times: 1 }] }] },
    ]);
  });

  it("de un reto solo quedan sus primeras palabras", () => {
    const fighter = { name: "LEO", pic: "TRAINER_PIC_X", class: "TRAINER_CLASS_X", skill: "normal" as const, team: [{ species: "SPECIES_RALTS", level: 5 }] };
    expect(steps({ kind: "battle", fighter, sight: 3, intro: "¡Eh!", defeat: "Vaya", after: "Bah" })).toEqual([{ type: "say", speaker: null, text: "¡Eh!" }]);
  });
});

describe("de una escena guiada que empieza sola a los bloques", () => {
  it("lo que se cuenta son mensajes", () => {
    expect(happensToSteps({ kind: "tell", texts: ["Uno", "Dos"] })).toEqual([
      { type: "say", speaker: null, text: "Uno" },
      { type: "say", speaker: null, text: "Dos" },
    ]);
  });

  it("quien juega dice quién es en el mismo orden que en el juego", () => {
    const hero = { kind: "hero" as const, before: ["Hola"], ask: "¿Chico o chica?", boy: "Chico", girl: "Chica", after: ["Adiós", "Suerte"] };
    expect(happensToSteps({ ...hero, name: true })).toEqual([
      { type: "say", speaker: null, text: "Hola" },
      { type: "choose_look", text: "¿Chico o chica?", boy: "Chico", girl: "Chica" },
      { type: "name_hero" },
      { type: "say", speaker: null, text: "Adiós" },
      { type: "say", speaker: null, text: "Suerte" },
    ]);
    expect(happensToSteps({ ...hero, name: false, before: [], after: [] }).map((s) => s.type)).toEqual(["choose_look"]);
  });
});
