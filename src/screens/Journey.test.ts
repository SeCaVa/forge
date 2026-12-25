import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Cover, CoverView, Game, Hero, NewGameView } from "../lib/api";
import { has } from "../i18n";
import { GAME_COVER, SILENCE } from "../lib/cover";
import { coverLine, mineOf, nextStage, speechLine, type Mine } from "./Journey";
import { MOMENTS } from "./SpeechWizard";

const view = (settings: Partial<Cover>, available = true): CoverView => ({
  settings: { ...GAME_COVER, ...settings },
  available,
  has_logo: false,
  logo_width: 182,
  logo_height: 60,
  has_picture: false,
});

describe("«Portada e intro» en «Paso a paso»", () => {
  it("dice con palabras lo que hace el proyecto", () => {
    expect(coverLine(view({}))).toBe("Como el juego original.");
    expect(coverLine(view({ skip_intro: true }))).toBe("A tu manera: sin la intro.");
    expect(coverLine(view({ own_logo: true, hide_version: true }))).toBe("A tu manera: con tu logo y sin el nombre de la versión.");
    expect(coverLine(view({ skip_intro: true, own_logo: true, hide_version: true }))).toBe(
      "A tu manera: sin la intro, con tu logo y sin el nombre de la versión.",
    );
    expect(coverLine(view({ back: "mine", start: "PULSA START", music: "MUS_SURF" }))).toBe("A tu manera: con tu imagen de fondo, con el texto «PULSA START» y con otra música.");
    expect(coverLine(view({ back: "tint", tint: 60, start: "", music: SILENCE }))).toBe("A tu manera: con el fondo en otros colores, sin el texto para empezar y sin música.");
    expect(coverLine(view({}, false))).toBe("Este proyecto no tiene la pantalla de título del juego original, así que Forge no la puede cambiar.");
  });

  it("tiene escrito cada texto que usa el asistente", () => {
    const wizard = readFileSync(join(__dirname, "CoverWizard.tsx"), "utf8");
    const keys = [...new Set([...wizard.matchAll(/"(coverWizard\.[A-Za-z.]+)"/g)].map((m) => m[1]))];
    expect(keys.length).toBeGreaterThan(80);
    for (const key of keys) if (!key.startsWith("coverWizard.previewNote")) expect(has(key), key).toBe(true);
  });
});

describe("«Partida nueva» en «Paso a paso»", () => {
  const game = (hero: Hero | null, rival: boolean) =>
    ({ settings: { speech: {}, hero }, speech: [{ id: "welcome", game: "Hola", max_width: null }], rival }) as unknown as NewGameView;

  it("dice quién es el protagonista y, donde lo pregunta el profesor, el rival", () => {
    expect(speechLine(game(null, true))).toBe("Como el juego original.");
    const luna = { girl: true, name: "Luna" };
    expect(speechLine(game(luna, false))).toBe("Sin profesor. El protagonista es una chica y se llama Luna.");
    expect(speechLine(game({ ...luna, rival: "Rufo" }, true))).toBe("Sin profesor. El protagonista es una chica y se llama Luna. Su rival se llama Rufo.");
    expect(speechLine(game({ girl: false, name: null }, true))).toBe(
      "Sin profesor. El protagonista es un chico y el jugador escribe su nombre. El nombre del rival también lo escribe el jugador.",
    );
  });

  it("enseña todos los textos del profesor de cada juego, con su nombre y su momento", () => {
    const core = readFileSync(join(__dirname, "../../crates/forge-core/src/newgame.rs"), "utf8");
    // Emerald's list comes first in the file, then FireRed's; the tests are after both.
    const lists = core.slice(core.indexOf("const TEXTS"), core.indexOf("struct Files")).split("const OAK");
    const games: Game[] = ["emerald", "firered"];
    expect(lists.length).toBe(games.length);
    games.forEach((name, i) => {
      const ids = [...lists[i].matchAll(/\("([a-z_]+)", Place::/g)].map((m) => m[1]);
      expect(ids.length).toBeGreaterThan(10);
      expect(MOMENTS[name].flatMap((m) => m.texts)).toEqual(ids);
      for (const id of ids) expect(has(`speechWizard.texts.${id}`), id).toBe(true);
      for (const m of MOMENTS[name]) for (const where of ["moments", "momentHelp"]) expect(has(`speechWizard.${where}.${m.id}`), m.id).toBe(true);
      for (const key of ["speechWizard.how.noneHelp", "speechWizard.none.startOriginal", "startWizard.noteCustom", "startWizard.how.originalHelp", "coverWizard.previewNote", "coverWizard.previewNoteMine"])
        expect(has(`${key}.${name}`), key).toBe(true);
    });
  });

  it("tiene escrito cada texto que usa el asistente", () => {
    const wizard = readFileSync(join(__dirname, "SpeechWizard.tsx"), "utf8");
    const keys = [...new Set([...wizard.matchAll(/"(speechWizard\.[A-Za-z.]+)"/g)].map((m) => m[1]))];
    expect(keys.length).toBeGreaterThan(40);
    for (const key of keys) expect(has(key), key).toBe(true);
  });
});

describe("por dónde va el proyecto", () => {
  const none: Mine = { title: false, menus: false, rules: false, speech: false, start: false, story: false, mons: false, things: false, drawings: false, sounds: false, world: false };

  it("propone la etapa que sigue a la última que tiene algo, y al final compartirlo", () => {
    expect(nextStage(none)).toBe("title");
    expect(nextStage({ ...none, title: true })).toBe("menus");
    // What was left behind like the original game may be as the person wants it.
    expect(nextStage({ ...none, story: true })).toBe("mons");
    expect(nextStage({ ...none, story: true, mons: "cannot" })).toBe("things");
    expect(nextStage({ ...none, title: "cannot" })).toBe("menus");
    expect(nextStage({ ...none, world: true })).toBe("share");
  });

  it("sabe qué hay hecho cuando ya se ha leído todo", () => {
    const views = {
      game: { settings: { speech: {}, hero: null, start: null, money: null, running_shoes: false, first_mon: null }, speech: [{}] },
      cover: view({ skip_intro: true }),
      menus: { available: false },
      story: { story: { chapters: [] }, people: { A: [] }, autos: {}, things: { A: [{}] } },
      mons: { available: true, pokemon: [] },
      gameMons: { changed: {} },
      drawings: { available: true, mine: [], changed: [] },
      rules: { available: [], rules: {} },
      moves: { available: true, own: [], changed: { MOVE_POUND: {} } },
      items: { available: true, own: [], changed: {} },
      sound: { available: false },
    } as unknown as Parameters<typeof mineOf>[0];
    expect(mineOf(views, null)).toBeNull();
    expect(mineOf({ ...views, story: null }, false)).toBeNull();
    expect(mineOf(views, false)).toEqual({
      ...none, title: true, menus: "cannot", rules: "cannot", story: true, things: true, sounds: "cannot",
    });
  });
});
