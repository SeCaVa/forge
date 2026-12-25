// The sound of the browser-only stand-in (see `mock.ts`): plain whistles, never the game's.
import type { BattleMusic, Choice, Cry, CryFrom, Song, SongUse, SoundView, TriedSong, Tune } from "./api";
import { OWN_SONG, SONG_NAME_MAX, takes, wavOf } from "./sound";

interface World {
  data: { music: Choice[]; species: Choice[] };
  /** The songs the maps have, by their folder. */
  places: () => Record<string, { music: string }>;
}

const RATE = 13379;
const url = (bytes: Uint8Array): string => `data:audio/wav;base64,${btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""))}`;

/** A whistle that is another one for each thing that is asked for. */
function whistle(of: string, seconds: number, loud = 0.3): string {
  const seed = [...of].reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 997, 7);
  const samples = new Float32Array(Math.round(seconds * RATE));
  for (let i = 0; i < samples.length; i++) {
    const step = Math.floor((i / RATE) * 4);
    samples[i] = loud * Math.sin((2 * Math.PI * i * (220 + ((seed * (step + 3)) % 440))) / RATE);
  }
  return url(wavOf(samples, RATE));
}

/** What a file is said to be long: the mock does not read it. */
const long = (tune: Tune, file: string | null, was: Song | undefined): number => (!file ? (was?.made.seconds ?? 60) : tune.kind === "audio" ? Math.max(1, (file.length * 0.75) / 2 / RATE) : 83);

export function soundHandlers(world: World) {
  let songs: Song[] = [];
  let cries: Record<string, Cry> = {};
  let battle: BattleMusic = {};

  const uses = (id: string): SongUse[] => [
    ...Object.entries(world.places()).flatMap(([name, p]) => (p.music === id ? [{ kind: "place" as const, name }] : [])),
    ...(Object.entries(battle).some(([k, v]) => k !== "people" && v === id) ? [{ kind: "battle" as const }] : []),
    ...Object.entries(battle.people ?? {}).flatMap(([key, v]) => (v === id ? [{ kind: "trainer" as const, name: key.split("/")[1] }] : [])),
  ];
  const listed = () => {
    const rest = world.data.music.filter((m) => !m.id.startsWith(OWN_SONG));
    world.data.music = [...songs.map((s) => ({ id: s.id, name: s.name })), ...rest];
  };
  const made = (tune: Tune, file: string | null): NonNullable<Tune["made"]> => {
    const seconds = long(tune, file, songs.find((s) => s.slot === tune.slot));
    return { seconds, parts: tune.kind === "midi" ? 6 : 0, left_out: 0, bytes: tune.kind === "midi" ? 4096 : takes(seconds, tune.small) };
  };
  const cried = (from: CryFrom, file: string | null) => {
    if (from.kind === "own" && !file) throw { code: "sound_none", detail: "" };
    return whistle(JSON.stringify(from) + (file?.length ?? ""), 0.8);
  };

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    sonido_ver: (): SoundView => ({
      available: true,
      songs: songs.map((s) => ({ ...s, uses: uses(s.id) })),
      room: 64,
      cries: structuredClone(cries),
      battle: structuredClone(battle),
      trainers: [{ key: "MiCueva/Pepe", name: "Pepe", map: "MiCueva" }],
      space: { size: 32 * 1024 * 1024, used: 29 * 1024 * 1024, own: songs.reduce((n, s) => n + s.made.bytes, 0) },
    }),
    sonido_oir: (a) => whistle(a.que as string, (a.que as string).startsWith("MUS_") ? 6 : 0.8),
    sonido_cancion_probar: (a): TriedSong => {
      const tune = a.cancion as Tune;
      return { song: { ...tune, made: made(tune, a.fichero as string | null) }, sound: whistle(tune.name, a.empalme ? 4 : 8, (0.3 * tune.volume) / 100) };
    },
    sonido_cancion_guardar: (a) => {
      const tune = a.cancion as Tune;
      if (tune.name.trim() === "" || tune.name.length > SONG_NAME_MAX) throw { code: "sound_name", detail: tune.name };
      if (songs.some((s) => s.slot !== tune.slot && s.name.toLowerCase() === tune.name.toLowerCase())) throw { code: "sound_name_taken", detail: tune.name };
      const slot = tune.slot || Math.max(0, ...songs.map((s) => s.slot)) + 1;
      const song: Song = { ...tune, slot, id: `${OWN_SONG}${slot}`, made: made(tune, a.fichero as string | null), uses: [] };
      songs = [...songs.filter((s) => s.slot !== slot), song].sort((x, y) => x.slot - y.slot);
      listed();
      return structuredClone(song);
    },
    sonido_cancion_nombre: (a) => {
      songs = songs.map((s) => (s.id === a.id ? { ...s, name: a.nombre as string } : s));
      listed();
    },
    sonido_cancion_quitar: (a) => {
      songs = songs.filter((s) => s.id !== a.id);
      for (const p of Object.values(world.places())) if (p.music === a.id) p.music = "MUS_LITTLEROOT";
      battle = Object.fromEntries(Object.entries(battle).filter(([k, v]) => k === "people" || v !== a.id));
      listed();
    },
    sonido_grito_probar: (a) => ({ seconds: 0.8, sound: cried(a.grito as CryFrom, a.fichero as string | null) }),
    sonido_grito_guardar: (a) => {
      const [who, from] = [a.especie as string, a.grito as CryFrom | null];
      const rest = Object.fromEntries(Object.entries(cries).filter(([id]) => id !== who));
      cries = from ? { ...rest, [who]: { ...from, seconds: 0.8, bytes: 8192 } } : rest;
    },
    sonido_grito_quitar: (a) => {
      cries = Object.fromEntries(Object.entries(cries).filter(([id]) => id !== a.especie));
    },
    sonido_combate_guardar: (a) => {
      battle = structuredClone(a.combate as BattleMusic);
    },
  };
  return handlers;
}
