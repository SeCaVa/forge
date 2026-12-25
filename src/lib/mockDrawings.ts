// The drawings of the browser-only stand-in (see `mock.ts`): figures made of rectangles, never the game's.
import type { DrawingsView, InFilm, MineDrawn, MonBeat, MonPart, Monster, NewDrawn, OpenedSheet, Reel, Sheet, SheetMove, SheetPose, Subject } from "./api";
import { subjectKey } from "./drawings";
import { bare, drawingOf, pointsOf, withoutBackground } from "./drawnImage";
import { nearest, onConsole, sameColour, type Colour } from "./pixels";

interface World {
  data: { sprites: { id: string; name: string }[]; items: { id: string; name: string }[] };
  trainers: { id: string; name: string; class: string | null; other_game: boolean }[];
  /** Everything written in the project, to know who comes out where. */
  written: () => Record<string, unknown>;
  /** The person's own Pokémon, that know what of them has been drawn by hand. */
  mons: () => { id: string; hand?: Monster["hand"] }[];
}

const hue = (h: number, light: number): Colour => {
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    return Math.round(255 * (light - 0.55 * Math.min(light, 1 - light) * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return onConsole([f(0), f(8), f(4)]);
};
const list = (h: number): Colour[] => [[115, 197, 164], [32, 32, 32], ...Array.from({ length: 7 }, (_, i) => hue(h, 0.25 + i * 0.09)), ...Array.from({ length: 7 }, (_, i) => hue(h + 150, 0.25 + i * 0.09))];
/** What a blank sheet comes with (see `FIRST` in drawings.rs). */
const FIRST: Colour[] = ["181821", "ffffff", "bdbdc6", "636373", "de3931", "8c1829", "f79431", "ffde52", "84ce5a", "318442", "73bdef", "295ab5", "8c52ad", "845231", "ffcea5"].map((c) => [0, 2, 4].map((i) => parseInt(c.slice(i, i + 2), 16)) as Colour);
const LISTS = [0, 60, 120, 180, 240, 300].map(list);

/** Rectangles of a colour: left, top, wide, high. */
type Box = [number, number, number, number, number];
function pose(w: number, h: number, boxes: Box[]): string {
  const px = new Array<number>(w * h).fill(0);
  for (const [x, y, bw, bh, c] of boxes) for (let j = Math.max(0, y); j < Math.min(h, y + bh); j++) for (let i = Math.max(0, x); i < Math.min(w, x + bw); i++) px[j * w + i] = c;
  return px.map((c) => c.toString(36)).join("");
}
const someone = (step: number): Box[] => [
  [4, 4, 8, 9, 13],
  [4, 4, 8, 3, 4],
  [3, 13, 10, 11, 6],
  [step === 1 ? 3 : 4, 24, 3, 7, 2],
  [step === 2 ? 10 : 9, 24, 3, 7, 2],
];
const beast = (up: number): Box[] => [
  [14, 26 - up, 36, 30, 5],
  [16, 14 - up, 8, 14, 6],
  [40, 14 - up, 8, 14, 6],
  [18, 56, 8, 6, 4],
  [38, 56, 8, 6, 4],
  [22, 34 - up, 5, 5, 1],
  [38, 34 - up, 5, 5, 1],
];
const half = (boxes: Box[]): Box[] => boxes.map(([x, y, w, h, c]) => [x >> 1, y >> 1, w >> 1, h >> 1, c]);

const WALK: SheetPose[] = [
  { key: "face", side: "south", n: 0 },
  { key: "face", side: "north", n: 0 },
  { key: "face", side: "west", n: 0 },
  ...["south", "north", "west"].flatMap((side) => [1, 2].map((n) => ({ key: "go", side, n }))),
];
const WALKS: SheetMove[] = ["south", "north", "west"].map((side, i) => ({
  key: "go",
  side,
  steps: [3 + i * 2, i, 4 + i * 2, i].map((p) => ({ pose: p, flip: false, ms: 133 })),
}));

const reel = (film: Reel["film"], scene: string, ...ids: string[]): Reel => ({ film, scene, pictures: ids.map((id) => ({ kind: "film", id })) });
const FILMS: Reel[] = [reel("intro", "pond", "s1_plants", "water_drop"), reel("intro", "ride", "trees_far", "torchic"), reel("credits", "sea", "sea", "bicycle")];
/** Squares of 8×8 that fit in the big ones. */
const SQUARES = 60;

/** The different squares of 8×8 of a drawing, and the first of each one's place. */
function squaresOf(s: Sheet): Map<string, number> {
  const out = new Map<string, number>();
  for (let y = 0; y < s.height; y += 8)
    for (let x = 0; x < s.width; x += 8) {
      const square = Array.from({ length: 8 }, (_, i) => s.poses[0].slice((y + i) * s.width + x, (y + i) * s.width + x + 8)).join("");
      if (!out.has(square)) out.set(square, y * s.width + x);
    }
  return out;
}

const hills = (list: number): Box[] => [
  [0, 0, 240, 64, 8],
  [0, 64, 240, 96, 3],
  [16, 40, 64, 24, 4],
  [120, 48, 80, 16, 5],
  [0, 104, 240, 56, list * 16 + 6],
  [96, 112, 48, 32, list * 16 + 12],
];

const refuse = (code: string, detail = "") => {
  throw { code, detail };
};

function picture(s: Sheet): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [s.width, s.height];
  const g = c.getContext("2d");
  [...s.poses[0]].forEach((digit, i) => {
    const n = parseInt(digit, 36);
    if (!n || !g) return;
    g.fillStyle = `rgb(${s.colours[n].join(" ")})`;
    g.fillRect(i % s.width, Math.floor(i / s.width), 1, 1);
  });
  return c.toDataURL();
}

async function loaded(data: string): Promise<HTMLImageElement> {
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject({ code: "drawing_image_bad", detail: "" });
    img.src = data;
  });
  return img;
}

