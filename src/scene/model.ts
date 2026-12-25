// Scene model, same shape as `crates/forge-core/src/scene.rs` (saved as
// forge/mapas/<Map>.json).

export type Dir = "down" | "up" | "left" | "right";
export type Movement = "still" | "look_around" | "wander";
export type MoveKind = "walk" | "walk_slow" | "run" | "jump" | "face" | "in_place";
export type Emote = "exclamation" | "question" | "heart" | "double_exclamation" | "cross";
export type Fade = "to_black" | "from_black" | "to_white" | "from_white";
export type Transition = "normal" | "door" | "silent" | "white" | "teleport";
export type Cmp = "eq" | "ne" | "lt" | "gt" | "le" | "ge";

export interface MoveStep {
  kind: MoveKind;
  dir: Dir;
  times: number;
}

export interface Branch {
  label: string;
  steps: Step[];
}

export type Cond =
  | { type: "flag"; flag: string; set: boolean }
  | { type: "var"; var: string; cmp: Cmp; value: number }
  | { type: "defeated"; trainer: string }
  /** One of the eight badges, by its number. */
  | { type: "badge"; badge: number }
  /** So many badges or more, whichever they are. */
  | { type: "badges"; count: number }
  | { type: "has_item"; item: string; amount: number }
  | { type: "money"; amount: number };

/** Something a shop sells: always, or once the player has `from` badges. */
export interface Good {
  item: string;
  from?: number;
}

export type Step =
  | { type: "say"; speaker?: string | null; text: string }
  | { type: "ask"; text: string; yes: Step[]; no: Step[] }
  | { type: "choose"; text: string; options: Branch[] }
  | { type: "move"; who: string; path: MoveStep[] }
  | { type: "emote"; who: string; emote: Emote }
  | { type: "wait"; seconds: number }
  | { type: "show"; npc: string }
  | { type: "hide"; npc: string }
  | { type: "fade"; fade: Fade }
  | { type: "shake"; strength: number }
  | { type: "music"; song?: string | null }
  | { type: "sound"; sound: string }
  | { type: "give_item"; item: string; amount: number }
  | { type: "give_pokemon"; species: string; level: number }
  | { type: "heal" }
  | { type: "trainer_battle"; trainer: string; defeat_text: string }
  | { type: "wild_battle"; species: string; level: number }
  | { type: "if"; cond: Cond; then: Step[]; otherwise: Step[] }
  | { type: "set_flag"; flag: string; value: boolean }
  | { type: "set_var"; var: string; op: "set" | "add"; value: number }
  | { type: "warp"; map: string; x: number; y: number; transition: Transition }
  | { type: "choose_look"; text: string; boy: string; girl: string }
  | { type: "name_hero" }
  | { type: "shop"; goods: Good[] }
  | { type: "give_badge"; badge: number; text: string }
  | { type: "take_item"; item: string; amount: number }
  | { type: "money"; op: "give" | "take"; amount: number }
  /** From then on the player wakes up there when they run out of Pokémon. */
  | { type: "set_home" }
  | { type: "movie"; movie: string }
  | { type: "end" };

export type Skill = "easy" | "normal" | "hard";

export interface Member {
  species: string;
  level: number;
}

/** A trainer of the author's own. */
export interface Fighter {
  /** Name shown in battle. */
  name: string;
  /** Picture in battle (`TRAINER_PIC_*`). */
  pic: string;
  /** What the game calls them (`TRAINER_CLASS_*`). */
  class: string;
  skill: Skill;
  team: Member[];
}

/** What a trainer hands over the first time they lose: a badge, an object or both. */
export interface Prize {
  /** From 1 to 8. */
  badge?: number | null;
  /** What is read on getting the badge. */
  got?: string;
  item?: string | null;
  amount?: number;
  /** What the trainer says on handing it over. */
  words: string;
}

/** The usual things a person does when spoken to, chosen in the guided steps. */
export type Does =
  | { kind: "say"; texts: string[] }
  | { kind: "item"; item: string; amount: number; before: string; after: string }
  | { kind: "pokemon"; species: string; level: number; before: string; after: string }
  /** `home`: it is also where the player wakes up when they run out of Pokémon. */
  | { kind: "heal"; before: string; after: string; home?: boolean }
  | { kind: "battle"; fighter: Fighter; sight: number; intro: string; defeat: string; after: string; prize?: Prize | null }
  | { kind: "shop"; goods: Good[]; before: string; after: string }
  /** In the way until `needs` is so; then goes away for good, with what was asked for if `take`. */
  | { kind: "guard"; needs: Cond; take?: boolean; before: string; after: string };

export interface Npc {
  id: string;
  sprite: string;
  x: number;
  y: number;
  movement: Movement;
  facing: Dir;
  face_player: boolean;
  /** What the author calls them («Abuela Rosa»); `id` is made from it. */
  name?: string | null;
  /** Wins over `scene`, which is for scenes made block by block. */
  does?: Does | null;
  scene: Step[];
}

export interface Tile {
  x: number;
  y: number;
}

/** What starts a scene that starts by itself: being in the place for the first time, or stepping on a tile. */
export type Trigger = { kind: "arrive" } | { kind: "tiles"; tiles: Tile[] };

/** The usual things that happen by themselves, chosen in the guided steps. */
export type Happens =
  | { kind: "tell"; texts: string[] }
  | { kind: "hero"; before: string[]; ask: string; boy: string; girl: string; name: boolean; after: string[] }
  /** Whoever steps there is told `text` and goes back a step, until `needs` is so. */
  | { kind: "stop"; needs: Cond; text: string };

