import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { ProjectCopy } from "./api";
import { has } from "../i18n";
import { changesOf, copyTitle, listed, size, thingName, touchedLine, when } from "./copies";

const at = (text: string) => new Date(text).getTime();
const now = at("2026-05-13T18:00:00"); // miércoles

const copy = (more: Partial<ProjectCopy>): ProjectCopy => ({ id: "1", at: at("2026-05-13T12:40:00"), name: null, why: "opened", about: null, to: null, forge: "0.1.0", same: false, touched: [], ...more });

describe("copias", () => {
  it("dice cuándo fue como lo diría una persona", () => {
    const said: [string, string][] = [
      ["2026-05-13T12:40:00", "hoy a las 12:40"],
      ["2026-05-13T00:05:00", "hoy a las 0:05"],
      ["2026-05-12T23:59:00", "ayer a las 23:59"],
      ["2026-05-11T01:30:00", "el lunes a la 1:30"],
      ["2026-05-07T09:00:00", "el jueves a las 9:00"],
      ["2026-05-06T09:00:00", "el 6 de mayo a las 9:00"],
      ["2025-12-31T13:15:00", "el 31 de diciembre de 2025 a las 13:15"],
      // Un reloj que iba adelantado.
      ["2026-05-14T09:00:00", "el 14 de mayo a las 9:00"],
    ];
    for (const [when_, text] of said) expect(when(at(when_), now)).toBe(text);
  });

  it("llama a cada copia por su nombre o por lo que la hizo", () => {
    expect(copyTitle(copy({ name: "Antes del gimnasio", why: "asked" }))).toBe("Antes del gimnasio");
    expect(copyTitle(copy({ why: "before", about: "fondo_quitar" }))).toBe("Antes de quitar un fondo de combate");
    expect(copyTitle(copy({ why: "before", about: "algo_de_otro_forge" }))).toBe("Antes de un cambio grande");
    expect(copyTitle(copy({ why: "back", about: "Uno", to: 5 }))).toBe("Antes de volver a «Uno»");
    expect(copyTitle(copy({ why: "back", to: at("2026-05-12T10:00:00") }), now)).toBe("Antes de volver a la copia de ayer a las 10:00");
  });

  it("tiene palabras para todo lo que el núcleo puede decir", () => {
    const core = join(__dirname, "../../crates/forge-core/src");
    const read = (f: string) => readFileSync(join(core, f), "utf8");
    const copies = read("copies.rs");
    const big = [...copies.slice(copies.indexOf("pub const BIG")).split("];")[0].matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
    expect(big.length).toBeGreaterThan(10);
    for (const order of big) expect(has(`copias.antes.${order}`), order).toBe(true);
    // An order that is not there would never have a copy before it, and nobody would notice.
    const app = readFileSync(join(__dirname, "../../src-tauri/src/lib.rs"), "utf8");
    const orders = new Set(app.slice(app.indexOf("generate_handler![")).split("]")[0].match(/[a-z_]+/g));
    expect(orders.size).toBeGreaterThan(100);
    for (const order of big) expect(orders.has(order), order).toBe(true);
    // The rules are saved with the same order whether they go back to the game's or not, and so is a place with somebody
    // less: those are told apart inside.
    const inside = [...copies.matchAll(/^pub\(crate\) const [A-Z]+: &str = "([a-z]+_[a-z_]+)"/gm)].map((m) => m[1]);
    expect(inside).toEqual(["reglas_original", "persona_quitar", "escena_quitar"]);
    for (const order of inside) expect(has(`copias.antes.${order}`), order).toBe(true);
    const why = copies.slice(copies.indexOf("pub enum Why")).split("\n}")[0];
    const reasons = [...why.matchAll(/^ {4}([A-Z][a-z]+),/gm)].map((m) => m[1].toLowerCase());
    expect(reasons).toContain("other");
    for (const r of reasons) expect(has(`copias.porque.${r}`), r).toBe(true);
    const words = read("copies/words.rs").split("#[cfg(test)]")[0];
    const own = [...words.slice(words.indexOf("const OWN")).split("];")[0].matchAll(/\("[a-z_]+", "([a-z]+)"\)/g)].map((m) => m[1]);
    const engine = [...words.slice(words.indexOf("About::Engine(if")).split("})")[0].matchAll(/^ +"([a-z]+)"$/gm)].map((m) => m[1]);
    expect(engine.length).toBe(4);
    for (const k of [...own, ...engine, "maps", "people"]) expect(has(`copias.cosas.${k}`), k).toBe(true);
  });

  it("cuenta lo que ha cambiado sin nombres de dentro", () => {
    expect(touchedLine(copy({ same: true }))).toBe("Tu proyecto está ahora así.");
    expect(touchedLine(copy({ touched: [{ kind: "maps", count: 2 }, { kind: "people", count: 1 }, { kind: "mons", count: 0 }] }))).toBe(
      "Desde entonces ha cambiado: 2 mapas, la gente de un lugar y los Pokémon.",
    );
    expect(thingName("algo_nuevo")).toBe("otros archivos del juego");
    const many = Array.from({ length: 20 }, (_, i) => `P${i}`);
    const [maps, people, rules] = changesOf([
      { kind: "maps", place: null, new: ["BosqueMio"], changed: [], gone: ["CuevaVieja"] },
      { kind: "people", place: "PuebloMio", new: [], changed: many, gone: [] },
      { kind: "rules", place: null, new: [], changed: [], gone: [] },
    ]);
    expect(maps).toEqual({ title: "Mapas", lines: [{ what: "va", names: "Bosque mio" }, { what: "vuelve", names: "Cueva vieja" }] });
    expect(people.title).toBe("La gente de Pueblo mio");
    expect(people.lines[0].names).toBe("P0, P1, P2, P3, P4, P5, P6, P7 y 12 más");
    expect(rules).toEqual({ title: "Las reglas", lines: [] });
  });

  it("listas y tamaños", () => {
    expect([listed([]), listed(["a"]), listed(["a", "b"]), listed(["a", "b", "c"])]).toEqual(["", "a", "a y b", "a, b y c"]);
    expect([size(300), size(40_000), size(1_300_000), size(80 << 20)]).toEqual(["1 KB", "39 KB", "1,2 MB", "80 MB"]);
  });
});
