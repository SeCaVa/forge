// What the game has in its places, for the browser-only stand-in (see `mock.ts`): made-up people with made-up words.
import type { BaseChange, BaseLine, BasePerson, BasePlace, BaseTrainer, Stance, TrainerEntry, TrainerShape, When } from "./base";
import type { Npc } from "../scene/model";

interface World {
  /** What is written in the project of each map, with the person's own people. */
  scenes: Record<string, unknown>;
  shown: (text: string) => { boxes: string[][]; bad_char: string | null };
}

const TEXTS: Record<string, string> = {
  hello: "¡Buenas, {JUGADOR}! Hoy hace un día estupendo.",
  bye: "Vuelve cuando quieras.",
  gift: "Toma, esto es para ti: {OBJETO}.",
  given: "¿Te sirvió lo que te di?",
  dare: "¡Eh! ¿Combatimos?",
  beaten: "¡Qué bien combates!",
  sign: "PUEBLO DE PRUEBA\nDonde se prueba todo.",
  arrival: "¿Quién anda ahí?",
};
const TAGS = [
  { tag: "{JUGADOR}", kind: "player" },
  { tag: "{OBJETO}", kind: "item" },
];
const SHARED: Record<string, string[]> = { bye: ["Route101"] };
const TRAINERS: Record<string, BaseTrainer> = {
  TRAINER_ANA: { name: "Ana", pic: "TRAINER_PIC_CHICA", class: "TRAINER_CLASS_JOVEN", items: [], team: [{ species: "SPECIES_ZIGZAGOON", level: 5, item: null, moves: [] }] },
  TRAINER_ANA_2: {
    name: "Ana",
    pic: "TRAINER_PIC_CHICA",
    class: "TRAINER_CLASS_JOVEN",
    items: ["ITEM_POTION"],
    team: [
      { species: "SPECIES_ZIGZAGOON", level: 25, item: null, moves: [] },
      { species: "SPECIES_RALTS", level: 26, item: "ITEM_ANTIDOTE", moves: ["MOVE_A", "MOVE_B"] },
    ],
  },
  TRAINER_BRUNO: { name: "Bruno", pic: "TRAINER_PIC_MONTANERO", class: "TRAINER_CLASS_MONTANERO", items: [], team: [{ species: "SPECIES_RALTS", level: 9, item: null, moves: [] }] },
};
const CLASSES: Record<string, string> = { TRAINER_CLASS_JOVEN: "Joven", TRAINER_CLASS_MONTANERO: "Montañero", TRAINER_CLASS_EXPERTA: "Experta" };

