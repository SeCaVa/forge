import { describe, expect, it } from "vitest";
import { stepOfIssue } from "./PersonWizard";

describe("dónde se arregla un problema de alguien hecho paso a paso", () => {
  const at = (step: string | null, code = "text_bad_char") => stepOfIssue({ step, code });

  it("lo que dice, en el paso de las palabras", () => {
    for (const where of ["texts", "texts.0", "texts.3", "before", "after", "intro", "defeat"]) expect(at(where)).toBe("words");
  });

  it("lo que da, en el paso del regalo", () => {
    expect(at("item", "item_unknown")).toBe("gift");
    expect(at("species", "species_unknown")).toBe("gift");
    expect(at("level", "level_range")).toBe("gift");
  });

  it("un entrenador, en su aspecto, su nombre o su equipo", () => {
    expect(at("fighter", "fighter_pic_unknown")).toBe("fighterLook");
    for (const code of ["fighter_name_empty", "fighter_name_long", "fighter_name_char", "fighter_class_unknown"]) expect(at("fighter", code)).toBe("fighterName");
    for (const code of ["fighter_team_size", "species_unknown", "level_range"]) expect(at("fighter", code)).toBe("team");
    expect(at("sight", "sight_range")).toBe("when");
  });

  it("lo que vende, lo que pide y su premio, cada cosa en su paso", () => {
    expect(at("goods", "shop_empty")).toBe("goods");
    expect(at("needs", "item_unknown")).toBe("needs");
    expect(at("prize", "prize_empty")).toBe("prize");
    expect(at("prize.item", "item_unknown")).toBe("prizeItem");
    expect(at("prize", "badge_range")).toBe("badge");
    for (const where of ["prize.got", "prize.words"]) expect(at(where)).toBe("prizeWords");
  });

  it("lo demás, en ningún paso en particular", () => {
    expect(at(null, "npc_duplicate")).toBeNull();
    expect(at("", "trainers_full")).toBeNull();
    expect(at("2.then.0")).toBeNull();
  });
});
