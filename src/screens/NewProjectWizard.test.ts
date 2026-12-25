import { describe, expect, it } from "vitest";
import { NAME_MAX, typedName, validName } from "./NewProjectWizard";

describe("el nombre de un proyecto nuevo", () => {
  it("se guarda sin espacios alrededor y con uno solo entre palabras", () => {
    expect(typedName("  Mi   aventura\ten Hoenn ")).toBe("Mi aventura en Hoenn");
    expect(typedName("   ")).toBe("");
  });

  it("necesita una letra o una cifra, y admite tildes y la ñ", () => {
    expect(validName("El año del ñu")).toBe(true);
    expect(validName("2")).toBe(true);
    expect(validName("")).toBe(false);
    expect(validName("   ")).toBe(false);
    // Signs alone would leave the project's folder without a name of its own.
    expect(validName("¡¿***?!")).toBe(false);
  });

  it("no es más largo de lo que el asistente deja escribir", () => {
    expect(validName("a".repeat(NAME_MAX))).toBe(true);
    expect(validName("a".repeat(NAME_MAX + 1))).toBe(false);
    // Spaces around it do not count.
    expect(validName(`  ${"ñ".repeat(NAME_MAX)}  `)).toBe(true);
  });
});
