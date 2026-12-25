// Scene blocks: definitions, toolbox and conversion between blocks and the
// scene model. Every visible word comes from the locale files.
import * as Blockly from "blockly/core";
import "./field";
import { gameLanguage, language, t } from "../i18n";
import { condState, dealDefinitions, dealState, GIVE, LOGIC, readCond, readDeal } from "./dealBlocks";
import type { Branch, Cond, MoveStep, Step } from "./model";
import { tGame } from "../lib/tongue";

export { namesIn } from "./names";

const HUE = { start: 30, talk: 20, move: 200, screen: 260, give: 140, logic: 330, travel: 60 };
const START_AUTO = "forge_start_auto";
const START_THING = "forge_start_thing";
/** What each kind of scene hangs from. */
const STARTS = [START_THING, START_AUTO, "forge_start"];

const dd = (prefix: string, values: string[]) => values.map((v) => [t(`${prefix}.${v}`), v]);
const pick = (name: string, kind: string) => ({ type: "field_pick", name, kind });
const stmt = (name: string, check?: string) => ({ type: "input_statement", name, ...(check ? { check } : {}) });
const num = (name: string, value: number, min: number, max: number, precision = 1) => ({
  type: "field_number",
  name,
  value,
  min,
  max,
  precision,
});

const DIRS = ["down", "up", "left", "right"];
const KINDS = ["walk", "walk_slow", "run", "jump", "face", "in_place"];
const EMOTES = ["exclamation", "question", "heart", "double_exclamation", "cross"];
const FADES = ["to_black", "from_black", "to_white", "from_white"];
const TRANSITIONS = ["normal", "door", "silent", "white", "teleport"];
const CMPS = ["eq", "ne", "lt", "gt", "le", "ge"];

