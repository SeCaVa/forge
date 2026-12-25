import { afterEach, describe, expect, it } from "vitest";
import { chosenLanguage, languageOf, onLanguage, setLanguage, t } from "../i18n";
import { excerpt, hourOf, inOrder, number, percent, quoted, typedNumber } from "./format";

afterEach(() => setLanguage("es"));

describe("el idioma de Forge", () => {
  it("es el del ordenador mientras nadie elija otro", () => {
    for (const system of ["es", "es-ES", "es-MX", "ES-es"]) expect(languageOf(system), system).toBe("es");
    for (const system of ["en-US", "fr", "ca-ES", "est", "", undefined]) expect(languageOf(system), system).toBe("en");
    expect(chosenLanguage("es")).toBe("es");
    expect(chosenLanguage("en")).toBe("en");
    // Neither nothing nor one that Forge does not have.
    for (const none of ["", null, undefined, "xx"]) expect(["es", "en"]).toContain(chosenLanguage(none));
  });

  it("cambia al momento y lo dice a quien esté pendiente", () => {
    let times = 0;
    const leave = onLanguage(() => times++);
    expect(t("wizard.next")).toBe("Siguiente");
    setLanguage("en");
    expect(t("wizard.next")).toBe("Next");
    setLanguage("en");
    expect(times).toBe(1);
    leave();
    setLanguage("es");
    expect(times).toBe(1);
  });
});

describe("el principio de un texto largo", () => {
  it("acaba en una palabra entera, y uno corto se queda como está", () => {
    expect(excerpt("¿Notas el olor a mar? Viene de más allá del faro viejo.")).toBe("¿Notas el olor a mar? Viene de más allá del…");
    expect(excerpt("¿Notas el olor a mar?")).toBe("¿Notas el olor a mar?");
    expect(excerpt("Hola, vecino", 7)).toBe("Hola…");
  });

  it("si es una sola palabra larguísima, se corta donde toque", () => {
    expect(excerpt("A".repeat(60))).toBe(`${"A".repeat(47)}…`);
  });
});

describe("números, horas y comillas", () => {
  const all = (at: Date) => [number(1500), number(12500), number(2.55, 1), typedNumber("0.5"), percent(30), quoted("Ana"), hourOf(at)];

  it("se escriben como en castellano", () => {
    expect(all(new Date(2026, 0, 2, 14, 5))).toEqual(["1500", "12.500", "2,6", "0,5", "30 %", "«Ana»", { h: 14, m: "05" }]);
  });

  it("y como en inglés", () => {
    setLanguage("en");
    expect(all(new Date(2026, 0, 2, 14, 5))).toEqual(["1,500", "12,500", "2.6", "0.5", "30%", "“Ana”", { h: 2, m: "05 PM" }]);
    expect(hourOf(new Date(2026, 0, 2, 0, 30))).toEqual({ h: 12, m: "30 AM" });
  });

  it("las listas van por orden alfabético en los dos", () => {
    expect(["Ñu", "Oso", "Árbol", "Nube"].sort(inOrder)).toEqual(["Árbol", "Nube", "Ñu", "Oso"]);
  });
});
