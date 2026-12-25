// The moves, the items, the game's Pokémon and the rules of the browser-only stand-in (see `mock.ts`): made-up ones.
import type { Choice, DexText, GameItem, GameMon, GameMove, ItemSaid, MonChange, MonModel, MonMotion, MonMoves, MoveSaid, Moving, OwnItem, OwnMove, Rules, RulesView } from "./api";
import { BACKS, KINDS } from "./motion";

interface World {
  data: { items: Choice[]; species: Choice[] };
  kit: { types: Choice[]; moves: { id: string; name: string; type: string; power: number; category: string }[]; stones: string[] };
  model: (species: string) => unknown;
  mons: () => { id: string; base: string; motion?: MonMotion }[];
}

const upper = (name: string) => name.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toUpperCase().replace(/[^A-Z0-9]+/g, "_");

/** Roughly the lines a text would take. */
function lines(text: string, wide: number, most: number): DexText {
  const out: string[] = [];
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const last = out[out.length - 1];
    if (last !== undefined && last.length + word.length < wide) out[out.length - 1] = `${last} ${word}`;
    else out.push(word);
  }
  return { lines: out, most, bad_char: /[<>#~$]/.exec(text)?.[0] ?? null };
}

/** Something new gets the name it is known by the first time it is kept, and the first free place. */
function kept<T extends { id: string; slot: number }>(all: T[], one: T, name: string): T {
  const old = all.findIndex((o) => o.id === one.id);
  if (old >= 0) all[old] = one;
  else {
    one.id = upper(name);
    while (all.some((o) => o.id === one.id)) one.id += "_2";
    while (all.some((o) => o.slot === one.slot)) one.slot++;
    all.push(one);
  }
  return structuredClone(one);
}

export function dataHandlers({ data, kit, model, mons }: World): Record<string, (a: Record<string, unknown>) => unknown> {
  const texts = ["Un golpe con todo el cuerpo.", "Una chispa que puede paralizar.", "Un aire que lo mueve todo.", "Quien lo usa se queda dormido."];
  const moves: GameMove[] = kit.moves.map((m, i) => ({ ...m, category: m.category as GameMove["category"], accuracy: i === 3 ? 0 : 100 - i * 5, pp: 35 - i * 5, text: texts[i] ?? texts[0], powered: i < 3 }));
  const items: GameItem[] = data.items.map((c, i) => ({
    ...c,
    plural: `${c.name}s`,
    text: "Lo que hace este objeto de prueba.",
    price: 100 * (i + 1),
    kind: (["medicine", "medicine", "ball", "ball", "medicine", "stone"] as const)[i] ?? "other",
    ...(i < 2 ? { amount: { unit: "heal" as const, n: 20 * (i + 1) } } : {}),
    copies: true,
    named: true,
    priced: true,
    evolves: i === 5,
  }));
  items.push({ id: "ITEM_LETTER", name: "Carta de prueba", plural: "Cartas de prueba", text: "Una carta.", price: 0, kind: "key", copies: false, named: true, priced: false, evolves: false });
  const [names, moveNames] = [data.items.map((c) => ({ ...c })), kit.moves.map((c) => ({ ...c }))];
  const changedMoves: Record<string, MoveSaid> = {};
  const changedItems: Record<string, ItemSaid> = {};
  const changedMons: Record<string, MonChange> = {};
  let ownMoves: OwnMove[] = [];
  let ownItems: OwnItem[] = [];
  let rules: Rules = {};

  /** The rest of the app calls them by what they are called now. */
  const tell = () => {
    const mine = ownItems.map((o) => ({ id: `ITEM_FORGE_${o.id}`, name: o.name ?? "" }));
    data.items.splice(0, data.items.length, ...mine, ...names.map((c) => ({ ...c, name: changedItems[c.id]?.name ?? c.name })));
    const like = (o: OwnMove) => moveNames.find((m) => m.id === o.base) ?? moveNames[0];
    const new_ = ownMoves.map((o) => ({ ...like(o), ...(o as object), id: `MOVE_FORGE_${o.id}` }) as (typeof moveNames)[number]);
    kit.moves.splice(0, kit.moves.length, ...new_, ...moveNames.map((c) => ({ ...c, ...(changedMoves[c.id] as object) })));
  };
  const say = <T extends object>(all: Record<string, T>, id: string, said: T): T => {
    if (Object.keys(said).length > 0) all[id] = structuredClone(said);
    else delete all[id];
    tell();
    return structuredClone(said);
  };
  const plain = data.species.map((c) => ({ ...c }));
  const fronts = KINDS.flatMap((k) => k.ways.map(([, id]) => id));
  /** How each of them moves: whoever is like another, as that one does. */
  const moving = (id: string): Moving => {
    const mine = mons().find((m) => id === `SPECIES_FORGE_${m.id}`);
    const born: MonMoves = { beats: [{ pose: 0, ticks: 10 }, { pose: 1, ticks: 25 }], front: fronts[(id.length * 7) % fronts.length], wait: 0, back: "BACK_ANIM_H_SHAKE" };
    const first = mine ? moving(mine.base).now : born;
    return structuredClone({ now: { ...first, ...(mine ? mine.motion : changedMons[id]?.motion) }, first, two: true, can: true, fronts, backs: Object.keys(BACKS) });
  };

  return {
    movimientos_ver: () => structuredClone({ available: true, moves, types: kit.types, changed: changedMoves, own: ownMoves, room: 60, name_length: 16, lines: 2 }),
    movimiento_cambiar: (a) => say(changedMoves, a.id as string, a.cambio as MoveSaid),
    movimiento_propio: (a) => {
      const one = kept(ownMoves, structuredClone(a.movimiento) as OwnMove, (a.movimiento as OwnMove).name ?? "");
      tell();
      return one;
    },
    movimiento_quitar: (a) => {
      ownMoves = ownMoves.filter((o) => o.id !== a.id);
      tell();
    },
    movimiento_texto: (a) => lines(a.texto as string, 28, 2),
    objetos_ver: () => structuredClone({ available: true, items, changed: changedItems, own: ownItems, room: 100, name_length: 19, plural_length: 21, lines: 3, max_amount: 250, max_price: 999999 }),
    objeto_cambiar: (a) => say(changedItems, a.id as string, a.cambio as ItemSaid),
    objeto_propio: (a) => {
      const one = kept(ownItems, structuredClone(a.objeto) as OwnItem, (a.objeto as OwnItem).name ?? "");
      tell();
      return one;
    },
    objeto_quitar: (a) => {
      ownItems = ownItems.filter((o) => o.id !== a.id);
      tell();
    },
    objeto_texto: (a) => ({ ...lines(a.texto as string, 18, 3), plural: a.nombre ? `${(a.nombre as string).trim()}s` : "" }),
    pokemon_juego_ver: () => structuredClone({ available: true, changed: changedMons, issues: [] }),
    pokemon_juego_modelo: (a): GameMon => {
      const its = model(a.especie as string) as MonModel;
      const next = its.evolves[0];
      return { ...its, name: plain.find((c) => c.id === a.especie)?.name ?? "", turns: next ? [{ species: next, how: { kind: "level", level: 16 } }] : [], catch: 45, exp: 64 };
    },
    pokemon_juego_cambiar: (a) => {
      const id = a.especie as string;
      const said = say(changedMons, id, a.cambio as MonChange);
      const now = data.species.find((c) => c.id === id);
      if (now) now.name = said.name ?? plain.find((c) => c.id === id)?.name ?? now.name;
      return said;
    },
    pokemon_movimiento: (a) => moving(a.especie as string),
    pokemon_movimiento_guardar: (a) => {
      const [id, said] = [a.especie as string, a.movimiento as MonMotion];
      const motion = Object.keys(said).length > 0 ? structuredClone(said) : undefined;
      const mine = mons().find((m) => id === `SPECIES_FORGE_${m.id}`);
      if (mine) mine.motion = motion;
      else {
        const { motion: _, ...rest } = changedMons[id] ?? {};
        say(changedMons, id, { ...rest, ...(motion && { motion }) });
      }
      return moving(id);
    },
    reglas_leer: (): RulesView => ({
      rules: structuredClone(rules),
      available: ["wits", "items", "level", "cap", "share", "no_bag", "free_hms", "forget_hms", "lasting_machines", "poison", "shiny", "walk_indoors", "same_light", "speed", "follow"],
      leaders: [15, 19, 24, 29, 31, 33, 42, 46, 58],
      shinies: [4096, 1024, 512, 128],
      follows: true,
    }),
    reglas_guardar: (a) => structuredClone((rules = structuredClone(a.reglas) as Rules)),
  };
}