/** Block definitions; built on demand so they use the current language. */
function definitions() {
  const step = (type: string, colour: number, rest: Record<string, unknown>) => ({
    type,
    colour,
    previousStatement: "step",
    nextStatement: "step",
    tooltip: t(`blocks.${type.replace("forge_", "")}.tip`),
    ...rest,
  });
  const m = (type: string, n = 0) => t(`blocks.${type}.m${n}`);
  return [
    {
      type: "forge_start",
      colour: HUE.start,
      message0: m("start"),
      message1: "%1",
      args1: [stmt("STEPS", "step")],
      tooltip: t("blocks.start.tip"),
    },
    // The same block for a scene that starts by itself, where nobody is being spoken to.
    {
      type: START_AUTO,
      colour: HUE.start,
      message0: t("blocks.start.auto"),
      message1: "%1",
      args1: [stmt("STEPS", "step")],
      tooltip: t("blocks.start.tipAuto"),
    },
    // And for what happens on looking at something of the map.
    {
      type: START_THING,
      colour: HUE.start,
      message0: t("cosas.blocks.start.m0"),
      message1: "%1",
      args1: [stmt("STEPS", "step")],
      tooltip: t("cosas.blocks.start.tip"),
    },
    step("forge_say", HUE.talk, {
      message0: m("say"),
      args0: [pick("TEXT", "text")],
      message1: m("say", 1),
      args1: [{ type: "field_input", name: "SPEAKER", text: "" }],
    }),
    step("forge_ask", HUE.talk, {
      message0: m("ask"),
      args0: [pick("TEXT", "text")],
      message1: m("ask", 1),
      args1: [stmt("YES", "step")],
      message2: m("ask", 2),
      args2: [stmt("NO", "step")],
    }),
    step("forge_choose", HUE.talk, {
      message0: m("choose"),
      args0: [pick("TEXT", "text")],
      message1: "%1",
      args1: [stmt("OPTIONS", "option")],
    }),
    {
      type: "forge_option",
      colour: HUE.talk,
      previousStatement: "option",
      nextStatement: "option",
      message0: m("option"),
      args0: [{ type: "field_input", name: "LABEL", text: tGame("blocks.option.default") }],
      message1: "%1",
      args1: [stmt("STEPS", "step")],
      tooltip: t("blocks.option.tip"),
    },
    step("forge_move", HUE.move, {
      message0: m("move"),
      args0: [pick("WHO", "actor")],
      message1: "%1",
      args1: [stmt("PATH", "movestep")],
    }),
    {
      type: "forge_movestep",
      colour: HUE.move,
      previousStatement: "movestep",
      nextStatement: "movestep",
      message0: m("movestep"),
      args0: [
        { type: "field_dropdown", name: "KIND", options: dd("blocks.kind", KINDS) },
        { type: "field_dropdown", name: "DIR", options: dd("blocks.dir", DIRS) },
        num("TIMES", 1, 1, 20),
      ],
      tooltip: t("blocks.movestep.tip"),
    },
    step("forge_emote", HUE.move, {
      message0: m("emote"),
      args0: [pick("WHO", "actor"), { type: "field_dropdown", name: "EMOTE", options: dd("blocks.emotes", EMOTES) }],
    }),
    step("forge_wait", HUE.move, { message0: m("wait"), args0: [num("SECONDS", 1, 0, 60, 0.1)] }),
    step("forge_show", HUE.move, { message0: m("show"), args0: [pick("NPC", "npc")] }),
    step("forge_hide", HUE.move, { message0: m("hide"), args0: [pick("NPC", "npc")] }),
    step("forge_fade", HUE.screen, {
      message0: m("fade"),
      args0: [{ type: "field_dropdown", name: "FADE", options: dd("blocks.fades", FADES) }],
    }),
    step("forge_shake", HUE.screen, {
      message0: m("shake"),
      args0: [{ type: "field_dropdown", name: "STRENGTH", options: dd("blocks.strength", ["1", "2", "3"]) }],
    }),
    step("forge_music", HUE.screen, { message0: m("music"), args0: [pick("SONG", "music")] }),
    step("forge_sound", HUE.screen, { message0: m("sound"), args0: [pick("SOUND", "sound")] }),
    step("forge_give_item", HUE.give, { message0: m("give_item"), args0: [pick("ITEM", "item"), num("AMOUNT", 1, 1, 99)] }),
    step("forge_give_pokemon", HUE.give, {
      message0: m("give_pokemon"),
      args0: [pick("SPECIES", "species"), num("LEVEL", 5, 1, 100)],
    }),
    step("forge_heal", HUE.give, { message0: m("heal") }),
    step("forge_trainer_battle", HUE.give, {
      message0: m("trainer_battle"),
      args0: [pick("TRAINER", "trainer")],
      message1: m("trainer_battle", 1),
      args1: [pick("TEXT", "text")],
    }),
    step("forge_wild_battle", HUE.give, {
      message0: m("wild_battle"),
      args0: [pick("SPECIES", "species"), num("LEVEL", 5, 1, 100)],
    }),
    step("forge_if_flag", HUE.logic, {
      message0: m("if_flag"),
      args0: [pick("FLAG", "flag"), { type: "field_dropdown", name: "SET", options: dd("blocks.flagState", ["on", "off"]) }],
      message1: m("then"),
      args1: [stmt("THEN", "step")],
      message2: m("else"),
      args2: [stmt("ELSE", "step")],
    }),
    step("forge_if_var", HUE.logic, {
      message0: m("if_var"),
      args0: [pick("VAR", "var"), { type: "field_dropdown", name: "CMP", options: dd("blocks.cmp", CMPS) }, num("VALUE", 1, 0, 65535)],
      message1: m("then"),
      args1: [stmt("THEN", "step")],
      message2: m("else"),
      args2: [stmt("ELSE", "step")],
    }),
    step("forge_if_defeated", HUE.logic, {
      message0: m("if_defeated"),
      args0: [pick("TRAINER", "trainer")],
      message1: m("then"),
      args1: [stmt("THEN", "step")],
      message2: m("else"),
      args2: [stmt("ELSE", "step")],
    }),
    step("forge_set_flag", HUE.logic, {
      message0: m("set_flag"),
      args0: [{ type: "field_dropdown", name: "VALUE", options: dd("blocks.flagSet", ["on", "off"]) }, pick("FLAG", "flag")],
    }),
    step("forge_set_var", HUE.logic, {
      message0: m("set_var"),
      args0: [pick("VAR", "var"), { type: "field_dropdown", name: "OP", options: dd("blocks.varOp", ["set", "add"]) }, num("VALUE", 1, 0, 65535)],
    }),
    step("forge_choose_look", HUE.talk, {
      message0: m("choose_look"),
      args0: [pick("TEXT", "text")],
      message1: m("choose_look", 1),
      args1: [
        { type: "field_input", name: "BOY", text: tGame("blocks.choose_look.boy") },
        { type: "field_input", name: "GIRL", text: tGame("blocks.choose_look.girl") },
      ],
    }),
    step("forge_name_hero", HUE.talk, { message0: m("name_hero") }),
    step("forge_movie", HUE.screen, { message0: m("movie"), args0: [pick("MOVIE", "movie")] }),
    step("forge_warp", HUE.travel, {
      message0: m("warp"),
      args0: [pick("MAP", "map"), pick("TILE", "tile")],
      message1: m("warp", 1),
      args1: [{ type: "field_dropdown", name: "TRANSITION", options: dd("blocks.transitions", TRANSITIONS) }],
    }),
    { ...step("forge_end", HUE.travel, { message0: m("end") }), nextStatement: undefined },
    ...dealDefinitions({
      step,
      pick,
      num,
      ways: { message1: m("then"), args1: [stmt("THEN", "step")], message2: m("else"), args2: [stmt("ELSE", "step")] },
      give: HUE.give,
      logic: HUE.logic,
    }),
  ];
}

