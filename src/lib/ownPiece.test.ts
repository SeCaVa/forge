import { describe, expect, it } from "vitest";
import { askSteps, changeSteps, paceOf, partsOf, resized, walkOf } from "./ownPiece";

describe("cambiar una pieza propia", () => {
  it("reconoce lo que se contestó al hacerla", () => {
    expect(walkOf([0, 0, 0])).toBe("solid");
    expect(walkOf([1, 1])).toBe("floor");
    expect(walkOf([2, 0, 0])).toBe("mixed");
    expect(walkOf([2, 2])).toBe("mixed");
  });

  it("dice si la nueva tapa lo de alrededor o deja hueco", () => {
    const was = { width: 3, height: 3 };
    expect(resized(was, { width: 3, height: 3 })).toBeNull();
    expect(resized(was, { width: 4, height: 3 })).toBe("covers");
    expect(resized(was, { width: 3, height: 2 })).toBe("uncovers");
    expect(resized(was, { width: 2, height: 4 })).toBe("both");
  });

  it("solo pregunta lo que hace falta", () => {
    const asks = { background: false, edges: false, walk: true, solid: true };
    expect(changeSteps("name", asks)).toEqual(["what", "name"]);
    expect(changeSteps("remove", asks)).toEqual(["what", "remove"]);
    expect(changeSteps("look", asks)).toEqual(["what", "moves", "does", "walk", "door", "check"]);
    expect(changeSteps("image", { ...asks, background: true, solid: false })).toEqual(["what", "pick", "background", "moves", "does", "walk", "check"]);
    // Tall grass on all of it says how one walks there, and there is no wall for a door.
    expect(askSteps({ background: false, edges: true, walk: false, solid: false })).toEqual(["moves", "edges", "does"]);
  });

  it("reparte un terreno por el tamaño de su imagen", () => {
    expect(partsOf(2, 3)).toBeNull();
    expect(Object.keys(partsOf(3, 3)!)).toHaveLength(9);
    expect(partsOf(5, 3)).toMatchObject({ c: [1, 1], se: [2, 2], ino: [3, 0], ise: [4, 1], c3: [4, 2] });
  });

  it("reconoce la velocidad", () => {
    expect([paceOf(32), paceOf(8), paceOf(12)]).toEqual(["slow", "fast", null]);
  });
});
