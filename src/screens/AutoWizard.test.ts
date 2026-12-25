import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { autoLine } from "../components/AutoList";
import { has } from "../i18n";
import es from "../locales/es.json";
import type { Auto } from "../scene/model";
import { clicked, stepOfAutoIssue } from "./AutoWizard";

const auto = (rest: Partial<Auto>): Auto => ({ id: "una", when: { kind: "arrive" }, once: true, does: null, scene: [], ...rest });
const tiles = (n: number) => ({ kind: "tiles" as const, tiles: Array.from({ length: n }, (_, x) => ({ x, y: 0 })) });

describe("lo que pasa solo en un lugar, dicho con palabras", () => {
  it("dice cuándo empieza y qué pasa", () => {
    expect(autoLine(auto({ does: { kind: "tell", texts: ["Aquí huele\na mar."] } }))).toBe("Al llegar aquí por primera vez: se cuenta «Aquí huele a mar.»");
    expect(autoLine(auto({ when: tiles(1), does: { kind: "tell", texts: ["Uno", "Dos"] } }))).toBe("Al pisar una casilla, solo la primera vez: se cuenta «Uno» y sigue");
    const hero = { kind: "hero" as const, before: [], ask: "¿?", boy: "a", girl: "b", after: [] };
    expect(autoLine(auto({ when: tiles(3), once: false, does: { ...hero, name: true } }))).toBe(
      "Al pisar una de sus 3 casillas, cada vez: quien juega elige si es chico o chica y escribe su nombre",
    );
    expect(autoLine(auto({ does: { ...hero, name: false } }))).toBe("Al llegar aquí por primera vez: quien juega elige si es chico o chica");
    const stop = { kind: "stop" as const, needs: { type: "badge" as const, badge: 1 }, text: "Aún no" };
    expect(autoLine(auto({ when: tiles(2), once: false, does: stop }))).toBe("Al pisar una de sus 2 casillas, cada vez: no deja pasar hasta que tengas la medalla 1");
    // Made block by block, or with nothing in it yet.
    expect(autoLine(auto({ scene: [{ type: "heal" }] }))).toBe("Al llegar aquí por primera vez: una escena hecha con bloques");
    expect(autoLine(auto({}))).toBe("Al llegar aquí por primera vez: todavía no pasa nada");
  });

  it("corta un mensaje largo", () => {
    const line = autoLine(auto({ does: { kind: "tell", texts: ["x".repeat(80)] } }));
    expect(line).toContain(`«${"x".repeat(47)}…»`);
  });
});

describe("dónde se arregla un problema de una escena que empieza sola", () => {
  const at = (step: string | null, code = "text_bad_char") => stepOfAutoIssue({ step, code });

  it("sus casillas, en el paso de las casillas", () => {
    for (const code of ["auto_no_tiles", "auto_tiles_many", "auto_outside", "auto_same_tile"]) expect(at(null, code)).toBe("tiles");
  });

  it("lo que se cuenta y la pregunta, en el paso de las palabras", () => {
    for (const where of ["texts", "texts.1", "texts.4", "ask"]) expect(at(where)).toBe("words");
    expect(at("ask", "text_too_wide")).toBe("words");
  });

  it("lo de antes y lo de después, en su paso", () => {
    for (const where of ["before.1", "after.2"]) expect(at(where)).toBe("extra");
  });

  it("lo que hace falta para pasar, en el suyo", () => {
    expect(at("needs", "badge_range")).toBe("needs");
    expect(at("text")).toBe("words");
    expect(at(null, "stop_needs_tiles")).toBe("when");
  });

  it("lo demás, en ningún paso en particular", () => {
    expect(at(null, "auto_duplicate")).toBeNull();
    expect(at(null, "scene_empty")).toBeNull();
    expect(at("2.then.1")).toBeNull();
    expect(at("3", "auto_no_self")).toBeNull();
  });
});

describe("un clic en una casilla del mapa", () => {
  const other = auto({ id: "otra", name: "La otra" });
  const taken = [{ x: 5, y: 5, auto: other }];

  it("marca una libre y quita una marcada", () => {
    expect(clicked([], taken, { x: 1, y: 2 })).toEqual({ tiles: [{ x: 1, y: 2 }], theirs: null });
    expect(clicked([{ x: 1, y: 2 }, { x: 3, y: 4 }], taken, { x: 1, y: 2 })).toEqual({ tiles: [{ x: 3, y: 4 }], theirs: null });
  });

  it("no marca la que ya hace empezar otra escena, y dice cuál", () => {
    expect(clicked([{ x: 1, y: 2 }], taken, { x: 5, y: 5 })).toEqual({ tiles: [{ x: 1, y: 2 }], theirs: other });
  });

  it("pero si ya estaba marcada (un archivo tocado a mano) la quita", () => {
    expect(clicked([{ x: 5, y: 5 }, { x: 1, y: 2 }], taken, { x: 5, y: 5 })).toEqual({ tiles: [{ x: 1, y: 2 }], theirs: null });
  });
});

describe("los textos de «Algo que pasa solo»", () => {
  const sources = ["AutoWizard.tsx", "../components/AutoList.tsx"].map((f) => readFileSync(join(__dirname, f), "utf8")).join("\n");
  const leaves = (o: object, pre: string): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === "string" ? [`${pre}${k}`] : leaves(v, `${pre}${k}.`)));

  it("cada texto que usan está escrito", () => {
    const keys = [...new Set([...sources.matchAll(/"((?:autoWizard|auto\.line)\.[A-Za-z.]+)"/g)].map((m) => m[1]))];
    expect(keys.length).toBeGreaterThan(60);
    for (const key of keys) expect(has(key), key).toBe(true);
  });

  it("y cada texto escrito se usa", () => {
    // Chosen by what is being asked: `autoWizard.does.<kind>` with its help, and the words a new scene starts with.
    const made = (key: string) => /^autoWizard\.(does|sample)\./.test(key);
    for (const key of [...leaves(es.autoWizard, "autoWizard."), ...leaves(es.auto, "auto.")]) expect(made(key) || sources.includes(`"${key}"`), key).toBe(true);
    for (const kind of ["tell", "hero", "blocks"]) expect(has(`autoWizard.does.${kind}`) && has(`autoWizard.does.${kind}Help`), kind).toBe(true);
    for (const key of ["tell", "ask", "boy", "girl", "after"]) expect(has(`autoWizard.sample.${key}`), key).toBe(true);
  });
});
