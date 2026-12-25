import { describe, expect, it } from "vitest";
import en from "../locales/en.json";
import es from "../locales/es.json";
import type { Colour } from "./pixels";
import traces from "./monMoves.json";
import { BACKS, chosen, GROUPS, KINDS, kindOf, lasts, lengthOf, longer, LONGEST, MOST_BEATS, paint, poseAt, QUIET, RHYTHMS, ROOM, seconds, SIDE, stateAt, ticksOf, timed, usual, WHOLE } from "./motion";

const all = Object.keys(traces);

describe("the movements of the engine", () => {
  it("are all there, each of them once", () => {
    const named = KINDS.flatMap((k) => k.ways.map(([, name]) => name));
    expect([...named].sort()).toEqual([...all].sort());
    expect(new Set(KINDS.map((k) => k.id)).size).toBe(KINDS.length);
    expect(Object.keys(BACKS)).toHaveLength(25);
    for (const three of Object.values(BACKS)) for (const name of three) expect(all).toContain(name);
  });

  it("have a name in both languages", () => {
    for (const words of [es, en]) {
      const said = words.motion as unknown as { kind: Record<string, string>; way: Record<string, string>; group: Record<string, string>; rhythm: Record<string, string> };
      expect(Object.keys(said.kind).sort()).toEqual(KINDS.map((k) => k.id).sort());
      expect(new Set(Object.values(said.kind)).size).toBe(KINDS.length);
      for (const [way] of KINDS.flatMap((k) => k.ways)) if (way !== "one") expect(said.way[way], way).toBeTruthy();
      for (const g of GROUPS) expect(said.group[g], g).toBeTruthy();
      for (const r of RHYTHMS) expect(said.rhythm[r.id], r.id).toBeTruthy();
    }
  });

  it("begin and end where the drawing is", () => {
    for (const id of all) {
      expect(lengthOf(id), id).toBeGreaterThan(10);
      const last = stateAt(id, lengthOf(id) - 1);
      expect([last.hidden, last.mix, ...last.turn], id).toEqual([false, 0, 256, 0, 0, 256]);
      // These are left a bit to the side, also in the game.
      expect(Math.abs(last.x) + Math.abs(last.y), id).toBeLessThanOrEqual(id.startsWith("ANIM_V_SHAKE_H_SLIDE") ? 3 : 0);
    }
    expect(stateAt(all[0], -1)).toEqual(stateAt(all[0], 100000));
    expect(lengthOf("ANIM_NOBODY")).toBe(0);
  });

  it("know what each one is", () => {
    expect(kindOf("ANIM_SPIN_LONG")).toMatchObject({ kind: { id: "spin" }, way: "long" });
    expect(kindOf(QUIET)).toBeNull();
    expect(usual(KINDS.find((k) => k.id === "zigzag")!)).toBe("ANIM_ZIGZAG_SLOW");
    expect(usual(KINDS.find((k) => k.id === "grow")!)).toBe("ANIM_GROW");
  });
});

describe("painting one", () => {
  const colours: Colour[] = [[1, 2, 3], [80, 160, 240]];
  const point = (x: number, y: number) => {
    const pose = new Uint8Array(SIDE * SIDE);
    pose[y * SIDE + x] = 1;
    return pose;
  };
  const seen = (out: Uint8ClampedArray) => [...Array(ROOM * ROOM).keys()].filter((i) => out[i * 4 + 3] > 0).map((i) => [i % ROOM, Math.floor(i / ROOM)]);

  it("puts it where the console does", () => {
    const out = new Uint8ClampedArray(ROOM * ROOM * 4);
    const still = stateAt(all[0], -1);
    paint(out, point(0, 63), colours, still);
    expect(seen(out)).toEqual([[16, 79]]);
    expect([...out.slice((79 * ROOM + 16) * 4, (79 * ROOM + 16) * 4 + 4)]).toEqual([80, 160, 240, 255]);
    paint(out, point(0, 63), colours, { ...still, x: -10, y: 4 });
    expect(seen(out)).toEqual([[6, 83]]);
    // Half the step in the drawing is twice the size on the screen.
    paint(out, point(32, 32), colours, { ...still, turn: [128, 0, 0, 128] });
    expect(seen(out)).toHaveLength(4);
    paint(out, point(32, 32), colours, { ...still, hidden: true });
    expect(seen(out)).toHaveLength(0);
    paint(out, point(32, 32), colours, { ...still, mix: 8, light: [255, 0, 0] });
    expect([...out.slice((48 * ROOM + 48) * 4, (48 * ROOM + 48) * 4 + 3)]).toEqual([168, 80, 120]);
  });
});

describe("the poses one after another", () => {
  const beats = [{ pose: 0, ticks: 10 }, { pose: 1, ticks: 20 }];

  it("ends with the first one", () => {
    expect([0, 9, 10, 29, 30, 500].map((t) => poseAt(beats, t))).toEqual([0, 0, 1, 1, 0, 0]);
    expect(lasts({ beats, front: QUIET, wait: 50 })).toBe(30);
    expect(lasts({ beats, front: "ANIM_SPIN", wait: 50 })).toBe(50 + lengthOf("ANIM_SPIN"));
  });

  it("never asks for more than the game keeps", () => {
    expect(timed(beats, 1, 1000)[1].ticks).toBe(LONGEST);
    expect(timed(beats, 1, -4)[1].ticks).toBe(1);
    let many = beats;
    for (let i = 0; i < 100; i++) many = longer(many);
    expect(many.length).toBeLessThanOrEqual(MOST_BEATS);
    expect(ticksOf(many)).toBeLessThanOrEqual(WHOLE);
    const full = Array(5).fill({ pose: 1, ticks: LONGEST });
    expect(longer(full)).toBe(full);
    expect(timed([...full.slice(1), { pose: 0, ticks: 1 }, { pose: 1, ticks: 100 }], 4, 99)[4].ticks).toBe(80);
    for (const r of RHYTHMS) expect(ticksOf(r.beats)).toBeLessThanOrEqual(WHOLE);
  });

  it("keeps only what was changed", () => {
    const first = { beats, front: "ANIM_SPIN", wait: 0, back: "BACK_ANIM_GROW" };
    expect(chosen(first, first)).toEqual({});
    expect(chosen({ ...first, wait: 3, back: QUIET }, first)).toEqual({ wait: 3, back: QUIET });
    expect(chosen({ ...first, beats: [] }, first)).toEqual({});
    expect(chosen({ ...first, beats: longer(beats) }, first).beats).toHaveLength(3);
  });

  it("says the time as people do", () => {
    expect(seconds(30, ",")).toBe("0,5 s");
    expect(seconds(60, ".")).toBe("1 s");
    expect(seconds(5, ",")).toBe("0,08 s");
  });
});
