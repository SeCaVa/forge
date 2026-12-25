// What the game comes with, for the screens that change it: its people and what they say, its signs and scenes, and
// its trainers.

import type { Dir, Skill, Tile } from "../scene/model";
import { placeName } from "./places";
import { t } from "../i18n";

/** How somebody of the game moves, of the ways Forge offers. */
export type Way = "still" | "look_around" | "wander" | "sides" | "upright";

/** What has been changed of somebody of the game. What is not here is as the game has it. */
export interface BaseChange {
  sprite?: string;
  way?: Way;
  facing?: Dir;
  at?: Tile;
  gone?: boolean;
  /** The person of the project's own who is in their place. */
  instead?: string;
}

export interface Stance {
  sprite: string;
  x: number;
  y: number;
  /** `null`: they move in a way of the game's own. */
  way: Way | null;
  facing: Dir;
}

export type BaseKind = "person" | "item" | "obstacle" | "plant";
/** What the scenes of the game do with somebody: a key under `base.uses`. */
export type BaseUse = "moves" | "placed" | "comes" | "look" | "unseen";

/** When something is said: `kind` is a key under `base.when`. */
export interface When {
  kind: string;
  item?: string;
  n?: number;
}

/** Something in a text that is not letters. */
export interface BaseTag {
  /** The way it is typed: `{OBJETO}`. */
  tag: string;
  /** What it is: a key under `base.tags`. */
  kind: string;
}

export interface Saying {
  now: string;
  original: string;
  changed: boolean;
  tags: BaseTag[];
  /** A word of a list: one short line and no more. */
  word: boolean;
}

export interface BaseLine {
  id: string;
  when: When[];
  /** `null`: the game puts it together from pieces, and it cannot be changed here. */
  text: Saying | null;
  /** How many of this place say the same, this one too. */
  here: number;
  /** The other maps where it is also said. */
  maps: string[];
}

export interface Fight {
  trainer: string;
  when: When[];
  /** 0 the first time, and then which of the battles after it. */
  rematch: number;
}

export interface BasePerson extends Stance {
  /** What number they are in the map: how they are asked for. */
  n: number;
  kind: BaseKind;
  original: Stance;
  change: BaseChange;
  /** What they are called, if somebody of the project's own is in their place. */
  instead: string | null;
  /** `false`: from the next map they are seen where they were. */
  movable: boolean;
  uses: BaseUse[];
  says: BaseLine[];
  fights: Fight[];
  gives: string[];
}

export interface BaseSign {
  id: string;
  tiles: Tile[];
  /** A thing hidden there, instead of something to read. */
  hidden: string | null;
  gone: boolean;
  says: BaseLine[];
}

export interface BaseScene {
  id: string;
  /** The tiles it starts on. None: on arriving. */
  tiles: Tile[];
  gone: boolean;
  says: BaseLine[];
  fights: Fight[];
  /** Who of this place is in it. */
  who: number[];
}

export interface BasePlace {
  map: string;
  /** The other maps that have the very same people. */
  same: string[];
  people: BasePerson[];
  signs: BaseSign[];
  scenes: BaseScene[];
}

export interface BaseShown {
  boxes: string[][];
  /** A key under `errors` and what it is about. */
  problem: [string, string] | null;
}

export interface BaseMon {
  species: string;
  level: number;
  item?: string | null;
  /** Empty: the last ones it learns by its level. */
  moves: string[];
}

export interface BaseTrainer {
  name: string;
  pic: string;
  class: string;
  /** Without it, as the game has it. */
  skill?: Skill | null;
  items: string[];
  team: BaseMon[];
}

/** A trainer of the game in the list of all of them. */
export interface TrainerEntry {
  id: string;
  name: string;
  english?: string;
  /** What they are called in the game, if they have been given another name. */
  was?: string;
  pic: string;
  changed: boolean;
  rematch: number;
  maps: string[];
  /** No scene of the game fights with them. */
  unused: boolean;
}

export interface TrainerShape {
  id: string;
  now: BaseTrainer;
  original: BaseTrainer;
  changed: boolean;
  /** They fight with two Pokémon out: at least two are needed. */
  double: boolean;
  /** `false`: the player has given them their name. */
  named: boolean;
  name_max: number;
  team_max: number;
  items_max: number;
  moves_max: number;
}

/** What is wrong with a trainer of the game that has been changed: `code` is a key under `base.issue`. */
export interface BaseIssue {
  trainer: string;
  name: string;
  code: string;
  detail: string;
}

/** Whether the person has changed anything of somebody. */
export function isChanged(p: Pick<BasePerson, "change" | "says">): boolean {
  return Object.values(p.change).some((v) => v !== undefined && v !== false) || p.says.some((l) => l.text?.changed);
}

/** What starts what is said: talking to somebody, reading something, or a scene of the game. */
export type From = "talk" | "read" | "scene";

