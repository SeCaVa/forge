// The person's songs and cries, as the screens ask for them step by step.
import { t } from "../i18n";
import type { BattleMusic, Choice, Cry, CryFrom, Song, SongAgain, SoundView, Tune } from "./api";
import { number, typedNumber } from "./format";

/** What a song of the person's is called in the project. */
export const OWN_SONG = "MUS_FORGE_";
export const SONG_NAME_MAX = 40;
/** Times a second the game plays its samples: a recording is asked for like that. */
const RATE = 13379;
/** The heaviest file that is read, and the longest recording, in seconds. */
const MAX_BYTES = 200 * 1024 * 1024;
const MAX_SECONDS = 600;

export type SongFile = { kind: Tune["kind"]; name: string; data: string; seconds: number };

/** Whether a file is a MIDI one by what it has inside. */
export const isMidi = (start: Uint8Array): boolean => [0x4d, 0x54, 0x68, 0x64].every((b, i) => start[i] === b);

function base64(bytes: Uint8Array): string {
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}

/** One channel of samples between -1 and 1 as a sound file, 16 bits each. */
export function wavOf(samples: Float32Array, rate: number): Uint8Array {
  const out = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const word = (at: number, text: string) => [...text].forEach((c, i) => out.setUint8(at + i, c.charCodeAt(0)));
  word(0, "RIFF");
  out.setUint32(4, 36 + samples.length * 2, true);
  word(8, "WAVEfmt ");
  out.setUint32(16, 16, true);
  out.setUint16(20, 1, true);
  out.setUint16(22, 1, true);
  out.setUint32(24, rate, true);
  out.setUint32(28, rate * 2, true);
  out.setUint16(32, 2, true);
  out.setUint16(34, 16, true);
  word(36, "data");
  out.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => out.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, s)) * 32767), true));
  return new Uint8Array(out.buffer);
}

/** The file the person picks, as the core reads it: a MIDI one as it is, and any recording the program can play. */
export async function songFile(file: File, only?: Tune["kind"]): Promise<SongFile> {
  if (file.size > MAX_BYTES) throw { code: "sound_heavy", detail: file.name };
  const bytes = await file.arrayBuffer();
  const name = file.name.replace(/\.[^.]+$/, "").replace(/[_\s]+/g, " ").trim().slice(0, SONG_NAME_MAX);
  if (isMidi(new Uint8Array(bytes, 0, Math.min(4, bytes.byteLength)))) {
    if (only === "audio") throw { code: "sound_wav", detail: file.name };
    return { kind: "midi", name, data: `data:audio/midi;base64,${base64(new Uint8Array(bytes))}`, seconds: 0 };
  }
  let heard: AudioBuffer;
  try {
    // Read at once as many times a second as the game plays: nothing of it is kept that would not be heard.
    heard = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(bytes);
  } catch {
    throw { code: "sound_wav", detail: file.name };
  }
  if (heard.duration > MAX_SECONDS) throw { code: "sound_long", detail: `${Math.ceil(heard.duration / 60)}/${MAX_SECONDS / 60}` };
  const all = Array.from({ length: heard.numberOfChannels }, (_, i) => heard.getChannelData(i));
  const samples = new Float32Array(heard.length);
  for (const channel of all) for (let i = 0; i < samples.length; i++) samples[i] += channel[i] / all.length;
  return { kind: "audio", name, data: `data:audio/wav;base64,${base64(wavOf(samples, heard.sampleRate))}`, seconds: heard.duration };
}

/** The songs to choose from. The person's own go first, and say whose they are. */
export const songItems = (music: Choice[]) => music.map((m) => ({ id: m.id, name: m.name, hint: m.id.startsWith(OWN_SONG) ? t("sonido.yours") : m.english }));

/** `75.4` → `1:15`. */
export const clock = (seconds: number): string => `${Math.floor(Math.round(seconds) / 60)}:${String(Math.round(seconds) % 60).padStart(2, "0")}`;

/** `1:15`, `75` or `75,5` → seconds. `null` if it is not a moment. */
export function moment(typed: string): number | null {
  const found = /^(?:(\d{1,2}):)?(\d{1,4}(?:[.,]\d{1,2})?)$/.exec(typed.trim());
  if (!found) return null;
  const seconds = Number(found[2].replace(",", "."));
  return found[1] !== undefined && seconds >= 60 ? null : Number(found[1] ?? 0) * 60 + seconds;
}

/** What something takes in the game, in words: `240 KB`, `1,3 MB`. */
export function room(bytes: number): string {
  const [n, unit] = bytes < 1024 * 1024 ? [Math.max(1, Math.round(bytes / 1024)), "KB"] : [Math.round((bytes / 1024 / 1024) * 10) / 10, "MB"];
  return `${number(n, 1)} ${unit}`;
}

/** What is left in the game, if it is known. */
export const left = (space: SoundView["space"]): number | null => (space.used === null ? null : Math.max(0, space.size - space.used));

/** What a recording would take in the game, more or less. */
export const takes = (seconds: number, small: boolean): number => Math.round(seconds * RATE * (small ? 33 / 64 : 1));

export const VOLUMES = [60, 100, 150] as const;

// ---------------------------------------------------------------- a song, step by step

export type SongStep = "file" | "repeat" | "from" | "volume" | "size" | "name" | "summary";

/** How a song ends: it is heard once, it starts again, or it goes back to some moment of it. */
export type Repeat = "once" | "whole" | "part";