/** The languages they are defined in: that of Forge and that of the game. */
let defined = "";

export function defineBlocks() {
  const now = `${language()} ${gameLanguage()}`;
  if (defined === now) return;
  const blocks = definitions();
  for (const { type } of blocks as { type: string }[]) delete Blockly.Blocks[type];
  Blockly.common.defineBlocksWithJsonArray(blocks);
  defined = now;
}

/** The blocks to choose from. `auto`: for a scene that starts by itself, where there is no «este personaje». */
export function toolbox(auto = false) {
  const cat = (key: string, colour: number, blocks: Record<string, unknown>[]) => ({
    kind: "category",
    name: t(`blocks.categories.${key}`),
    colour: String(colour),
    contents: blocks.map((b) => ({ kind: "block", ...b })),
  });
  const b = (type: string, extra: Record<string, unknown> = {}) => ({ type, ...extra });
  const moveDefault = { inputs: { PATH: { block: { type: "forge_movestep" } } } };
  const options = {
    inputs: {
      OPTIONS: { block: { type: "forge_option", next: { block: { type: "forge_option", fields: { LABEL: tGame("blocks.option.default2") } } } } },
    },
  };
  return {
    kind: "categoryToolbox",
    contents: [
      cat("talk", HUE.talk, [b("forge_say"), b("forge_ask"), b("forge_choose", options), b("forge_option"), b("forge_choose_look"), b("forge_name_hero")]),
      cat("move", HUE.move, [
        ...(auto ? [] : [b("forge_move", moveDefault)]),
        b("forge_move", { ...moveDefault, fields: { WHO: "player" } }),
        b("forge_movestep"),
        b("forge_emote", { fields: { WHO: auto ? "player" : "self" } }),
        b("forge_wait"),
        b("forge_show"),
        b("forge_hide"),
      ]),
      cat("screen", HUE.screen, [b("forge_fade"), b("forge_fade", { fields: { FADE: "from_black" } }), b("forge_shake"), b("forge_music"), b("forge_sound"), b("forge_movie")]),
      cat("give", HUE.give, [b("forge_give_item"), b("forge_give_pokemon"), b("forge_heal"), b("forge_trainer_battle"), b("forge_wild_battle"), ...GIVE]),
      cat("logic", HUE.logic, [b("forge_if_flag"), b("forge_set_flag"), b("forge_if_var"), b("forge_set_var"), b("forge_if_defeated"), ...LOGIC]),
      cat("travel", HUE.travel, [b("forge_warp"), b("forge_end")]),
    ],
  };
}

