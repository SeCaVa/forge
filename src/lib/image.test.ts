import { describe, expect, it } from "vitest";
import { isPng } from "./image";

describe("qué clase de imagen es un archivo", () => {
  it("mira lo que lleva dentro, no cómo se llama", () => {
    expect(isPng(Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]))).toBe(true);
    // `RIFF`, como empieza un WebP, y un archivo que no llega ni a eso.
    expect(isPng(Uint8Array.from([0x52, 0x49, 0x46, 0x46, 0x24, 0, 0, 0]))).toBe(false);
    expect(isPng(Uint8Array.from([0x89, 0x50]))).toBe(false);
  });
});
