// Typed calls to the Rust side. In a plain browser (`npm run dev` without
// Tauri) a small mock answers instead, so the interface can be worked on alone.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { mock } from "./mock";
import { onMockProgress } from "./mockProgress";
import type { BaseChange, BaseIssue, BasePlace, BaseShown, BaseTrainer, TrainerEntry, TrainerShape } from "./base";
import type { Auto, Issue, MapScenes, Npc, Preview, Thing } from "../scene/model";
import type { Colour } from "./pixels";
import type { Progress, Task } from "./progress";
import { sent, told } from "./tongue";
import { setGameLanguage } from "../i18n";

export type Game = "emerald" | "firered";

export interface ForgeError {
  code: string;
  detail: string;
}

export interface Check {
  id: string;
  ok: boolean;
  detail: string;
}

export interface EnvReport {
  host: { kind: "native" } | { kind: "wsl"; distro: string };
  ready: boolean;
  checks: Check[];
}

/** The game a project starts from: already in Castilian Spanish, or the original in English. */
export type Base = "castellano" | "ingles";

export interface Project {
  root: string;
  manifest: { format: number; name: string; game: Game; engine: { repo: string; tag: string } };
  base: Base;
  /** Files written on opening to finish a change that had been cut short the last time. */
  finished?: number;
  /** What keeps a change that was cut short from being finished, if anything does. */
  unfinished?: ForgeError | null;
}

/** How the saving of a project stands. */
export interface Saving {
  /**
   * Files written to finish a change that had been cut short, since the project was last opened in front of
   * the person. Whether the change is finished, `stuck` says.
   */
  finished: number;
  /** What keeps a change that was cut short from being finished, if anything does: its code is one of `STUCK`. */
  stuck: ForgeError | null;
}

/** What the person can say about a change that Forge will not finish by itself: it stays, or the project stays as it is. */
export type Resolve = "finish" | "leave";

/**
 * Sent to the window when the project has to be opened again in front of the person: Forge has finished an
 * earlier change behind what is on screen, or the person has just said what to do with one.
 */
export const LOOK_AGAIN = "forge:mirar-otra-vez";

/**
 * Sent to the window when something that was asked has been refused because an earlier change is unfinished:
 * the screen of the project asks how the saving stands and says it, whichever part of it had asked.
 */
export const SAVING_ASK = "forge:guardado";

/**
 * What keeps a change that was cut short from being finished (the code of `Saving.stuck`), which is also what
 * is answered to whatever is asked of the project meanwhile.
 */
const STUCK = new Set(["save_pending", "save_changed", "save_link", "save_newer"]);

/**
 * Whether a failure says only that an earlier change is unfinished. The screen of the project says that by
 * itself, with what can be done about it.
 */
export function saysStuck(e: unknown): boolean {
  return isForgeError(e) && STUCK.has(e.code);
}

export interface Recent {
  name: string;
  root: string;
}

export interface Settings {
  emulator_path: string | null;
  base_rom_emerald: string | null;
  base_rom_firered: string | null;
  wsl_distro: string | null;
  projects_dir: string | null;
  recent: Recent[];
  /** «No, gracias» to looking for a newer Forge each time it opens. */
  no_look_for_versions: boolean;
  /** That of Forge, `es` or `en`. Without it, the one of the system. */
  language?: string | null;
}

/** The Forge that is running. */
export interface Version {
  actual: string;
  /** Whether this copy can put a newer one in its place: only the published ones can. */
  se_actualiza: boolean;
}

export interface NewVersion {
  version: string;
  novedades: string;
}

export interface MapEntry {
  group: string;
  name: string;
  id: string;
  layout: string;
  region: string | null;
  /** What the game calls the place, the same for a town and for the houses in it. Empty when it gives it none. */
  place: string;
  /** Made with Forge, not one of the game's own. */
  own: boolean;
  /** What its author called it, when that is not the name of its folder. */
  title?: string | null;
}

export interface MapEvent {
  kind: "npc" | "warp" | "trigger" | "sign";
  x: number;
  y: number;
  label: string;
}

/** A stretch of the story: where it happens and what happens in it. */
export interface Chapter {
  /** Empty in a chapter that is being added. */
  id: string;
  name: string;
  note: string;
  /** Folder names of its maps. */
  places: string[];
}

export interface Story {
  format: number;
  chapters: Chapter[];
}

export interface StoryView {
  story: Story;
  /** The people Forge has put on each map. */
  people: Record<string, Npc[]>;
  /** What happens by itself on each map, where something does. */
  autos: Record<string, Auto[]>;
  /** How many trainers of the author's fit in the game. */
  trainer_room: number;
  /** The signs, objects and PCs of each map, where there are any. */
  things: Record<string, Thing[]>;
  /** How much more the game can remember. */
  room: Room;
}

/**
 * The marks that are left for what happens once (a gift, an object that is taken), and how many of them can
 * remember a hidden object.
 */
export interface Room {
  marks: number;
  hidden: number;
}

/** What to do with the drawing of the tile a thing is on: what there is, nothing painted for it, or a tile of `Looks`. */
export type Drawing = { kind: "keep" } | { kind: "bare" } | { kind: "paint"; block: number };

/** What the graphics of a map have to draw a sign or a PC with. */
export interface Looks {
  signs: { block: number; imagen: string }[];
  pcs: { block: number; imagen: string }[];
}

/** One of the eight badges of the game. */
export interface Badge {
  number: number;
  /** How the trainer card shows it. */
  imagen: string;
  /** The moves that can be used on the map from then on: `CUT`, `SURF`… */
  moves: string[];
}

/** A picture a trainer can have in battle. */
export interface TrainerPic {
  id: string;
  name: string;
  /** Its words in English, to look for it by. */
  english?: string | null;
  /** What the game calls most of its trainers with this picture. */
  class: string | null;
  /** From the other game of the engine. */
  other_game: boolean;
}

export interface TrainerMaterial {
  kit: { available: boolean; pics: TrainerPic[]; classes: Choice[]; room: number };
  /** Picture id → image. */
  pictures: Record<string, string>;
}

export interface MapView {
  name: string;
  id: string;
  width: number;
  height: number;
  imagen: string;
  events: MapEvent[];
  /** Per metatile: `collision << 4 | elevation` (collision 0 = walkable). */
  walk: number[];
  /** Per metatile: 1 where the game can warp the player (door, stairs, exit mat). Empty if unknown. */
  door: number[];
  /** Per metatile: 1 where it is water one surfs or dives in. Empty in a map with none. */
  water: number[];
  /** Per metatile, as the map stores it: tile in bits 0-9, collision in 10-11, elevation in 12-15. */
  blocks: number[];
}

/** The tiles a map can be painted with. Every list has one value per tile, in the order of the picture. */
/** A whole thing to paint in one go (a house, the gym, a tree), as the game's maps have it. */
export interface Piece {
  /** Size in tiles. */
  width: number;
  height: number;
  /** Row by row: the whole block to paint, or -1 where the piece has nothing. */
  blocks: number[];
  /** It has a door, stairs or another way out. */
  door: boolean;
  /** It is drawn with the tiles of this kind of place, not with the ones every map has. */
  local: boolean;
  /** How many times the game's maps have it. */
  times: number;
  /** The name the person gave it, when it is made from an image of theirs. */
  mine: string | null;
  /** How it is told from the others of theirs, to change it or take it away. */
  id: string | null;
}

/** A piece of the person's as it is now. */
export interface OwnPiece {
  name: string;
  width: number;
  height: number;
  /** The image it was made from, as it was given. None if its file is not there any more. */
  imagen: string | null;
  /** The answers it was made with (see `OwnNew`). `hace` has nothing in it when nothing happens on any of its squares. */
  no_background: boolean;
  walk: number[];
  door: number | null;
  hace: string[];
  posturas: number;
  fotogramas: number;
  entera: boolean;
  comun: boolean;
  terreno: OwnParts | null;
  /** The maps where it is painted, and how many copies of it each one has. */
  maps: { map: string; times: number }[];
  /** Ways to another map that are on its door. */
  doors: number;
}

/** Which square of an image (across and down) goes on each part of a ground with edges: `c` its middle, `n` its top… */
export type OwnParts = Record<string, [number, number]>;

/** An image of the person's and their answers about it. */
export interface OwnNew {
  /** A data URL. */
  imagen: string;
  nombre: string;
  sinFondo: boolean;
  /** Per square: 0 it stops the player, 1 the player steps on it, 2 passes behind it. Empty: as what happens there says. */
  paso: number[];
  puerta: number | null;
  /** Per square: what happens there (see `OwnHappens`), or nothing. */
  hace: (string | null)[];
  /** How many poses the image has side by side, and how many frames (60 a second) each one is seen. */
  posturas: number;
  fotogramas: number;
  /** The squares are the ones of the image, also the empty ones around the drawing. */
  entera: boolean;
  /** If it is a ground whose edges are chosen while painting. */
  terreno: OwnParts | null;
  /** In the part several groups share. `null`: where it fits best. */
  comun: boolean | null;
}

/** Something that can happen on a square. */
export interface OwnHappens {
  id: string;
  /** The heading it goes under. */
  grupo: string;
  /** Whether one steps there (1) or it stops the player (0), and whether that is always so. */
  paso: number;
  fijo: boolean;
}

/** One of the person's groups of images. */
export interface OwnGroup {
  id: string;
  /** Without one, it is the first there was for its kind of map. */
  titulo: string | null;
  /** It has nothing of the game's. */
  todo: boolean;
  piezas: number;
  /** Pieces it shares with the groups in `con`. */
  comunes: number;
  con: string[];
  /** In hundredths. */
  lleno: number;
  mapas: string[];
  /** The map asked about is drawn with it. */
  puesto: boolean;
  /** The map would keep what it has of the game's basic tiles. */
  conserva: boolean;
}

/** What the painter needs to know of the person's pieces besides their squares. */
export interface OwnTold {
  /** Squares one can see through: they go on whatever ground there is. */
  cosas: { id: number; bloque: number; suelo: number; detras: boolean }[];
  /** Those without their ground, eight in a row. */
  encima: string | null;
  /** The blocks that stay under a thing. */
  suelos: number[];
  /** The squares of them that are plain ground. */
  llanos: number[];
  /** Squares that are a thing on another ground: the square, the ground (a block) and the thing (a square). */
  mezclas: [number, number, number][];
  /** Squares with nothing on them. */
  libres: number[];
  terrenos: { id: string; nombre: string; partes: Record<string, number> }[];
  /** Squares that move at the same pace: a row of the picture for each, with its poses side by side. */
  mueven: { fotogramas: number; posturas: number; ids: number[]; imagen: string }[];
}

/** What goes on a square: a piece of one square, one of the squares of a piece (across and down), or a block of the game's. */
export type OwnWhat = string | [string, number, number] | number;

/** What goes on a whole map, in the order it is laid. A row of squares has one for each of the map's. With neither
 *  `relleno` nor `suelo`, the rest goes on the map as it is. */
export interface OwnPlan {
  /** The ground there is where nothing else is said. */
  relleno?: string;
  suelo?: (OwnWhat | null)[][];
  /** Grounds with edges, on rectangles `[x, y, width, height]` or squares. `junta`: other grounds they have no edge with. */
  terrenos?: { terreno: string; rects?: [number, number, number, number][]; casillas?: [number, number][]; junta?: string[] }[];
  encima?: (OwnWhat | null)[][];
  piezas?: [string, number, number][];
  /** Whether the player can be on a square (1) or not (0), where it is not as its piece says. */
  paso?: (number | null)[][];
  borde?: { pieza?: OwnWhat; casillas?: OwnWhat[][]; suelo?: string };
}

