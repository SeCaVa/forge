import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Song, SoundView } from "./api";
import { has } from "../i18n";
import { soundsLine } from "../screens/Sounds";
import { bytesOf } from "./listen";
import { battleOf, BATTLES, battlesChanged, clock, cryDraft, cryFrom, cryReady, crySteps, draftOf, isMidi, left, marked, moment, momentsProblem, newSong, PITCHES, room, sameCry, songItems, songSteps, SPEEDS, takes, tuneOf, VOLUMES, wavOf } from "./sound";

const song = (more: Partial<Song> = {}): Song => ({ id: "MUS_FORGE_3", slot: 3, name: "Mi tema", kind: "midi", again: null, volume: 100, small: false, made: { seconds: 90, parts: 4, left_out: 0, bytes: 5000 }, uses: [], ...more });
const view = (more: Partial<SoundView> = {}): SoundView => ({ available: true, songs: [], room: 64, cries: {}, battle: {}, trainers: [], space: { size: 100, used: null, own: 0 }, ...more });

describe("traer una canción", () => {
  it("solo pregunta lo que hace falta", () => {
    expect(songSteps(null, "whole")).toEqual(["file", "repeat", "volume", "name", "summary"]);
    expect(songSteps("midi", "part")).toEqual(["file", "repeat", "from", "volume", "name", "summary"]);
    expect(songSteps("audio", "once")).toEqual(["file", "repeat", "volume", "size", "name", "summary"]);
  });

  it("lee los momentos como se dicen", () => {
    expect(["1:15", "75", "75,5", "0:07.25", " 12 "].map(moment)).toEqual([75, 75, 75.5, 7.25, 12]);
    expect(["", "a", "1:75", "-3", "1:2:3", "1,234"].map(moment)).toEqual([null, null, null, null, null, null]);
    expect([0, 7.4, 75.4, 119.6].map(clock)).toEqual(["0:00", "0:07", "1:15", "2:00"]);
  });

  it("avisa de un final que va antes del principio", () => {
    const at = (from: string, to: string) => momentsProblem({ ...newSong, repeat: "part", from, to }, 90);
    expect([at("10", ""), at("", "30"), at("10", "1:20")]).toEqual([null, null, null]);
    expect([at("x", ""), at("10", "1:99")]).toEqual(["momentBad", "momentBad"]);
    expect([at("30", "20"), at("95", ""), at("20", "20,3")]).toEqual(["momentLate", "momentLate", "momentLate"]);
  });

  it("pide al núcleo lo que se ha contestado, y lo vuelve a enseñar igual", () => {
    const d = { ...newSong, name: "  Mi tema ", volume: 150 };
    expect(tuneOf({ ...d, repeat: "once" }, null)).toEqual({ slot: 0, name: "Mi tema", kind: "midi", again: null, volume: 150, small: false });
    expect(tuneOf({ ...d, repeat: "whole", from: "9" }, null).again).toEqual({ from: 0 });
    expect(tuneOf({ ...d, repeat: "part", from: "0:09,5", to: "" }, song()).again).toEqual({ from: 9.5 });
    expect(tuneOf({ ...d, repeat: "part", from: "9", to: "60" }, song({ kind: "audio" }))).toMatchObject({ slot: 3, kind: "audio", again: { from: 9, to: 60 } });
    for (const again of [null, { from: 0 }, { from: 9.5 }, { from: 0, to: 60 }, { from: 3, to: 12.25 }]) {
      const one = song({ again, volume: 60 });
      expect(tuneOf(draftOf(one), one)).toMatchObject({ again, volume: 60, slot: 3, name: "Mi tema" });
    }
    expect(marked({ from: 0 }).repeat).toBe("whole");
    expect(marked({ from: 4.5, to: 20 })).toEqual({ repeat: "part", from: "4,5", to: "20" });
  });

  it("hace del audio un archivo que el núcleo sabe leer", () => {
    const wav = wavOf(new Float32Array([0, 1, -1, 2]), 13379);
    const words = new DataView(wav.buffer);
    expect(String.fromCharCode(...wav.slice(0, 4), ...wav.slice(8, 16), ...wav.slice(36, 40))).toBe("RIFFWAVEfmt data");
    expect([words.getUint32(4, true), words.getUint32(24, true), words.getUint32(28, true), words.getUint32(40, true)]).toEqual([wav.length - 8, 13379, 26758, 8]);
    expect([44, 46, 48, 50].map((at) => words.getInt16(at, true))).toEqual([0, 32767, -32767, 32767]);
    expect(isMidi(new TextEncoder().encode("MThd"))).toBe(true);
    expect(isMidi(wav)).toBe(false);
    expect([...new Uint8Array(bytesOf("data:audio/wav;base64,AAEC/w=="))]).toEqual([0, 1, 2, 255]);
  });

  it("dice cuánto ocupa y cuánto queda", () => {
    expect([300, 245760, 1363149].map(room)).toEqual(["1 KB", "240 KB", "1,3 MB"]);
    // a minute is a little less than 1 MB, and half of that heard worse
    expect(takes(60, false) / 1024 / 1024).toBeCloseTo(0.77, 2);
    expect(takes(60, true) / takes(60, false)).toBeCloseTo(33 / 64, 3);
    expect([left({ size: 100, used: null, own: 0 }), left({ size: 100, used: 60, own: 0 }), left({ size: 100, used: 160, own: 0 })]).toEqual([null, 40, 0]);
  });

  it("las tuyas dicen que lo son en cualquier lista", () => {
    const items = songItems([{ id: "MUS_FORGE_3", name: "Mi tema" }, { id: "MUS_SURF", name: "Surf", english: "Surf" }]);
    expect(items.map((i) => i.hint)).toEqual(["Tuya", "Surf"]);
  });
});

