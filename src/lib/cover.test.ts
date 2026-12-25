import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Cover } from "./api";
import { coverChanged, coverOf, draftOf, GAME_COVER, lacks, SILENCE, stepsOf, type CoverDraft } from "./cover";

const ALL = { logo: true, picture: true, intro: true };
const NONE = { logo: false, picture: false, intro: false };
const draft = (what: Partial<CoverDraft>): CoverDraft => ({ ...draftOf(GAME_COVER), how: "custom", ...what });

describe("«Portada e intro»", () => {
  it("vuelve a enseñar lo que se guardó", () => {
    const saved: Cover[] = [
      GAME_COVER,
      { ...GAME_COVER, skip_intro: true },
      { ...GAME_COVER, own_intro: true },
      { ...GAME_COVER, own_logo: true, hide_version: true, back: "mine", start: "PULSA START", music: "MUS_SURF" },
      { ...GAME_COVER, back: "tint", tint: 210, start: "", music: SILENCE },
    ];
    for (const c of saved) {
      expect(coverOf(draftOf(c), ALL)).toEqual(c);
      expect(draftOf(c).how).toBe(coverChanged(c) ? "custom" : "original");
    }
    expect(saved.map(coverChanged)).toEqual([false, true, true, true, true]);
  });

  it("como el juego original no pregunta nada más, y no guarda nada de lo elegido", () => {
    const d = { ...draftOf({ ...GAME_COVER, own_logo: true, music: "MUS_SURF" }), how: "original" as const };
    expect(stepsOf(d)).toEqual(["how", "summary"]);
    expect(coverOf(d, ALL)).toEqual(GAME_COVER);
    expect(lacks("summary", { ...d, ownLogo: true }, NONE)).toBe(false);
  });

  it("a mi manera, sin cambiar nada, sigue siendo el juego original", () => {
    expect(coverOf(draft({}), NONE)).toEqual(GAME_COVER);
    expect(stepsOf(draft({}))).toEqual(["how", "intro", "logo", "version", "back", "words", "music", "summary"]);
  });

  it("no deja seguir hasta que está lo que falta, y mientras enseña lo del juego", () => {
    const missing: [Parameters<typeof lacks>[0], Partial<CoverDraft>][] = [
      ["intro", { intro: "mine" }],
      ["logo", { ownLogo: true }],
      ["back", { back: "mine" }],
      ["back", { back: "tint" }],
      ["words", { words: "mine", text: "  " }],
      ["music", { music: "other" }],
    ];
    for (const [step, what] of missing) {
      expect(lacks(step, draft(what), NONE), JSON.stringify(what)).toBe(true);
      expect(lacks("summary", draft(what), NONE), JSON.stringify(what)).toBe(true);
      expect(coverOf(draft(what), NONE)).toEqual(GAME_COVER);
    }
    const whole = draft({ ownLogo: true, back: "tint", tint: 90, words: "mine", text: "Pulsa start", music: "other", song: "MUS_SURF" });
    expect(lacks("summary", whole, { ...NONE, logo: true })).toBe(false);
    expect(coverOf(whole, { ...NONE, logo: true })).toEqual({ ...GAME_COVER, own_logo: true, back: "tint", tint: 90, start: "Pulsa start", music: "MUS_SURF" });
  });

  it("lo que se deja de elegir no se guarda", () => {
    // A colour, words and a song picked before changing one's mind.
    const d = draft({ back: "game", tint: 90, words: "none", text: "PULSA", music: "none", song: "MUS_SURF" });
    expect(coverOf(d, ALL)).toEqual({ ...GAME_COVER, start: "", music: SILENCE });
  });

  it("tiene los mismos campos que el núcleo", () => {
    const core = readFileSync(join(__dirname, "../../crates/forge-core/src/cover.rs"), "utf8");
    const body = core.slice(core.indexOf("pub struct Cover {"));
    const fields = [...body.slice(0, body.indexOf("\n}")).matchAll(/^ {4}pub (\w+):/gm)].map((m) => m[1]);
    expect(Object.keys(GAME_COVER)).toEqual(fields);
  });
});