export interface OwnWholeMap extends OwnPlan {
  nombre: string;
  titulo?: string;
  ancho: number;
  alto: number;
  grupo: string;
  /** The map a new one takes its weather, music and kind of place from. */
  como: string;
}

export interface OwnPainted {
  nuevo: boolean;
  casillas: number;
  /** In hundredths: the group's own half and, if it has one, the shared one. */
  lleno: number[];
}

/** What is seen around a map. */
export interface MapBorder {
  /** Repeated enough to know what it is like. */
  imagen: string;
  ancho: number;
  alto: number;
  bloques: number[];
  /** The most squares a side can have. */
  lado: number;
  /** The person chose it, and it can go back. */
  mio: boolean;
}

/** What to put around a map: a whole piece, or blocks row by row. */
export type NewBorder = { pieza: string } | { casillas: number[][] };

/** What a map has to do with the person's own graphics. */
export interface OwnTiles {
  /** The map is drawn with the person's. */
  using: boolean;
  /** The group it is drawn with or would be, its name if it has one, and whether it has nothing of the game's. */
  grupo: string;
  titulo: string | null;
  todo: boolean;
  /** The set of tiles of the place the map is drawn with now, as the engine calls it. */
  place: string;
  /** If it changed to the person's: squares that would be left as floor, and how many of them are doors. */
  lost: number;
  doors: number;
  /** Other maps that have this same drawing, and change with it. */
  others: number;
  /** If it can go back to the graphics of its place: the squares painted since it left them. */
  back: number | null;
  /** Images the person has already given for this kind of map. */
  pieces: number;
}

/** What an image of the person's would be as a piece. */
export interface OwnPreview {
  /** As the game will show it, on the map's floor. */
  imagen: string;
  /** All its poses side by side, if it moves. */
  tira: string | null;
  /** Size in squares. */
  width: number;
  height: number;
  /** Per square, row by row: 1 where the image has something. */
  cells: number[];
  /** The image has no see-through part and its corners are one colour: it may be a background. */
  background: boolean;
  /** Colours that are shown as a close one: the game cannot hold them all. */
  approx: number;
  /** A good part of it is shown in colours that are not like its own: there is no room for them. */
  off: boolean;
  /** Whether there is room for it. */
  fits: boolean;
  /** If there is not: it would not fit among an empty set of the person's graphics either. */
  alone: boolean;
  /** How full the person's graphics would be with it, in hundredths. */
  full: number;
}

export interface Palette {
  /** One 16×16 picture per tile, `columns` per row. */
  imagen: string;
  columns: number;
  /** Tile number: the low 10 bits of a block. */
  ids: number[];
  /** 1 if the game can warp the player from the tile. */
  door: number[];
  /** Whole block to paint, the way the project's maps most often have the tile. */
  usual: number[];
  /** Whole block to paint when the tile must let the player through. */
  open: number[];
  /** Whole block to paint when the tile must stop the player. */
  solid: number[];
  /** How many times the project's maps use the tile. */
  used: number[];
  /** A piece copied from a map only fits maps drawn with the same two tilesets. */
  tilesets: [string, string];
  /** Whole things to paint in one go, buildings first. */
  pieces: Piece[];
  /** About the person's pieces, if the map is drawn with them. */
  propias: OwnTold | null;
}

export interface Warp {
  x: number;
  y: number;
  elevation: number;
  dest_map: string;
  dest_warp_id: number;
}

export interface DoorEnd {
  map: string;
  x: number;
  y: number;
  elevation: number;
}

export interface DoorRef {
  map: string;
  index: number;
  x: number;
  y: number;
}

export type Side = "up" | "down" | "left" | "right";

export interface Connection {
  direction: Side;
  map: string;
  offset: number;
}

/** A door or a connection that leads nowhere, or a map that cannot be read. */
export interface MapIssue {
  map: string;
  code: string;
  /** The tile of the door it is about. */
  x: number | null;
  y: number | null;
  /** The side of the map the connection is on. */
  side: string | null;
  /** The map it leads to. */
  to: string;
  /** The game cannot be made with it. The others are only worth a look. */
  stops: boolean;
}

/** Rows and columns to add (positive) or cut (negative) on each side of a map. */
export interface Resize {
  up: number;
  down: number;
  left: number;
  right: number;
}

/** Something that stands on the part of a map that is cut off. */
export interface Cut {
  kind: "person" | "scene" | "game_person" | "door" | "sign" | "trigger" | "own_sign" | "own_item" | "own_pc" | "own_look";
  x: number;
  y: number;
  /** What the author calls the person, or the scene that starts by itself; what a sign of theirs says, which object it is; empty for the rest. */
  name: string;
}

export interface ResizePlan {
  width: number;
  height: number;
  /** Why it cannot be done, if so. */
  blocked: "too_small" | "too_big" | "dive" | "people" | "start" | null;
  /** People on the part that is cut: they have to be moved first. */
  people: Cut[];
  /** Doors, signs and triggers on the part that is cut: they are removed. */
  removed: Cut[];
  /** A map of the game whose things change place: its own scripts may still use the old spots. */
  moves_original: boolean;
}

/** What taking away a map of the person's does. */
export interface RemovePlan {
  /** Why it cannot go yet, if so: a new game starts there, or scenes of other maps take the player there. */
  blocked: "start" | "leads" | "fights" | null;
  /** Those scenes: the map, and what the person calls whoever has it. Empty for a thing. */
  leads: { map: string; name: string }[];
  /** The other maps that lose a door, and the ones it was joined to. */
  doors: string[];
  neighbours: string[];
  /** The chapter of the story it was in. */
  chapter: string | null;
}

/** A tile of a map, by the name of the map's folder. */
export interface StartSpot {
  map: string;
  x: number;
  y: number;
}

export interface FirstMon {
  species: string;
  level: number;
}

/** What the person chose for a new game. `null` (or a missing text) means «as the original game». */
/** Who the player is when the game starts without the professor. */
export interface Hero {
  girl: boolean;
  /** `null`: the player types it on the game's screen for names. */
  name: string | null;
  /** The rival's name, in the game whose professor asks for it. Missing: the player types it too. */
  rival?: string | null;
}

export interface NewGame {
  format: number;
  start: StartSpot | null;
  money: number | null;
  running_shoes: boolean;
  first_mon: FirstMon | null;
  /** Texts of the professor's speech the person rewrote, by id. */
  speech: Record<string, string>;
  /** Set when the game starts without the professor's speech. */
  hero: Hero | null;
}

/** A text of the professor's speech as the original game has it. */
export interface SpeechText {
  id: string;
  game: string;
  /** Widest it can be, in pixels, when it is a word of a menu. */
  max_width: number | null;
}

export interface NewGameView {
  settings: NewGame;
  /** Empty when this engine's speech cannot be rewritten. */
  speech: SpeechText[];
  /** This game's professor asks for the rival's name too: without him, somebody has to give them one. */
  rival: boolean;
  original_money: number;
  max_money: number;
  /** Letters of the player's name, at most. */
  name_length: number;
}

/** What the person chose for the title screen and the intro. Everything `false` is the original game. */
export interface Cover {
  format: number;
  /** The game's opening scenes do not play. */
  skip_intro: boolean;
  /** The person's own movie plays instead of them: the one with the id `intro`. */
  own_intro?: boolean;
  /** The title screen shows the person's logo. */
  own_logo: boolean;
  /** The name of the version under the logo is not shown. */
  hide_version: boolean;
  back: CoverBack;
  /** With `back: "tint"`, how far the colours of the game's drawing turn round the wheel, in degrees. */
  tint: number;
  /** What it says to start. `null`: the game's words. Empty: nothing. */
  start: string | null;
  /** Its song. `null`: the game's. */
  music: string | null;
}

/** What is behind the logo: the game's own drawing, the same in other colours or a picture of the person's. */
export type CoverBack = "game" | "tint" | "mine";

export interface CoverView {
  settings: Cover;
  /** `false`: this project does not have its game's title screen, so it cannot be changed. */
  available: boolean;
  /** The person gave a logo before; it is kept even while the game's own is shown. */
  has_logo: boolean;
  /** Largest logo that fits, in pixels. A bigger image is made smaller. */
  logo_width: number;
  logo_height: number;
  /** The same as `has_logo`, for the picture behind it. */
  has_picture: boolean;
  /** The same, for their own opening. */
  has_intro?: boolean;
}

/** How the person's image ended up as the logo. */
export interface LogoFit {
  width: number;
  height: number;
  /** Size of the drawing in the image, without its empty margins. */
  from_width: number;
  from_height: number;
  /** It had more colours than the game shows at once: the closest ones were merged. */
  fewer_colours: boolean;
  /** No see-through part: it shows as a box. */
  solid: boolean;
  /** It reaches the name of the version, which the game shows over it. */
  under_version: boolean;
}

export interface CoverPreview {
  /** The title screen, as a picture. */
  imagen: string;
  /** Set when the logo is the person's. */
  fit: LogoFit | null;
  /** Set when the picture behind it is the person's. */
  filled: PictureFit | null;
}

/** How the person's picture ended up filling the screen. */
export interface PictureFit {
  from_width: number;
  from_height: number;
  /** It does not have the shape of the screen: only its middle is seen. */
  cut: boolean;
  /** It is smaller than the screen, and its points are made bigger. */
  bigger: boolean;
  fewer_colours: boolean;
}

/** The title screen with the game's drawing in other colours. */
export interface CoverTint {
  tint: number;
  imagen: string;
}

/** How a scene of a movie comes or goes: at once, through black or white, from a side or like the slats of a blind. */
export type Crossing = "cut" | "black" | "white" | "slide" | "blinds";
/** How the picture of a scene moves. */
export type Motion = "still" | "left" | "right" | "up" | "down" | "shake";
/** What the one in front of a scene does. */
export type FrontHow = "stay" | "appear" | "cross" | "arrive" | "leave";

export interface MovieFront {
  who: Subject;
  how: FrontHow;
  /** The side they come from, or go away by. */
  from: "left" | "right";
  /** The point of the screen where their feet are. */
  x: number;
  y: number;
}

export interface MovieScene {
  /** Names of the person's pictures. More than one take turns. */
  pictures: string[];
  /** Seconds each of them is seen. */
  every: number;
  /** What there is without a picture: `#rrggbb`. */
  colour: string | null;
  text: string;
  place: "top" | "middle" | "bottom";
  box: boolean;
  /** Dark letters, for a light picture. */
  dark: boolean;
  /** What it lasts, coming and going too. If it waits, what it moves. */
  seconds: number;
  /** It stays until a button is pressed. */
  wait: boolean;
  enter: Crossing;
  leave: Crossing;
  motion: Motion;
  /** Points it moves in all, or how much it shakes. */
  points: number;
  front?: MovieFront | null;
}

/** A movie of the person's: the opening of the game (`intro`) or one that a scene plays. */
export interface Movie {
  /** Empty for a new one. */
  id: string;
  name: string;
  music: string | null;
  scenes: MovieScene[];
  /** Any button ends it. The opening always does. */
  skip: boolean;
  /** What comes after it, if it is not the opening. */
  after: "title" | "play" | "credits";
}

export interface MoviesView {
  movies: Movie[];
  most_scenes: number;
  most_pictures: number;
  most_points: number;
  most_shake: number;
}

/** A pose for some frames of the console. */
export interface Beat {
  pose: number;
  flip: boolean;
  frames: number;
}