describe("los gritos", () => {
  it("cada respuesta lleva a lo que falta por saber", () => {
    expect([crySteps("same"), crySteps("other"), crySteps("changed"), crySteps("own")]).toEqual([["cry"], ["cry"], ["cry", "cryTune"], ["cry", "cryFile"]]);
    expect(cryReady({ ...sameCry, how: "other" }).cry).toBe(false);
    expect(cryReady({ ...sameCry, how: "changed" }).cryTune).toBe(false);
    expect(cryReady({ ...sameCry, how: "changed", pitch: 120 }).cryTune).toBe(true);
    expect(cryReady({ ...sameCry, how: "own" }).cryFile).toBe(false);
  });

  it("pide lo que se ha contestado, y lo vuelve a enseñar igual", () => {
    expect(cryFrom(sameCry, "SPECIES_ABRA")).toBeNull();
    expect(cryFrom({ ...sameCry, how: "changed", pitch: 120 }, "SPECIES_ABRA")).toEqual({ kind: "changed", species: "SPECIES_ABRA", pitch: 120, speed: 100 });
    for (const from of [{ kind: "other", species: "SPECIES_ONIX" }, { kind: "changed", species: "SPECIES_ONIX", pitch: 70, speed: 145 }, { kind: "own" }] as const) {
      const draft = cryDraft({ ...from, seconds: 1, bytes: 1 });
      expect(cryFrom(draft, "SPECIES_ABRA")).toEqual(from);
      expect(crySteps(draft.how).every((step) => cryReady(draft)[step])).toBe(true);
    }
  });
});

describe("la música de los combates", () => {
  it("no dice nada de lo que suena como en el juego", () => {
    expect(battleOf({ wild: null, leader: "MUS_FORGE_1", people: {} })).toEqual({ leader: "MUS_FORGE_1" });
    expect(battleOf({ wild: undefined, people: { "A/b": "MUS_SURF" } })).toEqual({ people: { "A/b": "MUS_SURF" } });
    expect(battlesChanged({ wild: null, leader: "MUS_FORGE_1", people: { "A/b": "MUS_SURF" } })).toBe(2);
  });
});

describe("«Música y sonidos» en «Paso a paso»", () => {
  it("dice con palabras lo que tiene el proyecto", () => {
    expect(soundsLine(view())).toBe("Como el juego original.");
    expect(soundsLine(view({ songs: [song()] }))).toBe("A tu manera: 1 canción tuya.");
    const all = view({ songs: [song(), song({ id: "MUS_FORGE_4", slot: 4 })], cries: { SPECIES_ABRA: { kind: "own", seconds: 1, bytes: 1 } }, battle: { wild: "MUS_SURF" } });
    expect(soundsLine(all)).toBe("A tu manera: 2 canciones tuyas, 1 grito cambiado y otra música en los combates.");
  });

  it("tiene escrito cada texto que usan las pantallas", () => {
    const src = join(__dirname, "..");
    const files = ["screens", "components"].flatMap((dir) => readdirSync(join(src, dir)).filter((f) => f.endsWith(".tsx")).map((f) => readFileSync(join(src, dir, f), "utf8")));
    const keys = [...new Set(files.flatMap((f) => [...f.matchAll(/"(sonido\.[A-Za-z_.]+)"/g)].map((m) => m[1])))];
    expect(keys.length).toBeGreaterThan(80);
    // and the ones that are put together from an answer
    const made = [
      ...["same", "other", "changed", "own"].map((how) => `cry.${how}`),
      ...(["pitch", "speed"] as const).flatMap((what) => (what === "pitch" ? PITCHES : SPEEDS).map((_, i) => `cry.${what}s.${i}`)),
      ...BATTLES.flatMap((k) => ["name", "ask", "help"].map((x) => `battle.${k}.${x}`)),
      ...VOLUMES.flatMap((v) => [`song.volumes.${v}`, `song.volumes.${v}Help`]),
      ...["whole", "part", "once"].flatMap((r) => [`song.repeats.${r}`, `song.repeats.${r}Help`]),
      ...["midi", "audio"].flatMap((k) => [`kind.${k}`, `song.read.${k}`]),
      ...["place", "cover", "battle", "trainer", "scene", "other"].map((k) => `use.${k}`),
      ...["changedOf", "otherOf", "own", "changed"].map((k) => `cryIs.${k}`),
      ...["momentBad", "momentLate"].map((k) => `song.${k}`),
    ].map((k) => `sonido.${k}`);
    for (const key of [...keys, ...made]) expect(has(key), key).toBe(true);
  });
});
