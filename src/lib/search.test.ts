import { describe, expect, it } from "vitest";
import { enterPicks, finder, oncePerName } from "./search";

describe("buscar en una lista", () => {
  it("no mira tildes, mayúsculas ni el orden, y también busca en inglés", () => {
    const old = ["PokéAbuela", "Expert f", "OBJ_EVENT_GFX_EXPERT_F"] as const;
    for (const typed of ["", "  ", "pokeabu", "ABUELA", "expert", "f expert", "expert_f"]) expect(finder(typed)(...old), typed).toBe(true);
    expect(finder("abuelo")(...old)).toBe(false);
    expect(finder("alola raichu")("Raichu (Alola)", undefined)).toBe(true);
    expect(finder("nidoran♀")("Nidoran♂")).toBe(false);
  });

  it("no repite nombres, y el elegido no se pierde", () => {
    const list = [
      { id: "A", name: "Joven" },
      { id: "B", name: "Bella" },
      { id: "C", name: "Joven" },
    ];
    expect(oncePerName(list, "").map((c) => c.id)).toEqual(["A", "B"]);
    expect(oncePerName(list, "C").map((c) => c.id)).toEqual(["C", "B"]);
  });

  it("con Intro se queda el primero que se ve; otra vez Intro ya no es de la lista", () => {
    const enter = (typed: string, first: string | undefined, chosen: string, key = "Enter") => {
      const done: string[] = [];
      enterPicks(typed, first, chosen, (id) => done.push(id))({ key, preventDefault: () => done.push("suyo") });
      return done;
    };
    expect(enter("casa", "Casa", "")).toEqual(["suyo", "Casa"]);
    expect(enter("casa", "Casa", "Casa")).toEqual([]);
    expect(enter("  ", "Casa", "")).toEqual([]);
    // Nothing found: the answer of before, out of sight, is not taken for good.
    expect(enter("asdf", undefined, "Casa")).toEqual(["suyo"]);
    expect(enter("casa", "Casa", "", "a")).toEqual([]);
  });
});
