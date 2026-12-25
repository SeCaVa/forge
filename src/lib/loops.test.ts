import { describe, expect, it } from "vitest";
import { beatsFrom, beatsOf, COUNTS, paceOf, repaced, RESTS, SPEEDS, unseen, USUAL, withCount, type Order } from "./loops";

const poses = (beats: { pose: number }[]) => beats.map((b) => b.pose);

describe("el ritmo de una cosa que se mueve sola", () => {
  it("va del primero al último y otra vez, o vuelve por donde ha ido", () => {
    expect(poses(beatsOf(4, USUAL))).toEqual([0, 1, 2, 3]);
    expect(poses(beatsOf(4, { ...USUAL, order: "back" }))).toEqual([0, 1, 2, 3, 2, 1]);
    // Con dos, ir y volver es lo mismo.
    expect(beatsOf(2, { ...USUAL, order: "back" })).toEqual(beatsOf(2, USUAL));
    expect(beatsOf(3, { order: "round", ticks: 5, rest: 60 }).map((b) => b.ticks)).toEqual([65, 5, 5]);
  });

  it("lo que se elige se reconoce al volver a abrirlo", () => {
    for (const count of COUNTS.slice(1))
      for (const order of ["round", "back"] as Order[])
        for (const { ticks } of SPEEDS)
          for (const { ticks: rest } of RESTS) {
            const beats = beatsOf(count, { order, ticks, rest });
            expect(unseen(beats, count)).toEqual([]);
            expect(paceOf(beats, count)).toEqual({ order: count === 2 ? "round" : order, ticks, rest });
          }
    expect(paceOf([{ pose: 0, ticks: 5 }, { pose: 1, ticks: 9 }, { pose: 0, ticks: 5 }], 2)).toBeNull();
    expect(paceOf([{ pose: 0, ticks: 5 }, { pose: 1, ticks: 9 }], 2)).toBeNull();
  });

  it("con otro número de dibujos sigue el mismo ritmo, y ninguno se queda sin salir", () => {
    const pace = { order: "back" as const, ticks: 20, rest: 60 };
    expect(repaced(beatsOf(3, pace), 3, 6)).toEqual(beatsOf(6, pace));
    // Quieta no tiene ritmo: al dejar de estarlo, el de siempre.
    expect(repaced(beatsOf(1, USUAL), 1, 4)).toEqual(beatsOf(4, USUAL));
    expect(repaced([{ pose: 0, ticks: 5 }, { pose: 1, ticks: 9 }], 2, 3)).toEqual(beatsOf(3, USUAL));
    expect(unseen([{ pose: 0, ticks: 5 }, { pose: 2, ticks: 5 }], 4)).toEqual([1, 3]);
  });

  it("los tiempos de lo que se trae se acercan a los del juego", () => {
    expect(beatsFrom([100, 40, 0, 60000])).toEqual([
      { pose: 0, ticks: 6 },
      { pose: 1, ticks: 2 },
      { pose: 2, ticks: 1 },
      { pose: 3, ticks: 600 },
    ]);
  });

  it("los dibujos que se añaden empiezan como el último", () => {
    const d = { width: 1, height: 1, poses: [Uint8Array.of(1), Uint8Array.of(2)], colours: [], shiny: null, looks: [] };
    const more = withCount(d, 4);
    expect(more.poses.map((p) => p[0])).toEqual([1, 2, 2, 2]);
    expect(more.poses[2]).not.toBe(d.poses[1]);
    expect(withCount(more, 1).poses).toHaveLength(1);
    expect(withCount(d, 2)).toBe(d);
  });
});