export interface ShownFigure {
  poses: string[];
  width: number;
  height: number;
  walk: Beat[];
  still: Beat[];
  /** Left edge, before and after moving, and top edge. */
  x: [number, number];
  top: number;
  /** Between which frames they move, or appear. */
  when: [number, number];
  appears: boolean;
}

/** How a picture of the person's ended up on the screen. */
export interface Took {
  from_width: number;
  from_height: number;
  cut: boolean;
  bigger: boolean;
  /** It has the points of the screen: when it moves, its edge is drawn again and again. */
  edges: boolean;
}

/** A scene as the game shows it. The times are frames of the console, 60 a second. */
export interface ShownScene {
  enter: number;
  stay: number;
  leave: number;
  wait: boolean;
  enters: Crossing;
  leaves: Crossing;
  pictures: string[];
  /** Size of the pictures, with what goes past the screen, and how much of it is on the left and above. */
  width: number;
  height: number;
  left: number;
  above: number;
  every: number;
  way: [[number, number], [number, number]];
  shake: number;
  words: string | null;
  arrow: [number, number] | null;
  figure: ShownFigure | null;
  bytes: number;
  took: Took[];
  fewer_colours: boolean;
  /** The pictures that take turns share nothing: each takes its own room. */
  apart: boolean;
  /** The letters are too much like what is behind them. */
  hard_to_read: boolean;
  /** Where the feet of whoever is in front go for the box of the words not to hide them, and whether it does now. */
  floor: number;
  covered: boolean;
}

export interface ShownMovie {
  scenes: ShownScene[];
  bytes: number;
  frames: number;
  skip: boolean;
  /** Ended with a button, it goes to white and not to black. */
  white: boolean;
}

/** When an entry of the START menu shows up: when the story hands it over, from the first step, or never. */
export type When = "story" | "start" | "never";
export type TextSpeed = "slow" | "mid" | "fast" | "instant";

/** What the person chose for the menus. Everything left out (`null`, `false`, `story`) is the original game. */
export interface Menus {
  format: number;
  /** Words of the menus the person rewrote, by id. */
  words: Record<string, string>;
  /** Colour behind the first menu, as `#rrggbb`. */
  backdrop: string | null;
  pokedex: When;
  pokenav: When;
  /** Frame of the windows a new game starts with, from 1. */
  frame: number | null;
  text_speed: TextSpeed | null;
  stereo: boolean;
  /** The game does not offer to switch Pokémon when the rival sends another. */
  battle_set: boolean;
  no_battle_scene: boolean;
  /** The colour each of the game's screens turns to, as `#rrggbb`. */
  tints: Partial<Record<MenuRoom, string>>;
}

/** A screen of the game whose colours can be changed. */
export type MenuRoom = "options" | "party" | "summary" | "bag" | "shop" | "pokedex" | "storage" | "naming";
/** What a preview shows. */
export type MenuScreen = "first" | "pause" | "options" | "battle" | "safari";

/** A word of a menu as the original game has it. */
export interface MenuWord {
  id: string;
  /** `main` (the first menu), `saved` (its box of the saved game), `pause` (the START menu), `lines` and `answers`
   * (the options screen), `battle` or `safari`. */
  group: "main" | "saved" | "pause" | "lines" | "answers" | "battle" | "safari";
  game: string;
  /** What it says with the words of «Tu mundo», if they change it. */
  said: string | null;
  /** One that reads better, if the game's own does not read well. */
  better: string | null;
  /** Widest it can be, in pixels. */
  max_width: number;
  max_letters: number | null;
}

/** Something of the words of the menus the game would show wrong. */
export interface MenuIssue {
  code: string;
  /** More than one if they share a line. */
  words: string[];
  now: number;
  most: number;
  sign: string | null;
}

export interface MenusView {
  settings: Menus;
  /** `false`: this game's menus are not the ones Forge knows, and they are left alone. */
  available: boolean;
  words: MenuWord[];
  /** The game's own colour behind the first menu, as `#rrggbb`. */
  backdrop: string | null;
  /** How many window frames the game has. */
  frames: number;
  speeds: TextSpeed[];
  /** `false`: this game's story never hands a PokéNav over. */
  pokenav: boolean;
  /** The screens whose colours can be changed, with the game's own colour that stands for each. */
  rooms: { id: MenuRoom; colour: string }[];
}

export interface NewMap {
  name: string;
  /** The name as its author wrote it, with its spaces and accents. */
  title?: string;
  width: number;
  height: number;
  template: string;
  group?: string;
  /** Start with the template's drawing and size instead of bare floor. */
  copy?: boolean;
  /** Draw it with the person's own images. */
  own?: boolean;
  /** With which of their groups. Without one, the first for its kind of map. */
  own_group?: string | null;
}

export interface Choice {
  id: string;
  name: string;
  /** Engine name when `name` is a translation. */
  english?: string;
  /** What the game calls it, if what is shown is another thing. Only `src/lib/tongue.ts` puts it. */
  game?: string;
}

export interface GameData {
  items: Choice[];
  species: Choice[];
  trainers: Choice[];
  music: Choice[];
  sounds: Choice[];
  sprites: Choice[];
}

/** How one of the person's Pokémon is drawn. The turns are degrees round the wheel of tints. */
export type MonLook = { kind: "same" } | { kind: "dyed"; turn: number; shiny: number } | { kind: "own"; shiny: number; back: boolean };

export interface LearnedMove {
  level: number;
  move: string;
}

export interface DexEntry {
  category: string;
  /** In tenths of a metre. */
  height: number;
  /** In tenths of a kilo. */
  weight: number;
  text: string;
}

export type EvolveHow = { kind: "level"; level: number } | { kind: "item"; item: string } | { kind: "friendship" } | { kind: "trade" };

export interface Evolution {
  species: string;
  how: EvolveHow;
}

/** HP, Attack, Defence, Special Attack, Special Defence and Speed. */
export type Stats = [number, number, number, number, number, number];
/** The usual one, a second one and the hidden one; `ABILITY_NONE` where there is none. */
export type Abilities = [string, string, string];

/** A Pokémon of the person's own. What does not come is as in the one it is like. */
export interface Monster {
  /** Empty in one not saved yet. */
  id: string;
  slot: number;
  name: string;
  /** The Pokémon of the game it is like. */
  base: string;
  look: MonLook;
  types?: string[];
  stats?: Stats;
  abilities?: Abilities;
  moves?: LearnedMove[];
  dex?: DexEntry;
  evolves?: Evolution[];
  from?: Evolution;
  /** What of it has been drawn in Forge, in place of what its look says. */
  hand?: { battle?: boolean; icon?: number; footprint?: boolean };
  /** How it moves when it comes out, where it is not as the one it is like. */
  motion?: MonMotion;
}

/** One of the two poses of a Pokémon, for a while: `ticks` are sixtieths of a second. */
export interface MonBeat {
  pose: number;
  ticks: number;
}

/** How a Pokémon moves when it comes out: its poses one after another, the movement of its drawing, what it waits
 * before it, and the one it makes from behind. */
export interface MonMoves {
  /** Empty if it only has a pose. */
  beats: MonBeat[];
  front: string;
  wait: number;
  back: string;
}

/** What the person has chosen of that. The rest is as it was. */
export type MonMotion = Partial<MonMoves>;

export interface Moving {
  now: MonMoves;
  /** As in the game, or as in the one it is like. */
  first: MonMoves;
  /** Whether it has a second pose, and whether it can be given one. */
  two: boolean;
  can: boolean;
  /** The movements this engine knows. */
  fronts: string[];
  backs: string[];
}

/** How a Pokémon looks, as images. */
export interface MonSeen {
  front: string;
  back: string;
  shiny: string;
  icon: string;
}

export interface MonTint {
  turn: number;
  front: string;
  back: string;
  icon: string;
}

/** A drawing with every tint there is to choose from. */
export interface MonShown {
  seen: MonSeen;
  tints: MonTint[];
  /** What was changed in a drawing of the person's to make it fit in the game. */
  notes: MonNotes;
}

export interface MonNotes {
  smaller: boolean;
  /** It had more colours than the game shows at once: the closest ones were merged. */
  fewer_colours: boolean;
  /** Nothing in it is see-through: it will be seen as a box. */
  solid: boolean;
  /** It had more different squares than fit: the closest ones were made the same. */
  fewer_squares?: boolean;
}

/** What a Pokémon of the game is like. */
export interface MonModel {
  types: string[];
  stats: Stats;
  abilities: Abilities;
  moves: LearnedMove[];
  dex: DexEntry;
  evolves: string[];
}

export interface MoveInfo {
  id: string;
  name: string;
  english?: string;
  type: string;
  power: number;
  category: "physical" | "special" | "status";
}

export interface AbilityInfo {
  id: string;
  name: string;
  english?: string;
  /** What it does, in a game in Spanish. */
  text?: string;
}

/** What the project offers to make a Pokémon with. */
/** A Pokémon of the team a test starts with. Without moves it knows the ones of its level. */
export interface Mate {
  species: string;
  level: number;
  moves?: string[];
}

export type TestTeam = { kind: "usual" } | { kind: "none" } | { kind: "own"; mons: Mate[] };

/** A moment of the game to try it from. What is left out is as the game has it. */
export interface Moment {
  team: TestTeam;
  /** Without it, the ones the chapters give. */
  badges?: number;
  /** Without it, what a new game starts with and what the chapters give. */
  money?: number;
  /** Besides what the chapters give. */
  items?: { item: string; amount: number }[];
  /** The last chapter already played. */
  until?: string;
  /** Marks and counters put by hand, over what the chapters leave. */
  flags?: Record<string, boolean>;
  vars?: Record<string, number>;
}

export interface NamedMoment {
  /** Empty in a new one. */
  id: string;
  name: string;
  moment: Moment;
}

/** How the game is after playing some chapters. */
export interface PlayedStory {
  flags: Record<string, boolean>;
  vars: Record<string, number>;
  items: Record<string, number>;
  mons: { species: string; level: number }[];
  badges: number[];
  money: number;
  beaten: string[];
  /** Forge's own marks: they are counted, never named. */
  marks: Record<string, boolean>;
}

export interface MomentsView {
  last: Moment | null;
  saved: NamedMoment[];
  /** The story, with how the game is after each chapter and the ones before it. */
  chapters: { id: string; name: string; played: PlayedStory }[];
  flags: string[];
  vars: string[];
  money: number;
  first: Mate | null;
  /** When the player last saved inside the game, if the emulator keeps it next to the game. */
  game_saved: number | null;
}

export interface MonKit {
  available: boolean;
  /** The Pokémon a new one can be like. */
  bases: string[];
  types: Choice[];
  moves: MoveInfo[];
  abilities: AbilityInfo[];
  /** The things that make a Pokémon turn into another. */
  stones: string[];
}

export interface MonIssue {
  id: string;
  name: string;
  code: string;
  detail: string;
}

/** Where one of the person's Pokémon is in the game. */
export interface MonUses {
  scenes: number;
  /** A new game starts with it. */
  start: boolean;
  /** Places where it comes out in the wild. */
  wild: number;
  /** Trainers of the game who have been given it. */
  teams: number;
  /** The ones in the game that turn into it, by their constants. */
  grows: string[];
  /** Movies where it is in front: their names, and nothing for the opening. */
  films: string[];
}

