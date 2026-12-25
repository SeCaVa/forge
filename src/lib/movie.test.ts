import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { ShownMovie } from "./api";
import { advance, frameAt, press, START, type Frame, type Press } from "./movie";

// What the code of the game shows, frame by frame, as the tests of the core write it down.
const trace: { movie: ShownMovie; runs: { presses: [number, number][]; frames: unknown[][] }[] } = JSON.parse(readFileSync("src/lib/movie.trace.json", "utf8"));

const buttons: Record<number, Press> = { 1: "go", 2: "go", 4: "skip", 8: "skip" };

/** A frame with the numbers the console has. */
function row(movie: ShownMovie, f: Frame): unknown[] {
  const figure = movie.scenes[f.scene].figure;
  const squares = figure ? (figure.width * figure.height) / 64 : 0;
  const front = f.figure && [f.figure.pose * squares, +f.figure.flip, f.figure.x, f.figure.solid];
  return [f.picture, f.x, f.y, f.shift, f.fade, +(f.white && f.fade > 0), f.open, +f.shown, front, f.arrow];
}

describe("what the wizard plays", () => {
  it("is what the game plays, frame by frame", () => {
    expect(trace.runs.length).toBeGreaterThan(5);
    for (const { presses, frames } of trace.runs) {
      let at = START;
      const seen: unknown[][] = [];
      for (let n = 0; seen.length < 5000; n++) {
        for (const [when, button] of presses) if (when === n) at = press(trace.movie, at, buttons[button] ?? "other");
        if (at.over) break;
        seen.push(row(trace.movie, frameAt(trace.movie, at)));
        at = advance(trace.movie, at);
      }
      const wrong = frames.findIndex((f, n) => JSON.stringify(f) !== JSON.stringify(seen[n]));
      expect({ presses, wrong, game: frames[wrong], here: seen[wrong] }).toEqual({ presses, wrong: -1, game: undefined, here: undefined });
      expect(seen.length).toBe(frames.length);
    }
  });
});
