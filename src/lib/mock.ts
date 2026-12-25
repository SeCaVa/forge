// Browser-only stand-in for the Rust side, used by `npm run dev` and tests.
// It never contains game graphics: maps and tiles are plain coloured shapes.

import type { Cover, DexOrder, DexOrderView, LogoFit, MenuRoom, Menus, MenuWord, Monster, OwnNew, PictureFit, PlaceChange } from "./api";
import { GAME_COVER } from "./cover";
import { dataHandlers } from "./mockData";
import { baseHandlers } from "./mockBase";
import { crowdedLines, MORE_WORDS, room, ROOMS, wordyScreen } from "./mockMenus";
import { drawingHandlers } from "./mockDrawings";
import { soundHandlers } from "./mockSound";
import { movieHandlers } from "./mockMovies";
import { worldHandlers } from "./mockWorld";
import { play } from "./mockProgress";

const settings = {
  emulator_path: null,
  base_rom_emerald: null,
  base_rom_firered: null,
  wsl_distro: null,
  projects_dir: null,
  recent: [{ name: "Mi aventura en Hoenn", root: "/home/ana/forge-proyectos/mi-aventura-en-hoenn" }],
  no_look_for_versions: false,
};

const project = {
  root: "/home/ana/forge-proyectos/mi-aventura-en-hoenn",
  manifest: {
    format: 1,
    name: "Mi aventura en Hoenn",
    game: "emerald",
    engine: { repo: "https://github.com/SeCaVa/pokeemerald-expansion-castellano", tag: "v0.3" },
  },
  base: "castellano",
};

const ENGINES = {
  castellano: project.manifest.engine,
  ingles: { repo: "https://github.com/rh-hideout/pokeemerald-expansion", tag: "expansion/1.18.0" },
};

const upper = (name: string) => name.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toUpperCase();

// Made-up tiles in plain colours. [number, colour, shape, how the maps usually have it]
// "floor" lets the player through, "wall" stops them, "door" can lead to another map.
type Shape = "plain" | "dots" | "tree" | "waves" | "rock" | "door" | "bricks" | "roof" | "window" | "sign" | "fence" | "stairs" | "mat" | "table";
type Kind = "floor" | "wall" | "door" | "water" | "unused";
const TILES: [number, string, Shape, Kind][] = [
  [0, "#101418", "plain", "unused"],
  [1, "#7fbf7f", "plain", "floor"],
  [2, "#8fcf8f", "plain", "floor"],
  [3, "#7fbf7f", "dots", "floor"],
  [4, "#7fbf7f", "tree", "wall"],
  [5, "#e3cf9a", "plain", "floor"],
  [6, "#5a9be0", "waves", "water"],
  [7, "#7fbf7f", "rock", "wall"],
  [8, "#c9b79c", "door", "door"],
  [9, "#c9b79c", "bricks", "wall"],
  [10, "#b5483c", "roof", "wall"],
  [11, "#c9b79c", "window", "wall"],
  [12, "#7fbf7f", "sign", "wall"],
  [13, "#7fbf7f", "fence", "wall"],
  [14, "#8d8d99", "stairs", "door"],
  [15, "#101418", "plain", "unused"],
  [16, "#e9dcc0", "plain", "floor"],
  [17, "#a9a3b8", "bricks", "wall"],
  [18, "#b5483c", "mat", "door"],
  [19, "#e9dcc0", "table", "wall"],
  [20, "#c8a2c8", "dots", "floor"],
  [512, "#8fcf8f", "dots", "floor"],
  [513, "#7fbf7f", "fence", "wall"],
  [514, "#5a9be0", "plain", "water"],
];
const tileAt = new Map(TILES.map((t, i) => [t[0], i]));
const ATTR: Record<Kind, number> = { floor: 0x3000, wall: 0x0400, door: 0x3000, water: 0x1000, unused: 0x3000 };
const block = (id: number) => id | ATTR[TILES[tileAt.get(id) ?? 0][3]];

// The person's own images: each square of one is a tile of its own, numbered from 600.
// Tiles 512 to 599 are the ones of the place, which a map loses when it takes the person's.
const OWN_FIRST = 600;
const OWN_SET = "gTileset_ForgeGeneral";
interface OwnSquare {
  picture: HTMLCanvasElement;
  door: boolean;
  /** The whole block, as the person said it is painted. */
  block: number;
}
const ownSquares: OwnSquare[] = [];
type MockPiece = { width: number; height: number; blocks: number[]; door: boolean; local: boolean; times: number; mine: string; id: string };
const ownPieces: MockPiece[] = [];
/** What each one was made from, by its `id`. */
const ownAnswers: Record<string, OwnNew> = {};
/** The person's groups. Here all of them have the same pieces. */
const ownGroups: { id: string; titulo: string | null; todo: boolean; con: string[] }[] = [{ id: "ForgeGeneral", titulo: null, todo: false, con: [] }];
let ownMade = 0;
const ofPlace = (b: number) => (b & 0x3ff) >= 512 && (b & 0x3ff) < OWN_FIRST;
const isDoor = (id: number) => (id >= OWN_FIRST ? (ownSquares[id - OWN_FIRST]?.door ?? false) : TILES[tileAt.get(id) ?? 0][3] === "door");

const ownPiece = (id: unknown) => {
  const found = ownPieces.find((p) => p.id === id);
  if (!found) throw { code: "tiles_piece_gone", detail: String(id) };
  return found;
};
/** The first square of each whole copy of a piece on a drawing. */
const copies = (l: Layout, p: MockPiece) =>
  l.blocks.flatMap((_, at) => (p.blocks.every((b, i) => b < 0 || l.blocks[at + Math.floor(i / p.width) * l.w + (i % p.width)] === b) ? [at] : []));
/** Puts a piece on a drawing, or floor where `of` was. */
const stand = (l: Layout, of: MockPiece, at: number, piece: MockPiece | null) =>
  of.blocks.forEach((b, i) => {
    const k = at + Math.floor(i / of.width) * l.w + (i % of.width);
    if (b >= 0 && k >= 0 && k < l.blocks.length) l.blocks[k] = piece ? b : block(1);
  });

/** A picked image on the map's squares: centred, standing on the bottom. With several poses side by side, the first one. */
async function onSquares(data: string, poses = 1) {
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject({ code: "tiles_image_bad", detail: "" });
    img.src = data;
  });
  if (img.naturalWidth % poses) throw { code: "tiles_strip", detail: "" };
  const wide = img.naturalWidth / poses;
  const [width, height] = [Math.ceil(wide / 16), Math.ceil(img.naturalHeight / 16)];
  if (width > 16 || height > 16) throw { code: "tiles_image_big", detail: `${img.naturalWidth}×${img.naturalHeight}` };
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [width * 16, height * 16];
  const g = canvas.getContext("2d")!;
  const [dx, dy] = [Math.floor((width * 16 - wide) / 2), height * 16 - img.naturalHeight];
  g.drawImage(img, 0, 0, wide, img.naturalHeight, dx, dy, wide, img.naturalHeight);
  const cells = Array.from({ length: width * height }, (_, i) => {
    const px = g.getImageData((i % width) * 16, Math.floor(i / width) * 16, 16, 16).data;
    return Number(px.some((v, k) => k % 4 === 3 && v >= 128));
  });
  if (!cells.includes(1)) throw { code: "tiles_image_empty", detail: "" };
  if (poses === 1) return { canvas, width, height, cells, strip: null };
  const all = document.createElement("canvas");
  [all.width, all.height] = [width * 16 * poses, height * 16];
  for (let n = 0; n < poses; n++) all.getContext("2d")!.drawImage(img, n * wide, 0, wide, img.naturalHeight, n * width * 16 + dx, dy, wide, img.naturalHeight);
  return { canvas, width, height, cells, strip: all.toDataURL() };
}

function drawTile(g: CanvasRenderingContext2D, x: number, y: number, id: number) {
  if (id >= OWN_FIRST) {
    g.fillStyle = TILES[1][1];
    g.fillRect(x, y, 16, 16);
    const own = ownSquares[id - OWN_FIRST];
    if (own) g.drawImage(own.picture, x, y);
    return;
  }
  const [, colour, shape] = TILES[tileAt.get(id) ?? 0];
  g.fillStyle = colour;
  g.fillRect(x, y, 16, 16);
  const box = (c: string, bx: number, by: number, w: number, h: number) => {
    g.fillStyle = c;
    g.fillRect(x + bx, y + by, w, h);
  };
  if (shape === "dots") for (const [dx, dy] of [[3, 4], [10, 3], [6, 10], [12, 12]]) box("#fff5", dx, dy, 2, 2);
  if (shape === "tree") (box("#2f6b3a", 2, 1, 12, 11), box("#6b4a2f", 6, 12, 4, 4));
  if (shape === "waves") (box("#fff6", 2, 4, 6, 1), box("#fff6", 9, 10, 5, 1));
  if (shape === "rock") box("#8d8d99", 3, 4, 10, 9);
  if (shape === "door") (box("#6b4a2f", 3, 2, 10, 14), box("#f2c14e", 10, 9, 2, 2));
  if (shape === "bricks") (box("#0002", 0, 7, 16, 1), box("#0002", 7, 0, 1, 7), box("#0002", 3, 8, 1, 8), box("#0002", 11, 8, 1, 8));
  if (shape === "roof") (box("#0003", 0, 5, 16, 1), box("#0003", 0, 11, 16, 1));
  if (shape === "window") (box("#0002", 0, 7, 16, 1), box("#9fd3f0", 4, 3, 8, 8));
  if (shape === "sign") (box("#e9dcc0", 2, 3, 12, 7), box("#6b4a2f", 7, 10, 2, 5));
  if (shape === "fence") (box("#e9dcc0", 0, 6, 16, 2), box("#e9dcc0", 2, 3, 2, 10), box("#e9dcc0", 11, 3, 2, 10));
  if (shape === "stairs") for (const sy of [2, 6, 10, 14]) box("#0004", 1, sy, 14, 1);
  if (shape === "mat") box("#f2c14e", 2, 10, 12, 4);
  if (shape === "table") box("#6b4a2f", 1, 3, 14, 10);
}

function picture(w: number, h: number, ids: number[]): string {
  const c = document.createElement("canvas");
  c.width = w * 16;
  c.height = h * 16;
  const g = c.getContext("2d");
  if (g) ids.forEach((id, i) => drawTile(g, (i % w) * 16, Math.floor(i / w) * 16, id));
  return c.toDataURL();
}