/** The person's own Pokémon and what there is to say of each. */
export interface MonsView {
  available: boolean;
  pokemon: Monster[];
  faces: Record<string, MonSeen>;
  issues: MonIssue[];
  /** Where each one is in the rest of the project. */
  uses: Record<string, MonUses>;
  room: number;
  /** With one more than these, the games saved before cannot be gone on with. */
  save_room: number;
}

/** What is said of a move of the game, or of a new one: what does not come is as in the game's. */
export interface MoveSaid {
  name?: string;
  type?: string;
  power?: number;
  /** Out of a hundred. 0: it never misses. */
  accuracy?: number;
  pp?: number;
  category?: MoveInfo["category"];
  text?: string;
}

/** A move of the person's own. */
export interface OwnMove extends MoveSaid {
  /** Empty in one not saved yet. The engine calls it `MOVE_FORGE_<id>`. */
  id: string;
  slot: number;
  /** The one of the game it does the same as. */
  base: string;
}

/** A move of the game, as the game has it. */
export interface GameMove extends Required<MoveSaid> {
  id: string;
  english?: string;
  /** Like that of `Choice`. */
  game?: string;
  /** Its power can be another: some work theirs out in their own way. */
  powered: boolean;
}

export interface MovesView {
  available: boolean;
  moves: GameMove[];
  types: Choice[];
  changed: Record<string, MoveSaid>;
  own: OwnMove[];
  /** How many of the person's own fit. */
  room: number;
  name_length: number;
  lines: number;
}

/** What is said of an item of the game, or of a new one: what does not come is as in the game's. */
export interface ItemSaid {
  name?: string;
  plural?: string;
  text?: string;
  price?: number;
  /** How much it heals, or how many steps it lasts. */
  amount?: number;
}

/** An item of the person's own. */
export interface OwnItem extends ItemSaid {
  /** Empty in one not saved yet. The engine calls it `ITEM_FORGE_<id>`. */
  id: string;
  slot: number;
  /** The one of the game it does the same as. Without it, it does nothing and is kept with the important ones. */
  base?: string;
  /** The one it looks like until it is drawn. */
  look?: string;
}

export type ItemKind = "medicine" | "ball" | "battle" | "held" | "train" | "stone" | "field" | "treasure" | "berry" | "machine" | "key" | "other";

/** An item of the game, as the game has it. */
export interface GameItem {
  id: string;
  name: string;
  english?: string;
  /** Like that of `Choice`. */
  game?: string;
  plural: string;
  text: string;
  price: number;
  kind: ItemKind;
  amount?: { unit: "heal" | "steps"; n: number };
  /** A new one can do the same. */
  copies: boolean;
  /** Its name can be another. */
  named: boolean;
  /** It can be bought and sold. */
  priced: boolean;
  /** Some Pokémon turns into another with it, and not with a new one like it unless the person says so. */
  evolves: boolean;
}

export interface ItemsView {
  available: boolean;
  items: GameItem[];
  changed: Record<string, ItemSaid>;
  own: OwnItem[];
  room: number;
  name_length: number;
  plural_length: number;
  lines: number;
  max_amount: number;
  max_price: number;
}

/** What a Pokémon of the game turns into. Without `how`, in the way the game says, which is none of the usual ones. */
export interface GameTurn {
  species: string;
  how?: EvolveHow;
}

/** What has been changed of a Pokémon of the game. What does not come is as in the game. */
export interface MonChange {
  name?: string;
  types?: string[];
  stats?: Stats;
  abilities?: Abilities;
  moves?: LearnedMove[];
  dex?: DexEntry;
  evolves?: GameTurn[];
  /** From 1, the hardest one to catch, to 255. */
  catch?: number;
  exp?: number;
  motion?: MonMotion;
  /** The other shapes of it, that change of name with it. The core finds them. */
  forms?: string[];
}

/** A Pokémon of the game, as the game has it. */
export interface GameMon extends MonModel {
  name: string;
  turns: GameTurn[];
  catch: number;
  exp: number;
}

export interface GameMonsView {
  available: boolean;
  changed: Record<string, MonChange>;
  issues: MonIssue[];
}

/** Who is in the Pokédex of the region: the game's with the person's at the end, the ones of the list and then the rest of the game's, or nobody else. */
export type DexKind = "game" | "mine_first" | "only";

export interface DexOrder {
  kind: DexKind;
  /** The person's own Pokémon and the game's, by their constant. */
  list: string[];
}

export interface DexOrderView {
  available: boolean;
  order: DexOrder;
  /** In the order they are met in the person's game. */
  proposed: Record<"mine_first" | "only", string[]>;
  /** The game's own list for the region. */
  game: string[];
  /** Everybody of the game there is to choose from. */
  choices: string[];
  /** The game's that come out where the person has put them. */
  met: string[];
  /** How many of the ones in it some people of the game ask for. */
  asked: number[];
}

/** The rules of the game. What does not come is as in the original one. */
export interface Rules {
  rivals?: { wits?: "simple" | "clever" | "expert"; no_items?: boolean; level?: number };
  /** With no badge, with one… and with the eight of them. */
  cap?: { levels: number[]; little: boolean };
  share?: "team" | "item";
  no_bag?: boolean;
  free_hms?: boolean;
  forget_hms?: boolean;
  lasting_machines?: boolean;
  poison?: "up_to_one" | "faint";
  /** One in this many. */
  shiny?: number;
  walk_indoors?: boolean;
  same_light?: boolean;
  speed?: "fast" | "fastest";
  follow?: boolean;
}

export type RuleAsked =
  | "wits"
  | "items"
  | "level"
  | "cap"
  | "share"
  | "no_bag"
  | "free_hms"
  | "forget_hms"
  | "lasting_machines"
  | "poison"
  | "shiny"
  | "walk_indoors"
  | "same_light"
  | "speed"
  | "follow";

export interface RulesView {
  rules: Rules;
  /** The ones this engine has. */
  available: RuleAsked[];
  /** The levels of the leaders of the game, as they came. */
  leaders: number[];
  shinies: number[];
  /** Whether the first Pokémon goes behind the hero in the engine as it came. */
  follows: boolean;
}

/** Something of the world the engine has a word for. */
export type WordKind = "pokemon" | "ball" | "pokedex" | "trainer" | "center" | "mart" | "gym" | "league" | "pc" | "pokenav" | "pokeblock" | "bag" | "region";

/** What the person calls it. What is not said is worked out from the word. */
export interface Word {
  one: string;
  many?: string;
  /** It is said of «ella». */
  feminine?: boolean;
  /** A woman, and several. Only of whoever trains Pokémon. */
  her?: string;
  hers?: string;
  /** It goes with its article: «en el Valle». Only of the region. */
  article?: boolean;
}

export interface Words {
  words?: Partial<Record<WordKind, Word>>;
  /** Any other word of the engine, letter by letter. */
  others?: { from: string; to: string }[];
  /** The name inside the file of the game. */
  title?: string;
}

export interface WordsView {
  words: Words;
  known: { kind: WordKind; name: string; feminine: boolean; letters: number }[];
  /** Articles and plurals are the ones of the Spanish translation. */
  spanish: boolean;
  /** The name the game came with inside its file. */
  title: string;
  most: number;
  most_title: number;
  available: boolean;
}

export interface WordSample {
  before: string;
  after: string;
}

/** How the game reads with some words. */
export interface WordsLook {
  /** `code`: a key under `mundo.words.issue.*`. */
  issues: { kind?: WordKind; code: string; detail: string }[];
  samples: WordSample[];
  changed: number;
  /** Speeches that are cut in other places now. */
  wrapped: number;
  /** Texts of the menus and the battles that are longer than they were. */
  longer: number;
  longest: WordSample[];
  /** Kinds of trainers whose name did not fit, and how they are called instead. */
  shortened: WordSample[];
  /** What the engine has drawn with these words (data URLs), as it was and as it is drawn again. */
  signs: { before: string; after: string }[];
}

/** A kind of trainer of the person's own. */
export interface OwnClass {
  /** Empty in one that is new. */
  id: string;
  name: string;
  /** What they give when they lose. */
  money: "little" | "normal" | "much";
  /** The kind of the game that lends it its music. Without it, the one of any trainer. */
  like?: string;
}

export interface ClassesView {
  /** This engine has where to put them. */
  available: boolean;
  /** `maps`: where somebody is one of them. */
  classes: (OwnClass & { maps: string[] })[];
  /** How many more fit. */
  room: number;
  name_length: number;
}

/** A kind of battle, as whoever plays tells it apart. */
export type Ground =
  | "grass"
  | "long_grass"
  | "plain"
  | "sand"
  | "water"
  | "pond"
  | "underwater"
  | "mountain"
  | "cave"
  | "building"
  | "gym"
  | "leader"
  | "elite"
  | "champion"
  | "villains"
  | "legends";

/** Where a backdrop comes out. With both, only there on that ground; with nothing, wherever no other one does. */
export interface Spot {
  /** The folder of a map. */
  map?: string;
  ground?: Ground;
}

/** What is seen behind the ones who fight, of the person's own. */
export interface Backdrop {
  /** Empty in one that is new. */
  id: string;
  name: string;
  spots: Spot[];
}

export interface BackdropsView {
  /** This engine has where to put them. */
  available: boolean;
  backdrops: Backdrop[];
  /** The kinds of battle there are in this game. */
  grounds: Ground[];
  /** How many more fit. */
  room: number;
}

/** One of the drawings there is of a Pokémon. */
export type MonPart = "battle" | "female" | "icon" | "icon_female" | "footprint" | "follow" | "follow_female";

/** Something there is a drawing of. */
export type Subject =
  | { kind: "person"; id: string }
  /** `behind`: their back, when it has colours of its own. */
  | { kind: "trainer"; id: string; behind?: boolean }
  | { kind: "pokemon"; id: string; which: MonPart }
  | { kind: "item"; id: string }
  /** The hero's head on the map of the region. */
  | { kind: "head"; girl: boolean }
  /** The hero while the professor speaks. */
  | { kind: "speech"; girl: boolean }
  /** What grows from a berry, or what all of them look like at first: `soil` and `sprout`. */
  | { kind: "berry"; id: string }
  /** Something of the opening movie or of the credits. */
  | { kind: "film"; id: string }
  /** One of the person's own that go behind the ones who fight. */
  | { kind: "backdrop"; id: string };

/** Who can be added to the game. */
export type NewDrawn = "person" | "trainer";

/** Something of the maps that goes through its drawings by itself. */
export interface Loop {
  poses: number;
  beats: MonBeat[];
}

/** A drawing as it travels. */
export interface Sheet {
  width: number;
  height: number;
  /** Each pose, row by row: a digit (`0`-`9`, `a`-`z`, `A`-`Z`, `-`, `_`) for each point, that says which colour it has. */
  poses: string[];
  /** Sixteen, or several lists of sixteen in some big pictures. The first of each is not seen. */
  colours: Colour[];
  shiny?: Colour[];
  /** The ones it has other times it is seen in a film. */
  looks?: Colour[][];
  /** Which of the lists that are shared it is painted with. */
  list?: number;
}

export interface SheetPose {
  key: string;
  side?: string;
  /** Which of the ones that are for the same, or 0 if there is only one. */
  n: number;
}

export interface SheetMove {
  key: string;
  side?: string;
  steps: { pose: number; flip: boolean; ms: number }[];
}

/** `free`: any fifteen colours. `lists`: the ones of one of a few lists. `print`: only one. */
export type SheetColours = "free" | "lists" | "print";