export function baseHandlers({ scenes, shown }: World): Record<string, (args: Record<string, unknown>) => unknown> {
  const texts: Record<string, string> = {};
  const trainers: Record<string, BaseTrainer> = {};
  const changes: Record<string, Record<number, BaseChange>> = {};
  const out: Record<string, Set<string>> = {};
  const goneOf = (map: string) => (out[map] ??= new Set());
  const changesOf = (map: string) => (changes[map] ??= {});

  const say = (id: string, ...when: When[]): BaseLine => {
    const [original, now] = [TEXTS[id], texts[id] ?? TEXTS[id]];
    return { id, when, text: { now, original, changed: now !== original, tags: TAGS.filter((g) => original.includes(g.tag)), word: false }, here: 1, maps: SHARED[id] ?? [] };
  };
  const ownOf = (map: string) => (scenes[map] as { npcs?: Npc[] } | undefined)?.npcs ?? [];
  const person = (map: string, n: number, original: Stance, more: Partial<BasePerson>): BasePerson => {
    const change = changesOf(map)[n] ?? {};
    const instead = change.instead ? (ownOf(map).find((p) => p.id === change.instead)?.name ?? change.instead) : null;
    const { sprite = original.sprite, way = original.way, facing = original.facing, at = original } = change;
    return { n, kind: "person", original, change: structuredClone(change), instead, movable: true, uses: [], says: [], fights: [], gives: [], sprite, way, facing, x: at.x, y: at.y, ...more };
  };
  const place = (map: string): BasePlace => {
    if (map.includes("_")) return { map, same: [], people: [person(map, 0, { sprite: "OBJ_EVENT_GFX_TWIN", x: 3, y: 4, way: "still", facing: "down" }, { says: [say("bye")] })], signs: [], scenes: [] };
    return {
      map,
      same: [],
      people: [
        person(map, 0, { sprite: "OBJ_EVENT_GFX_TWIN", x: 16, y: 10, way: "wander", facing: "down" }, { says: [say("hello"), say("gift", { kind: "yes" }), say("given", { kind: "given" })], gives: ["ITEM_POTION"], uses: ["moves"] }),
        person(map, 1, { sprite: "OBJ_EVENT_GFX_GIRL_1", x: 11, y: 12, way: "look_around", facing: "left" }, {
          says: [say("dare", { kind: "challenge" }), say("beaten", { kind: "lose" }), say("bye", { kind: "after" })],
          fights: [
            { trainer: "TRAINER_ANA", when: [], rematch: 0 },
            { trainer: "TRAINER_ANA_2", when: [{ kind: "rematch" }], rematch: 1 },
          ],
        }),
        person(map, 2, { sprite: "OBJ_EVENT_GFX_OLD_MAN", x: 8, y: 6, way: "still", facing: "down" }, { kind: "item", gives: ["ITEM_SUPER_POTION"] }),
      ],
      signs: [{ id: "s0", tiles: [{ x: 15, y: 13 }], hidden: null, gone: goneOf(map).has("s0"), says: [say("sign")] }],
      scenes: [{ id: "c0", tiles: [{ x: 10, y: 2 }], gone: goneOf(map).has("c0"), says: [say("arrival")], fights: [], who: [0] }],
    };
  };
  const set = (map: string, n: number, change: BaseChange | null) => {
    if (change) changesOf(map)[n] = structuredClone(change);
    else delete changesOf(map)[n];
  };
  const keep = (map: string, npcs: Npc[]) => (scenes[map] = { format: 1, ...(scenes[map] as object | undefined), npcs });
  const trainer = (id: string) => trainers[id] ?? TRAINERS[id];

  return {
    base_lugar: (a) => structuredClone(place(a.mapa as string)),
    base_texto_vista: (a) => {
      const { boxes, bad_char } = shown(a.texto as string);
      const odd = /\{[^}]*\}?/g;
      const tag = [...(a.texto as string).matchAll(odd)].map((m) => m[0]).find((g) => !TAGS.some((k) => k.tag === g));
      return { boxes: tag ? [] : boxes, problem: tag ? ["base_text_tag", tag] : bad_char ? ["base_text_char", bad_char] : null };
    },
    base_texto_guardar: (a) => {
      if (a.texto === null || a.texto === TEXTS[a.cual as string]) delete texts[a.cual as string];
      else texts[a.cual as string] = a.texto as string;
    },
    base_persona_guardar: (a) => set(a.mapa as string, a.persona as number, a.cambio as BaseChange | null),
    base_persona_tomar: (a) => {
      const [map, n] = [a.mapa as string, a.persona as number];
      const p = place(map).people[n];
      const npc = { id: (a.nombre as string).toLowerCase().replace(/\W+/g, "_"), name: a.nombre, sprite: p.sprite, x: p.x, y: p.y, movement: "still", facing: p.facing, face_player: true, does: { kind: "say", texts: [p.says[0]?.text?.now ?? "…"] }, scene: [] } as unknown as Npc;
      keep(map, [...ownOf(map), npc]);
      set(map, n, { ...p.change, gone: true, instead: npc.id });
      return structuredClone(npc);
    },
    base_persona_devolver: (a) => {
      const [map, n] = [a.mapa as string, a.persona as number];
      const id = changesOf(map)[n]?.instead;
      keep(map, ownOf(map).filter((p) => p.id !== id));
      set(map, n, null);
    },
    base_quitar: (a) => {
      if (a.quitado) goneOf(a.mapa as string).add(a.cual as string);
      else goneOf(a.mapa as string).delete(a.cual as string);
    },
    base_lugar_vaciar: (a) => {
      const map = a.mapa as string;
      const p = place(map);
      for (const q of p.people) if ((q.kind === "person" || a.cosas) && !q.change.instead) set(map, q.n, { ...q.change, gone: true });
      for (const s of [...p.signs, ...p.scenes]) goneOf(map).add(s.id);
    },
    base_lugar_original: (a) => {
      const map = a.mapa as string;
      for (const p of place(map).people) if (!p.change.instead) set(map, p.n, null);
      goneOf(map).clear();
    },
    base_entrenadores: () =>
      Object.keys(TRAINERS).map((id): TrainerEntry => {
        const now = trainer(id);
        return { id, name: `${CLASSES[now.class]} ${now.name}`, was: now.name === TRAINERS[id].name ? undefined : TRAINERS[id].name, pic: now.pic, changed: id in trainers, rematch: id.endsWith("_2") ? 1 : 0, maps: id === "TRAINER_BRUNO" ? [] : ["OldaleTown"], unused: id === "TRAINER_BRUNO" };
      }),
    base_entrenador: (a): TrainerShape => {
      const id = a.cual as string;
      return structuredClone({ id, now: trainer(id), original: TRAINERS[id], changed: id in trainers, double: false, named: true, name_max: 10, team_max: 6, items_max: 4, moves_max: 4 });
    },
    base_entrenador_guardar: (a) => {
      if (a.entrenador) trainers[a.cual as string] = structuredClone(a.entrenador as BaseTrainer);
      else delete trainers[a.cual as string];
    },
  };
}