/** Pictures one under another as the poses of a drawing of this size: enough to see them moving. */
async function moving(data: string, s: Sheet, floor: number | null, busy: number[], free: boolean): Promise<{ sheet: Sheet; smaller: boolean; fewer: boolean }> {
  const img = await loaded(data);
  const many = s.poses.length;
  const [w, h] = [img.naturalWidth, img.naturalHeight / many];
  const scale = Math.min(1, s.width / w, s.height / h);
  const [tw, th] = [w, h].map((n) => Math.max(1, Math.round(n * scale)));
  const c = document.createElement("canvas");
  [c.width, c.height] = [s.width * many, s.height];
  const g = c.getContext("2d")!;
  g.imageSmoothingEnabled = false;
  for (let n = 0; n < many; n++) g.drawImage(img, 0, n * h, w, h, n * s.width + ((s.width - tw) >> 1), floor === null ? (s.height - th) >> 1 : Math.max(0, s.height - th - floor), tw, th);
  const { drawing, fewer } = drawingOf(withoutBackground(pointsOf(g.getImageData(0, 0, c.width, c.height).data, c.width, c.height), many), many);
  if (bare(drawing)) refuse("drawing_image_empty");
  const colours = s.colours.map(onConsole);
  const room = free ? colours.map((_, n) => n).filter((n) => n > 0 && !busy.includes(n)) : [];
  const used = new Set(drawing.poses.flatMap((p) => [...p]));
  const turn = drawing.colours.map((mine, n) => {
    if (n === 0 || !used.has(n)) return 0;
    const at = busy.find((b) => sameColour(colours[b], mine)) ?? room.shift();
    if (at === undefined) return nearest(colours, mine);
    colours[at] = mine;
    return at;
  });
  return { sheet: { ...s, colours, poses: drawing.poses.map((p) => Array.from(p, (n) => turn[n].toString(16)).join("")) }, smaller: scale < 1, fewer };
}