/** A drawing ready to be changed. */
export interface OpenedSheet {
  sheet: Sheet;
  poses: SheetPose[];
  moves: SheetMove[];
  colours: SheetColours;
  lists: Colour[][];
  /** Who else has this same drawing. */
  same: string[];
  /** Who else changes if its colours do, with another drawing. */
  tinted: string[];
  /** It is not how the game came. */
  changed: boolean;
  /** Its colours are not the ones the game came with. */
  recoloured: boolean;
  /** The game has it with more colours than can be drawn with here. */
  reduced: boolean;
  /** How many rows below its feet each pose has to have: the game puts the two sexes of a Pokémon at the same height.
   * Empty if it does not matter. */
  floors: number[];
  film?: InFilm;
}

/** What only the drawings of the films have. */
export interface InFilm {
  /** What its colours are called, and then the ones it has other times. Empty if it always has the same. */
  looks: string[];
  /** Colours the game sets by itself while the film goes. */
  fixed: number[];
  /** The ones of those that go with another one, and how the two came each of the times they are seen. */
  after: { of: number; at: number; came: [Colour, Colour][] }[];
  /** The colours each of the ones that share its lists is painted with. */
  theirs: Record<string, number[]>;
  /** The ones that get their own colours back when it does. */
  back: string[];
  /** Two squares that are the same one in the game: which pose, and where. */
  twins: [[number, number, number], [number, number, number]][];
  /** How many different squares it takes, with the others in its file, and how many fit. */
  squares: [number, number] | null;
  /** The Pokémon that gives it its colours. */
  mon: string | null;
  /** There is nothing behind it. */
  whole: boolean;
}

/** A part of a film, with what there is to draw of it. */
export interface Reel {
  /** `world`: not of a film, but of the battles, the menus and what comes out on the maps. */
  film: "intro" | "credits" | "world";
  scene: string;
  pictures: Extract<Subject, { kind: "film" | "backdrop" }>[];
}

/** What an image of the person's became. `all`: it had every pose, and not only the one it was brought for. */
export interface BroughtSheet {
  sheet: Sheet;
  notes: MonNotes;
  all: boolean;
}

export interface HeroPart {
  key: string;
  subject: Subject;
}

/** Somebody or something the person has drawn, and the maps where they come out. */
export interface MineDrawn {
  kind: NewDrawn | "thing";
  id: string;
  name: string;
  maps: string[];
  /** Only in the things. */
  moving?: Loop;
}

/** What there is to draw in the project, and what has been drawn. */
export interface DrawingsView {
  /** New people and trainers can be added. */
  available: boolean;
  people: string[];
  /** The ones of them a new one can start from. */
  walkers: string[];
  /** The ones a new thing can start from. */
  seeds: string[];
  trainers: Extract<Subject, { kind: "trainer" }>[];
  /** Him and her. */
  heroes: [HeroPart[], HeroPart[]];
  items: string[];
  /** What can be seen growing. None in a game without where to plant. */
  berries: string[];
  films: Reel[];
  /** The names of the person's own backdrops. */
  backdrops: Choice[];
  mine: MineDrawn[];
  changed: Subject[];
  /** Whether the first Pokémon goes behind the hero, or `null` if this engine does not know how. */
  follow: boolean | null;
  room_people: number;
  room_trainers: number;
}

/** The ways of coming across a wild Pokémon. */
export type WildKind = "land" | "water" | "fishing" | "rocks";

export interface WildRow {
  species: string;
  min: number;
  max: number;
  /** Next to the others, from 1 (very rare) to 5 (very common). */
  common: number;
}

/** Who comes out in one way in one place. */
export interface WildZone {
  /** Out of 180 steps or rocks, how many end in a fight. */
  rate: number;
  /** One list; fishing has three: the old rod, the good one and the super one. All of them empty: nobody. */
  lists: WildRow[][];
}

export interface WildSeen {
  kind: WildKind;
  /** Tiles (or rocks) of the map where it can happen. */
  spots: number;
  /** They come out of the floor of a cave or a building, not of the grass. */
  floor: boolean;
  /** How likely each of the places of each list is: there is room for as many Pokémon as places. */
  rates: number[][];
  game: WildZone;
  /** Out of every hundred, how many times each one comes out. */
  game_shares: number[][];
  own: WildZone | null;
  own_shares: number[][];
}

export interface WildView {
  /** Why it cannot be changed from here, if it cannot: a key under `wild.closed`. */
  closed: string | null;
  kinds: WildSeen[];
}

/** Something wrong with the wild Pokémon of a map: `code` is a key under `wild.issue`. */
export interface WildIssue {
  map: string;
  kind: WildKind;
  code: string;
  detail: string;
}

/** A name of the game a map can take: the one of another place. */
export interface NamedPlace {
  id: string;
  name: string;
  own: boolean;
  frame: string | null;
}

/** Where a song goes back to when it ends, in seconds, and where it ends if it is not at its end. */
export interface SongAgain {
  from: number;
  to?: number | null;
}

/** A song of the person's: from a MIDI file or from a recording. */
export interface Tune {
  /** Its place among them. Without one it is new. */
  slot?: number;
  name: string;
  kind: "midi" | "audio";
  /** Without it, it is heard once. */
  again?: SongAgain | null;
  /** 100 is as loud as the game's. */
  volume: number;
  /** A recording in half the room, that is heard a little worse. */
  small: boolean;
  /** What Forge has worked out of it. `from`: where it really goes back to. `parts`: of the MIDI file, and the ones that do not fit. */
  made?: { seconds: number; from?: number; parts: number; left_out: number; bytes: number };
}

/** A place a song is heard. `name`: the map or the trainer. */
export interface SongUse {
  kind: "place" | "cover" | "intro" | "movie" | "battle" | "trainer" | "scene" | "other";
  name?: string;
}

export interface Song extends Tune {
  id: string;
  slot: number;
  made: NonNullable<Tune["made"]>;
  uses: SongUse[];
}

export interface TriedSong {
  song: Tune & { made: NonNullable<Tune["made"]> };
  /** Where the file itself says it repeats. */
  marks?: SongAgain;
  sound: string;
}

/** Where the cry of a Pokémon comes from. `pitch`, `speed`: in hundredths, 100 is as it was. */
export type CryFrom = { kind: "other"; species: string } | { kind: "changed"; species: string; pitch: number; speed: number } | { kind: "own" };

export type Cry = CryFrom & { seconds: number; bytes: number };

export interface TriedCry {
  seconds: number;
  sound: string;
}

/** What sounds in the battles. What is not there is as in the game. */
export interface BattleMusic {
  wild?: string | null;
  trainer?: string | null;
  leader?: string | null;
  wild_win?: string | null;
  trainer_win?: string | null;
  leader_win?: string | null;
  /** Against one trainer of the project (`map/person`). */
  people?: Record<string, string>;
}

export interface SoundView {
  /** This engine can have songs and cries of the person's. */
  available: boolean;
  songs: Song[];
  /** Songs there can be. */
  room: number;
  /** The Pokémon whose cry is not the one they came with. */
  cries: Record<string, Cry>;
  battle: BattleMusic;
  trainers: { key: string; name: string; map: string }[];
  /** In bytes. `used`: `null` until the game has been made once. */
  space: { size: number; used: number | null; own: number };
}

/** What a map is like. */
export interface PlaceView {
  /** The name on the sign, as it is written in the game. Empty: the place has none of its own. */
  name: string;
  place: string;
  /** The other maps of the same place: they share its name and its sign. */
  same: string[];
  /** The name comes out on arriving. */
  sign: boolean;
  /** The picture behind the name. `null`: here the game always uses the same one. */
  frame: string | null;
  frames: string[];
  /** The one a new name starts with. */
  new_frame: string | null;
  /** The place of the game it stands at in the map of the region, for one of the person's. */
  near: string | null;
  music: string;
  weather: string;
  weathers: string[];
  bike: boolean;
  escape: boolean;
  dark: boolean;
  /** Something is not as the game had it. */
  changed: boolean;
  /** And that is the name of the place or its sign, that go back for all of its maps. */
  place_changed: boolean;
  places: NamedPlace[];
  /** Names of their own that still fit in the game. */
  free: number;
  name_length: number;
}

/** What to change in a place: what is not said stays as it is. */
export interface PlaceChange {
  name?: { kind: "written"; text: string; everywhere: boolean } | { kind: "of"; place: string };
  near?: string;
  sign?: boolean;
  frame?: string;
  music?: string;
  weather?: string;
  bike?: boolean;
  escape?: boolean;
  dark?: boolean;
}

export interface DexText {
  lines: string[];
  most: number;
  bad_char: string | null;
}

export interface Diagnosis {
  code: string;
  file: string | null;
  line: number | null;
  message: string;
}

export interface BuildResult {
  ok: boolean;
  rom_path: string | null;
  diagnosis: Diagnosis | null;
  /** The scenes that have to be mended before the game can be made. */
  issues: Issue[];
  /** What is wrong with the ways between maps. */
  maps: MapIssue[];
  /** What is wrong with the person's own Pokémon. */
  pokemon: MonIssue[];
  /** And with the wild ones they have chosen. */
  wild: WildIssue[];
  /** And with the trainers of the game they have changed. */
  base: BaseIssue[];
}

export interface TestResult {
  ok: boolean;
  problema: string | null;
  captura: string | null;
  emulador_abierto: boolean;
  falta_emulador: boolean;
}

/** The game made as the project is now, and how it went when it was played (if it could be made). */
export interface PlayResult {
  compilacion: BuildResult;
  prueba: TestResult | null;
}

export interface ExportResult {
  patch_path: string;
  base_crc32: string;
  rom_crc32: string;
  patch_sha256: string;
  patch_size: number;
}

// ---- Copias del proyecto y proyectos en un archivo ----

/** Why a copy of the project was made. */
export type CopyWhy = "asked" | "first" | "opened" | "version" | "before" | "back" | "built" | "other";
/** A kind of thing that has changed (`copias.cosas.*`), and how many; 0 when it is not something that is counted. */
export interface Touched {
  kind: string;
  count: number;
}
export interface ProjectCopy {
  id: string;
  /** Milliseconds since 1970. */
  at: number;
  name: string | null;
  why: CopyWhy;
  /** What was going to be done (`copias.antes.*`), or the name of the copy the person was going back to. */
  about: string | null;
  /** When the copy they were going back to was made. */
  to: number | null;
  forge: string;
  /** The project is right now as it was then. */
  same: boolean;
  /** What has changed since. */
  touched: Touched[];
}
export interface CopiesView {
  /** The newest first. */
  copies: ProjectCopy[];
  /** How many of those without a name are kept. */
  last: number;
  /** Why the last one that Forge wanted to make by itself could not be made. */
  problem: ForgeError | null;
}
/** The things of a kind that are different now from a copy, by name. */
export interface ChangedThing {
  kind: string;
  /** The folder of the map where they are. */
  place: string | null;
  new: string[];
  changed: string[];
  gone: string[];
}
export interface CameBack {
  files: number;
  /** How the project was before going back. */
  saved: ProjectCopy | null;
}
/** What the file of a project would have. */
export interface PackPlan {
  files: number;
  /** What there is in the folder of the project that is not of the game. */
  loose: string[];
  whole: boolean;
}
export interface PackedProject {
  path: string;
  bytes: number;
  files: number;
  whole: boolean;
}
/** What is in the file of a project, before opening it. */
export interface PackFound {
  name: string;
  /** A name that no project here has yet. */
  suggested: string;
  game: Game;
  base: Base;
  at: number;
  files: number;
  whole: boolean;
  /** Where its engine is downloaded from, when it is none of the two that Forge starts projects with. */
  elsewhere: string | null;
}

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * For trying the interface in a browser against a real project: the address of
 * the development bridge (`crates/forge-core/examples/puente.rs`).
 */