interface Layout {
  w: number;
  h: number;
  blocks: number[];
  tilesets: [string, string];
  /** The person's group it is drawn with. */
  group?: string;
  /** The square that is chosen for what goes around it. */
  border?: number;
  /** What it had before it took the person's graphics, and what was left of it then. */
  before?: { blocks: number[]; left: number[]; tilesets: [string, string] };
}

function outdoor(): Layout {
  const [w, h] = [20, 20];
  const ids: number[] = Array.from({ length: w * h }, (_, i) => {
    const [x, y] = [i % w, Math.floor(i / w)];
    if (x === 0 || y === 0 || x === w - 1 || y === h - 1) return 4;
    return (x + y) % 2 ? 2 : 1;
  });
  const put = (x: number, y: number, id: number) => (ids[y * w + x] = id);
  for (const hx of [4, 13]) {
    [10, 10, 10].forEach((id, i) => put(hx + i, 6, id));
    [9, 11, 9].forEach((id, i) => put(hx + i, 7, id));
    [9, 8, 9].forEach((id, i) => put(hx + i, 8, id));
    for (let y = 9; y <= 12; y++) put(hx + 1, y, 5);
  }
  for (let x = 5; x <= 14; x++) put(x, 12, 5);
  put(15, 13, 12);
  return { w, h, blocks: ids.map(block), tilesets: ["gTileset_General", "gTileset_Petalburg"] };
}

function indoor(): Layout {
  const [w, h] = [11, 9];
  const ids: number[] = Array.from({ length: w * h }, (_, i) => (i < w ? 17 : 16));
  ids[(h - 1) * w + 8] = ids[(h - 1) * w + 9] = 18;
  ids[3 * w + 4] = ids[3 * w + 5] = 19;
  return { w, h, blocks: ids.map(block), tilesets: ["gTileset_Building", "gTileset_BrendansMaysHouse"] };
}

const layouts: Record<string, Layout> = { LAYOUT_HOUSE1: indoor() };

const mapList: { group: string; name: string; id: string; layout: string; region: string | null; place?: string; own?: boolean; title?: string | null }[] = [
  { group: "TownsAndRoutes", name: "LittlerootTown", id: "MAP_LITTLEROOT_TOWN", layout: "LAYOUT_LITTLEROOT_TOWN", region: "REGION_HOENN", place: "Villa Raíz" },
  { group: "TownsAndRoutes", name: "OldaleTown", id: "MAP_OLDALE_TOWN", layout: "LAYOUT_OLDALE_TOWN", region: "REGION_HOENN", place: "Pueblo Escaso" },
  { group: "TownsAndRoutes", name: "Route101", id: "MAP_ROUTE101", layout: "LAYOUT_ROUTE101", region: "REGION_HOENN", place: "Ruta 101" },
  // Two houses drawn from one layout, as the games do with their Pokémon Centers.
  { group: "IndoorLittleroot", name: "LittlerootTown_BrendansHouse_1F", id: "MAP_LITTLEROOT_TOWN_BRENDANS_HOUSE_1F", layout: "LAYOUT_HOUSE1", region: null, place: "Villa Raíz" },
  { group: "IndoorLittleroot", name: "LittlerootTown_MaysHouse_1F", id: "MAP_LITTLEROOT_TOWN_MAYS_HOUSE_1F", layout: "LAYOUT_HOUSE1", region: null, place: "Villa Raíz" },
];

const entry = (name: unknown) => mapList.find((e) => e.name === name);
const layoutOf = (name: unknown): Layout => {
  const id = entry(name)?.layout ?? "";
  return (layouts[id] ??= outdoor());
};

const scenes: Record<string, unknown> = {};
const warps: Record<string, unknown> = {};
const links: Record<string, unknown> = {};

interface Spot {
  kind: string;
  x: number;
  y: number;
  label: string;
}

/** What the game itself has on each map: a person, and outdoors a door and a sign. */
const fixed: Record<string, Spot[]> = {};
function fixedOf(name: string): Spot[] {
  const indoor = layoutOf(name).tilesets[0] === "gTileset_Building";
  return (fixed[name] ??= indoor
    ? [{ kind: "npc", x: 3, y: 4, label: "OBJ_EVENT_GFX_TWIN" }]
    : [
        { kind: "npc", x: 16, y: 10, label: "OBJ_EVENT_GFX_TWIN" },
        { kind: "warp", x: 14, y: 8, label: "MAP_LITTLEROOT_TOWN_MAYS_HOUSE_1F" },
        { kind: "sign", x: 15, y: 13, label: "LittlerootTown_EventScript_TownSign" },
      ]);
}

interface MockThing {
  id: string;
  x: number;
  y: number;
  does?: { kind: string; text?: string; item?: string; hidden?: boolean } | null;
  painted?: { was: number; now: number } | null;
}

const thingsOf = (name: string) => (scenes[name] as { things?: MockThing[] } | undefined)?.things ?? [];

/** The scenes of a map with other things, which its file only names when there are any. */
function keepThings(name: string, things: MockThing[]) {
  const { things: _, ...rest } = (scenes[name] as { format: number; npcs: unknown[]; things?: unknown }) ?? { format: 1, npcs: [] };
  scenes[name] = things.length > 0 ? { ...rest, things } : rest;
  return structuredClone(scenes[name]);
}

/** How many of the things of every map can only be taken once, hidden or not. */
const takenOnce = (hidden: boolean) =>
  Object.keys(scenes)
    .flatMap(thingsOf)
    .filter((it) => it.does?.kind === "item" && !!it.does.hidden === hidden).length;

interface Change {
  up: number;
  down: number;
  left: number;
  right: number;
}

/** What taking away a map does, with the rules of the real thing. */
function removePlan(name: string) {
  const me = entry(name);
  if (!me) throw { code: "map_file_missing", detail: name };
  if (!me.own) throw { code: "map_not_own", detail: name };
  const others = (of: Record<string, unknown>, leads: (e: Record<string, unknown>) => boolean) =>
    mapList.filter((m) => m !== me && ((of[m.name] ?? []) as Record<string, unknown>[]).some(leads)).map((m) => m.name);
  return {
    blocked: newGame.start?.map === name ? "start" : null,
    leads: [],
    doors: others(warps, (w) => w.dest_map === me.id),
    neighbours: others(links, (c) => c.map === me.id),
    chapter: story.chapters.find((c) => c.places.includes(name))?.name ?? null,
  };
}

/** What a change of size does to a map, with the rules of the real thing. */
function resizePlan(name: string, c: Change) {
  const l = layoutOf(name);
  const [w, h] = [l.w + c.left + c.right, l.h + c.up + c.down];
  const inside = (x: number, y: number, mw: number, mh: number) => x >= 0 && y >= 0 && x < mw && y < mh;
  const cuts = (e: { x: number; y: number }) => inside(e.x, e.y, l.w, l.h) && !inside(e.x + c.left, e.y + c.up, w, h);
  const npcs = ((scenes[name] as { npcs?: { id: string; x: number; y: number }[] } | undefined)?.npcs ?? []).filter(cuts);
  const game = fixedOf(name).filter(cuts);
  const mine = ((warps[name] ?? []) as { x: number; y: number }[]).filter(cuts);
  const people = [
    ...npcs.map((n) => ({ kind: "person", x: n.x, y: n.y, name: n.id })),
    ...thingsOf(name).filter(cuts).map((it) => ({ kind: it.does ? `own_${it.does.kind}` : "own_look", x: it.x, y: it.y, name: it.does?.text ?? it.does?.item ?? "" })),
    ...game.filter((e) => e.kind === "npc").map((e) => ({ kind: "game_person", x: e.x, y: e.y, name: "" })),
  ];
  const removed = [
    ...[...game.filter((e) => e.kind === "warp"), ...mine].map((e) => ({ kind: "door", x: e.x, y: e.y, name: "" })),
    ...game.filter((e) => e.kind === "sign").map((e) => ({ kind: "sign", x: e.x, y: e.y, name: "" })),
  ];
  const start = newGame.start?.map === name && cuts(newGame.start);
  const blocked =
    w < 1 || h < 1 ? "too_small" : (w + 15) * (h + 14) > 0x2800 || w > 255 || h > 255 ? "too_big" : people.length ? "people" : start ? "start" : null;
  return { plan: { width: w, height: h, blocked, people, removed, moves_original: (c.left !== 0 || c.up !== 0) && name.length > 0 && !made.has(name) }, cuts };
}

/** Maps made in this session with «Mapa nuevo». */
const made = new Set<string>();

const choices = (prefix: string, names: string[]) =>
  names.map((n) => ({ id: `${prefix}${n.toUpperCase().replace(/[^A-Z0-9]+/g, "_")}`, name: n }));

const gameData = {
  items: choices("ITEM_", ["Potion", "Super Potion", "Poke Ball", "Great Ball", "Antidote", "Rare Candy"]).map((c, i) => ({
    ...c,
    name: ["Poción", "Superpoción", "Poké Ball", "Super Ball", "Antídoto", "Caramelo Raro"][i],
    english: c.name,
  })),
  species: choices("SPECIES_", ["Treecko", "Torchic", "Mudkip", "Zigzagoon", "Wurmple", "Ralts"]),
  trainers: choices("TRAINER_", ["Roxanne 1", "Brawly 1", "Calvin 1"]),
  music: choices("MUS_", ["Littleroot", "Oldale", "Encounter Twins"]),
  sounds: choices("SE_", ["Pin", "Ding Dong", "Door"]),
  sprites: choices("OBJ_EVENT_GFX_", ["Boy 1", "Girl 1", "Twin", "Old Man", "Nurse"]),
};

// Plain coloured figures: the mock never carries game graphics.
function figure(seed: number): string {
  const c = document.createElement("canvas");
  c.width = 16;
  c.height = 32;
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = `hsl(${(seed * 67) % 360} 60% 55%)`;
    g.fillRect(3, 14, 10, 16);
    g.fillStyle = "#f2c9a0";
    g.fillRect(4, 4, 8, 9);
  }
  return c.toDataURL();
}

/** A made-up badge: a coloured diamond. */
function badgePicture(n: number): string {
  const c = document.createElement("canvas");
  c.width = c.height = 16;
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = `hsl(${n * 45} 65% 50%)`;
    for (let y = 0; y < 14; y++) g.fillRect(8 - Math.min(y, 13 - y), y + 1, 2 * Math.min(y, 13 - y), 1);
  }
  return c.toDataURL();
}