/** When something is said, in words. `item`: what a thing is called. */
export function whenText(when: When[], item: (id: string) => string, from: From = "talk"): string {
  // Going from the outside in: «si vuelves a combatir, al perder».
  const all = when.length === 0 ? [t(`base.when.from.${from}`)] : when.map((w) => t(`base.when.${w.kind}`, { item: w.item ? item(w.item) : "", n: w.n ?? "" }));
  return all.join(", ").replace(/^./u, (c) => c.toUpperCase());
}

/** A text in one line, cut where it stops fitting. */
export function short(text: string, most = 70): string {
  const line = text.replace(/\s+/gu, " ").trim();
  return [...line].length > most ? `${[...line].slice(0, most - 1).join("").trimEnd()}…` : line;
}

/** What is left of a change once something else is chosen: what is as in the game is not kept. */
export function merged(p: Pick<BasePerson, "change" | "original">, more: Partial<BaseChange>): BaseChange | null {
  const next: BaseChange = { ...p.change, ...more };
  const o = p.original;
  if (next.sprite === o.sprite) delete next.sprite;
  if (next.at && next.at.x === o.x && next.at.y === o.y) delete next.at;
  if (o.way !== null && (next.way ?? o.way) === o.way && (next.way !== undefined && next.way !== "still" ? true : (next.facing ?? o.facing) === o.facing)) {
    delete next.way;
    delete next.facing;
  }
  if (!next.gone) delete next.gone;
  for (const k of Object.keys(next) as (keyof BaseChange)[]) if (next[k] === undefined) delete next[k];
  return Object.keys(next).length > 0 ? next : null;
}

/** The special things a text came with that are not in what is typed now. */
export function missing(typed: string, tags: BaseTag[]): BaseTag[] {
  return tags.filter((g) => !typed.includes(g.tag));
}

/** What moves somebody by itself in the story of the game, in words, and what comes of it. */
export function usesText(uses: BaseUse[]): string[] {
  return uses.map((u) => t(`base.uses.${u}`));
}

/** Everything of a place that is not somebody: what lies on the floor or grows there. */
export function isThing(p: Pick<BasePerson, "kind">): boolean {
  return p.kind !== "person";
}

/** Whether there is something of the game left in a place to take out. */
export function anyLeft(place: BasePlace, things: boolean): boolean {
  const people = place.people.some((p) => !p.change.gone && (things || !isThing(p)));
  return people || place.signs.some((s) => !s.gone && (things || s.hidden === null)) || place.scenes.some((s) => !s.gone);
}

/** Whether something of a place has been taken out, moved or made to look otherwise. Those with one of the project's own
 *  in their place have their own way back. */
export function anyChanged(place: BasePlace): boolean {
  return place.people.some((p) => p.instead === null && isChanged({ change: p.change, says: [] })) || place.signs.some((s) => s.gone) || place.scenes.some((s) => s.gone);
}

/** The texts said in a place that are not the game's any more, each once. */
export function changedTexts(place: BasePlace): string[] {
  const all = [...place.people, ...place.signs, ...place.scenes].flatMap((w) => w.says);
  return [...new Set(all.filter((l) => l.text?.changed).map((l) => l.id))];
}

/** The parts of a trainer that can be changed, each with its own question. */
export type TrainerPart = "pic" | "name" | "team" | "items" | "skill";

/** Which parts of a trainer are not as the game has them. */
export function changedParts(now: BaseTrainer, original: BaseTrainer): TrainerPart[] {
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  const team = (t: BaseTrainer) => t.team.map((m) => [m.species, m.level, m.item ?? null, m.moves]);
  const parts: [TrainerPart, boolean][] = [
    ["pic", now.pic !== original.pic],
    ["name", now.name !== original.name || now.class !== original.class],
    ["team", !same(team(now), team(original))],
    ["items", !same(now.items, original.items)],
    ["skill", !!now.skill],
  ];
  return parts.filter(([, changed]) => changed).map(([part]) => part);
}

/** One part of a trainer as in the game, and the rest as it is. `null`: nothing of theirs is changed any more. */
export function partBack(now: BaseTrainer, original: BaseTrainer, part: TrainerPart): BaseTrainer | null {
  const next = { ...now };
  if (part === "pic") next.pic = original.pic;
  if (part === "name") Object.assign(next, { name: original.name, class: original.class });
  if (part === "team") next.team = original.team;
  if (part === "items") next.items = original.items;
  if (part === "skill") next.skill = null;
  return changedParts(next, original).length > 0 ? next : null;
}

/** What one is of the battles somebody can be fought in, in words. */
export function trainerHint(e: Pick<TrainerEntry, "was" | "rematch" | "maps" | "unused">): string {
  const where = e.maps.length > 0 ? e.maps.slice(0, 2).map(placeName).join("; ") + (e.maps.length > 2 ? "…" : "") : e.unused ? t("base.trainers.unused") : "";
  return [e.was ? t("base.trainers.was", { name: e.was }) : "", e.rematch > 0 ? t("base.trainers.rematch", { n: e.rematch }) : "", where].filter(Boolean).join(" · ");
}