/** A scene that starts by itself, with nobody being spoken to. */
export interface Auto {
  id: string;
  /** What the author calls it («Llegada al pueblo»); `id` is made from it. */
  name?: string | null;
  when: Trigger;
  /** It happens once and never again. On arriving it is always so. */
  once: boolean;
  /** Wins over `scene`, which is for scenes made block by block. */
  does?: Happens | null;
  scene: Step[];
}

/** What a thing on the map is. */
export type Holds =
  | { kind: "sign"; text: string }
  /** Taken once and for all. `hidden`: nothing shows it is there. `sprite`: how it is seen, if not as a ball. */
  | { kind: "item"; item: string; amount: number; hidden: boolean; sprite?: string | null }
  | { kind: "pc" };

/** Something on a tile to look at or to pick up. */
export interface Thing {
  /** Empty in one that is being put. */
  id: string;
  x: number;
  y: number;
  /** Without it, looking at the tile starts `scene`. */
  does?: Holds | null;
  scene?: Step[];
  /** What was painted for it on the map. */
  painted?: { was: number; now: number; shared?: string | null } | null;
}

export interface MapScenes {
  format: number;
  npcs: Npc[];
  /** What happens in the place by itself. A place where nothing does has none. */
  autos?: Auto[];
  /** Signs, objects, PCs. */
  things?: Thing[];
}

export interface Issue {
  map: string;
  npc: string | null;
  /** The scene that starts by itself, when the problem is in one of those. */
  auto?: string | null;
  /** The sign, the object, the PC…, when the problem is in one of those. */
  thing?: string | null;
  step: string | null;
  code: string;
  detail: string;
  /** The game is not made until it is put right. */
  stops: boolean;
}

export interface Preview {
  boxes: string[][];
  bad_char: string | null;
  bytes: number;
  max_bytes: number;
  /** Width of the longest line, in pixels. */
  width: number;
}

/** Turns what the user typed into a valid NPC id. */
export function cleanId(name: string): string {
  const s = name
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return (/^[0-9]/.test(s) ? `p${s}` : s).slice(0, 24).replace(/_+$/, "");
}

/** What a person, or a scene that starts by itself, is called on screen. */
export function personName(n: Pick<Npc, "id" | "name">): string {
  return n.name?.trim() || n.id;
}

/** An id for someone called `name` that nobody in `taken` has. `plain`: the one for a name with no letter to keep. */
export function personId(name: string, taken: string[], plain = "persona"): string {
  const base = cleanId(name) || plain;
  if (!taken.includes(base)) return base;
  for (let n = 2; ; n++) {
    const tail = `_${n}`;
    const id = base.slice(0, 24 - tail.length).replace(/_+$/, "") + tail;
    if (!taken.includes(id)) return id;
  }
}

/**
 * The blocks a guided behaviour amounts to, to go on with it block by block. `mark` is the name of the mark that
 * remembers a gift was given, and `self` who it is. A challenge keeps only its first words: its trainer lives in the
 * guided steps.
 */
export function doesToSteps(does: Does, mark: string, self = ""): Step[] {
  const say = (text: string): Step => ({ type: "say", speaker: null, text });
  const once = (give: Step, before: string, after: string): Step[] => [
    { type: "if", cond: { type: "flag", flag: mark, set: true }, then: [say(after)], otherwise: [say(before), give, { type: "set_flag", flag: mark, value: true }] },
  ];
  switch (does.kind) {
    case "say":
      return does.texts.map(say);
    case "item":
      return once({ type: "give_item", item: does.item, amount: does.amount }, does.before, does.after);
    case "pokemon":
      return once({ type: "give_pokemon", species: does.species, level: does.level }, does.before, does.after);
    case "heal":
      return [say(does.before), { type: "fade", fade: "to_black" }, { type: "heal" }, ...(does.home ? [{ type: "set_home" } as Step] : []), { type: "fade", fade: "from_black" }, say(does.after)];
    case "shop":
      return [say(does.before), { type: "shop", goods: does.goods }, say(does.after)];
    case "guard": {
      const leave: Step[] = [{ type: "fade", fade: "to_black" }, { type: "hide", npc: self }, { type: "fade", fade: "from_black" }];
      return [{ type: "if", cond: does.needs, then: [say(does.after), ...(does.take ? takes(does.needs) : []), ...leave], otherwise: [say(does.before)] }];
    }
    case "battle":
      return [say(does.intro)];
  }
}

/** What keeps of the player whatever had been asked of them: only an object or some money can be kept. */
function takes(needs: Cond): Step[] {
  if (needs.type === "has_item") return [{ type: "take_item", item: needs.item, amount: needs.amount }];
  return needs.type === "money" ? [{ type: "money", op: "take", amount: needs.amount }] : [];
}

/** The blocks a guided scene that starts by itself amounts to, to go on with it block by block. */
export function happensToSteps(does: Happens): Step[] {
  const say = (text: string): Step => ({ type: "say", speaker: null, text });
  if (does.kind === "tell") return does.texts.map(say);
  // Blocks know no «a step back the way they came»: the author chooses where to.
  if (does.kind === "stop")
    return [{ type: "if", cond: does.needs, then: [], otherwise: [say(does.text), { type: "move", who: "player", path: [{ kind: "walk", dir: "down", times: 1 }] }] }];
  return [
    ...does.before.map(say),
    { type: "choose_look", text: does.ask, boy: does.boy, girl: does.girl },
    ...(does.name ? [{ type: "name_hero" } as Step] : []),
    ...does.after.map(say),
  ];
}