// ------------------------------------------------------------ model → blocks

type State = { type: string; fields?: Record<string, unknown>; inputs?: Record<string, { block: State }>; next?: { block: State } };

function chain(states: State[]): { block: State } | undefined {
  if (states.length === 0) return undefined;
  const [first, ...rest] = states;
  const next = chain(rest);
  return { block: next ? { ...first, next } : first };
}

function withInputs(s: State, inputs: Record<string, State[]>): State {
  const out: Record<string, { block: State }> = {};
  for (const [k, v] of Object.entries(inputs)) {
    const c = chain(v);
    if (c) out[k] = c;
  }
  return Object.keys(out).length ? { ...s, inputs: out } : s;
}

function moveState(m: MoveStep): State {
  return { type: "forge_movestep", fields: { KIND: m.kind, DIR: m.dir, TIMES: m.times } };
}

function optionState(o: Branch): State {
  return withInputs({ type: "forge_option", fields: { LABEL: o.label } }, { STEPS: o.steps.map(stepState) });
}

export function stepState(s: Step): State {
  switch (s.type) {
    case "say":
      return { type: "forge_say", fields: { TEXT: s.text, SPEAKER: s.speaker ?? "" } };
    case "ask":
      return withInputs({ type: "forge_ask", fields: { TEXT: s.text } }, { YES: s.yes.map(stepState), NO: s.no.map(stepState) });
    case "choose":
      return withInputs({ type: "forge_choose", fields: { TEXT: s.text } }, { OPTIONS: s.options.map(optionState) });
    case "move":
      return withInputs({ type: "forge_move", fields: { WHO: s.who } }, { PATH: s.path.map(moveState) });
    case "emote":
      return { type: "forge_emote", fields: { WHO: s.who, EMOTE: s.emote } };
    case "wait":
      return { type: "forge_wait", fields: { SECONDS: s.seconds } };
    case "show":
      return { type: "forge_show", fields: { NPC: s.npc } };
    case "hide":
      return { type: "forge_hide", fields: { NPC: s.npc } };
    case "fade":
      return { type: "forge_fade", fields: { FADE: s.fade } };
    case "shake":
      return { type: "forge_shake", fields: { STRENGTH: String(s.strength) } };
    case "music":
      return { type: "forge_music", fields: { SONG: s.song ?? "" } };
    case "sound":
      return { type: "forge_sound", fields: { SOUND: s.sound } };
    case "give_item":
      return { type: "forge_give_item", fields: { ITEM: s.item, AMOUNT: s.amount } };
    case "give_pokemon":
      return { type: "forge_give_pokemon", fields: { SPECIES: s.species, LEVEL: s.level } };
    case "heal":
      return { type: "forge_heal" };
    case "trainer_battle":
      return { type: "forge_trainer_battle", fields: { TRAINER: s.trainer, TEXT: s.defeat_text } };
    case "wild_battle":
      return { type: "forge_wild_battle", fields: { SPECIES: s.species, LEVEL: s.level } };
    case "if": {
      const branches = { THEN: s.then.map(stepState), ELSE: s.otherwise.map(stepState) };
      const c = s.cond;
      if (c.type === "flag") return withInputs({ type: "forge_if_flag", fields: { FLAG: c.flag, SET: c.set ? "on" : "off" } }, branches);
      if (c.type === "var") return withInputs({ type: "forge_if_var", fields: { VAR: c.var, CMP: c.cmp, VALUE: c.value } }, branches);
      if (c.type === "defeated") return withInputs({ type: "forge_if_defeated", fields: { TRAINER: c.trainer } }, branches);
      return withInputs(condState(c), branches);
    }
    case "set_flag":
      return { type: "forge_set_flag", fields: { FLAG: s.flag, VALUE: s.value ? "on" : "off" } };
    case "set_var":
      return { type: "forge_set_var", fields: { VAR: s.var, OP: s.op, VALUE: s.value } };
    case "warp":
      return { type: "forge_warp", fields: { MAP: s.map, TILE: s.x < 0 && s.y < 0 ? "" : `${s.x},${s.y}`, TRANSITION: s.transition } };
    case "choose_look":
      return { type: "forge_choose_look", fields: { TEXT: s.text, BOY: s.boy, GIRL: s.girl } };
    case "name_hero":
      return { type: "forge_name_hero" };
    case "movie":
      return { type: "forge_movie", fields: { MOVIE: s.movie } };
    case "end":
      return { type: "forge_end" };
    default:
      return dealState(s);
  }
}