const bridge = (import.meta as { env?: Record<string, string | undefined> }).env?.VITE_FORGE_PUENTE;

async function viaBridge<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const reply = await fetch(`${bridge}/${cmd}`, { method: "POST", body: JSON.stringify(args) });
  const body = await reply.json();
  if (!reply.ok) throw body;
  return body as T;
}

function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const said = sent(args);
  const answer = inTauri ? invoke<T>(cmd, said) : bridge ? viaBridge<T>(cmd, said) : mock<T>(cmd, said);
  return answer.then(told).catch((e) => {
    // The change was not made because an earlier one had just been finished: whatever is on screen was made
    // looking at the project as it was, and asking for the same again from there could make it twice.
    if (isForgeError(e) && e.code === "save_recovered") window.dispatchEvent(new CustomEvent(LOOK_AGAIN, { detail: "behind" }));
    // An earlier change is unfinished, or this one has been cut short: what keeps it, and what the person can
    // say about it, is on the screen of the project, which may not have heard of it yet.
    if (saysStuck(e) || (isForgeError(e) && e.code === "save_unfinished")) window.dispatchEvent(new CustomEvent(SAVING_ASK));
    throw e;
  });
}

/** What Forge puts in the game is said in its language from the moment the project is open. */
const opened = (project: Promise<Project>): Promise<Project> =>
  project.then((p) => {
    setGameLanguage(p.base === "castellano" ? "es" : "en");
    return p;
  });