export interface SongDraft {
  file: SongFile | null;
  repeat: Repeat;
  /** As they are typed. Without `to`, up to its end. */
  from: string;
  to: string;
  volume: number;
  small: boolean;
  name: string;
}

export function songSteps(kind: Tune["kind"] | null, repeat: Repeat): SongStep[] {
  return ["file", "repeat", ...(repeat === "part" ? (["from"] as const) : []), "volume", ...(kind === "audio" ? (["size"] as const) : []), "name", "summary"];
}

export const newSong: SongDraft = { file: null, repeat: "whole", from: "", to: "", volume: 100, small: false, name: "" };

const typed = (seconds: number | null | undefined): string => (seconds ? typedNumber(Math.round(seconds * 100) / 100) : "");

export function draftOf(song: Song): SongDraft {
  const again = song.again;
  const repeat = !again ? "once" : again.from > 0 || again.to ? "part" : "whole";
  return { file: null, repeat, from: typed(again?.from), to: typed(again?.to), volume: song.volume, small: song.small, name: song.name };
}

/** Where the file says it repeats, as it is asked. */
export const marked = (marks: SongAgain): Pick<SongDraft, "repeat" | "from" | "to"> => (marks.from > 0 || marks.to ? { repeat: "part", from: typed(marks.from), to: typed(marks.to) } : { repeat: "whole", from: "", to: "" });

/** What is wrong with the moments it goes back from and to, if anything: a key under `sonido.song.*`. */
export function momentsProblem(d: SongDraft, seconds: number): "momentBad" | "momentLate" | null {
  const [from, to] = [d.from.trim() === "" ? 0 : moment(d.from), d.to.trim() === "" ? seconds : moment(d.to)];
  if (from === null || to === null) return "momentBad";
  // Half a second is the shortest there can be between one and the other.
  return from + 0.5 > Math.min(to, seconds || to) ? "momentLate" : null;
}

export function tuneOf(d: SongDraft, song: Song | null): Tune {
  const from = moment(d.from) ?? 0;
  const to = d.to.trim() === "" ? null : moment(d.to);
  return {
    slot: song?.slot ?? 0,
    name: d.name.trim() || "…",
    kind: d.file?.kind ?? song?.kind ?? "midi",
    again: d.repeat === "once" ? null : d.repeat === "whole" ? { from: 0 } : { from, ...(to === null ? {} : { to }) },
    volume: d.volume,
    small: d.small,
  };
}

// ---------------------------------------------------------------- a cry

export type CryHow = "same" | "other" | "changed" | "own";
export type CryStep = "cry" | "cryTune" | "cryFile";

export interface CryDraft {
  how: CryHow;
  /** The one it is taken from: for `other` and `changed`. `null` in `changed` is its own. */
  species: string | null;
  pitch: number;
  speed: number;
  /** What the person has just brought, or that there was one already. */
  file: { name: string; data: string } | null;
  kept: boolean;
}

export const sameCry: CryDraft = { how: "same", species: null, pitch: 100, speed: 100, file: null, kept: false };

/** From the lowest to the highest, and from the slowest to the quickest. */
export const PITCHES = [70, 85, 100, 120, 145] as const;
export const SPEEDS = [70, 85, 100, 120, 145] as const;

export function cryDraft(cry: Cry | undefined): CryDraft {
  if (!cry) return sameCry;
  if (cry.kind === "own") return { ...sameCry, how: "own", kept: true };
  if (cry.kind === "other") return { ...sameCry, how: "other", species: cry.species };
  return { ...sameCry, how: "changed", species: cry.species, pitch: cry.pitch, speed: cry.speed };
}

/** The questions about a cry, by the first answer. */
export const crySteps = (how: CryHow): CryStep[] => ["cry", ...(how === "changed" ? (["cryTune"] as const) : how === "own" ? (["cryFile"] as const) : [])];

export const cryReady = (d: CryDraft): Record<CryStep, boolean> => ({ cry: d.how !== "other" || d.species !== null, cryTune: d.pitch !== 100 || d.speed !== 100 || d.species !== null, cryFile: !!d.file || d.kept });

/** What is asked of the core. `natural`: the Pokémon of the game whose cry it would have. `null`: that one. */
export function cryFrom(d: CryDraft, natural: string): CryFrom | null {
  if (d.how === "same") return null;
  if (d.how === "own") return { kind: "own" };
  if (d.how === "other") return d.species ? { kind: "other", species: d.species } : null;
  return { kind: "changed", species: d.species ?? natural, pitch: d.pitch, speed: d.speed };
}

// ---------------------------------------------------------------- the battles

export const BATTLES = ["wild", "wild_win", "trainer", "trainer_win", "leader", "leader_win"] as const;
export type BattleKind = (typeof BATTLES)[number];

/** Songs of the battles that are not the game's. */
export const battlesChanged = (b: BattleMusic): number => BATTLES.filter((k) => !!b[k]).length + Object.keys(b.people ?? {}).length;

/** Nothing is said of what is as in the game. */
export function battleOf(b: BattleMusic): BattleMusic {
  const out: BattleMusic = Object.fromEntries(BATTLES.flatMap((k) => (b[k] ? [[k, b[k]]] : [])));
  const people = Object.entries(b.people ?? {}).filter(([, song]) => song);
  return people.length > 0 ? { ...out, people: Object.fromEntries(people) } : out;
}

/** Whether there is something of the person's in how the game sounds. */
export const soundChanged = (v: SoundView): boolean => v.songs.length > 0 || Object.keys(v.cries).length > 0 || battlesChanged(v.battle) > 0;

