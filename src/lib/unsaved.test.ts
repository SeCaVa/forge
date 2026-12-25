import { describe, expect, it } from "vitest";
import { somethingUnsaved, watchUnsaved } from "./unsaved";

describe("lo que se perdería al cerrar el programa", () => {
  it("se pregunta en el momento, y solo por lo que sigue abierto", () => {
    let drawn = false;
    const [stop, other] = [watchUnsaved(() => drawn), watchUnsaved(() => false)];
    expect(somethingUnsaved()).toBe(false);
    drawn = true;
    expect(somethingUnsaved()).toBe(true);
    stop();
    expect(somethingUnsaved()).toBe(false);
    other();
  });
});
