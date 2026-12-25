import { describe, expect, it } from "vitest";
import type { MapEntry, StoryView } from "./api";
import type { Auto, Npc } from "../scene/model";
import { has } from "../i18n";
import { cardFor, cardOf, closeCard, doneOf, FIRST_STEPS, noteTried } from "./firstSteps";

const map = (own: boolean) => ({ name: own ? "Mio" : "LittlerootTown", own }) as MapEntry;
const someone = (more: Partial<Npc>) => ({ id: "a", does: null, scene: [], ...more }) as Npc;
const story = (people: Npc[], autos: Auto[] = []) => ({ people: { Mio: people }, autos: { Mio: autos } }) as unknown as StoryView;
const battle = { kind: "battle" } as unknown as Npc["does"];

/** A memory like the one of the window. */
const memory = () => {
  const all = new Map<string, string>();
  return { getItem: (k: string) => all.get(k) ?? null, setItem: (k: string, v: string) => void all.set(k, v) };
};

describe("«Empieza por aquí»", () => {
  it("un proyecto recién hecho lo tiene todo por hacer", () => {
    expect(doneOf([map(false)], story([]), false)).toEqual({ town: false, talk: false, fight: false, play: false });
    expect(doneOf([], null, false)).toEqual({ town: false, talk: false, fight: false, play: false });
    for (const s of FIRST_STEPS) for (const k of ["name", "help"]) expect(has(`guia.first.steps.${s.id}.${k}`), `${s.id}.${k}`).toBe(true);
  });

  it("cada paso se marca al hacerlo, se haga como se haga", () => {
    expect(doneOf([map(false), map(true)], story([]), false).town).toBe(true);
    const says = someone({ does: { kind: "say", texts: ["Hola"] } });
    expect(doneOf([], story([says]), false)).toMatchObject({ talk: true, fight: false });
    // Somebody put there that does nothing yet does not talk.
    expect(doneOf([], story([someone({})]), false).talk).toBe(false);
    expect(doneOf([], story([someone({ scene: [{ type: "say", text: "Hola" }] })]), false)).toMatchObject({ talk: true, fight: false });
    expect(doneOf([], story([someone({ does: battle })]), false)).toMatchObject({ talk: false, fight: true });
    // Inside of a question of a scene made with blocks.
    const fight = { type: "trainer_battle", trainer: "TRAINER_X", defeat_text: "" } as const;
    expect(doneOf([], story([someone({ scene: [{ type: "ask", text: "¿Luchas?", yes: [fight], no: [] }] })]), false).fight).toBe(true);
    expect(doneOf([], story([], [{ id: "x", when: { kind: "arrive" }, once: true, scene: [fight] }]), false).fight).toBe(true);
    expect(doneOf([], null, true).play).toBe(true);
  });

  it("sale en el primer proyecto, y no en los de quien ya tenía", () => {
    const at = memory();
    cardFor("/a", false, at);
    expect(cardOf("/a", at)).toBeNull();
    cardFor("/b", true, at);
    expect(cardOf("/b", at)).toEqual({ tried: false });
    expect(cardOf("/a", at)).toBeNull();
    // Started again in another before having got anywhere.
    cardFor("/c", false, at);
    expect(cardOf("/c", at)).toEqual({ tried: false });
    noteTried("/otro", at);
    expect(cardOf("/c", at)).toEqual({ tried: false });
    noteTried("/c", at);
    expect(cardOf("/c", at)).toEqual({ tried: true });
    cardFor("/d", false, at);
    expect(cardOf("/d", at)).toBeNull();
  });

  it("cerrada, no vuelve nunca", () => {
    const at = memory();
    cardFor("/a", true, at);
    closeCard(at);
    expect(cardOf("/a", at)).toBeNull();
    cardFor("/b", true, at);
    noteTried("/b", at);
    expect(cardOf("/b", at)).toBeNull();
  });

  it("lo que no se entiende no estorba", () => {
    for (const odd of ["{", "null", "7", '{"root":3}', '{"root":"/a"}']) {
      const at = { getItem: () => odd, setItem: () => {} };
      expect(cardOf("/a", at)).toBeNull();
    }
    const full = {
      getItem: () => null,
      setItem: () => {
        throw new Error("lleno");
      },
    };
    expect(() => cardFor("/a", true, full)).not.toThrow();
  });
});
