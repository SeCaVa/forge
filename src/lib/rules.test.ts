import { describe, expect, it } from "vitest";
import type { RuleAsked, Rules, RulesView } from "./api";
import { answersOf, leadersNow, levelOf, levelsProblem, raised, rulesLine, rulesOf, ruleSteps, ruleWords, topicsOf, TOPICS } from "./rules";

const ALL: RuleAsked[] = ["wits", "items", "level", "cap", "share", "no_bag", "free_hms", "forget_hms", "lasting_machines", "poison", "shiny", "walk_indoors", "same_light", "speed", "follow"];
const view = (rules: Rules, more: Partial<RulesView> = {}): RulesView => ({ rules, available: ALL, leaders: [15, 19, 24, 29, 31, 33, 42, 46, 58], shinies: [4096, 1024, 512, 128], follows: true, ...more });
const EVERY: Rules = {
  rivals: { wits: "clever", no_items: true, level: 30 },
  no_bag: true,
  cap: { levels: [10, 20, 30, 40, 50, 60, 70, 80, 90], little: true },
  share: "item",
  free_hms: true,
  forget_hms: true,
  lasting_machines: true,
  poison: "faint",
  shiny: 512,
  speed: "fastest",
  walk_indoors: true,
  same_light: true,
  follow: false,
};

describe("«Las reglas»", () => {
  it("lo que se guarda es lo mismo que se vuelve a preguntar", () => {
    for (const rules of [{}, EVERY, { rivals: { wits: "clever" as const, level: 10 } }, { no_bag: true, rivals: { level: -20 } }, { forget_hms: true }]) {
      expect(rulesOf(answersOf(view(rules)), view({}))).toEqual(rules);
    }
    expect(answersOf(view(EVERY)).topics).toEqual(new Set(TOPICS));
    expect(answersOf(view({})).topics.size).toBe(0);
  });

  it("reconoce cada dificultad ya hecha", () => {
    const a = answersOf(view({}));
    for (const difficulty of ["easy", "hard", "hardest"] as const) {
      const rules = rulesOf({ ...a, topics: new Set(["difficulty"]), difficulty }, view({}));
      expect(answersOf(view(rules)).difficulty).toBe(difficulty);
    }
    expect(answersOf(view(EVERY)).difficulty).toBe("own");
    // Everything as in the game, said one by one, is nothing.
    expect(rulesOf({ ...a, topics: new Set(["difficulty"]), difficulty: "own" }, view({}))).toEqual({});
  });

  it("pregunta solo por lo que se marca", () => {
    const a = answersOf(view({}));
    expect(ruleSteps(a)).toEqual(["what", "summary"]);
    expect(ruleSteps({ ...a, topics: new Set(["machines", "walk", "follow"]) })).toEqual(["what", "summary"]);
    expect(ruleSteps({ topics: new Set(["share", "cap", "difficulty"]), difficulty: "own" })).toEqual(["what", "difficulty", "wits", "items", "level", "bag", "cap", "capHow", "share", "summary"]);
  });

  it("no ofrece lo que el motor no tiene", () => {
    expect(topicsOf(view({}))).toEqual([...TOPICS]);
    expect(topicsOf(view({}, { available: ALL.filter((x) => x !== "level" && x !== "follow") }))).toEqual(TOPICS.filter((x) => x !== "difficulty" && x !== "follow"));
  });

  it("los niveles suben con los de los rivales, como los cuenta el juego", () => {
    expect([raised(5, 10), raised(10, 25), raised(100, 50), raised(1, -50), raised(3, -50)]).toEqual([6, 13, 100, 1, 2]);
    expect(leadersNow(view({}), 25)[0]).toBe("19");
    expect(levelOf({ ...answersOf(view({})), topics: new Set(["difficulty"]), difficulty: "hardest" })).toBe(25);
    expect(levelOf({ ...answersOf(view({})), difficulty: "hardest" })).toBe(0);
  });

  it("dice qué límite no puede ser", () => {
    expect(levelsProblem(["2", "2", "100"])).toBeNull();
    expect(levelsProblem(["1"])).toBe("cap_level");
    expect(levelsProblem(["20", ""])).toBe("cap_level");
    expect(levelsProblem(["101"])).toBe("cap_level");
    expect(levelsProblem(["20", "19"])).toBe("cap_order");
  });

  it("dice con palabras lo que hace el proyecto", () => {
    expect(rulesLine(view({}))).toBe("Como el juego original.");
    expect(rulesLine(view({ shiny: 512 }))).toBe("A tu manera: los variocolor.");
    expect(rulesLine(view({ shiny: 512, share: "team", lasting_machines: true }))).toBe("A tu manera: el reparto de experiencia, las MT y los variocolor.");
    const words = ruleWords(EVERY);
    expect(words.map(([topic]) => topic).sort()).toEqual([...TOPICS].sort());
    for (const [, said] of words) expect(said).not.toMatch(/datos\.|\{/);
    expect(words[0][1]).toBe("Los entrenadores piensan mucho. No usan objetos. Un 30 % más de nivel. Contra ellos no se puede usar la mochila.");
  });
});