// The story in chapters, and what a trainer of the author's can be made with: made-up pictures and words.
let story: { format: number; chapters: { id: string; name: string; note: string; places: string[] }[] } = { format: 1, chapters: [] };
const TRAINER_ROOM = 9;
const FREE_MARKS = 245;
const HIDDEN_MARKS = 120;
const trainerPics = [
  { id: "TRAINER_PIC_CHICO", name: "Chico", class: "TRAINER_CLASS_JOVEN", other_game: false },
  { id: "TRAINER_PIC_CHICA", name: "Chica", class: "TRAINER_CLASS_JOVEN", other_game: false },
  { id: "TRAINER_PIC_MONTANERO", name: "Montañero", class: "TRAINER_CLASS_MONTANERO", other_game: false },
  { id: "TRAINER_PIC_SABIA", name: "Sabia", class: null, other_game: false },
];
const trainerClasses = [
  { id: "TRAINER_CLASS_JOVEN", name: "JOVEN" },
  { id: "TRAINER_CLASS_MONTANERO", name: "MONTAÑERO" },
  { id: "TRAINER_CLASS_EXPERTA", name: "EXPERTA" },
];

function trainerFigure(seed: number): string {
  const c = document.createElement("canvas");
  c.width = c.height = 64;
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = `hsl(${(seed * 83 + 20) % 360} 55% 50%)`;
    g.fillRect(18, 28, 28, 32);
    g.fillStyle = "#f2c9a0";
    g.fillRect(22, 8, 20, 20);
    g.fillStyle = "#303030";
    g.fillRect(26, 16, 3, 3);
    g.fillRect(35, 16, 3, 3);
  }
  return c.toDataURL();
}

/** A made-up creature: a round body with ears, of the colour of `hue`, seen from the front or from behind. */
function creature(hue: number, behind = false, side = 64): string {
  const c = document.createElement("canvas");
  c.width = c.height = side;
  const g = c.getContext("2d");
  if (g) {
    g.scale(side / 64, side / 64);
    g.fillStyle = `hsl(${hue} 60% 45%)`;
    for (const [x, y, w, h] of [
      [14, 26, 36, 30],
      [16, 14, 8, 14],
      [40, 14, 8, 14],
      [18, 56, 8, 6],
      [38, 56, 8, 6],
    ])
      g.fillRect(x, y, w, h);
    g.fillStyle = behind ? `hsl(${hue} 60% 32%)` : "#202020";
    for (const x of behind ? [30] : [22, 38]) g.fillRect(x, 34, 5, 5);
  }
  return c.toDataURL();
}

const MON_TYPES = ["Normal", "Fire", "Water", "Grass", "Electric", "Rock", "Fairy"].map((n, i) => ({
  id: `TYPE_${n.toUpperCase()}`,
  name: ["Normal", "Fuego", "Agua", "Planta", "Eléctrico", "Roca", "Hada"][i],
}));
const monHue = (species: string) => (Math.max(0, gameData.species.findIndex((c) => c.id === species)) * 57 + 100) % 360;
const monSeen = (hue: number, shiny: number) => ({ front: creature(hue), back: creature(hue, true), shiny: creature(shiny), icon: creature(hue, false, 32) });
const monShown = (hue: number) => ({
  seen: monSeen(hue, hue + 40),
  tints: Array.from({ length: 11 }, (_, i) => (i + 1) * 30).map((turn) => ({ turn, front: creature(hue + turn), back: creature(hue + turn, true), icon: creature(hue + turn, false, 32) })),
  notes: { smaller: false, fewer_colours: false, solid: false },
});
const monModel = (species: string) => ({
  types: [MON_TYPES[1 + (monHue(species) % 5)].id],
  stats: [45, 50, 40, 60, 50, 65],
  abilities: ["ABILITY_A", "ABILITY_NONE", "ABILITY_B"],
  moves: [
    { level: 1, move: "MOVE_A" },
    { level: 5, move: "MOVE_B" },
    { level: 12, move: "MOVE_C" },
  ],
  dex: { category: "Inventado", height: 5, weight: 60, text: "Un texto de prueba que no es del juego." },
  evolves: [],
});
// The wild Pokémon: a place with grass and one with nothing, and what the person changes.
type MockZone = { rate: number; lists: { species: string; min: number; max: number; common: number }[][] };
const WILD_RATES: Record<string, number[][]> = {
  land: [[20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1]],
  water: [[60, 30, 5, 4, 1]],
  fishing: [[70, 30], [60, 20, 20], [40, 40, 15, 4, 1]],
  rocks: [[60, 30, 5, 4, 1]],
};
const ownWild: Record<string, Record<string, MockZone>> = {};
/** Near what the engine would do: here the places are not shared out. */
const mockShares = (common: number[]) => {
  const weights = common.map((c) => [1, 4, 10, 20, 40][c - 1]);
  const all = weights.reduce((a, b) => a + b, 0);
  return weights.map((w) => Math.round((w * 100) / all));
};
const sharesOf = (z: MockZone) => z.lists.map((l) => mockShares(l.map((r) => r.common)));
function mockWild(map: string) {
  const some = gameData.species.slice(0, 3).map((c, i) => ({ species: c.id, min: 2 + i, max: 3 + i, common: 5 - i }));
  const kinds = (["land", "water", "fishing", "rocks"] as const).map((kind) => {
    const has = kind === "land" && map !== "PuebloPrueba";
    const game: MockZone = { rate: has ? 20 : 0, lists: WILD_RATES[kind].map(() => (has ? some : [])) };
    const own = ownWild[map]?.[kind] ?? null;
    return { kind, spots: has ? 40 : 0, floor: false, rates: WILD_RATES[kind], game, game_shares: sharesOf(game), own, own_shares: own ? sharesOf(own) : [] };
  });
  return { closed: null, kinds };
}
// What a place is like: they all share one of two names.
type MockPlace = { id: string; name: string; own: boolean; frame: string | null };
const mockPlaces: MockPlace[] = [
  { id: "MAPSEC_A", name: "Pueblo Prueba", own: false, frame: "wood" },
  { id: "MAPSEC_B", name: "Ruta de prueba", own: false, frame: "stone" },
];
const plainPlace = { place: "MAPSEC_A", sign: true, near: null as string | null, music: "MUS_LITTLEROOT", weather: "WEATHER_SUNNY", bike: true, escape: false, dark: false };
const ownPlaces: Record<string, typeof plainPlace> = {};
function mockPlace(map: string) {
  const p = ownPlaces[map] ?? plainPlace;
  const its = mockPlaces.find((m) => m.id === p.place)!;
  return {
    ...p,
    name: its.name,
    same: mapList.map((m) => m.name).filter((n) => n !== map && (ownPlaces[n] ?? plainPlace).place === p.place),
    frame: its.frame,
    frames: ["wood", "marble", "stone", "brick", "underwater", "stone2"],
    new_frame: "wood",
    weathers: ["WEATHER_SUNNY", "WEATHER_SHADE", "WEATHER_RAIN", "WEATHER_SNOW", "WEATHER_NONE"],
    changed: map in ownPlaces,
    place_changed: false,
    places: mockPlaces,
    free: 43,
    name_length: 16,
  };
}
function mockSign(text: string, frame: string): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [96, 40];
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = { wood: "#c98d4f", marble: "#b9c796", stone: "#a9a2b8", brick: "#c8703a", underwater: "#5cc9b0", stone2: "#7f9cc9" }[frame] ?? "#888";
    g.fillRect(0, 2, 96, 36);
    g.fillStyle = "#fff";
    g.font = "9px sans-serif";
    g.textAlign = "center";
    g.fillText(text, 48, 23, 84);
  }
  return c.toDataURL();
}
const wildUses = (species: string) => Object.values(ownWild).filter((kinds) => JSON.stringify(kinds).includes(`"${species}"`)).length;

const monKit = {
  available: true,
  bases: gameData.species.map((c) => c.id),
  types: MON_TYPES,
  moves: ["Golpe", "Chispa", "Brisa", "Siesta"].map((name, i) => ({
    id: `MOVE_${"ABCD"[i]}`,
    name,
    type: MON_TYPES[i].id,
    power: i === 3 ? 0 : 40 + i * 10,
    category: ["physical", "special", "special", "status"][i],
  })),
  abilities: ["Valiente", "Tranquilo", "Veloz"].map((name, i) => ({ id: `ABILITY_${"ABC"[i]}`, name, text: "Lo que hace esta habilidad de prueba." })),
  stones: ["ITEM_RARE_CANDY"],
};
type MockMon = { id: string; slot: number; name: string; base: string; look: { kind: string; turn?: number; shiny?: number; back?: boolean }; hand?: Monster["hand"]; motion?: Monster["motion"]; evolves?: Monster["evolves"] };
let mons: MockMon[] = [];
/** The person's own Pokémon go first in the list of all of them. */
const monNames = () => {
  const others = gameData.species.filter((c) => !c.id.startsWith("SPECIES_FORGE_"));
  gameData.species = [...mons.map((m) => ({ id: `SPECIES_FORGE_${m.id}`, name: m.name })), ...others];
};
const monFace = (m: MockMon) => {
  const hue = m.look.kind === "own" ? 0 : monHue(m.base) + (m.look.turn ?? 0);
  return monSeen(hue, hue + (m.look.shiny ?? 40));
};

/** The order of the Pokédex, and a proposal much like the core's: the ones to begin with, who is met and the rest. */
let dexOrder: DexOrder = { kind: "game", list: [] };
const mockDexOrder = (): DexOrderView => {
  const own = mons.map((m) => `SPECIES_FORGE_${m.id}`);
  const theirs = gameData.species.map((c) => c.id).filter((id) => !id.startsWith("SPECIES_FORGE_"));
  const first = newGame.first_mon as { species: string } | null;
  const starters = [...(first ? [first.species] : []), ...(newGame.start ? [] : ["SPECIES_TREECKO", "SPECIES_MUDKIP", "SPECIES_TORCHIC"])];
  const wild = Object.values(ownWild).flatMap((kinds) => Object.values(kinds).flatMap((zone) => zone.lists.flat().map((r) => r.species)));
  const met = [...new Set([...starters, ...wild])];
  const only = [...new Set([...met, ...own])];
  const list = dexOrder.list.filter((id) => own.includes(id) || theirs.includes(id));
  return structuredClone({
    available: true,
    order: { ...dexOrder, list: dexOrder.kind === "game" ? [] : [...new Set([...list, ...own])] },
    proposed: { mine_first: only.filter((id) => own.includes(id)), only },
    game: theirs,
    choices: theirs,
    met: met.filter((id) => theirs.includes(id)),
    asked: [],
  });
};