/** An image on a drawing of this size, with the closest of its colours. */
async function brought(data: string, s: Sheet, floor: number | null): Promise<{ pose: string; colours: Colour[]; smaller: boolean; solid: boolean }> {
  const img = await loaded(data);
  const scale = Math.min(1, s.width / img.naturalWidth, s.height / img.naturalHeight);
  const [w, h] = [Math.max(1, Math.round(img.naturalWidth * scale)), Math.max(1, Math.round(img.naturalHeight * scale))];
  const c = document.createElement("canvas");
  [c.width, c.height] = [s.width, s.height];
  const g = c.getContext("2d")!;
  g.drawImage(img, (s.width - w) >> 1, floor === null ? (s.height - h) >> 1 : Math.max(0, s.height - h - floor), w, h);
  const px = g.getImageData(0, 0, s.width, s.height).data;
  const colours: Colour[] = [s.colours[0]];
  const digits = Array.from({ length: s.width * s.height }, (_, i) => {
    if (px[i * 4 + 3] < 128) return "0";
    const mine = onConsole([px[i * 4], px[i * 4 + 1], px[i * 4 + 2]]);
    let at = colours.findIndex((o, n) => n > 0 && o.every((v, k) => v === mine[k]));
    if (at < 0) at = colours.length < 16 ? colours.push(mine) - 1 : 15;
    return at.toString(16);
  });
  if (digits.every((d) => d === "0")) refuse("drawing_image_empty");
  while (colours.length < 16) colours.push([0, 0, 0]);
  return { pose: digits.join(""), colours, smaller: scale < 1, solid: !digits.includes("0") };
}

