import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { wayText } from "./components/WayList";
import { stepOfIssue } from "./lib/pokemon";
import { has, t } from "./i18n";

const core = join(__dirname, "../crates/forge-core/src");
// Some modules have a folder with a part of their own.
const rust = readdirSync(core, { recursive: true, encoding: "utf8" })
  .filter((f) => f.endsWith(".rs"))
  .map((f) => readFileSync(join(core, f), "utf8"))
  .join("\n");
const desktop = join(__dirname, "../src-tauri/src");
const shell = readdirSync(desktop).map((f) => readFileSync(join(desktop, f), "utf8")).join("\n");

function codes(src: string, re: RegExp): string[] {
  return [...new Set([...src.matchAll(re)].map((m) => m[1]))];
}

// The scenes, with the shops and badges and the things of the maps, which have a file each.
const scenesCode = ["scene.rs", "scene/deals.rs", "scene/things.rs"].map((f) => readFileSync(join(core, f), "utf8").split("#[cfg(test)]")[0]).join("\n");
const said = (kind: "issue" | "path", key: string) => has(`scene.${kind}.${key}`) || has(`cosas.${kind}.${key}`);

describe("textos de la interfaz", () => {
  it("rellena variables", () => {
    expect(t("build.where", { file: "src/a.c", line: 3 })).toBe("Archivo src/a.c, línea 3");
  });

  it("explica cada código de error del núcleo", () => {
    const errs = codes(rust + shell, /ForgeError::new\("([a-z_]+)"/g);
    expect(errs.length).toBeGreaterThan(10);
    // Those that depend on what a program said.
    const causes = codes(readFileSync(join(core, "error.rs"), "utf8"), /Some\("([a-z_]+)"\)/g);
    expect(causes.length).toBeGreaterThan(1);
    // Those that are chosen before the error is made.
    const chosen = codes(rust, /"((?:base_rom|clone|projects|setup)_[a-z_]+)"/g);
    expect(chosen.length).toBeGreaterThan(6);
    // Those of putting a newer Forge in place of this one.
    const newer = codes(shell, /failed\(&?app, "([a-z_]+)"/g);
    expect(newer.sort()).toEqual(["update_check", "update_download", "update_install"]);
    for (const c of [...errs, ...causes, ...chosen, ...newer]) expect(has(`errors.${c}`), c).toBe(true);
  });

  it("explica cada diagnóstico de compilación y de arranque", () => {
    const build = readFileSync(join(core, "build.rs"), "utf8").split("#[cfg(test)]")[0];
    const boot = readFileSync(join(core, "boot.rs"), "utf8");
    // What of the person's own stops the game before it is compiled.
    const stopped = codes(build.slice(build.indexOf("fn stopped_by"), build.indexOf("pub fn prepare")), /ome\("([a-z_]+)"\)/g);
    expect(stopped.sort()).toEqual(["first_mon_gone", "maps_invalid", "pokemon_invalid", "scenes_invalid", "wild_invalid"]);
    for (const c of [...stopped, ...codes(build, /code: "([a-z_]+)"/g)]) expect(has(`build.diagnosis.${c}`), c).toBe(true);
    for (const c of codes(build, /generic\("([a-z_]+)"/g)) expect(has(`build.diagnosis.${c}`), c).toBe(true);
    for (const c of codes(boot, /Some\("([a-z_]+)"\)/g)) expect(has(`boot.${c}`), c).toBe(true);
  });

  it("explica cada problema de las escenas", () => {
    // The code is what `issue` is given second; first comes where the problem is.
    const given = [/(?:issue|found)\(\s*[^,;()]+,\s*"([a-z_]+)"/g, /code: "([a-z_]+)"/g, /problem\("([a-z_]+)"/g, /"([a-z]+_full)"/g];
    const found = given.flatMap((re) => codes(scenesCode, re));
    expect(found.length).toBeGreaterThan(35);
    for (const c of ["warp_blocked", "badge_twice", "shop_empty", "thing_taken", "hidden_full", "too_many_things"]) expect(found).toContain(c);
    for (const c of found) expect(said("issue", c), c).toBe(true);
    // The problems of a trainer of the author's are told in the same list.
    const trainers = readFileSync(join(core, "trainers.rs"), "utf8").split("#[cfg(test)]")[0];
    const fighter = codes(trainers, /out\.push\(\("([a-z_]+)"/g);
    expect(fighter.length).toBe(8);
    for (const c of fighter) expect(has(`scene.issue.${c}`), c).toBe(true);
  });

  it("explica cada problema de un Pokémon propio y lleva a su pregunta", () => {
    const own = readFileSync(join(core, "pokemon.rs"), "utf8").split("#[cfg(test)]")[0];
    const body = own.slice(own.indexOf("fn problems("), own.indexOf("pub fn check("));
    const found = [...codes(body, /\("([a-z_]+)", /g), ...codes(body, /word\([^"]+"([a-z_]+)"/g), ...codes(body, /word\([^"]+"[a-z_]+", "([a-z_]+)"/g)];
    expect(found.length).toBeGreaterThan(18);
    for (const c of found) {
      expect(has(`pokemon.issue.${c}`), c).toBe(true);
      expect(stepOfIssue(c, false), c).not.toBe("summary");
    }
  });

  it("tiene palabras para cada dibujo del protagonista", () => {
    const own = readFileSync(join(core, "drawings.rs"), "utf8");
    const body = own.slice(own.indexOf("fn hero("), own.indexOf("pub fn view("));
    const found = [...codes(body, /\("([a-z_]+)", (?:"[A-Z_]+"|true|false)\)/g), ...codes(body, /key: "([a-z_]+)"/g)];
    expect(found.length).toBeGreaterThan(14);
    for (const c of found) expect(has(`drawings.hero.${c}`), c).toBe(true);
  });

  it("tiene palabras para cada pieza de la intro, de los créditos, del mundo y de lo que se planta", () => {
    type Table = { scenes: { film: string; scene: string }[]; pictures: { id: string; poses: { key: string }[]; moves?: { key: string }[]; looks?: { key: string }[]; base?: string }[] };
    const tables = ["films.json", "world.json"].map((file) => JSON.parse(readFileSync(join(core, "drawings", file), "utf8")) as Table);
    const films: Table = { scenes: tables.flatMap((f) => f.scenes), pictures: tables.flatMap((f) => f.pictures) };
    expect(tables.every((f) => f.pictures.length > 60)).toBe(true);
    for (const s of films.scenes) expect(has(`drawings.scene.${s.film}.${s.scene}`), s.scene).toBe(true);
    for (const p of films.pictures) {
      for (const k of [`drawings.film.${p.id}`, `drawings.filmWhen.${p.id}`]) expect(has(k), k).toBe(true);
      for (const { key } of [...p.poses, ...(p.moves ?? [])]) expect(has(`draw.pose.${key}`), `${p.id}: ${key}`).toBe(true);
      for (const key of [...(p.looks ?? []).map((l) => l.key), ...(p.base ? [p.base] : [])]) expect(has(`draw.look.${key}`), `${p.id}: ${key}`).toBe(true);
    }
    // What the engine calls each of the days of a berry.
    for (const day of ["planted", "sprouted", "taller", "flowering", "berries"]) expect(has(`draw.pose.berry_${day}`), day).toBe(true);
    for (const id of ["soil", "sprout"]) expect(has(`drawings.berry.${id}`), id).toBe(true);
  });

  it("explica cada problema de los Pokémon salvajes y por qué no se puede cambiar un lugar", () => {
    const wild = readFileSync(join(core, "wild.rs"), "utf8").split("#[cfg(test)]")[0];
    const found = codes(wild, /issue\("([a-z_]+)"/g);
    expect(found.sort()).toEqual(["many", "species"]);
    for (const c of found) expect(has(`wild.issue.${c}`), c).toBe(true);
    const closed = codes(wild, /closed\("([a-z_]+)"\)/g);
    expect(closed.sort()).toEqual(["engine", "several"]);
    for (const c of closed) expect(has(`wild.closed.${c}`), c).toBe(true);
  });

  it("dice dónde está cada problema de alguien hecho paso a paso", () => {
    const scene = scenesCode;
    const places = [
      ...codes(scene, /issue\("([a-z.]+)",/g),
      ...codes(scene, /self\.(?:say|text|known|shop|give_badge|unless)\("([a-z.]+)"/g),
      ...codes(scene, /\}, "([a-z.]+)"\);/g),
      // Of a scene that starts by itself: the question, and each message by its number.
      ...codes(scene, /self\.step\(&\w+, "([a-z]+)"\)/g),
      ...codes(scene, /self\.say\(&format!\("([a-z]+)\.\{\}"/g),
    ];
    const known = ["after", "ask", "before", "defeat", "fighter", "goods", "intro", "item", "level", "needs", "prize", "prize.got", "prize.item", "prize.words", "sight", "species", "sprite", "text", "texts"];
    expect([...new Set(places)].sort()).toEqual(known);
    for (const p of places.flatMap((p) => p.split("."))) expect(said("path", p), p).toBe(true);
  });

  it("tiene palabras para todo lo que se cuenta de lo que trae el juego", () => {
    const part = (file: string) => readFileSync(join(core, file), "utf8").split("#[cfg(test)]")[0];
    // The names of a list of Rust, the way they get here.
    const listed = (src: string, name: string) => {
      const body = src.slice(src.indexOf(`enum ${name} {`)).split("\n}")[0];
      return codes(body, /^ {4}([A-Z]\w*)/gm).map((n) => n.replace(/(?<=.)[A-Z]/g, "_$&").toLowerCase());
    };
    const when = listed(part("base/scripts.rs"), "When");
    expect(when).toContain("no_room");
    expect(when.length).toBeGreaterThan(18);
    for (const k of when) expect(has(`base.when.${k}`), k).toBe(true);
    const uses = listed(part("base.rs"), "Use");
    expect(uses.length).toBe(5);
    for (const k of uses) expect(has(`base.uses.${k}`), k).toBe(true);
    const ways = listed(part("base/people.rs") + part("base.rs"), "Way");
    expect(ways.length).toBe(5);
    for (const k of ways) expect(has(`base.way.${k}`) && has(`base.way.${k}Help`), k).toBe(true);

    const words = part("base/words.rs");
    const tags = [...codes(words, /=> \("[^"]+", "([a-z_]+)", \d+\)/g), ...codes(words, /^ {12}"([a-z_]+)",$/gm)];
    expect(tags).toContain("colour");
    expect(tags.length).toBeGreaterThan(20);
    for (const k of tags) expect(has(`base.tags.${k}`), k).toBe(true);

    // The problems of a trainer: the ones of the person's own trainers, and the ones only these have.
    const more = codes(part("base/fighters.rs"), /[^w]\("([a-z_]+)", (?:format!|\w+\.)/g);
    expect(more).toContain("move_twice");
    expect(more.length).toBe(6);
    for (const c of [...more, ...codes(part("trainers.rs"), /out\.push\(\("([a-z_]+)"/g)]) expect(has(`base.issue.${c}`), c).toBe(true);
  });

  it("explica cada problema de puertas y conexiones", () => {
    const edit = readFileSync(join(core, "mapedit.rs"), "utf8").split("#[cfg(test)]")[0];
    const found = [...codes(edit, /issue\("([a-z_]+)"/g), ...codes(edit, /MapIssue \{ map, code: "([a-z_]+)"/g)];
    expect(found.length).toBe(10);
    for (const c of found) expect(has(`map_issues.${c}`), c).toBe(true);
    // Said with where it is: the tile of the door or the side of the map, and no word left to fill in.
    const at = { map: "Pueblo", x: 3, y: 7, side: "left", to: "Ruta", stops: true };
    expect(wayText({ ...at, code: "warp_unknown_map" })).toBe("La puerta de la casilla (3, 7) lleva a un mapa que no existe.");
    expect(wayText({ ...at, code: "connection_other_game" })).toContain("Por la izquierda está pegado a Ruta");
    for (const c of found) expect(wayText({ ...at, code: c }), c).not.toMatch(/[{}]/);
  });

  it("explica por qué no se puede quitar un mapa", () => {
    const edit = readFileSync(join(core, "mapedit.rs"), "utf8").split("#[cfg(test)]")[0];
    const plan = edit.slice(edit.indexOf("let blocked = if"), edit.indexOf("Ok(RemovePlan {"));
    expect(codes(plan, /[Ss]ome\("([a-z_]+)"\)/g).sort()).toEqual(["fights", "leads", "start"]);
    const wizard = readFileSync(join(__dirname, "screens", "RemoveMapWizard.tsx"), "utf8");
    for (const c of ["fights", "leads", "start"]) expect(has(`removeMap.${c}Block`) && wizard.includes(`"removeMap.${c}Block"`), c).toBe(true);
    expect(has("errors.map_remove_blocked")).toBe(true);
  });

  it("explica por qué no se puede cambiar el tamaño de un mapa", () => {
    const edit = readFileSync(join(core, "mapedit.rs"), "utf8").split("#[cfg(test)]")[0];
    const plan = edit.slice(edit.lastIndexOf("let blocked = if"), edit.indexOf("Ok(ResizePlan {"));
    const found = codes(plan, /Some\("([a-z_]+)"\)/g);
    expect(found.sort()).toEqual(["dive", "people", "start", "too_big", "too_small"]);
    // every reason has its own words in the wizard, or cannot be reached from it (the edges stop first)
    const wizard = readFileSync(join(__dirname, "screens", "ResizeWizard.tsx"), "utf8");
    for (const c of ["dive", "too_big", "start"]) expect(wizard.includes(`blocked === "${c}"`), c).toBe(true);
    for (const key of ["dive", "tooBig", "startBlock", "personBlock", "peopleBlock", "gamePersonBlock", "gamePeopleBlock", "sceneBlock", "scenesBlock"]) {
      expect(has(`resizeWizard.${key}`) && wizard.includes(`"resizeWizard.${key}"`), key).toBe(true);
    }
    // whoever is told that the game's people are in the way is told where to move them or take them away
    for (const key of ["gamePersonBlock", "gamePeopleBlock"]) expect(t(`resizeWizard.${key}`, { n: 2 }), key).toContain(`«${t("base.open")}»`);
    expect(has("errors.map_resize_blocked")).toBe(true);
  });

  it("nombra cada comprobación y paso de Preparar mi PC", () => {
    const env = readFileSync(join(core, "env.rs"), "utf8");
    for (const c of codes(env, /tool_check\(host, "([a-z_]+)"/g)) expect(has(`env.checks.${c}`), c).toBe(true);
    for (const c of codes(env, /id: "([a-z_]+)"/g)) expect(has(`env.steps.${c}`) || has(`env.checks.${c}`), c).toBe(true);
  });
});
