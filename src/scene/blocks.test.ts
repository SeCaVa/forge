import * as Blockly from "blockly/core";
import { describe, expect, it } from "vitest";
import { defineBlocks, readScene, sceneState, toolbox } from "./blocks";
import type { Step } from "./model";

const scene: Step[] = [
  { type: "say", speaker: "Ana", text: "¡Hola, {JUGADOR}!" },
  { type: "ask", text: "¿Quieres una poción?", yes: [{ type: "give_item", item: "ITEM_POTION", amount: 2 }], no: [{ type: "say", speaker: null, text: "Vaya." }] },
  {
    type: "choose",
    text: "¿Qué prefieres?",
    options: [
      { label: "Agua", steps: [{ type: "give_pokemon", species: "SPECIES_MUDKIP", level: 5 }] },
      { label: "Nada", steps: [] },
    ],
  },
  { type: "move", who: "self", path: [{ kind: "walk", dir: "left", times: 2 }, { kind: "jump", dir: "up", times: 1 }] },
  { type: "emote", who: "player", emote: "heart" },
  { type: "wait", seconds: 0.5 },
  { type: "show", npc: "beto" },
  { type: "hide", npc: "beto" },
  { type: "fade", fade: "to_black" },
  { type: "shake", strength: 2 },
  { type: "music", song: "MUS_LITTLEROOT" },
  { type: "music", song: null },
  { type: "sound", sound: "SE_PIN" },
  { type: "heal" },
  { type: "trainer_battle", trainer: "TRAINER_ROXANNE_1", defeat_text: "¡Qué fuerte!" },
  { type: "wild_battle", species: "SPECIES_TORCHIC", level: 7 },
  { type: "if", cond: { type: "flag", flag: "ya habló", set: false }, then: [{ type: "set_flag", flag: "ya habló", value: true }], otherwise: [] },
  { type: "if", cond: { type: "var", var: "visitas", cmp: "ge", value: 3 }, then: [], otherwise: [{ type: "set_var", var: "visitas", op: "add", value: 1 }] },
  { type: "if", cond: { type: "defeated", trainer: "TRAINER_ROXANNE_1" }, then: [], otherwise: [] },
  { type: "choose_look", text: "¿Eres chico o chica?", boy: "Un chico", girl: "Una chica" },
  { type: "name_hero" },
  { type: "movie", movie: "final" },
  { type: "warp", map: "LittlerootTown_ProfessorBirchsLab", x: 6, y: 12, transition: "door" },
  { type: "shop", goods: [{ item: "ITEM_POTION" }, { item: "ITEM_SUPER_POTION", from: 2 }] },
  { type: "give_badge", badge: 3, text: "¡Tienes la tercera medalla!" },
  { type: "take_item", item: "ITEM_POTION", amount: 2 },
  { type: "money", op: "give", amount: 500 },
  { type: "money", op: "take", amount: 999_999 },
  { type: "set_home" },
  { type: "if", cond: { type: "badge", badge: 8 }, then: [{ type: "heal" }], otherwise: [] },
  { type: "if", cond: { type: "badges", count: 4 }, then: [], otherwise: [{ type: "heal" }] },
  { type: "if", cond: { type: "has_item", item: "ITEM_POTION", amount: 2 }, then: [], otherwise: [] },
  { type: "if", cond: { type: "money", amount: 1000 }, then: [], otherwise: [] },
  { type: "end" },
];

describe("bloques de escena", () => {
  it("convierte la escena en bloques y vuelve igual", () => {
    defineBlocks();
    const ws = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState(scene), ws);
    const { steps, index } = readScene(ws);
    expect(steps).toEqual(scene);
    expect(index.get("2.yes.1")).toBeTruthy();
    expect(index.get("3.1.1")).toBeTruthy();
    expect(index.get("18.else.1")).toBeTruthy();
  });

  it("una escena que empieza sola cuelga de su propio bloque de inicio", () => {
    defineBlocks();
    const ws = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState(scene, true), ws);
    const start = ws.getTopBlocks(false);
    expect(start.map((b) => b.type)).toEqual(["forge_start_auto"]);
    expect(start[0].toString()).toContain("Cuando empieza esta escena");
    expect(readScene(ws).steps).toEqual(scene);
    // And the one of somebody spoken to is still theirs.
    const other = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState(scene), other);
    expect(other.getTopBlocks(false).map((b) => b.type)).toEqual(["forge_start"]);
  });

  it("lo que pasa al mirar algo del mapa cuelga de su propio bloque de inicio", () => {
    defineBlocks();
    const ws = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState(scene, true, true), ws);
    const start = ws.getTopBlocks(false);
    expect(start.map((b) => b.type)).toEqual(["forge_start_thing"]);
    expect(start[0].toString()).toContain("Al mirar esta casilla");
    expect(readScene(ws).steps).toEqual(scene);
  });

  it("todos los bloques que se ofrecen están escritos y vuelven como un paso", () => {
    defineBlocks();
    const offered = toolbox().contents.flatMap((c) => (c.contents as unknown as { type: string }[]).map((b) => b.type));
    for (const type of ["shop", "give_badge", "take_item", "money", "set_home", "if_badge", "if_badges", "if_item", "if_money"]) expect(offered).toContain(`forge_${type}`);
    for (const type of new Set(offered)) {
      if (type === "forge_option" || type === "forge_movestep") continue;
      const ws = new Blockly.Workspace();
      Blockly.serialization.workspaces.load(sceneState([]), ws);
      const block = ws.newBlock(type);
      ws.getTopBlocks(false).find((b) => b.type === "forge_start")!.getInput("STEPS")!.connection!.connect(block.previousConnection!);
      expect(readScene(ws).steps, type).toHaveLength(1);
      expect(`${block.toString()} ${block.getTooltip()}`, type).not.toMatch(/blocks\.|cosas\./);
    }
  });

  it("el bloque de viajar recién puesto no tiene casilla, y no se inventa ninguna", () => {
    const none: Step[] = [{ type: "warp", map: "", x: -1, y: -1, transition: "normal" }];
    const w = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState([]), w);
    const block = w.newBlock("forge_warp");
    w.getTopBlocks(false).find((b) => b.type === "forge_start")!.getInput("STEPS")!.connection!.connect(block.previousConnection!);
    expect(readScene(w).steps).toEqual(none);
    block.setFieldValue("3,0", "TILE");
    expect(readScene(w).steps).toEqual([{ ...none[0], x: 3, y: 0 }]);
    const again = new Blockly.Workspace();
    Blockly.serialization.workspaces.load(sceneState(none), again);
    expect(readScene(again).steps).toEqual(none);
  });

  it("en una escena que empieza sola ningún bloque nuevo es de «este personaje»", () => {
    const whos = (auto: boolean) => {
      const found: string[] = [];
      for (const cat of toolbox(auto).contents) {
        for (const b of cat.contents as unknown as { type: string; fields?: { WHO?: string } }[]) if (b.type === "forge_move" || b.type === "forge_emote") found.push(b.fields?.WHO ?? "self");
      }
      return found;
    };
    expect(whos(false)).toEqual(["self", "player", "self"]);
    expect(whos(true)).toEqual(["player", "player"]);
  });
});
