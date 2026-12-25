// What `mock.ts` answers about the words of the world, without an engine: only for `npm run dev`.
import type { Backdrop, BackdropsView, BroughtSheet, ClassesView, Ground, OpenedSheet, OwnClass, Sheet, Words, WordsLook, WordsView } from "./api";

type Handlers = Record<string, (args: Record<string, unknown>) => unknown>;

const KNOWN: WordsView["known"] = [
  { kind: "pokemon", name: "Pokémon", feminine: false, letters: 7 },
  { kind: "ball", name: "Poké Ball", feminine: true, letters: 9 },
  { kind: "pokedex", name: "Pokédex", feminine: true, letters: 7 },
  { kind: "trainer", name: "Entrenador", feminine: false, letters: 10 },
  { kind: "center", name: "Centro Pokémon", feminine: false, letters: 14 },
  { kind: "mart", name: "Tienda Pokémon", feminine: true, letters: 14 },
  { kind: "gym", name: "Gimnasio", feminine: false, letters: 8 },
  { kind: "league", name: "Liga Pokémon", feminine: true, letters: 12 },
  { kind: "pc", name: "PC", feminine: false, letters: 2 },
  { kind: "pokenav", name: "Pokénav", feminine: false, letters: 7 },
  { kind: "pokeblock", name: "Pokécubo", feminine: false, letters: 8 },
  { kind: "bag", name: "Mochila", feminine: true, letters: 7 },
  { kind: "region", name: "Hoenn", feminine: false, letters: 5 },
];

const GROUNDS: Ground[] = ["grass", "long_grass", "plain", "sand", "water", "pond", "underwater", "mountain", "cave", "building", "gym", "leader", "elite", "champion", "villains", "legends"];

/** Some sky, some ground and where each one stands: made-up colours, never the game's. */
function meadow(n: number): Sheet {
  const poses = [Array.from({ length: 240 * 112 }, (_, i) => {
    const [x, y] = [i % 240, Math.floor(i / 240)];
    const on = (cx: number, cy: number, rx: number, ry: number) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 < 1;
    return on(176, 66, 60, 14) || on(66, 112, 70, 16) ? "3" : y < 40 ? "1" : "2";
  }).join("")];
  const colours = Array.from({ length: 48 }, (_, i): [number, number, number] => (i === 1 ? [160, 208, 248] : i === 2 ? [(n * 40) % 200, 176, 96] : i === 3 ? [(n * 40) % 200, 136, 64] : [0, 0, 0]));
  return { width: 240, height: 112, poses, colours };
}

/** A sign with a text of its own: a made-up plate, never the game's. */
function plate(text: string): string {
  const c = document.createElement("canvas");
  [c.width, c.height] = [120, 16];
  const pen = c.getContext("2d");
  if (!pen) return "";
  [pen.fillStyle, pen.font] = ["#384860", "bold 11px monospace"];
  pen.fillRect(0, 0, 120, 16);
  pen.fillStyle = "#f8f8f8";
  pen.fillText(text.toUpperCase(), 4, 12, 112);
  return c.toDataURL();
}

export function worldHandlers(): Handlers {
  let backdrops: Backdrop[] = [];
  let classes: OwnClass[] = [];
  const opened = (sheet: Sheet): OpenedSheet => ({ sheet, poses: [{ key: "whole", n: 0 }], moves: [], colours: "free", lists: [], same: [], tinted: [], changed: false, recoloured: false, reduced: false, floors: [] });
  const none = { smaller: false, fewer_colours: false, solid: false, fewer_squares: false };
  let words: Words = {};
  const look = (said: Words): WordsLook => ({
    issues: [],
    samples: KNOWN.filter((k) => said.words?.[k.kind]).map((k) => ({ before: `Aquí se habla de ${k.name}.`, after: `Aquí se habla de ${said.words?.[k.kind]?.one}.` })),
    changed: 1200,
    wrapped: 12,
    longer: 0,
    longest: [],
    shortened: [],
    signs: KNOWN.filter((k) => said.words?.[k.kind]).map((k) => ({ before: plate(k.name), after: plate(said.words?.[k.kind]?.one ?? "") })),
  });
  return {
    palabras_leer: (): WordsView => ({ words: structuredClone(words), known: KNOWN, spanish: true, title: "POKEMON EMER", most: 20, most_title: 12, available: true }),
    palabras_mirar: (a) => look(a.palabras as Words),
    palabras_guardar: (a) => look((words = structuredClone(a.palabras) as Words)),
    clases_ver: (): ClassesView => ({ available: true, classes: classes.map((c) => ({ ...c, maps: [] })), room: 100 - classes.length, name_length: 12 }),
    clase_guardar: (a) => {
      const one = structuredClone(a.clase) as OwnClass;
      one.id ||= `TRAINER_CLASS_FORGE_${Date.now()}`;
      classes = classes.some((c) => c.id === one.id) ? classes.map((c) => (c.id === one.id ? one : c)) : [...classes, one];
      return one;
    },
    clase_quitar: (a) => void (classes = classes.filter((c) => c.id !== a.id)),
    fondos_ver: (): BackdropsView => ({ available: true, backdrops: structuredClone(backdrops), grounds: GROUNDS, room: 60 - backdrops.length }),
    fondo_empezar: (a) => opened(meadow(a.desde ? GROUNDS.indexOf(a.desde as Ground) : 0)),
    fondo_traer: (): BroughtSheet => ({ sheet: meadow(3), notes: { ...none, fewer_colours: true }, all: false }),
    fondo_guardar: (a) => {
      const one = structuredClone(a.fondo) as Backdrop;
      one.id ||= `FONDO_${Date.now()}`;
      const key = (s: Backdrop["spots"][number]) => `${s.map}/${s.ground}`;
      const mine = new Set(one.spots.map(key));
      const others = backdrops.map((b) => (b.id === one.id ? one : { ...b, spots: b.spots.filter((s) => !mine.has(key(s))) }));
      backdrops = others.some((b) => b.id === one.id) ? others : [...others, one];
      return { backdrop: one, notes: none };
    },
    fondo_quitar: (a) => void (backdrops = backdrops.filter((b) => b.id !== a.id)),
  };
}