/** Rough stand-in for the game's line breaking (34 characters per line). */
function preview(text: string) {
  const boxes = text
    .trim()
    .split(/\n\s*\n/)
    .filter(Boolean)
    .map((para) => {
      const lines: string[] = [];
      let line = "";
      for (const w of para.split(/\s+/)) {
        if (line && (line + " " + w).length > 34) {
          lines.push(line);
          line = w;
        } else line = line ? `${line} ${w}` : w;
      }
      if (line) lines.push(line);
      return lines;
    });
  const width = Math.max(0, ...boxes.flat().map((l) => l.replace("{JUGADOR}", "1234567").length * 6));
  return { boxes, bad_char: /[<>#~$]/.exec(text)?.[0] ?? null, bytes: text.length + 1, max_bytes: 900, width };
}

// A made-up speech: the mock never carries the game's own texts.
const speech = [
  ["welcome", "Hello! Sorry for the wait.\n\nWelcome to this sample world!\n\nPeople call me the PROFESSOR."],
  ["pokemon", "This is one of the creatures of this world."],
  ["world", "People and creatures live together here.\n\nI study them. That is what I do."],
  ["and_you", "And you are?"],
  ["boy_or_girl", "Are you a boy? Or are you a girl?"],
  ["boy", "BOY"],
  ["girl", "GIRL"],
  ["your_name", "All right. What is your name?"],
  ["so_its", "So it is {JUGADOR}?"],
  ["youre", "Ah, okay!\n\nYou are {JUGADOR}, the one who is moving here."],
  ["ready", "Are you ready?\n\nYour own adventure is about to begin.\n\nSee you later!"],
].map(([id, game]) => ({ id, game, max_width: id === "boy" || id === "girl" ? 40 : null }));

let newGame = { format: 1, start: null as { map: string; x: number; y: number } | null, money: null, running_shoes: false, first_mon: null, speech: {} as Record<string, string>, hero: null as { girl: boolean; name: string | null } | null };

let cover = GAME_COVER;
/** The images the person gave for the title screen. */
let coverLogo: string | null = null;
let coverPicture: string | null = null;
const LOGO_BOX = [182, 60];

// Made-up menus: the mock never carries the game's own words, colours or frames.
const menuWords: MenuWord[] = [
  ["continue", "main", "GO ON", 200],
  ["new_game", "main", "FRESH START", 200],
  ["option", "main", "SETTINGS", 200],
  ["mystery_gift", "main", "SURPRISE", 200],
  ["mystery_events", "main", "SURPRISE DAYS", 200],
  ["saved_player", "saved", "HERO", 44],
  ["saved_time", "saved", "CLOCK", 60],
  ["saved_pokedex", "saved", "BOOK", 72],
  ["saved_badges", "saved", "MEDALS", 88],
  ["pokedex", "pause", "BOOK", 48],
  ["pokemon", "pause", "TEAM", 48],
  ["bag", "pause", "PACK", 48],
  ["pokenav", "pause", "RADIO", 48],
  ["save", "pause", "KEEP", 48],
  ["pause_option", "pause", "SETTINGS", 48],
  ["exit", "pause", "LEAVE", 48],
].map(([id, group, game, max_width]): MenuWord => ({ id: id as string, group: group as MenuWord["group"], game: game as string, said: null, better: null, max_width: max_width as number, max_letters: null })).concat(MORE_WORDS);
const MENU_BACKDROP = "#7088d0";
const MENU_FRAMES = ["#4a5a78", "#b04848", "#3c8c5c", "#c08a2c", "#7a4ca0", "#2c8c9c"];
let menus: Menus = { format: 1, words: {}, backdrop: null, pokedex: "story", pokenav: "story", frame: null, text_speed: null, stereo: false, battle_set: false, no_battle_scene: false, tints: {} };

/** A made-up window frame, three tiles a side, see-through at the corners and in the middle. */
function menuFrame(colour: string): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [24, 24];
  const g = c.getContext("2d");
  if (g) {
    g.fillStyle = colour;
    g.fillRect(2, 2, 20, 20);
    g.fillStyle = "#ffffff";
    g.fillRect(5, 5, 14, 14);
    g.clearRect(8, 8, 8, 8);
  }
  return c.toDataURL("image/png");
}

/** A made-up picture of a menu, with the shape the game gives it. */
function menuScreen(m: Menus, which: string): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [240, 160];
  const g = c.getContext("2d");
  if (!g) return c.toDataURL("image/png");
  const word = (id: string) => m.words[id]?.trim() || menuWords.find((w) => w.id === id)?.game || "";
  const edge = MENU_FRAMES[((m.frame ?? 1) - 1) % MENU_FRAMES.length];
  const box = (x: number, y: number, w: number, h: number, dim: boolean) => {
    g.fillStyle = edge;
    g.fillRect(x - 8, y - 8, w + 16, h + 16);
    g.fillStyle = "#ffffff";
    g.fillRect(x - 3, y - 3, w + 6, h + 6);
    if (dim) {
      g.fillStyle = "rgba(0, 0, 0, 0.44)";
      g.fillRect(x - 8, y - 8, w + 16, h + 16);
    }
  };
  g.font = "10px monospace";
  g.textBaseline = "top";
  if (which !== "first" && which !== "pause") {
    wordyScreen(g, m, which);
    return c.toDataURL("image/png");
  }
  const write = (text: string, x: number, y: number, colour = "#606060") => {
    g.fillStyle = colour;
    g.fillText(text, x, y);
  };
  if (which === "pause") {
    const entries = [m.pokedex !== "never" && word("pokedex"), word("pokemon"), word("bag"), m.pokenav !== "never" && word("pokenav"), "ALEX", word("save"), word("pause_option"), word("exit")].filter((e): e is string => e !== false);
    box(176, 8, 56, entries.length * 16 + 16, false);
    write("▶", 176, 18);
    entries.forEach((e, i) => write(e, 184, 18 + i * 16));
  } else {
    g.fillStyle = m.backdrop ?? MENU_BACKDROP;
    g.fillRect(0, 0, 240, 160);
    box(16, 8, 208, 48, false);
    box(16, 72, 208, 16, true);
    box(16, 104, 208, 16, true);
    write(word("continue"), 16, 10);
    write(word("saved_player"), 16, 26, "#2080f8");
    write("ALEX", 92, 26, "#2080f8");
    write(word("saved_time"), 124, 26, "#2080f8");
    write("12:34", 194, 26, "#2080f8");
    if (m.pokedex !== "never") {
      write(word("saved_pokedex"), 16, 42, "#2080f8");
      write("25", 104, 42, "#2080f8");
    }
    write(word("saved_badges"), 124, 42, "#2080f8");
    write("3", 218, 42, "#2080f8");
    write(word("new_game"), 16, 74, "#404040");
    write(word("option"), 16, 106, "#404040");
  }
  return c.toDataURL("image/png");
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject({ code: "logo_bad", detail: "mock" });
    img.src = src;
  });
}

/** A made-up title screen: the mock never carries the game's graphics. */
async function titleScreen(chosen: Cover, logo: string | null, picture: string | null) {
  const words = chosen.start?.trim().toUpperCase() ?? "PULSA START";
  if (/[^A-ZÁÉÍÓÚÜÑ0-9 !¡?¿.,:'-]/.test(words)) throw { code: "cover_letter", detail: words };
  if (words.length > 20) throw { code: "cover_words_long", detail: `${words.length * 8}/160` };
  const c = document.createElement("canvas");
  [c.width, c.height] = [240, 160];
  const g = c.getContext("2d");
  let [fit, filled]: [LogoFit | null, PictureFit | null] = [null, null];
  if (g) {
    if (picture) {
      const img = await loadImage(picture);
      const [fw, fh] = [img.naturalWidth, img.naturalHeight];
      const k = Math.max(240 / fw, 160 / fh);
      g.imageSmoothingEnabled = k < 1;
      g.drawImage(img, 120 - (fw * k) / 2, 80 - (fh * k) / 2, fw * k, fh * k);
      filled = { from_width: fw, from_height: fh, cut: fw * 2 !== fh * 3, bigger: k > 1, fewer_colours: fw * fh > 240 };
    } else {
      const turn = chosen.back === "tint" ? chosen.tint : 0;
      g.fillStyle = `hsl(${220 + turn} 43% 11%)`;
      g.fillRect(0, 0, 240, 160);
      g.fillStyle = `hsl(${166 + turn} 56% 28%)`;
      for (let i = 0; i < 6; i++) g.fillRect(20 + i * 36, 84 + (i % 2) * 10, 28, 40);
    }
    g.textAlign = "center";
    if (logo) {
      const img = await loadImage(logo);
      const [fw, fh] = [img.naturalWidth, img.naturalHeight];
      const k = Math.min(1, LOGO_BOX[0] / fw, LOGO_BOX[1] / fh);
      const [w, h] = [Math.max(1, Math.round(fw * k)), Math.max(1, Math.round(fh * k))];
      g.drawImage(img, 120 - Math.floor(w / 2), 32 - Math.floor(h / 2), w, h);
      fit = { width: w, height: h, from_width: fw, from_height: fh, fewer_colours: false, solid: !/png/i.test(logo.slice(0, 20)), under_version: h > 36 };
    } else {
      g.fillStyle = "#f2c14e";
      g.font = "bold 30px sans-serif";
      g.fillText("JUEGO", 114, 42);
    }
    if (!chosen.hide_version) {
      g.fillStyle = "#7be0b0";
      g.font = "bold 11px sans-serif";
      g.fillText("VERSIÓN DE MUESTRA", 130, 70);
    }
    g.fillStyle = "#fff";
    g.font = "10px sans-serif";
    g.fillText(words, 128, 116);
    g.fillText("© Juego de muestra", 128, 154);
  }
  return { imagen: c.toDataURL(), fit, filled };
}

/** One of its images as it is shown, with nothing over it. */
async function coverAlone(image: string, logo: boolean): Promise<string> {
  const img = await loadImage(image);
  const [w, h] = [img.naturalWidth, img.naturalHeight];
  if (logo ? w <= LOGO_BOX[0] && h <= LOGO_BOX[1] : w === 240 && h === 160) return image;
  const c = document.createElement("canvas");
  const k = logo ? Math.min(LOGO_BOX[0] / w, LOGO_BOX[1] / h) : Math.max(240 / w, 160 / h);
  [c.width, c.height] = logo ? [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))] : [240, 160];
  c.getContext("2d")?.drawImage(img, (c.width - w * k) / 2, (c.height - h * k) / 2, w * k, h * k);
  return c.toDataURL();
}