export function drawingHandlers(world: World) {
  /** What has been drawn, by its subject. */
  const drawn = new Map<string, { subject: Subject; sheet: Sheet }>();
  const mine: Omit<MineDrawn, "maps">[] = [];
  /** The poses and the pace of a thing, as the game plays them. */
  const loop = (poses: number, beats: MonBeat[]) => ({
    poses: Array.from({ length: poses }, (_, n) => ({ key: "loop", n: poses > 1 ? n + 1 : 0 })),
    moves: beats.length > 1 ? [{ key: "loop", steps: beats.map((b) => ({ pose: b.pose, flip: false, ms: Math.round((b.ticks * 1000) / 60) })) }] : [],
  });
  const add = (kind: MineDrawn["kind"], given: string, sheet: Sheet, beats?: MonBeat[]): Subject => {
    const name = given.trim();
    if (!name) refuse("drawing_name_empty");
    const word = name.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^A-Za-z0-9]+/g, "_").toUpperCase();
    let id = `${kind === "trainer" ? "TRAINER_PIC" : "OBJ_EVENT_GFX"}_FORGE_${word}`;
    while (mine.some((m) => m.id === id)) id += "_2";
    mine.push({ kind, id, name, ...(beats ? { moving: { poses: sheet.poses.length, beats } } : {}) });
    const subject: Subject = { kind: kind === "trainer" ? "trainer" : "person", id };
    drawn.set(subjectKey(subject), { subject, sheet: structuredClone(sheet) });
    names();
    return subject;
  };
  const person = (id: string): Subject => ({ kind: "person", id });
  const heroes = (): DrawingsView["heroes"] =>
    [false, true].map((girl) => [
      { key: "walk", subject: person(world.data.sprites.filter((s) => !s.id.includes("FORGE"))[girl ? 1 : 0].id) },
      { key: "head", subject: { kind: "head", girl } as Subject },
    ]) as DrawingsView["heroes"];
  /** The Pokémon whose male and female no longer have the same colours. */
  const apart = new Set<string>();
  /** The first Pokémon goes behind the hero. */
  let follow = false;
  const twoSexes = (id: string) => !id.startsWith("SPECIES_FORGE_") && seed(id) % 2 === 0;
  const seed = (id: string) => [...id].reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 360, 7);

  const born = (s: Subject): Omit<OpenedSheet, "changed" | "recoloured" | "sheet"> & { sheet: Sheet } => {
    const free = { colours: "free" as const, lists: [], same: [], tinted: [], reduced: false, floors: [] };
    if (s.kind === "berry") {
      const colours = list(110);
      if (s.id === "soil") return { ...free, sheet: { width: 16, height: 16, poses: [pose(16, 16, [[3, 9, 10, 4, 12]])], colours }, poses: [{ key: "berry_planted", n: 0 }], moves: [] };
      const steps = [0, 1].map((p) => ({ pose: p, flip: false, ms: 533 }));
      if (s.id === "sprout") return { ...free, sheet: { width: 16, height: 16, poses: [0, 1].map((n) => pose(16, 16, [[3, 10, 10, 3, 12], [7 + n, 5, 2, 5, 6]])), colours }, poses: [1, 2].map((n) => ({ key: "berry_sprouted", n })), moves: [{ key: "berry_sprouted", steps }] };
      const tree = (big: number, n: number): Box[] => [[7, 16, 2, 14, 12], [4 - big, 12 - big * 4 + n, 8 + big * 2, 10 + big * 2, 5 + big], ...(big > 1 ? ([[5, 12 + n, 2, 2, 14], [9, 9 + n, 2, 2, 14]] as Box[]) : [])];
      const keys = ["berry_taller", "berry_flowering", "berry_berries"];
      return {
        ...free,
        sheet: { width: 16, height: 32, poses: keys.flatMap((_, big) => [0, 1].map((n) => pose(16, 32, tree(big, n)))), colours },
        poses: keys.flatMap((key) => [1, 2].map((n) => ({ key, n }))),
        moves: keys.map((key, k) => ({ key, steps: steps.map((x) => ({ ...x, pose: x.pose + k * 2 })) })),
      };
    }
    if (s.kind === "film") {
      const none: InFilm = { looks: [], fixed: [], after: [], theirs: {}, back: [], twins: [], squares: null, mon: null, whole: false };
      const whole = { poses: [{ key: "whole", n: 0 }], moves: [] };
      const colours = list(seed(s.id));
      if (s.id === "s1_plants" || s.id === "sea") {
        const sheet: Sheet = { width: 240, height: 160, poses: [pose(240, 160, hills(1))], colours: [...colours, ...list(seed(s.id) + 90)] };
        return { ...free, ...whole, sheet, film: { ...none, squares: [squaresOf(sheet).size, SQUARES], whole: true, fixed: s.id === "sea" ? [8] : [] } };
      }
      if (s.id === "trees_far") return { ...free, ...whole, tinted: ["torchic"], sheet: { width: 240, height: 160, poses: [pose(240, 160, hills(0))], colours, looks: [list(seed(s.id) + 30)] }, film: { ...none, looks: ["day", "sunset"], theirs: { torchic: [1, 2, 3] }, squares: [12, SQUARES], whole: true } };
      const steps = [0, 1].map((p) => ({ pose: p, flip: false, ms: 200 }));
      const twins: InFilm["twins"] = s.id === "water_drop" ? [[[0, 0, 0], [1, 0, 0]]] : [];
      return { ...free, sheet: { width: 32, height: 32, poses: [0, 4].map((n) => pose(32, 32, half(beast(n)))), colours }, poses: [1, 2].map((n) => ({ key: "film_move", n })), moves: [{ key: "film_move", steps }], film: { ...none, twins } };
    }
    if (s.kind === "backdrop") {
      const sheet: Sheet = { width: 240, height: 112, poses: [pose(240, 112, hills(1))], colours: [...list(seed(s.id)), ...list(seed(s.id) + 90), ...list(seed(s.id) + 180)] };
      return { ...free, sheet, poses: [{ key: "whole", n: 0 }], moves: [], film: { looks: [], fixed: [], after: [], theirs: {}, back: [], twins: [], squares: [squaresOf(sheet).size, SQUARES], mon: null, whole: true } };
    }
    if (s.kind === "person") {
      const others = world.data.sprites.filter((o) => o.id !== s.id && !o.id.includes("FORGE")).map((o) => o.id);
      return { ...free, tinted: s.id.includes("FORGE") ? [] : others.slice(0, 2), sheet: { width: 16, height: 32, poses: WALK.map((p) => pose(16, 32, someone(p.n))), colours: list(seed(s.id)) }, poses: WALK, moves: WALKS };
    }
    if (s.kind === "trainer") return { ...free, sheet: { width: 64, height: 64, poses: [pose(64, 64, someone(0).map(([x, y, w, h, c]) => [x * 2 + 16, y * 2, w * 2, h * 2, c]))], colours: list(seed(s.id)) }, poses: [{ key: s.behind ? "back" : "front", n: 0 }], moves: [] };
    if (s.kind === "pokemon") {
      const colours = list(seed(s.id));
      if (s.which === "footprint") return { ...free, colours: "print", sheet: { width: 16, height: 16, poses: [pose(16, 16, [[4, 6, 8, 7, 1], [3, 3, 2, 3, 1], [11, 3, 2, 3, 1]])], colours: [[248, 248, 248], [96, 96, 96], ...Array.from({ length: 14 }, (): Colour => [0, 0, 0])] }, poses: [{ key: "footprint", n: 0 }], moves: [] };
      if (s.which === "icon" || s.which === "icon_female") {
        const steps = [0, 1].map((p) => ({ pose: p, flip: false, ms: 133 }));
        const sheet = { width: 32, height: 32, poses: [pose(32, 32, half(beast(0))), pose(32, 32, half(beast(4)))], colours };
        const small = { ...free, sheet, poses: [1, 2].map((n) => ({ key: "icon", n })), moves: [{ key: "icon", steps }] };
        // One of the person's own has colours of its own.
        return monOf(s) ? small : { ...small, colours: "lists", lists: LISTS, sheet: { ...sheet, colours: LISTS[1], list: 1 } };
      }
      if (s.which === "follow" || s.which === "follow_female") {
        const sides = ["south", "north", "west"];
        return {
          ...free,
          sheet: { width: 32, height: 32, poses: sides.flatMap(() => [0, 4].map((n) => pose(32, 32, half(beast(n))))), colours, shiny: list(seed(s.id) + 40) },
          poses: sides.flatMap((side) => ["face", "go"].map((key) => ({ key, side, n: 0 }))),
          moves: sides.map((side, i) => ({ key: "go", side, steps: [0, 1].map((n) => ({ pose: i * 2 + n, flip: false, ms: 133 })) })),
        };
      }
      const steps = [1, 0].map((p) => ({ pose: p, flip: false, ms: 260 }));
      return {
        ...free,
        ...(twoSexes(s.id) ? { tinted: apart.has(s.id) ? [] : [s.id], floors: [4, 4, 0] } : {}),
        sheet: { width: 64, height: 64, poses: [beast(0), beast(6), beast(0).slice(0, 5)].map((b) => pose(64, 64, b)), colours, shiny: list(seed(s.id) + 40) },
        poses: [{ key: "front", n: 1 }, { key: "front", n: 2 }, { key: "back", n: 0 }],
        moves: [{ key: "front", steps }],
      };
    }
    const side = s.kind === "item" ? 24 : s.kind === "head" ? 16 : 64;
    const high = s.kind === "speech" ? 96 : side;
    return { ...free, sheet: { width: side, height: high, poses: [pose(side, high, [[side >> 2, high >> 2, side >> 1, high >> 1, 5], [(side >> 2) + 2, (high >> 2) + 2, side >> 2, high >> 3, 13]])], colours: list(seed(subjectKey(s))) }, poses: [{ key: s.kind, n: 0 }], moves: [] };
  };
  const monOf = (s: Subject) => (s.kind === "pokemon" ? world.mons().find((m) => s.id === `SPECIES_FORGE_${m.id}`) : undefined);
  const isMine = (s: Subject) => "id" in s && (mine.some((m) => m.id === s.id) || !!monOf(s));
  const byHand = (s: Subject, sheet?: Sheet) => {
    const [mon, which] = [monOf(s), s.kind === "pokemon" && s.which];
    if (mon && which === "battle") mon.hand = { ...mon.hand, battle: !!sheet };
    if (mon && which === "icon") mon.hand = { ...mon.hand, icon: sheet && 6 };
    if (mon && which === "footprint") mon.hand = { ...mon.hand, footprint: !!sheet };
  };
  const open = (s: Subject): OpenedSheet => {
    const had = drawn.get(subjectKey(s));
    const first = born(s);
    const recoloured = !!had && !isMine(s) && JSON.stringify(had.sheet.colours) !== JSON.stringify(first.sheet.colours);
    const moving = mine.find((m) => s.kind === "person" && m.id === s.id)?.moving;
    return structuredClone({ ...first, ...(moving ? loop(moving.poses, moving.beats) : {}), ...(had ? { sheet: had.sheet } : {}), changed: !!had && (!isMine(s) || !!monOf(s)), recoloured });
  };
  const uses = (id: string) =>
    Object.entries(world.written())
      .filter(([, what]) => JSON.stringify(what).includes(`"${id}"`))
      .map(([map]) => map);
  const names = () => {
    const plain = <T extends { id: string }>(all: T[]) => all.filter((x) => !x.id.includes("_FORGE_"));
    world.data.sprites = [...mine.filter((m) => m.kind !== "trainer").map(({ id, name }) => ({ id, name })), ...plain(world.data.sprites)];
    world.trainers.splice(0, world.trainers.length, ...mine.filter((m) => m.kind === "trainer").map(({ id, name }) => ({ id, name, class: null, other_game: false })), ...plain(world.trainers));
  };

  return {
    /** The picture of something that has been drawn, for the lists of the rest of the screens. */
    seen: (s: Subject) => {
      const had = drawn.get(subjectKey(s));
      return had && picture(had.sheet);
    },
    handlers: {
      dibujos_ver: (): DrawingsView => ({
        available: true,
        people: world.data.sprites.map((s) => s.id),
        walkers: world.data.sprites.map((s) => s.id),
        seeds: world.data.sprites.map((s) => s.id),
        trainers: world.trainers.map((p) => ({ kind: "trainer", id: p.id })),
        heroes: heroes(),
        items: world.data.items.map((i) => i.id),
        berries: ["soil", "sprout", ...world.data.items.slice(0, 2).map((i) => i.id)],
        backdrops: [],
        films: FILMS,
        follow,
        mine: mine.map((m) => ({ ...m, maps: uses(m.id) })),
        changed: [...drawn.values()].map((d) => d.subject).filter((s) => !isMine(s)),
        room_people: 100 - mine.length,
        room_trainers: 90 - mine.length,
      }),
      dibujos_fotos: (a: Record<string, unknown>) => (a.cuales as Subject[]).map((s) => picture(open(s).sheet)),
      dibujos_objetos: () => Object.fromEntries(world.data.items.map((i) => [i.id, picture(open({ kind: "item", id: i.id }).sheet)])),
      dibujo_partes: (a: Record<string, unknown>): MonPart[] => (twoSexes(a.especie as string) ? ["battle", "female", "icon", "footprint", "follow"] : ["battle", "icon", "footprint", "follow"]),
      dibujo_abrir: (a: Record<string, unknown>) => open(a.cual as Subject),
      dibujo_guardar: (a: Record<string, unknown>) => {
        const subject = a.cual as Subject;
        drawn.set(subjectKey(subject), { subject, sheet: structuredClone(a.hoja as Sheet) });
        byHand(subject, a.hoja as Sheet);
        if (subject.kind === "pokemon" && a.aparte) apart.add(subject.id);
        return open(subject);
      },
      dibujo_devolver: (a: Record<string, unknown>) => {
        drawn.delete(subjectKey(a.cual as Subject));
        byHand(a.cual as Subject);
        return open(a.cual as Subject);
      },
      dibujo_empezar: (a: Record<string, unknown>): OpenedSheet => {
        const from: Subject = a.tipo === "person" ? person((a.desde as string) ?? "") : { kind: "trainer", id: (a.desde as string) ?? "" };
        const as = open(from);
        const opened = { ...as, same: [], tinted: [], changed: false, recoloured: false };
        if (a.desde) return opened;
        const [width, height] = (a.tamano as [number, number]) ?? [64, 64];
        return { ...opened, sheet: { width, height, poses: opened.poses.map(() => "0".repeat(width * height)), colours: [opened.sheet.colours[0], ...FIRST] } };
      },
      dibujo_nuevo: (a: Record<string, unknown>): Subject => add(a.tipo as NewDrawn, a.nombre as string, a.hoja as Sheet),
      cosa_empezar: (a: Record<string, unknown>): OpenedSheet => {
        const as = open(person((a.desde as string) ?? ""));
        const [width, height] = a.tamano as [number, number];
        const blank: Sheet = { width, height, poses: ["0".repeat(width * height)], colours: [as.sheet.colours[0], ...FIRST] };
        return { ...as, ...loop(1, []), same: [], tinted: [], changed: false, recoloured: false, sheet: a.desde ? { ...as.sheet, poses: as.sheet.poses.slice(0, 1) } : blank };
      },
      cosa_nueva: (a: Record<string, unknown>): Subject => add("thing", a.nombre as string, a.hoja as Sheet, a.ritmo as MonBeat[]),
      cosa_guardar: (a: Record<string, unknown>) => {
        const [sheet, beats] = [structuredClone(a.hoja as Sheet), a.ritmo as MonBeat[]];
        mine.find((m) => m.id === a.id)!.moving = { poses: sheet.poses.length, beats };
        const subject = person(a.id as string);
        drawn.set(subjectKey(subject), { subject, sheet });
      },
      dibujo_nombre: (a: Record<string, unknown>) => {
        const one = mine.find((m) => m.id === a.id);
        if (one) one.name = a.nombre as string;
        names();
      },
      dibujo_quitar: (a: Record<string, unknown>) => {
        const maps = uses(a.id as string);
        if (maps.length > 0) refuse("drawing_used", maps.join(", "));
        const at = mine.findIndex((m) => m.id === a.id);
        const [gone] = mine.splice(at, 1);
        drawn.delete(subjectKey(gone.kind === "trainer" ? { kind: "trainer", id: gone.id } : person(gone.id)));
        names();
      },
      dibujo_de_imagen: async (a: Record<string, unknown>) => {
        const sheet = structuredClone(a.hoja as Sheet);
        const got = await brought(a.imagen as string, sheet, a.suelo as number | null);
        sheet.poses[a.pose as number] = got.pose;
        if (a.colores === "free") sheet.colours = got.colours;
        return { sheet, notes: { smaller: got.smaller, fewer_colours: false, solid: got.solid }, all: false };
      },
      dibujo_de_tira: async (a: Record<string, unknown>) => {
        const got = await moving(a.imagen as string, a.hoja as Sheet, a.suelo as number | null, a.ocupados as number[], a.colores === "free");
        return { sheet: got.sheet, notes: { smaller: got.smaller, fewer_colours: got.fewer, solid: got.sheet.poses.every((p) => !p.includes("0")) }, all: true };
      },
      dibujo_de_imagen_pelicula: async (a: Record<string, unknown>) => {
        const sheet = structuredClone(a.hoja as Sheet);
        const got = await brought(a.imagen as string, sheet, null);
        sheet.poses[a.pose as number] = got.pose;
        sheet.colours.splice(0, 16, ...got.colours);
        return { sheet, notes: { smaller: got.smaller, fewer_colours: false, solid: got.solid, fewer_squares: false }, all: false };
      },
      dibujo_cuadritos: (a: Record<string, unknown>): [number, number] => [squaresOf(a.hoja as Sheet).size, SQUARES],
      // The ones that do not fit become the first one: enough to see that it fits.
      dibujo_simplificar: (a: Record<string, unknown>): Sheet => {
        const sheet = structuredClone(a.hoja as Sheet);
        const px = [...sheet.poses[0]];
        const kept = [...squaresOf(sheet)].slice(0, SQUARES).map(([square]) => square);
        for (let y = 0; y < sheet.height; y += 8)
          for (let x = 0; x < sheet.width; x += 8) {
            const at = (i: number) => (y + (i >> 3)) * sheet.width + x + (i & 7);
            const square = Array.from({ length: 64 }, (_, i) => px[at(i)]).join("");
            if (!kept.includes(square)) [...kept[0]].forEach((c, i) => (px[at(i)] = c));
          }
        sheet.poses[0] = px.join("");
        return sheet;
      },
      dibujos_seguir: (a: Record<string, unknown>) => {
        follow = a.si as boolean;
      },
      dibujo_exportar: () => undefined,
      dibujo_icono: (a: Record<string, unknown>): Sheet => open({ kind: "pokemon", id: a.especie as string, which: "icon" }).sheet,
    },
  };
}
