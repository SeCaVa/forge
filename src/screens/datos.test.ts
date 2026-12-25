import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import es from "../locales/es.json";
import { GAME_PARTS } from "../lib/gameMon";
import { DIFFICULTIES, TOPICS } from "../lib/rules";
import { ITEM_PARTS, MOVE_PARTS } from "../lib/said";
import { has } from "../i18n";

const here = (file: string) => readFileSync(join(__dirname, file), "utf8");
const core = (file: string) => readFileSync(join(__dirname, "../../crates/forge-core/src", file), "utf8");
const SCREENS = ["RulesWizard.tsx", "MoveWizard.tsx", "ItemWizard.tsx", "Things.tsx", "GameMons.tsx", "PokemonWizard.tsx", "Journey.tsx", "../components/Asks.tsx", "../lib/rules.ts", "../lib/said.ts", "../lib/gameMon.ts"];
const known = (key: string) => expect(has(key), key).toBe(true);

describe("los textos de las reglas, los movimientos, los objetos y los Pokémon del juego", () => {
  it("tienen escrito todo lo que se pregunta", () => {
    const keys = [...new Set(SCREENS.flatMap((f) => [...here(f).matchAll(/"(datos\.[A-Za-z_.]+[A-Za-z_])"/g)].map((m) => m[1])))];
    expect(keys.length).toBeGreaterThan(90);
    for (const key of keys) if (key !== "datos.stages") known(key);
    for (const p of GAME_PARTS) for (const key of [`part.${p}`, `part.${p}Help`, `the.${p}`]) known(`datos.mons.${key}`);
    for (const p of MOVE_PARTS) for (const key of [`part.${p}`, `the.${p}`, `${p}.ask`, `${p}.help`]) known(`datos.moves.${key}`);
    for (const p of ITEM_PARTS) for (const key of [`the.${p}`, `${p}.ask`]) known(`datos.items.${key}`);
    for (const step of ["which", "does", "like", "name", "plural", "look", "parts", "price", "text"]) for (const end of ["ask", "help"]) known(`datos.items.${step}.${end}`);
    for (const x of ["", "Stone", "Carried"]) for (const key of ["items.like.help", "items.summary.like", "things.like"]) known(`datos.${key}${x}`);
    for (const step of ["which", "like", "parts"]) for (const end of ["ask", "help"]) known(`datos.moves.${step}.${end}`);
    for (const x of TOPICS) {
      known(`datos.rules.topic.${x}`);
      if (x !== "follow") for (const end of ["", "Help"]) known(`datos.rules.what.${x}${end}`);
    }
    const answers: Record<string, readonly string[]> = {
      difficulty: DIFFICULTIES,
      wits: ["game", "simple", "clever", "expert"],
      items: ["game", "mine"],
      bag: ["game", "mine"],
      capHow: ["none", "little"],
      share: ["team", "item"],
      hms: ["free", "forget", "both"],
      poison: ["up_to_one", "faint"],
      speed: ["fast", "fastest"],
    };
    for (const [step, all] of Object.entries(answers)) for (const a of all) for (const end of ["", "Help"]) known(`datos.rules.${step}.${a}${end}`);
    for (const step of ["what", "level", "cap", "shiny", ...Object.keys(answers)]) for (const end of ["ask", "help"]) known(`datos.rules.${step}.${end}`);
  });

  it("explican cada cosa que el núcleo encuentra mal", () => {
    const wrong = (file: string, from: string, to: string) => {
      const code = core(file);
      const part = code.slice(code.indexOf(from), code.indexOf(to, code.indexOf(from)));
      return [...new Set([...part.matchAll(/(?:\(\(|, |\()"([a-z_]+)"/g)].map((m) => m[1]))];
    };
    const moves = wrong("moves.rs", "fn problem(", "fn fields(");
    const items = wrong("items.rs", "fn problem(", "\n}\n");
    const rules = wrong("rules.rs", "fn problem(", "\n}\n");
    expect([moves.length, items.length, rules.length].map((n) => n >= 4)).toEqual([true, true, true]);
    for (const c of [...moves, "base"]) known(`datos.moves.issue.${c}`);
    for (const c of [...items, "base", "look"]) known(`datos.items.issue.${c}`);
    for (const c of rules) known(`datos.rules.issue.${c}`);
    for (const c of ["catch", "exp"]) known(`pokemon.issue.${c}`);
    for (const c of ["move_file", "item_file", "rules_file"]) known(`errors.${c}`);
  });

  it("no enseñan nada de las tripas del juego", () => {
    const all = JSON.stringify(es.datos);
    expect(all).not.toMatch(/\b(script|flag|metatile|colisión|MOVE_|ITEM_|SPECIES_|GEN_)/i);
    expect(all).not.toMatch(/\bIA\b/);
  });
});