/** The title screen with the images just picked, or else the ones given before. */
function titleWith(chosen: Cover, logo: string | null, picture: string | null) {
  const [mine, behind] = [chosen.own_logo ? (logo ?? coverLogo) : null, chosen.back === "mine" ? (picture ?? coverPicture) : null];
  if (chosen.own_logo && !mine) throw { code: "logo_missing", detail: "" };
  if (chosen.back === "mine" && !behind) throw { code: "cover_picture_missing", detail: "" };
  return titleScreen(chosen, mine, behind);
}

/** To try «Preparar mi PC»: window.__mockLacks = ["wsl", "distro", "make", …], what the PC does not have. */
const lacking = () => (globalThis as { __mockLacks?: string[] }).__mockLacks ?? [];

/** The first time all of the game is made, and then what has changed. */
let whole = false;
async function making(raiz: unknown) {
  await play(whole ? "again" : "first", String(raiz));
  whole = true;
}

const played = () => ({
  compilacion: { ok: true, rom_path: project.root + "/pokeemerald.gba", diagnosis: null, issues: [], maps: [], pokemon: [], wild: [], base: [] },
  prueba: { ok: true, problema: null, captura: null, emulador_abierto: false, falta_emulador: true },
});

const drawings = drawingHandlers({ data: gameData, trainers: trainerPics, written: () => scenes, mons: () => mons });
const movies = movieHandlers({ seen: (who) => drawings.handlers.dibujos_fotos({ cuales: [who] })[0], cover: () => cover });

const sound = soundHandlers({ data: gameData, places: () => ownPlaces });