export const api = {
  readSettings: () => call<Settings>("ajustes_leer"),
  logError: (texto: string) => call<void>("registrar_error", { texto }).catch(() => {}),
  logPath: () => call<string>("ruta_registro"),
  saveSettings: (ajustes: Settings) => call<void>("ajustes_guardar", { ajustes }),
  /** The folder of the projects as the desktop sees it: where the window that chooses a folder starts. */
  projectsFolder: () => call<string>("proyectos_carpeta"),
  checkEnv: () => call<EnvReport>("entorno_comprobar"),
  prepareEnv: () => call<boolean>("entorno_preparar"),
  createProject: (nombre: string, juego: Game, base: Base) => opened(call<Project>("proyecto_crear", { nombre, juego, base })),
  openProject: (ruta: string) => opened(call<Project>("proyecto_abrir", { ruta })),
  /** How the saving of the project stands. It finishes first, if it can, a change that was cut short. */
  savingState: (raiz: string) => call<Saving>("guardado_estado", { raiz }),
  /** What the person says about a change that was cut short and Forge will not finish by itself. */
  resolveSaving: (raiz: string, como: Resolve) => call<void>("guardado_resolver", { raiz, como }),
  listMaps: (raiz: string) => call<MapEntry[]>("mapas_listar", { raiz }),
  viewMap: (raiz: string, nombre: string) => call<MapView>("mapa_ver", { raiz, nombre }),
  createMap: (raiz: string, nuevo: NewMap) => call<string>("mapa_crear", { raiz, nuevo }),
  /** Whether a new map can have this folder name: no map of the engine, of either game, has it or one that reads the same. */
  mapNameFree: (raiz: string, nombre: string) => call<boolean>("mapa_nombre_libre", { raiz, nombre }),
  paint: (raiz: string, mapa: string, casillas: { x: number; y: number; block: number }[]) =>
    call<void>("mapa_pintar", { raiz, mapa, casillas }),
  palette: (raiz: string, nombre: string) => call<Palette>("mapa_paleta", { raiz, nombre }),
  /** Gives the map a drawing of its own if it shares one with other maps. Returns its layout. */
  ownLayout: (raiz: string, mapa: string) => call<string>("mapa_dibujo_propio", { raiz, mapa }),
  ownTiles: (raiz: string, mapa: string) => call<OwnTiles>("graficos_estado", { raiz, mapa }),
  /** Draws the map with the person's from now on: with one of their groups, or the first for its kind of map. */
  useOwnTiles: (raiz: string, mapa: string, grupo: string | null) => call<void>("graficos_usar", { raiz, mapa, grupo }),
  /** Gives the map back the graphics of its place, and its drawing as it was when it left them. */
  dropOwnTiles: (raiz: string, mapa: string) => call<void>("graficos_volver", { raiz, mapa }),
  /** What can happen on a square in the game of the project. */
  ownHappens: (raiz: string) => call<OwnHappens[]>("graficos_que_pasa", { raiz }),
  /** The person's groups a map can be drawn with. */
  ownGroups: (raiz: string, mapa: string) => call<OwnGroup[]>("graficos_grupos", { raiz, mapa }),
  /** Makes a group for maps like `mapa`. `todo`: with nothing of the game's. `con`: another of those, to share a part with it. Returns its id. */
  createOwnGroup: (raiz: string, mapa: string, titulo: string, todo: boolean, con: string | null) =>
    call<string>("graficos_grupo_crear", { raiz, mapa, titulo, todo, con }),
  /** An image as the piece it would make, without writing anything. `pieza`: the one whose place it takes. */
  ownPreview: (raiz: string, mapa: string, nueva: OwnNew, pieza: string | null) => call<OwnPreview>("graficos_vista", { raiz, mapa, nueva, pieza }),
  addOwnPiece: (raiz: string, mapa: string, nueva: OwnNew) => call<Piece>("graficos_anadir", { raiz, mapa, nueva }),
  readOwnPiece: (raiz: string, mapa: string, pieza: string) => call<OwnPiece>("graficos_pieza", { raiz, mapa, pieza }),
  renameOwnPiece: (raiz: string, mapa: string, pieza: string, nombre: string) => call<void>("graficos_nombre", { raiz, mapa, pieza, nombre }),
  /** Makes a piece again, also where it is already painted. */
  changeOwnPiece: (raiz: string, mapa: string, pieza: string, nueva: OwnNew) => call<Piece>("graficos_cambiar", { raiz, mapa, pieza, nueva }),
  /** Paints a map drawn with the person's. `debajo`: the block under a thing. Returns the whole drawing. */
  paintOwn: (raiz: string, mapa: string, casillas: { x: number; y: number; block: number; debajo?: number }[]) =>
    call<number[]>("graficos_pintar", { raiz, mapa, casillas }),
  readBorder: (raiz: string, mapa: string) => call<MapBorder>("mapa_borde", { raiz, mapa }),
  setBorder: (raiz: string, mapa: string, borde: NewBorder) => call<void>("mapa_borde_poner", { raiz, mapa, borde }),
  dropBorder: (raiz: string, mapa: string) => call<void>("mapa_borde_volver", { raiz, mapa }),
  // The next five are for programs that make whole maps without the window; the app does the same step by step.
  renameOwnGroup: (raiz: string, grupo: string, titulo: string) => call<void>("graficos_grupo_nombre", { raiz, grupo, titulo }),
  /** Takes away a group no map is drawn with. */
  removeOwnGroup: (raiz: string, grupo: string) => call<void>("graficos_grupo_quitar", { raiz, grupo }),
  addOwnPieces: (raiz: string, mapa: string, nuevas: OwnNew[]) => call<Piece[]>("graficos_anadir_varias", { raiz, mapa, nuevas }),
  /** Paints a map from what goes on it: its grounds, the things over them, how the player is on each square and its border. */
  paintOwnMap: (raiz: string, mapa: string, plan: OwnPlan) => call<OwnPainted>("graficos_pintar_mapa", { raiz, mapa, plan }),
  /** Makes a map, or takes the one of that name, and paints it. */
  placeOwnMap: (raiz: string, entero: OwnWholeMap) => call<OwnPainted>("graficos_mapa_entero", { raiz, entero }),
  /** Takes a piece away, also from the maps it is painted on, which are left with their floor there. */
  removeOwnPiece: (raiz: string, mapa: string, pieza: string) => call<void>("graficos_quitar", { raiz, mapa, pieza }),
  readWarps: (raiz: string, mapa: string) => call<Warp[]>("puertas_leer", { raiz, mapa }),
  saveWarps: (raiz: string, mapa: string, puertas: Warp[]) => call<void>("puertas_guardar", { raiz, mapa, puertas }),
  linkDoors: (raiz: string, a: DoorEnd, b: DoorEnd) => call<void>("puertas_enlazar", { raiz, a, b }),
  /** The door and the doors that lead to it: what `removeDoor` takes away. */
  doorGroup: (raiz: string, mapa: string, indice: number) => call<DoorRef[]>("puerta_grupo", { raiz, mapa, indice }),
  removeDoor: (raiz: string, mapa: string, indice: number) => call<DoorRef[]>("puerta_quitar", { raiz, mapa, indice }),
  readConnections: (raiz: string, mapa: string) => call<Connection[]>("conexiones_leer", { raiz, mapa }),
  connect: (raiz: string, mapa: string, lado: Side, otro: string, desplazamiento: number) =>
    call<void>("conexiones_unir", { raiz, mapa, lado, otro, desplazamiento }),
  /** Without `otro` (a `MAP_*` id), every neighbour on that side goes. */
  disconnect: (raiz: string, mapa: string, lado: Side, otro?: string) => call<void>("conexiones_quitar", { raiz, mapa, lado, otro: otro ?? null }),
  /** Broken doors and connections of one map. */
  checkMap: (raiz: string, mapa: string) => call<MapIssue[]>("mapa_comprobar", { raiz, mapa }),
  /** What changing the size of a map would do, without doing it. */
  resizePlan: (raiz: string, mapa: string, cambio: Resize) => call<ResizePlan>("mapa_tamano_plan", { raiz, mapa, cambio }),
  resize: (raiz: string, mapa: string, cambio: Resize) => call<ResizePlan>("mapa_tamano_cambiar", { raiz, mapa, cambio }),
  /** What taking a map away would do, without doing it. */
  removePlan: (raiz: string, mapa: string) => call<RemovePlan>("mapa_quitar_plan", { raiz, mapa }),
  removeMap: (raiz: string, mapa: string) => call<RemovePlan>("mapa_quitar", { raiz, mapa }),
  gameData: (raiz: string) => call<GameData>("juego_datos", { raiz }),
  sprites: (raiz: string, ids: string[]) => call<Record<string, string>>("sprites_ver", { raiz, ids }),
  readScenes: (raiz: string, mapa: string) => call<MapScenes>("escenas_leer", { raiz, mapa }),
  saveScenes: (raiz: string, mapa: string, escenas: MapScenes) => call<void>("escenas_guardar", { raiz, mapa, escenas }),
  checkScenes: (raiz: string) => call<Issue[]>("escenas_comprobar", { raiz }),
  /** Puts a thing on a map, or changes the one with its `id`. Returns the map's scenes as they are now. */
  putThing: (raiz: string, mapa: string, cosa: Thing, dibujo: Drawing) => call<{ id: string; scenes: MapScenes }>("cosa_poner", { raiz, mapa, cosa, dibujo }),
  /** Takes it away, with what was painted for it. */
  removeThing: (raiz: string, mapa: string, id: string) => call<MapScenes>("cosa_quitar", { raiz, mapa, id }),
  thingLooks: (raiz: string, mapa: string) => call<Looks>("cosas_aspectos", { raiz, mapa }),
  /** What each object costs in the game's shops. */
  prices: (raiz: string) => call<Record<string, number>>("cosas_precios", { raiz }),
  badges: (raiz: string) => call<Badge[]>("cosas_medallas", { raiz }),
  textPreview: (raiz: string, texto: string) => call<Preview>("texto_vista", { raiz, texto }),
  readStory: (raiz: string) => call<StoryView>("historia_leer", { raiz }),
  /** Returns the story as it was kept: names tidied and new chapters with their id. */
  saveStory: (raiz: string, historia: Story) => call<Story>("historia_guardar", { raiz, historia }),
  trainerMaterial: (raiz: string) => call<TrainerMaterial>("entrenadores_material", { raiz }),
  readMons: (raiz: string) => call<MonsView>("pokemon_ver", { raiz }),
  monKit: (raiz: string) => call<MonKit>("pokemon_material", { raiz }),
  /** What a Pokémon of the game is like, and its drawings. */
  monModel: (raiz: string, especie: string) => call<{ model: MonModel; shown: MonShown }>("pokemon_modelo", { raiz, especie }),
  /** How the person's drawings (data URLs) would look. The ones that do not come are those `id` has already. */
  monPreview: (raiz: string, id: string | null, delante: string | null, detras: string | null, conDetras: boolean) =>
    call<MonShown>("pokemon_vista", { raiz, id, delante, detras, conDetras }),
  dexText: (raiz: string, texto: string) => call<DexText>("pokemon_texto", { raiz, texto }),
  /** `delante`, `detras`: the drawings the person has just picked, if any. Returns it as it was kept. */
  saveMon: (raiz: string, pokemon: Monster, delante: string | null, detras: string | null) =>
    call<Monster>("pokemon_guardar", { raiz, pokemon, delante, detras }),
  removeMon: (raiz: string, id: string) => call<void>("pokemon_quitar", { raiz, id }),
  /** The small picture of each of these Pokémon. */
  monIcons: (raiz: string, especies: string[]) => call<Record<string, string>>("pokemon_iconos", { raiz, especies }),
  readMoves: (raiz: string) => call<MovesView>("movimientos_ver", { raiz }),
  /** Without anything said, it is the original one again. Returns what is kept. */
  changeMove: (raiz: string, id: string, cambio: MoveSaid) => call<MoveSaid>("movimiento_cambiar", { raiz, id, cambio }),
  saveMove: (raiz: string, movimiento: OwnMove) => call<OwnMove>("movimiento_propio", { raiz, movimiento }),
  removeMove: (raiz: string, id: string) => call<void>("movimiento_quitar", { raiz, id }),
  moveText: (raiz: string, texto: string) => call<DexText>("movimiento_texto", { raiz, texto }),
  readItems: (raiz: string) => call<ItemsView>("objetos_ver", { raiz }),
  changeItem: (raiz: string, id: string, cambio: ItemSaid) => call<ItemSaid>("objeto_cambiar", { raiz, id, cambio }),
  saveItem: (raiz: string, objeto: OwnItem) => call<OwnItem>("objeto_propio", { raiz, objeto }),
  removeItem: (raiz: string, id: string) => call<void>("objeto_quitar", { raiz, id }),
  /** Its text in lines, and what several of it are called. */
  itemText: (raiz: string, nombre: string, texto: string) => call<DexText & { plural: string }>("objeto_texto", { raiz, nombre, texto }),
  readGameMons: (raiz: string) => call<GameMonsView>("pokemon_juego_ver", { raiz }),
  gameMon: (raiz: string, especie: string) => call<GameMon>("pokemon_juego_modelo", { raiz, especie }),
  changeGameMon: (raiz: string, especie: string, cambio: MonChange) => call<MonChange>("pokemon_juego_cambiar", { raiz, especie, cambio }),
  readDexOrder: (raiz: string) => call<DexOrderView>("pokemon_orden_ver", { raiz }),
  /** Returns it as it was kept. */
  saveDexOrder: (raiz: string, orden: DexOrder) => call<DexOrder>("pokemon_orden_guardar", { raiz, orden }),
  readRules: (raiz: string) => call<RulesView>("reglas_leer", { raiz }),
  saveRules: (raiz: string, reglas: Rules) => call<Rules>("reglas_guardar", { raiz, reglas }),
  readWords: (raiz: string) => call<WordsView>("palabras_leer", { raiz }),
  /** How the game would read with these words: nothing is kept. */
  lookWords: (raiz: string, palabras: Words) => call<WordsLook>("palabras_mirar", { raiz, palabras }),
  saveWords: (raiz: string, palabras: Words) => call<WordsLook>("palabras_guardar", { raiz, palabras }),
  /** The kinds of trainer of the person's own. */
  readClasses: (raiz: string) => call<ClassesView>("clases_ver", { raiz }),
  /** Returns it as it was kept. */
  saveClass: (raiz: string, clase: OwnClass) => call<OwnClass>("clase_guardar", { raiz, clase }),
  removeClass: (raiz: string, id: string) => call<void>("clase_quitar", { raiz, id }),
  /** What is seen behind the ones who fight. */
  readBackdrops: (raiz: string) => call<BackdropsView>("fondos_ver", { raiz }),
  /** What a new one starts from: the one the game has for that ground, or nothing. */
  startBackdrop: (raiz: string, desde: Ground | null) => call<OpenedSheet>("fondo_empezar", { raiz, desde }),
  /** How an image (data URL) would look as one. */
  backdropFromImage: (imagen: string) => call<BroughtSheet>("fondo_traer", { imagen }),
  /** `hoja`: its drawing, or the one it has if there is none. */
  saveBackdrop: (raiz: string, fondo: Backdrop, hoja: Sheet | null) => call<{ backdrop: Backdrop; notes: MonNotes }>("fondo_guardar", { raiz, fondo, hoja, imagen: null }),
  removeBackdrop: (raiz: string, id: string) => call<void>("fondo_quitar", { raiz, id }),
  readDrawings: (raiz: string) => call<DrawingsView>("dibujos_ver", { raiz }),
  /** How each of these looks, in their order; `null` in the ones that cannot be read. */
  drawingPictures: (raiz: string, cuales: Subject[]) => call<(string | null)[]>("dibujos_fotos", { raiz, cuales }),
  /** The picture of each item. */
  drawingItems: (raiz: string) => call<Record<string, string>>("dibujos_objetos", { raiz }),
  /** Which drawings there are of a Pokémon. */
  drawingParts: (raiz: string, especie: string) => call<MonPart[]>("dibujo_partes", { raiz, especie }),
  /** How a Pokémon moves when it comes out, of the game or of the person's own. */
  readMotion: (raiz: string, especie: string) => call<Moving>("pokemon_movimiento", { raiz, especie }),
  setMotion: (raiz: string, especie: string, movimiento: MonMotion) => call<Moving>("pokemon_movimiento_guardar", { raiz, especie, movimiento }),
  openDrawing: (raiz: string, cual: Subject) => call<OpenedSheet>("dibujo_abrir", { raiz, cual }),
  /** `aparte`: if others have the same colours, only this one changes them. */
  saveDrawing: (raiz: string, cual: Subject, hoja: Sheet, aparte: boolean) => call<OpenedSheet>("dibujo_guardar", { raiz, cual, hoja, aparte }),
  /** Leaves it as the game came with it. */
  giveBackDrawing: (raiz: string, cual: Subject) => call<OpenedSheet>("dibujo_devolver", { raiz, cual }),
  /** What somebody new starts from: the drawing of `desde`, or nothing, of that size. */
  startDrawing: (raiz: string, tipo: NewDrawn, desde: string | null, tamano: [number, number] | null) =>
    call<OpenedSheet>("dibujo_empezar", { raiz, tipo, desde, tamano }),
  newDrawing: (raiz: string, tipo: NewDrawn, nombre: string, hoja: Sheet) => call<Subject>("dibujo_nuevo", { raiz, tipo, nombre, hoja }),
  /** What a thing starts from: the drawing of `desde`, or nothing, of that size. It has only a pose. */
  startThing: (raiz: string, desde: string | null, tamano: [number, number]) => call<OpenedSheet>("cosa_empezar", { raiz, desde, tamano }),
  /** `ritmo`: which pose is seen and for how long, one after another, for ever. */
  newThing: (raiz: string, nombre: string, hoja: Sheet, ritmo: MonBeat[]) => call<Subject>("cosa_nueva", { raiz, nombre, hoja, ritmo }),
  saveThing: (raiz: string, id: string, hoja: Sheet, ritmo: MonBeat[]) => call<void>("cosa_guardar", { raiz, id, hoja, ritmo }),
  renameDrawing: (raiz: string, tipo: MineDrawn["kind"], id: string, nombre: string) => call<void>("dibujo_nombre", { raiz, tipo, id, nombre }),
  removeDrawing: (raiz: string, tipo: MineDrawn["kind"], id: string) => call<void>("dibujo_quitar", { raiz, tipo, id }),
  /** An image of the person's (a data URL) in place of a pose, or of all of them. `suelo`: it stands on the ground, with
   * these rows below, and not in the middle. */
  drawingFromImage: (hoja: Sheet, pose: number, imagen: string, colores: SheetColours, listas: Colour[][], suelo: number | null) =>
    call<BroughtSheet>("dibujo_de_imagen", { hoja, pose, imagen, colores, listas, suelo }),
  /** The pictures of something that moves, one under another in an image (a data URL), in place of the poses of `hoja`: only
   * the ones that go one after another. `ocupados`: the colours the others are painted with. */
  drawingFromStrip: (hoja: Sheet, imagen: string, colores: SheetColours, listas: Colour[][], suelo: number | null, ocupados: number[]) =>
    call<BroughtSheet>("dibujo_de_tira", { hoja, imagen, colores, listas, suelo, ocupados }),
  /** The same as `drawingFromImage` for a drawing of a film. */
  filmFromImage: (raiz: string, id: string, hoja: Sheet, pose: number, imagen: string) => call<BroughtSheet>("dibujo_de_imagen_pelicula", { raiz, id, hoja, pose, imagen }),
  /** How many different squares one of them takes like that, and how many fit. */
  filmSquares: (raiz: string, id: string, hoja: Sheet) => call<[number, number]>("dibujo_cuadritos", { raiz, id, hoja }),
  /** Makes the squares that look alike the same one, until they fit. */
  simplifyFilm: (raiz: string, id: string, hoja: Sheet) => call<Sheet>("dibujo_simplificar", { raiz, id, hoja }),
  /** Has the first Pokémon of the team go behind the hero, or not. */
  setFollow: (raiz: string, si: boolean) => call<void>("dibujos_seguir", { raiz, si }),
  exportDrawing: (hoja: Sheet, destino: string) => call<void>("dibujo_exportar", { hoja, destino }),
  /** The small drawing of a Pokémon made from the one it has in a battle. `cual`: which of the small ones. */
  smallDrawing: (raiz: string, especie: string, cual: MonPart) => call<Sheet>("dibujo_icono", { raiz, especie, cual }),
  readWild: (raiz: string, mapa: string) => call<WildView>("salvajes_ver", { raiz, mapa }),
  /** Without `zona`, those of the original game. */
  saveWild: (raiz: string, mapa: string, forma: WildKind, zona: WildZone | null) => call<void>("salvajes_guardar", { raiz, mapa, forma, zona }),
  /** Out of every hundred, how many times each one would come out, being this common. */
  wildShares: (sitios: number[], comunes: number[]) => call<number[]>("salvajes_reparto", { sitios, comunes }),
  readPlace: (raiz: string, mapa: string) => call<PlaceView>("lugar_ver", { raiz, mapa }),
  savePlace: (raiz: string, mapa: string, lugar: PlaceChange) => call<void>("lugar_guardar", { raiz, mapa, lugar }),
  /** Leaves it as the original game has it. */
  resetPlace: (raiz: string, mapa: string) => call<void>("lugar_original", { raiz, mapa }),
  /** The sign with a name, as the game draws it. */
  placeSign: (raiz: string, nombre: string, marco: string) => call<string>("lugar_rotulo", { raiz, nombre, marco }),
  /** What the game has in a place: its people and what they say, its signs and the scenes that start by themselves. */
  basePlace: (raiz: string, mapa: string) => call<BasePlace>("base_lugar", { raiz, mapa }),
  baseShow: (raiz: string, cual: string, texto: string) => call<BaseShown>("base_texto_vista", { raiz, cual, texto }),
  /** Without `texto`, what it says in the original game. */
  baseSay: (raiz: string, cual: string, texto: string | null) => call<void>("base_texto_guardar", { raiz, cual, texto }),
  /** `cambio`: everything that is not as in the game. Without it, nothing. */
  basePerson: (raiz: string, mapa: string, persona: number, cambio: BaseChange | null) => call<void>("base_persona_guardar", { raiz, mapa, persona, cambio }),
  /** Somebody of the game becomes a person of the project's own, in their place. */
  baseTake: (raiz: string, mapa: string, persona: number, nombre: string) => call<Npc>("base_persona_tomar", { raiz, mapa, persona, nombre }),
  /** The one of the game comes back, and the one who was in their place goes. */
  baseGiveBack: (raiz: string, mapa: string, persona: number) => call<void>("base_persona_devolver", { raiz, mapa, persona }),
  /** Takes a sign or a scene that starts by itself out, or puts it back. */
  baseRemove: (raiz: string, mapa: string, cual: string, quitado: boolean) => call<void>("base_quitar", { raiz, mapa, cual, quitado }),
  /** `cosas`: also what is on the floor. */
  baseEmpty: (raiz: string, mapa: string, cosas: boolean) => call<void>("base_lugar_vaciar", { raiz, mapa, cosas }),
  /** Everything of a place back as in the game, but its texts. */
  baseRestore: (raiz: string, mapa: string) => call<void>("base_lugar_original", { raiz, mapa }),
  baseTrainers: (raiz: string) => call<TrainerEntry[]>("base_entrenadores", { raiz }),
  baseTrainer: (raiz: string, cual: string) => call<TrainerShape>("base_entrenador", { raiz, cual }),
  /** Without `entrenador`, who they are in the original game. */
  saveBaseTrainer: (raiz: string, cual: string, entrenador: BaseTrainer | null) => call<void>("base_entrenador_guardar", { raiz, cual, entrenador }),
  readSound: (raiz: string) => call<SoundView>("sonido_ver", { raiz }),
  /** How a song, a sound or the cry of a Pokémon (`MUS_…`, `SE_…`, `SPECIES_…`) sounds in the game: a data URL. */
  hear: (raiz: string, que: string) => call<string>("sonido_oir", { raiz, que }),
  /** How a song of the person's would sound, without keeping it. `fichero`: the MIDI file or the recording (a WAV) as a
   * data URL, or `null` for the one it was made from. `empalme`: only how its end meets its start again. */
  trySong: (raiz: string, cancion: Tune, fichero: string | null, empalme: boolean) =>
    call<TriedSong>("sonido_cancion_probar", { raiz, cancion, fichero, empalme }),
  saveSong: (raiz: string, cancion: Tune, fichero: string | null) => call<Song>("sonido_cancion_guardar", { raiz, cancion, fichero }),
  renameSong: (raiz: string, id: string, nombre: string) => call<void>("sonido_cancion_nombre", { raiz, id, nombre }),
  removeSong: (raiz: string, id: string) => call<void>("sonido_cancion_quitar", { raiz, id }),
  tryCry: (raiz: string, grito: CryFrom, fichero: string | null) => call<TriedCry>("sonido_grito_probar", { raiz, grito, fichero }),
  /** Without `grito`, the one the Pokémon came with. */
  saveCry: (raiz: string, especie: string, grito: CryFrom | null, fichero: string | null) => call<void>("sonido_grito_guardar", { raiz, especie, grito, fichero }),
  /** The one it came with again: a recording of the person's goes. */
  removeCry: (raiz: string, especie: string) => call<void>("sonido_grito_quitar", { raiz, especie }),
  saveBattleMusic: (raiz: string, combate: BattleMusic) => call<void>("sonido_combate_guardar", { raiz, combate }),
  readNewGame: (raiz: string) => call<NewGameView>("partida_leer", { raiz }),
  /** Returns what was kept: texts typed just as the game has them are not the person's. */
  saveNewGame: (raiz: string, partida: NewGame) => call<NewGame>("partida_guardar", { raiz, partida }),
  readCover: (raiz: string) => call<CoverView>("portada_leer", { raiz }),
  /** How the title screen would look, without changing anything. `imagen` and `fondo`: the logo and the picture behind it that the person has just picked, if any. */
  coverPreview: (raiz: string, portada: Cover, imagen: string | null, fondo: string | null) => call<CoverPreview>("portada_vista", { raiz, portada, imagen, fondo }),
  /** The same with the game's drawing in each of the other colours there are. */
  coverTints: (raiz: string, portada: Cover, imagen: string | null) => call<CoverTint[]>("portada_tonos", { raiz, portada, imagen }),
  /** The logo, or the picture behind it, alone and to draw on it: the one that has just been picked, or the one that is kept. */
  coverAlone: (raiz: string, logo: boolean, imagen: string | null) => call<string>("portada_suelta", { raiz, logo, imagen }),
  saveCover: (raiz: string, portada: Cover, imagen: string | null, fondo: string | null) => call<Cover>("portada_guardar", { raiz, portada, imagen, fondo }),
  // The person's movies: the opening and the ones a scene plays. The new pictures go by the name the scenes give them.
  readMovies: (raiz: string) => call<MoviesView>("peliculas_leer", { raiz }),
  movieView: (raiz: string, pelicula: Movie, imagenes: Record<string, string>) => call<ShownMovie>("pelicula_vista", { raiz, pelicula, imagenes }),
  saveMovie: (raiz: string, pelicula: Movie, imagenes: Record<string, string>) => call<Movie>("pelicula_guardar", { raiz, pelicula, imagenes }),
  removeMovie: (raiz: string, id: string) => call<void>("pelicula_quitar", { raiz, id }),
  readMenus: (raiz: string) => call<MenusView>("menus_leer", { raiz }),
  /** The game's window frames, as pictures of three tiles a side. */
  menuFrames: (raiz: string) => call<string[]>("menus_marcos", { raiz }),
  /** How a menu would look with these choices: a picture of the game's screen. Nothing is kept. */
  menuPreview: (raiz: string, menus: Menus, cual: MenuScreen) => call<string>("menus_vista", { raiz, menus, cual }),
  /** What the game would show wrong with these words. */
  checkMenus: (raiz: string, menus: Menus) => call<MenuIssue[]>("menus_mirar", { raiz, menus }),
  /** The game's own screens with these colours; `null`, all of them. */
  menuRooms: (raiz: string, menus: Menus, cuales: MenuRoom[] | null) => call<{ id: MenuRoom; pictures: string[] }[]>("menus_pantallas", { raiz, menus, cuales }),
  /** Returns what was kept: what is just as the game has it is not the person's. */
  saveMenus: (raiz: string, menus: Menus) => call<Menus>("menus_guardar", { raiz, menus }),
  build: (raiz: string) => call<BuildResult>("compilar", { raiz }),
  test: (raiz: string) => call<PlayResult>("probar", { raiz }),
  version: () => call<Version>("version_ver"),
  newVersion: () => call<NewVersion | null>("version_buscar"),
  /** Forge closes and opens again when it is in its place. */
  putNewVersion: () => call<void>("version_poner"),
  /** `situacion`: the moment of the game it starts in; without it, the beginning. */
  testHere: (raiz: string, mapa: string, x: number, y: number, situacion: Moment | null = null) =>
    call<PlayResult>("probar_aqui", { raiz, mapa, x, y, situacion }),
  /** The moments kept for «Probar aquí», and what there is to make one with. */
  moments: (raiz: string) => call<MomentsView>("situaciones_ver", { raiz }),
  /** One with the same name is changed for it. Gives back all of them. */
  saveMoment: (raiz: string, situacion: NamedMoment) => call<NamedMoment[]>("situacion_guardar", { raiz, situacion }),
  removeMoment: (raiz: string, id: string) => call<NamedMoment[]>("situacion_quitar", { raiz, id }),
  exportBps: (raiz: string, destino: string, permitirBaseDesconocida: boolean) =>
    call<{ compilacion: BuildResult; parche: ExportResult | null }>("exportar", { raiz, destino, permitirBaseDesconocida }),
  /** Every copy of the project, with what has changed since each. */
  copies: (raiz: string) => call<CopiesView>("copias_ver", { raiz }),
  saveCopy: (raiz: string, nombre: string) => call<ProjectCopy>("copia_guardar", { raiz, nombre }),
  /** The project has just been opened: keeps what has changed since the last copy, if anything has. */
  copyOnOpen: (raiz: string) => call<ProjectCopy | null>("copia_al_abrir", { raiz }),
  copyChanges: (raiz: string, copia: string) => call<ChangedThing[]>("copia_cambios", { raiz, copia }),
  /** After this the project has to be opened again ({@link LOOK_AGAIN}): nothing on screen is as it was. */
  goBack: (raiz: string, copia: string) => call<CameBack>("copia_volver", { raiz, copia }),
  nameCopy: (raiz: string, copia: string, nombre: string) => call<void>("copia_nombrar", { raiz, copia, nombre }),
  removeCopy: (raiz: string, copia: string) => call<void>("copia_borrar", { raiz, copia }),
  packPlan: (raiz: string) => call<PackPlan>("proyecto_archivo_plan", { raiz }),
  /** `sueltos`: with what there is in its folder that is not of the game. */
  packSave: (raiz: string, destino: string, sueltos: boolean) => call<PackedProject>("proyecto_archivo_guardar", { raiz, destino, sueltos }),
  packLook: (archivo: string) => call<PackFound>("proyecto_archivo_ver", { archivo }),
  /** Downloads the engine it was made with and puts what is in the file on top. */
  packOpen: (archivo: string, nombre: string) => opened(call<Project>("proyecto_archivo_abrir", { archivo, nombre })),
};

/** Live log lines from long tasks (download, build, setup). */
export function onLog(handler: (line: string) => void): Promise<UnlistenFn> {
  if (!inTauri) return Promise.resolve(() => {});
  return listen<string>("registro", (e) => handler(e.payload));
}

/** How a long task goes. Without `va`, it has ended. */
export interface Going {
  tarea: Task;
  /** The project it is for, if it is for one that is open. */
  raiz?: string | null;
  va: Progress | null;
}
export function onProgress(handler: (p: Going) => void): Promise<UnlistenFn> {
  if (!inTauri) return Promise.resolve(onMockProgress(handler));
  return listen<Going>("progreso", (e) => handler(e.payload));
}

/** How much of the new version of Forge has been downloaded. */
export function onVersionProgress(handler: (p: { bytes: number; total: number | null }) => void): Promise<UnlistenFn> {
  if (!inTauri) return Promise.resolve(() => {});
  return listen<{ bytes: number; total: number | null }>("version_progreso", (e) => handler(e.payload));
}

export function isForgeError(e: unknown): e is ForgeError {
  return typeof e === "object" && e !== null && "code" in e;
}