/**
 * Workspace contents for a scene: the start block holding every step. `auto`: of a scene that starts by itself;
 * `thing`: of something that is looked at.
 */
export function sceneState(steps: Step[], auto = false, thing = false) {
  const start = withInputs({ type: thing ? START_THING : auto ? START_AUTO : "forge_start" }, { STEPS: steps.map(stepState) });
  return { blocks: { languageVersion: 0, blocks: [{ ...start, x: 24, y: 24, deletable: false }] } };
}

// ------------------------------------------------------------ blocks → model

/** The tile a field of the block «Viajar a…» holds ("3,4"), or nothing while it has none. */
export function tileOf(text: string): { x: number; y: number } | null {
  const [x, y] = text.split(",").map(Number);
  return text && Number.isInteger(x) && Number.isInteger(y) ? { x, y } : null;
}

/** Step positions ("3.yes.1") → block ids, to point at problems. */
export type PathIndex = Map<string, string>;

function str(b: Blockly.Block, f: string): string {
  return String(b.getFieldValue(f) ?? "");
}
function int(b: Blockly.Block, f: string): number {
  return Number(b.getFieldValue(f) ?? 0);
}

function readChain(first: Blockly.Block | null, path: string, index: PathIndex): Step[] {
  const out: Step[] = [];
  for (let b = first; b; b = b.getNextBlock()) {
    if (!b.isEnabled()) continue;
    const at = path ? `${path}.${out.length + 1}` : String(out.length + 1);
    const s = readStep(b, at, index);
    if (s) {
      index.set(at, b.id);
      out.push(s);
    }
  }
  return out;
}

function inner(b: Blockly.Block, input: string, path: string, index: PathIndex): Step[] {
  return readChain(b.getInputTargetBlock(input), path, index);
}