const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
  ...drawings.handlers,
  ...dataHandlers({ data: gameData, kit: monKit, model: monModel, mons: () => mons }),
  ...baseHandlers({ scenes, shown: preview }),
  ...sound,
  ...movies.handlers,
  ...worldHandlers(),
  ajustes_leer: () => settings,
  version_ver: () => ({ actual: "0.1.0", se_actualiza: true }),
  version_buscar: () => ({ version: "0.2.0", novedades: "Tiendas y medallas a tu manera.\nMúsica propia." }),
  version_poner: () => undefined,
  registrar_error: () => undefined,
  ruta_registro: () => "/home/ana/.local/share/es.secava.forge/logs/forge.log",
  ajustes_guardar: (a) => Object.assign(settings, a.ajustes),
  proyectos_carpeta: () => "\\\\wsl.localhost\\Ubuntu\\home\\ana\\forge-proyectos",
  entorno_comprobar: () => ({
    host: { kind: "wsl", distro: "Ubuntu" },
    ready: lacking().length === 0,
    checks: ["wsl", "distro", "git", "make", "gcc", "arm_gcc", "libpng", "python", "mgba"].map((id) => ({
      id,
      ok: !lacking().includes(id),
      detail: "",
    })),
  }),
  entorno_preparar: async () => {
    await play(lacking().includes("wsl") ? "ubuntu" : lacking().includes("distro") ? "all" : "tools");
    const reboot = lacking().includes("wsl");
    // What was in Windows is there from the next time it starts.
    (globalThis as { __mockLacks?: string[] }).__mockLacks = reboot ? lacking().filter((id) => id !== "wsl" && id !== "distro") : [];
    return reboot;
  },
  proyecto_crear: async (a) => {
    await play("download");
    return {
      ...project,
      base: a.base,
      manifest: { ...project.manifest, name: a.nombre, game: a.juego, engine: ENGINES[a.base as keyof typeof ENGINES] },
    };
  },
  proyecto_abrir: () => project,
  guardado_estado: () => ({ finished: 0, stuck: null }),
  guardado_resolver: () => null,
  mapas_listar: () => mapList.map((m) => ({ own: false, place: "", ...m })),
  mapa_ver: (a) => {
    const l = layoutOf(a.nombre);
    const mine = (warps[a.nombre as string] as { x: number; y: number; dest_map: string }[] | undefined) ?? [];
    const ids = l.blocks.map((b) => b & 0x3ff);
    return {
      name: a.nombre,
      id: entry(a.nombre)?.id ?? "MAP_MOCK",
      width: l.w,
      height: l.h,
      imagen: picture(l.w, l.h, ids),
      events: [...fixedOf(a.nombre as string), ...mine.map((d) => ({ kind: "warp", x: d.x, y: d.y, label: d.dest_map }))],
      walk: l.blocks.map((b) => (((b >> 10) & 3) << 4) | (b >> 12)),
      door: ids.map((id) => Number(isDoor(id))),
      water: ids.map((id) => Number(TILES[tileAt.get(id) ?? 0][3] === "water")),
      blocks: [...l.blocks],
    };
  },
  mapa_paleta: (a) => {
    // A map with the person's graphics has theirs instead of the ones of the place.
    const mine = layoutOf(a.nombre).tilesets[1] === OWN_SET;
    const ids = [...TILES.map((t) => t[0]).filter((id) => !(mine && ofPlace(id))), ...(mine ? ownSquares.map((_, i) => OWN_FIRST + i) : [])];
    const usual = (id: number) => (id >= OWN_FIRST ? ownSquares[id - OWN_FIRST].block : block(id));
    const counts = new Map<number, number>();
    for (const l of Object.values(layouts)) for (const b of l.blocks) counts.set(b & 0x3ff, (counts.get(b & 0x3ff) ?? 0) + 1);
    return {
      imagen: picture(8, Math.ceil(ids.length / 8), ids),
      columns: 8,
      ids,
      door: ids.map((id) => Number(isDoor(id))),
      usual: ids.map(usual),
      open: ids.map((id) => id | (id < OWN_FIRST && TILES[tileAt.get(id) ?? 0][3] === "water" ? 0x1000 : 0x3000)),
      solid: ids.map((id) => id | 0x0400),
      used: ids.map((id) => counts.get(id) ?? 0),
      tilesets: layoutOf(a.nombre).tilesets,
      // Made-up things, built with the tiles above: a house and a hut with nothing at its top corners.
      pieces: [
        ...(mine ? [...ownPieces].reverse() : []),
        ...(layoutOf(a.nombre).tilesets[0] === "gTileset_Building"
          ? []
          : [
              { width: 3, height: 2, blocks: [10, 10, 10, 11, 8, 11].map(block), door: true, local: false, times: 3, mine: null, id: null },
              { width: 3, height: 2, blocks: [-1, 10, -1, 9, 8, 9].map((id) => (id < 0 ? id : block(id))), door: true, local: false, times: 1, mine: null, id: null },
              { width: 2, height: 1, blocks: [13, 12].map(block), door: false, local: false, times: 2, mine: null, id: null },
            ]),
      ],
      propias: null,
    };
  },
  graficos_que_pasa: () => [
    { id: "hierba_alta", grupo: "suelo", paso: 1, fijo: false },
    { id: "arena", grupo: "suelo", paso: 1, fijo: false },
    { id: "agua", grupo: "agua", paso: 1, fijo: false },
    { id: "salta_abajo", grupo: "salto", paso: 0, fijo: true },
    { id: "escalera", grupo: "salida", paso: 1, fijo: false },
    { id: "mostrador", grupo: "mirar", paso: 0, fijo: true },
  ],
  graficos_grupos: (a) => {
    const now = typeof a.mapa === "string" ? layoutOf(a.mapa).group : undefined;
    const of = (id: string) => mapList.filter((m) => layoutOf(m.name).group === id).map((m) => m.name);
    return ownGroups.map((g) => ({ ...g, piezas: ownPieces.length, comunes: 0, lleno: Math.ceil((ownSquares.length * 100) / 424), mapas: of(g.id), puesto: now === g.id, conserva: !g.todo }));
  },
  graficos_grupo_crear: (a) => {
    const titulo = String(a.titulo).trim();
    if (ownGroups.some((g) => g.titulo === titulo)) throw { code: "tiles_group_twice", detail: titulo };
    const id = `ForgeMio${ownGroups.length}`;
    ownGroups.push({ id, titulo, todo: !!a.todo, con: a.con ? [String(a.con)] : [] });
    return id;
  },
  mapa_borde: (a) => {
    const l = layoutOf(a.mapa);
    const b = l.border ?? block(4);
    return { imagen: picture(4, 4, Array(16).fill(b & 0x3ff)), ancho: 2, alto: 2, bloques: [b, b, b, b], lado: 2, mio: l.border !== undefined };
  },
  mapa_borde_poner: (a) => {
    const way = a.borde as { pieza?: string; casillas?: number[][] };
    layoutOf(a.mapa).border = way.pieza ? ownPiece(way.pieza).blocks[0] : way.casillas?.[0][0];
  },
  mapa_borde_volver: (a) => {
    delete layoutOf(a.mapa).border;
  },
  graficos_estado: (a) => {
    const l = layoutOf(a.mapa);
    const using = l.tilesets[1] === OWN_SET;
    const lost = (x: number, y: number) => ofPlace(l.blocks[y * l.w + x] ?? 0);
    const sharing = mapList.filter((m) => m.layout === entry(a.mapa)?.layout);
    const doors = new Set(sharing.flatMap((m) => (warps[m.name] as { x: number; y: number }[] | undefined) ?? []).flatMap((d) => (lost(d.x, d.y) ? [d.y * l.w + d.x] : [])));
    return {
      using,
      grupo: l.group ?? "ForgeGeneral",
      titulo: ownGroups.find((g) => g.id === l.group)?.titulo ?? null,
      todo: ownGroups.find((g) => g.id === l.group)?.todo ?? false,
      place: l.tilesets[1].replace("gTileset_", ""),
      lost: using ? 0 : l.blocks.filter(ofPlace).length,
      doors: using ? 0 : doors.size,
      others: sharing.length - 1,
      back: using && l.before && l.before.blocks.length === l.blocks.length ? l.before.left.filter((b, i) => b !== l.blocks[i]).length : null,
      pieces: ownPieces.length,
    };
  },
  graficos_usar: (a) => {
    const l = layoutOf(a.mapa);
    const floor = block(l.tilesets[0] === "gTileset_Building" ? 16 : 1);
    const group = String(a.grupo ?? "ForgeGeneral");
    const all = l.group !== undefined || ownGroups.some((g) => g.id === group && g.todo);
    const left = l.blocks.map((b) => (all || ofPlace(b) ? floor : b));
    l.group = group;
    l.before ??= { blocks: l.blocks, left, tilesets: l.tilesets };
    l.before.left = left;
    l.blocks = [...left];
    l.tilesets = [l.tilesets[0], OWN_SET];
  },
  graficos_volver: (a) => {
    const l = layoutOf(a.mapa);
    if (l.tilesets[1] !== OWN_SET || l.before?.blocks.length !== l.blocks.length) throw { code: "tiles_no_way_back", detail: String(a.mapa) };
    l.blocks = [...l.before.blocks];
    l.tilesets = l.before.tilesets;
    delete l.group;
    delete l.before;
  },
  graficos_vista: async (a) => {
    if (layoutOf(a.mapa).tilesets[1] !== OWN_SET) throw { code: "tiles_not_own", detail: String(a.mapa) };
    const { canvas, width, height, cells, strip } = await onSquares((a.nueva as OwnNew).imagen, (a.nueva as OwnNew).posturas);
    const shown = document.createElement("canvas");
    [shown.width, shown.height] = [canvas.width, canvas.height];
    const g = shown.getContext("2d")!;
    g.fillStyle = TILES[1][1];
    cells.forEach((has, i) => has && g.fillRect((i % width) * 16, Math.floor(i / width) * 16, 16, 16));
    g.drawImage(canvas, 0, 0);
    const full = Math.min(100, Math.ceil(((ownSquares.length + cells.filter(Boolean).length) * 100) / 424));
    return { imagen: shown.toDataURL(), tira: strip, width, height, cells, background: false, approx: 0, off: false, fits: full < 100, alone: false, full };
  },
  graficos_anadir: async (a) => {
    const nueva = a.nueva as OwnNew;
    const name = nueva.nombre.trim();
    if (!name) throw { code: "tiles_name", detail: "" };
    const { canvas, width, height, cells } = await onSquares(nueva.imagen, nueva.posturas);
    const blocks = cells.map((has, i) => {
      if (!has) return -1;
      const picture = document.createElement("canvas");
      [picture.width, picture.height] = [16, 16];
      picture.getContext("2d")!.drawImage(canvas, -(i % width) * 16, -Math.floor(i / width) * 16);
      const door = nueva.puerta === i;
      const id = OWN_FIRST + ownSquares.length;
      ownSquares.push({ picture, door, block: id | (door || !nueva.paso[i] ? 0x0400 : 0x3000) });
      return ownSquares[id - OWN_FIRST].block;
    });
    const id = `pieza${ownMade++}`;
    const door = nueva.puerta !== null && blocks[nueva.puerta] >= 0;
    const piece = { width, height, blocks, door, local: true, times: 0, mine: name, id };
    ownAnswers[id] = nueva;
    ownPieces.push(piece);
    return piece;
  },
  graficos_pieza: (a) => {
    const p = ownPiece(a.pieza);
    const maps = mapList.map((m) => ({ map: m.name, times: copies(layoutOf(m.name), p).length })).filter((m) => m.times > 0);
    const { paso, puerta, hace, sinFondo, comun, ...rest } = ownAnswers[p.id];
    return { ...rest, name: p.mine, width: p.width, height: p.height, no_background: sinFondo, walk: paso, door: puerta, hace: hace.map((h) => h ?? ""), comun: comun ?? false, maps, doors: 0 };
  },
  graficos_nombre: (a) => {
    ownPiece(a.pieza).mine = String(a.nombre).trim();
  },
  graficos_quitar: (a) => {
    const p = ownPiece(a.pieza);
    for (const l of new Set(mapList.map((m) => layoutOf(m.name)))) for (const at of copies(l, p)) stand(l, p, at, null);
    ownPieces.splice(ownPieces.indexOf(p), 1);
  },
  graficos_cambiar: async (a) => {
    const old = ownPiece(a.pieza);
    const made = (await handlers.graficos_anadir(a)) as MockPiece;
    ownPieces.pop();
    for (const l of new Set(mapList.map((m) => layoutOf(m.name))))
      for (const at of copies(l, old)) {
        stand(l, old, at, null);
        stand(l, made, at + (old.height - made.height) * l.w, made);
      }
    ownPieces.splice(ownPieces.indexOf(old), 1, made);
    return made;
  },
  mapa_crear: (a) => {
    const n = a.nuevo as { name: string; title?: string; template: string; width: number; height: number; copy?: boolean; own?: boolean; own_group?: string | null };
    if (mapList.some((m) => m.name === n.name)) throw { code: "map_name_taken", detail: n.name };
    const from = layoutOf(n.template);
    const floor = from.tilesets[0] === "gTileset_Building" ? 16 : 1;
    const layout = "LAYOUT_" + upper(n.name);
    layouts[layout] = n.copy
      ? { ...from, blocks: [...from.blocks] }
      : { w: n.width, h: n.height, blocks: Array.from({ length: n.width * n.height }, () => block(floor)), tilesets: from.tilesets };
    if (n.own) [layouts[layout].tilesets, layouts[layout].group] = [[from.tilesets[0], OWN_SET], n.own_group ?? "ForgeGeneral"];
    mapList.push({ group: "TownsAndRoutes", name: n.name, id: "MAP_" + upper(n.name), layout, region: null, own: true, title: n.title && n.title !== n.name ? n.title : null });
    // A new map starts without people, doors or signs.
    fixed[n.name] = [];
    made.add(n.name);
    return "MAP_" + upper(n.name);
  },
  mapa_nombre_libre: (a) => !mapList.some((m) => upper(m.name) === upper(a.nombre as string)),
  mapa_pintar: (a) => {
    const l = layoutOf(a.mapa);
    for (const c of a.casillas as { x: number; y: number; block: number }[]) {
      if (c.x >= l.w || c.y >= l.h) throw { code: "map_cell_outside", detail: `${a.mapa} ${c.x},${c.y}` };
      l.blocks[c.y * l.w + c.x] = c.block;
    }
  },
  mapa_dibujo_propio: (a) => {
    const me = entry(a.mapa);
    if (!me) throw { code: "map_file_missing", detail: String(a.mapa) };
    if (mapList.some((m) => m !== me && m.layout === me.layout)) {
      const old = layoutOf(a.mapa);
      me.layout = "LAYOUT_" + upper(me.name);
      layouts[me.layout] = { ...old, blocks: [...old.blocks] };
    }
    return me.layout;
  },
  puertas_leer: (a) => warps[a.mapa as string] ?? [],
  puertas_guardar: (a) => {
    warps[a.mapa as string] = a.puertas;
  },
  puertas_enlazar: (a) => {
    const [x, y] = [a.a as { map: string; x: number; y: number }, a.b as { map: string; x: number; y: number }];
    const list = (m: string) => ((warps[m] ??= []) as unknown[]);
    const id = (m: string) => mapList.find((e) => e.name === m)?.id ?? "";
    list(x.map).push({ x: x.x, y: x.y, elevation: 0, dest_map: id(y.map), dest_warp_id: 0 });
    list(y.map).push({ x: y.x, y: y.y, elevation: 0, dest_map: id(x.map), dest_warp_id: 0 });
  },
  puerta_grupo: (a) => {
    const d = ((warps[a.mapa as string] ?? []) as { x: number; y: number }[])[a.indice as number];
    return d ? [{ map: a.mapa, index: a.indice, x: d.x, y: d.y }] : [];
  },
  puerta_quitar: (a) => {
    ((warps[a.mapa as string] ?? []) as unknown[]).splice(a.indice as number, 1);
    return [];
  },
  conexiones_leer: (a) => links[a.mapa as string] ?? [],
  conexiones_unir: (a) => {
    const id = mapList.find((e) => e.name === a.otro)?.id ?? "";
    const mine = ((links[a.mapa as string] ?? []) as { direction: unknown }[]).filter((c) => c.direction !== a.lado);
    links[a.mapa as string] = [...mine, { direction: a.lado, map: id, offset: a.desplazamiento }];
  },
  conexiones_quitar: (a) => {
    links[a.mapa as string] = ((links[a.mapa as string] ?? []) as { direction: unknown; map: unknown }[]).filter(
      (c) => c.direction !== a.lado || (a.otro != null && c.map !== a.otro),
    );
  },
  mapa_comprobar: () => [],
  mapa_tamano_plan: (a) => resizePlan(a.mapa as string, a.cambio as Change).plan,
  mapa_quitar_plan: (a) => removePlan(a.mapa as string),
  mapa_quitar: (a) => {
    const name = a.mapa as string;
    const plan = removePlan(name);
    if (plan.blocked) throw { code: "map_remove_blocked", detail: plan.blocked };
    const id = entry(name)?.id;
    mapList.splice(mapList.findIndex((m) => m.name === name), 1);
    for (const of of [warps, links, scenes, fixed]) delete (of as Record<string, unknown>)[name];
    for (const m of plan.doors) warps[m] = (warps[m] as { dest_map: string }[]).filter((w) => w.dest_map !== id);
    for (const m of plan.neighbours) links[m] = (links[m] as { map: string }[]).filter((c) => c.map !== id);
    for (const c of story.chapters) c.places = c.places.filter((p) => p !== name);
    return plan;
  },
  mapa_tamano_cambiar: (a) => {
    const [name, c] = [a.mapa as string, a.cambio as Change];
    const { plan, cuts } = resizePlan(name, c);
    if (plan.blocked) throw { code: "map_resize_blocked", detail: plan.blocked };
    const me = entry(name);
    if (!me) throw { code: "map_file_missing", detail: name };
    const old = layoutOf(name);
    // A drawing of its own, so the maps that shared it keep their size.
    if (mapList.some((m) => m !== me && m.layout === me.layout)) me.layout = "LAYOUT_" + upper(name) + "_PROPIO";
    const counts = new Map<number, number>();
    for (const b of old.blocks) if (((b >> 10) & 3) === 0) counts.set(b, (counts.get(b) ?? 0) + 1);
    const floor = [...counts].sort((x, y) => y[1] - x[1] || x[0] - y[0])[0]?.[0] ?? 0x3001;
    const blocks = Array.from({ length: plan.width * plan.height }, (_, i) => {
      const [x, y] = [(i % plan.width) - c.left, Math.floor(i / plan.width) - c.up];
      return x >= 0 && y >= 0 && x < old.w && y < old.h ? old.blocks[y * old.w + x] : floor;
    });
    const move = <T extends { x: number; y: number }>(list: T[]) => list.filter((e) => !cuts(e)).map((e) => ({ ...e, x: e.x + c.left, y: e.y + c.up }));
    fixed[name] = move(fixedOf(name));
    if (warps[name]) warps[name] = move(warps[name] as { x: number; y: number }[]);
    const s = scenes[name] as { npcs?: { x: number; y: number }[] } | undefined;
    if (s?.npcs) scenes[name] = { ...s, npcs: move(s.npcs) };
    if (thingsOf(name).length > 0) keepThings(name, move(thingsOf(name)));
    links[name] = ((links[name] ?? []) as { direction: string; offset: number }[]).map((k) => ({
      ...k,
      offset: k.offset + (k.direction === "up" || k.direction === "down" ? c.left : c.up),
    }));
    layouts[me.layout] = { w: plan.width, h: plan.height, blocks, tilesets: old.tilesets };
    if (newGame.start?.map === name) newGame.start = { ...newGame.start, x: newGame.start.x + c.left, y: newGame.start.y + c.up };
    return plan;
  },
  juego_datos: () => structuredClone(gameData),
  sprites_ver: (a) => Object.fromEntries((a.ids as string[]).map((id, i) => [id, drawings.seen({ kind: "person", id }) ?? figure(i)])),
  escenas_leer: (a) => scenes[a.mapa as string] ?? { format: 1, npcs: [] },
  escenas_guardar: (a) => {
    scenes[a.mapa as string] = a.escenas;
  },
  escenas_comprobar: () => [],
  texto_vista: (a) => preview(a.texto as string),
  historia_leer: () => ({
    story: structuredClone(story),
    people: Object.fromEntries(Object.entries(scenes).map(([map, s]) => [map, (s as { npcs: unknown[] }).npcs])),
    autos: Object.fromEntries(
      Object.entries(scenes)
        .map(([map, s]) => [map, (s as { autos?: unknown[] }).autos ?? []] as const)
        .filter(([, list]) => list.length > 0),
    ),
    trainer_room: TRAINER_ROOM + FREE_MARKS,
    things: Object.fromEntries(
      Object.keys(scenes)
        .map((map) => [map, thingsOf(map)] as const)
        .filter(([, list]) => list.length > 0),
    ),
    room: { marks: FREE_MARKS - takenOnce(false) - takenOnce(true), hidden: HIDDEN_MARKS - takenOnce(true) },
  }),
  cosa_poner: (a) => {
    const [name, l] = [a.mapa as string, layoutOf(a.mapa)];
    const all = thingsOf(name);
    const given = structuredClone(a.cosa) as MockThing;
    const id = given.id || Array.from({ length: all.length + 1 }, (_, i) => `cosa_${i + 1}`).find((n) => !all.some((it) => it.id === n))!;
    const old = all.find((it) => it.id === id);
    const drawing = (a.dibujo ?? { kind: "keep" }) as { kind: string; block?: number };
    const at = given.y * l.w + given.x;
    if (old?.painted) l.blocks[old.y * l.w + old.x] = old.painted.was;
    const now = drawing.kind === "paint" ? drawing.block : drawing.kind === "keep" ? old?.painted?.now : undefined;
    const painted = now === undefined ? undefined : { was: l.blocks[at], now };
    if (painted) l.blocks[at] = painted.now;
    const thing = { ...given, id, ...(painted ? { painted } : {}) };
    return { id, scenes: keepThings(name, old ? all.map((it) => (it === old ? thing : it)) : [...all, thing]) };
  },
  cosa_quitar: (a) => {
    const [name, l] = [a.mapa as string, layoutOf(a.mapa)];
    const gone = thingsOf(name).find((it) => it.id === a.id);
    if (!gone) throw { code: "thing_unknown", detail: String(a.id) };
    if (gone.painted) l.blocks[gone.y * l.w + gone.x] = gone.painted.was;
    return keepThings(name, thingsOf(name).filter((it) => it !== gone));
  },
  cosas_aspectos: (a) => {
    const look = (id: number) => ({ block: block(id), imagen: picture(1, 1, [id]) });
    return layoutOf(a.mapa).tilesets[0] === "gTileset_Building" ? { signs: [], pcs: [look(19)] } : { signs: [look(12)], pcs: [] };
  },
  cosas_precios: () => Object.fromEntries(gameData.items.map((c, i) => [c.id, [200, 700, 200, 600, 100, 10000][i]])),
  cosas_medallas: () => ["CUT", "FLASH", "ROCK_SMASH", "STRENGTH", "SURF", "FLY", "DIVE", "WATERFALL"].map((move, i) => ({ number: i + 1, imagen: badgePicture(i), moves: [move] })),
  historia_guardar: (a) => {
    const given = a.historia as typeof story;
    const ids = new Set(given.chapters.map((c) => c.id).filter(Boolean));
    const chapters = given.chapters.map((c) => {
      let id = c.id;
      for (let n = 1; !id; n++) if (!ids.has(`c${n}`)) id = `c${n}`;
      ids.add(id);
      return { ...c, id, name: c.name.trim().split(/\s+/).join(" "), note: c.note.trim() };
    });
    story = { format: 1, chapters };
    return structuredClone(story);
  },
  entrenadores_material: () => ({
    kit: { available: true, pics: trainerPics, classes: trainerClasses, room: TRAINER_ROOM },
    pictures: Object.fromEntries(trainerPics.map((p, i) => [p.id, drawings.seen({ kind: "trainer", id: p.id }) ?? trainerFigure(i)])),
  }),
  pokemon_ver: () => ({
    available: true,
    pokemon: structuredClone(mons),
    faces: Object.fromEntries(mons.map((m) => [m.id, monFace(m)])),
    issues: [],
    uses: Object.fromEntries(
      mons.map((m) => {
        const word = `"SPECIES_FORGE_${m.id}"`;
        const all = Object.values(scenes).flatMap((s) => (s as { npcs: unknown[] }).npcs);
        return [m.id, { scenes: all.filter((n) => JSON.stringify(n).includes(word)).length, start: (newGame.first_mon as { species: string } | null)?.species === `SPECIES_FORGE_${m.id}`, wild: wildUses(`SPECIES_FORGE_${m.id}`), teams: 0, films: [], grows: mons.filter((o) => o.evolves?.some((e) => e.species === `SPECIES_FORGE_${m.id}`)).map((o) => `SPECIES_FORGE_${o.id}`) }];
      }),
    ),
    room: 100,
    save_room: 6,
  }),
  pokemon_iconos: (a) => Object.fromEntries((a.especies as string[]).map((s) => [s, creature(monHue(s), false, 32)])),
  salvajes_ver: (a) => mockWild(a.mapa as string),
  salvajes_guardar: (a) => {
    const place = (ownWild[a.mapa as string] ??= {});
    if (a.zona) place[a.forma as string] = structuredClone(a.zona) as MockZone;
    else delete place[a.forma as string];
  },
  lugar_ver: (a) => mockPlace(a.mapa as string),
  lugar_guardar: (a) => {
    const [map, c] = [a.mapa as string, a.lugar as PlaceChange];
    const p = (ownPlaces[map] ??= { ...plainPlace });
    if (c.name?.kind === "of") p.place = c.name.place;
    else if (c.name?.everywhere) mockPlaces.find((m) => m.id === p.place)!.name = c.name.text;
    else if (c.name) mockPlaces.push({ id: (p.place = `MAPSEC_FORGE_${mockPlaces.length}`), name: c.name.text, own: true, frame: "wood" });
    if (c.frame) mockPlaces.find((m) => m.id === p.place)!.frame = c.frame;
    const { name: _, frame: __, ...rest } = c;
    Object.assign(p, rest);
  },
  lugar_original: (a) => {
    delete ownPlaces[a.mapa as string];
  },
  lugar_rotulo: (a) => {
    if (/[^\p{L}\p{N} .,'’!?-]/u.test(a.nombre as string)) throw { code: "place_name", detail: "" };
    return mockSign(a.nombre as string, a.marco as string);
  },
  salvajes_reparto: (a) => mockShares(a.comunes as number[]),
  pokemon_material: () => monKit,
  pokemon_modelo: (a) => ({ model: monModel(a.especie as string), shown: monShown(monHue(a.especie as string)) }),
  pokemon_vista: () => monShown(0),
  pokemon_texto: (a) => {
    const lines: string[] = [];
    for (const word of (a.texto as string).split(/\s+/).filter(Boolean)) {
      const last = lines[lines.length - 1];
      if (last !== undefined && last.length + word.length < 40) lines[lines.length - 1] = `${last} ${word}`;
      else lines.push(word);
    }
    return { lines, most: 4, bad_char: null };
  },
  pokemon_guardar: (a) => {
    const m = structuredClone(a.pokemon) as MockMon;
    const old = mons.findIndex((o) => o.id === m.id);
    if (old >= 0) mons[old] = m;
    else {
      m.id = upper(m.name).replace(/[^A-Z0-9]+/g, "_");
      while (mons.some((o) => o.id === m.id)) m.id += "_2";
      while (mons.some((o) => o.slot === m.slot)) m.slot++;
      mons.push(m);
    }
    monNames();
    return structuredClone(m);
  },
  pokemon_quitar: (a) => {
    mons = mons.filter((m) => m.id !== a.id);
    monNames();
  },
  pokemon_orden_ver: mockDexOrder,
  pokemon_orden_guardar: (a) => {
    const said = a.orden as DexOrder;
    if (said.kind === "only" && said.list.length === 0 && mons.length === 0) throw { code: "pokemon_order_empty", detail: "" };
    dexOrder = structuredClone(said.kind === "game" ? { kind: "game", list: [] } : said);
    return structuredClone(dexOrder);
  },
  partida_leer: () => ({ settings: structuredClone(newGame), speech, rival: false, original_money: 3000, max_money: 999999, name_length: 7 }),
  partida_guardar: (a) => {
    const g = structuredClone(a.partida) as typeof newGame;
    if (g.start) {
      const l = layoutOf(g.start.map);
      if (!entry(g.start.map) || g.start.x >= l.w || g.start.y >= l.h) throw { code: "start_bad", detail: g.start.map };
    }
    for (const [id, text] of Object.entries(g.speech)) {
      const own = speech.find((t) => t.id === id);
      if (!own) throw { code: "speech_missing", detail: id };
      if (!text.trim() || text.trim() === own.game) delete g.speech[id];
      else if (preview(text).bad_char) throw { code: "speech_bad", detail: `${id}: «${preview(text).bad_char}»` };
    }
    if (g.hero && g.hero.name !== null) {
      g.hero.name = g.hero.name.trim();
      if (!g.hero.name || [...g.hero.name].length > 7 || preview(g.hero.name).bad_char) throw { code: "hero_name_bad", detail: g.hero.name };
    }
    newGame = g;
    return structuredClone(g);
  },
  portada_leer: () => ({ settings: structuredClone(cover), available: true, has_logo: coverLogo !== null, logo_width: LOGO_BOX[0], logo_height: LOGO_BOX[1], has_picture: coverPicture !== null, has_intro: movies.has("intro") }),
  portada_suelta: (a) => {
    const image = (a.imagen as string | null) ?? (a.logo ? coverLogo : coverPicture);
    if (!image) throw { code: a.logo ? "logo_missing" : "cover_picture_missing", detail: "" };
    return coverAlone(image, !!a.logo);
  },
  portada_vista: (a) => titleWith(a.portada as Cover, a.imagen as string | null, a.fondo as string | null),
  portada_tonos: (a) => Promise.all(Array.from({ length: 11 }, async (_, i) => ({ tint: (i + 1) * 30, imagen: (await titleWith({ ...(a.portada as Cover), back: "tint", tint: (i + 1) * 30 }, a.imagen as string | null, null)).imagen }))),
  portada_guardar: async (a) => {
    const c = structuredClone(a.portada) as Cover;
    const [image, behind] = [a.imagen as string | null, a.fondo as string | null];
    await titleWith(c, image, behind);
    if (c.own_intro && !movies.has("intro")) throw { code: "cover_no_intro", detail: "" };
    if (c.own_logo && image) coverLogo = image;
    if (c.back === "mine" && behind) coverPicture = behind;
    cover = { ...c, start: c.start === null ? null : c.start.trim().toUpperCase() };
    return structuredClone(cover);
  },
  menus_leer: () => ({ settings: structuredClone(menus), available: true, words: menuWords, backdrop: MENU_BACKDROP, frames: MENU_FRAMES.length, speeds: ["slow", "mid", "fast", "instant"], pokenav: true, rooms: ROOMS }),
  menus_marcos: () => MENU_FRAMES.map(menuFrame),
  menus_vista: (a) => menuScreen(a.menus as Menus, a.cual as string),
  menus_mirar: (a) => crowdedLines(a.menus as Menus, (text) => preview(text).width),
  menus_pantallas: (a) => ROOMS.filter((r) => a.cuales === null || (a.cuales as MenuRoom[]).includes(r.id)).map((r) => ({ id: r.id, pictures: [room(r.id, (a.menus as Menus).tints[r.id])] })),
  menus_guardar: (a) => {
    const m = structuredClone(a.menus) as Menus;
    for (const [id, text] of Object.entries(m.words)) {
      const own = menuWords.find((w) => w.id === id);
      if (!own) throw { code: "menus_missing", detail: id };
      const p = preview(text.trim());
      if (!text.trim() || text.trim() === own.game) delete m.words[id];
      else if (p.bad_char || /[{}\\]/.test(text)) throw { code: "menus_word_bad", detail: `${id}: «${p.bad_char ?? "{"}»` };
      else if (p.width > own.max_width) throw { code: "menus_word_wide", detail: `${id}: ${p.width}/${own.max_width}` };
      else m.words[id] = text.trim();
    }
    const [crowded] = crowdedLines(m, (text) => preview(text).width);
    if (crowded) throw { code: crowded.code, detail: `${crowded.words[0]}: ${crowded.now}/${crowded.most}` };
    if (m.backdrop !== null && !/^#[0-9a-f]{6}$/i.test(m.backdrop)) throw { code: "menus_bad", detail: `colour ${m.backdrop}` };
    if (m.backdrop?.toLowerCase() === MENU_BACKDROP) m.backdrop = null;
    if (m.frame !== null && (m.frame < 1 || m.frame > MENU_FRAMES.length)) throw { code: "menus_bad", detail: `frame ${m.frame}` };
    if (m.frame === 1) m.frame = null;
    if (m.text_speed === "mid") m.text_speed = null;
    menus = m;
    return structuredClone(m);
  },
  compilar: async (a) => (await making(a.raiz), { ok: true, rom_path: project.root + "/pokeemerald.gba", diagnosis: null, issues: [], maps: [], pokemon: [], wild: [], base: [] }),
  probar: (a) => making(a.raiz).then(played),
  exportar: async (a) => (await play("final", String(a.raiz)), {
    compilacion: { ok: true, rom_path: project.root + "/pokeemerald-release.gba", diagnosis: null, issues: [], maps: [], pokemon: [], wild: [], base: [] },
    parche: {
      patch_path: "/home/ana/mi-juego.bps",
      base_crc32: "1F1C08FB",
      rom_crc32: "12345678",
      patch_sha256: "0".repeat(64),
      patch_size: 1234567,
    },
  }),
};

// ---- Copias del proyecto y proyectos en un archivo ----

const HOUR = 3_600_000;
type MockCopy = { id: string; at: number; name: string | null; why: string; about: string | null; to: number | null; forge: string; same: boolean; touched: { kind: string; count: number }[] };
const copyOf = (at: number, why: string, more: Partial<MockCopy> = {}): MockCopy => ({
  id: String(at),
  at,
  name: null,
  why,
  about: null,
  to: null,
  forge: "0.1.0",
  same: false,
  touched: [{ kind: "maps", count: 2 }, { kind: "people", count: 1 }, { kind: "story", count: 0 }],
  ...more,
});
let projectCopies = [
  copyOf(Date.now() - HOUR, "before", { about: "objeto_quitar" }),
  copyOf(Date.now() - 26 * HOUR, "asked", { name: "Antes del gimnasio" }),
  copyOf(Date.now() - 80 * HOUR, "first"),
];
const copyNamed = (a: Record<string, unknown>) => {
  const it = projectCopies.find((c) => c.id === a.copia);
  if (!it) throw { code: "copies_gone", detail: String(a.copia) };
  return it;
};
const addCopy = (c: MockCopy) => {
  projectCopies = [{ ...c, same: true, touched: [] }, ...projectCopies];
  return structuredClone(projectCopies[0]);
};

Object.assign(handlers, {
  copias_ver: () => ({ copies: structuredClone(projectCopies), last: 30, problem: null }),
  copia_guardar: (a) => addCopy(copyOf(Date.now(), "asked", { name: String(a.nombre) })),
  copia_al_abrir: () => null,
  copia_cambios: (a) => {
    copyNamed(a);
    return [
      { kind: "maps", place: null, new: ["BosqueMio"], changed: ["Route101"], gone: [] },
      { kind: "people", place: "LittlerootTown", new: ["Ana"], changed: [], gone: ["Guardia"] },
      { kind: "story", place: null, new: [], changed: [], gone: [] },
    ];
  },
  copia_volver: (a) => {
    const to = copyNamed(a);
    const saved = addCopy(copyOf(Date.now(), "back", { about: to.name, to: to.at }));
    projectCopies.forEach((c) => (c.same = c === to));
    return { files: 5, saved };
  },
  copia_nombrar: (a) => void (copyNamed(a).name = String(a.nombre)),
  copia_borrar: (a) => {
    const it = copyNamed(a);
    projectCopies = projectCopies.filter((c) => c !== it);
  },
  proyecto_archivo_plan: () => ({ files: 128, loose: ["notas.txt", "mis dibujos"], whole: false }),
  proyecto_archivo_guardar: (a) => ({ path: String(a.destino), bytes: 1_300_000, files: 128, whole: false }),
  proyecto_archivo_ver: () => ({ name: "La isla perdida", suggested: "La isla perdida", game: "emerald", base: "castellano", at: Date.now() - 50 * HOUR, files: 128, whole: false, elsewhere: null }),
  proyecto_archivo_abrir: async (a) => (await play("download"), { ...project, manifest: { ...project.manifest, name: String(a.nombre) } }),
} satisfies typeof handlers);

const playedUntil = (n: number) => ({
  flags: n > 0 ? { "ayudaste a la abuela": true } : {},
  vars: n > 1 ? { "cartas entregadas": 2 } : {},
  items: n > 0 ? { ITEM_POTION: 3 } : {},
  mons: n > 0 ? [{ species: "SPECIES_TREECKO", level: 5 }] : [],
  badges: [],
  money: 0,
  beaten: n > 1 ? ["TRAINER_FORGE_ROUTE101_LEO"] : [],
  marks: n > 0 ? { "@dado:LittlerootTown/ana": true, "@visto:LittlerootTown/llegada": true } : {},
});
let moments: { last: unknown; saved: { id: string; name: string; moment: unknown }[] } = { last: null, saved: [] };

Object.assign(handlers, {
  situaciones_ver: () => ({
    ...structuredClone(moments),
    chapters: [
      { id: "c1", name: "El comienzo", played: playedUntil(1) },
      { id: "c2", name: "La carta perdida", played: playedUntil(2) },
    ],
    flags: ["ayudaste a la abuela", "puerta abierta"],
    vars: ["cartas entregadas"],
    money: 3000,
    first: null,
    game_saved: Date.now() - 3 * HOUR,
  }),
  situacion_guardar: (a) => {
    const it = a.situacion as (typeof moments.saved)[number];
    const id = it.id || moments.saved.find((s) => s.name === it.name)?.id || `s${moments.saved.length + 1}`;
    moments.saved = [...moments.saved.filter((s) => s.id !== id), { ...it, id }];
    return structuredClone(moments.saved);
  },
  situacion_quitar: (a) => (moments.saved = moments.saved.filter((s) => s.id !== a.id)),
  probar_aqui: (a) => {
    moments = { ...moments, last: a.situacion ?? null };
    return making(a.raiz).then(played);
  },
} satisfies typeof handlers);

export async function mock<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  await new Promise((r) => setTimeout(r, 150));
  // To try how a failure looks: window.__mockFail = { mapa_pintar: { code: "map_write", detail: "…" } }
  const broken = (globalThis as { __mockFail?: Record<string, unknown> }).__mockFail?.[cmd];
  if (broken) throw broken;
  const h = handlers[cmd];
  if (!h) throw { code: "internal", detail: `mock: ${cmd}` };
  return h(args) as T;
}