function readStep(b: Blockly.Block, at: string, index: PathIndex): Step | null {
  const branches = () => ({ then: inner(b, "THEN", `${at}.then`, index), otherwise: inner(b, "ELSE", `${at}.else`, index) });
  switch (b.type) {
    case "forge_say": {
      const speaker = str(b, "SPEAKER").trim();
      return { type: "say", text: str(b, "TEXT"), speaker: speaker || null };
    }
    case "forge_ask":
      return { type: "ask", text: str(b, "TEXT"), yes: inner(b, "YES", `${at}.yes`, index), no: inner(b, "NO", `${at}.no`, index) };
    case "forge_choose": {
      const options: Branch[] = [];
      for (let o = b.getInputTargetBlock("OPTIONS"); o; o = o.getNextBlock()) {
        if (o.type !== "forge_option") continue;
        options.push({ label: str(o, "LABEL"), steps: inner(o, "STEPS", `${at}.${options.length + 1}`, index) });
      }
      return { type: "choose", text: str(b, "TEXT"), options };
    }
    case "forge_move": {
      const path: MoveStep[] = [];
      for (let m = b.getInputTargetBlock("PATH"); m; m = m.getNextBlock()) {
        path.push({ kind: str(m, "KIND") as MoveStep["kind"], dir: str(m, "DIR") as MoveStep["dir"], times: int(m, "TIMES") });
      }
      return { type: "move", who: str(b, "WHO") || "self", path };
    }
    case "forge_emote":
      return { type: "emote", who: str(b, "WHO") || "self", emote: str(b, "EMOTE") as never };
    case "forge_wait":
      return { type: "wait", seconds: int(b, "SECONDS") };
    case "forge_show":
      return { type: "show", npc: str(b, "NPC") };
    case "forge_hide":
      return { type: "hide", npc: str(b, "NPC") };
    case "forge_fade":
      return { type: "fade", fade: str(b, "FADE") as never };
    case "forge_shake":
      return { type: "shake", strength: int(b, "STRENGTH") };
    case "forge_music":
      return { type: "music", song: str(b, "SONG") || null };
    case "forge_sound":
      return { type: "sound", sound: str(b, "SOUND") };
    case "forge_give_item":
      return { type: "give_item", item: str(b, "ITEM"), amount: int(b, "AMOUNT") };
    case "forge_give_pokemon":
      return { type: "give_pokemon", species: str(b, "SPECIES"), level: int(b, "LEVEL") };
    case "forge_heal":
      return { type: "heal" };
    case "forge_trainer_battle":
      return { type: "trainer_battle", trainer: str(b, "TRAINER"), defeat_text: str(b, "TEXT") };
    case "forge_wild_battle":
      return { type: "wild_battle", species: str(b, "SPECIES"), level: int(b, "LEVEL") };
    case "forge_if_flag": {
      const cond: Cond = { type: "flag", flag: str(b, "FLAG"), set: str(b, "SET") === "on" };
      return { type: "if", cond, ...branches() };
    }
    case "forge_if_var": {
      const cond: Cond = { type: "var", var: str(b, "VAR"), cmp: str(b, "CMP") as never, value: int(b, "VALUE") };
      return { type: "if", cond, ...branches() };
    }
    case "forge_if_defeated":
      return { type: "if", cond: { type: "defeated", trainer: str(b, "TRAINER") }, ...branches() };
    case "forge_set_flag":
      return { type: "set_flag", flag: str(b, "FLAG"), value: str(b, "VALUE") === "on" };
    case "forge_set_var":
      return { type: "set_var", var: str(b, "VAR"), op: str(b, "OP") as never, value: int(b, "VALUE") };
    case "forge_warp":
      return { type: "warp", map: str(b, "MAP"), ...(tileOf(str(b, "TILE")) ?? { x: -1, y: -1 }), transition: str(b, "TRANSITION") as never };
    case "forge_choose_look":
      return { type: "choose_look", text: str(b, "TEXT"), boy: str(b, "BOY"), girl: str(b, "GIRL") };
    case "forge_name_hero":
      return { type: "name_hero" };
    case "forge_movie":
      return { type: "movie", movie: str(b, "MOVIE") };
    case "forge_end":
      return { type: "end" };
  }
  const cond = readCond(b);
  if (cond) return { type: "if", cond, ...branches() };
  return readDeal(b);
}

/** The scene as built in the workspace (loose blocks are ignored). */
export function readScene(ws: Blockly.Workspace): { steps: Step[]; index: PathIndex } {
  const index: PathIndex = new Map();
  const start = ws.getTopBlocks(false).find((b) => STARTS.includes(b.type));
  const steps = start ? readChain(start.getInputTargetBlock("STEPS"), "", index) : [];
  return { steps, index };
}
