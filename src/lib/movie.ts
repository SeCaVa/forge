// A movie of the person's, frame by frame: the same sums the code of the game makes (`movie/cine.c` in the core), so
// that what is played here is what is seen there. `movie.test.ts` compares both.

import type { Crossing, ShownFigure, ShownMovie, ShownScene } from "./api";

/** The screen of the console. */
export const SCREEN = [240, 160] as const;
/** Frames it shows in a second. */
export const RATE = 59.7275;
/** Frames in a second for what is said to last some: near enough. */
export const FRAMES = 60;

/** What a button does: go on, or end the movie if it can be. */
export type Press = "go" | "skip" | "other";

/** What there is on the screen in a frame. */
export interface Frame {
  scene: number;
  picture: number;
  /** The point of the picture at the corner of the screen. */
  x: number;
  y: number;
  /** How far to a side everything is, while it comes or goes that way. */
  shift: number;
  /** From 0 to 16, how near to black or white it is. */
  fade: number;
  white: boolean;
  /** Lines seen of every sixteen. */
  open: number;
  /** There is something else than black. */
  shown: boolean;
  figure: { pose: number; flip: boolean; x: number; solid: number } | null;
  /** Its height, when there is one. */
  arrow: number | null;
}

/** Where a movie is at. */
export interface Playing {
  scene: number;
  /** Frames of the scene so far. */
  at: number;
  /** Frames it has been leaving for. */
  out: number;
  /** Frames since somebody asked to end it. */
  skip: number;
  over: boolean;
}

export const START: Playing = { scene: 0, at: 0, out: 0, skip: 0, over: false };

const whole = Math.trunc;
/** What a picture that shakes moves, twice as much as the smallest tremor. */
const SHAKE = [[2, 0], [-2, 1], [1, -2], [-1, 2], [2, -1], [-1, -2], [-2, 1], [1, 0]] as const;
const BOUNCE = [0, 1, 2, 1] as const;

const total = (s: ShownScene) => s.enter + s.stay + s.leave;

function next(movie: ShownMovie, p: Playing): Playing {
  return { ...p, scene: p.scene + 1, at: 0, out: 0, over: p.scene + 1 === movie.scenes.length };
}

const leave = (movie: ShownMovie, p: Playing): Playing => (movie.scenes[p.scene].leave === 0 ? next(movie, p) : { ...p, out: 1 });

/** Somebody presses a button. */
export function press(movie: ShownMovie, p: Playing, button: Press): Playing {
  if (p.over || p.skip > 0) return p;
  const s = movie.scenes[p.scene];
  if (s.wait && p.out === 0 && (button === "go" || (button === "skip" && !movie.skip))) return p.at > s.enter ? leave(movie, p) : p;
  return movie.skip && (!s.wait || button === "skip") ? { ...p, skip: 1 } : p;
}

/** The frame after this one. */
export function advance(movie: ShownMovie, p: Playing): Playing {
  if (p.over) return p;
  if (p.skip > 0) return { ...p, skip: p.skip + 1, over: p.skip === 16 };
  const s = movie.scenes[p.scene];
  const on = { ...p, at: p.at + 1 };
  if (p.out > 0) return p.out === s.leave ? next(movie, on) : { ...on, out: p.out + 1 };
  return !s.wait && on.at >= s.enter + s.stay ? leave(movie, on) : on;
}

function beat(list: ShownFigure["still"], at: number) {
  let left = at % list.reduce((sum, b) => sum + b.frames, 0);
  return list.find((b) => (left -= b.frames) < 0) ?? list[0];
}

function figureAt(f: ShownFigure, at: number, shift: number, faded: boolean): Frame["figure"] {
  const [from, to] = f.when;
  const moving = at >= from && at < to;
  let x = f.x[at < from ? 0 : 1];
  if (moving) x = f.x[0] + whole(((f.x[1] - f.x[0]) * (at - from)) / (to - from));
  let solid = 16;
  if (f.appears && at < to) solid = at < from ? 0 : whole((16 * (at - from)) / (to - from));
  // The console cannot do both at once: while everything fades, they are seen or they are not.
  if (faded) solid = solid < 8 ? 0 : 16;
  x += shift;
  if (solid === 0 || x <= -f.width || x >= SCREEN[0]) return null;
  const { pose, flip } = f.walk.length > 0 && moving ? beat(f.walk, at - from) : beat(f.still, at);
  return { pose, flip, x, solid };
}

/** What is seen at a point of the movie. */
export function frameAt(movie: ShownMovie, p: Playing): Frame {
  const s = movie.scenes[p.scene];
  let how: Crossing = "cut";
  let [seen, of] = [1, 1];
  if (p.at < s.enter) [how, seen, of] = [s.enters, p.at, s.enter];
  else if (p.out > 0) [how, seen, of] = [s.leaves, s.leave - p.out, s.leave];

  const done = Math.min(p.at, total(s));
  const way = (axis: 0 | 1) => s.way[0][axis] + whole(((s.way[1][axis] - s.way[0][axis]) * done) / total(s));
  const shake = SHAKE[whole(p.at / 2) % 8];
  const place = (axis: 0 | 1) => (s.shake > 0 ? whole((shake[axis] * s.shake) / 2) : way(axis));

  const fades = how === "black" || how === "white";
  const fade = Math.max(p.skip, fades ? 16 - whole((16 * seen) / of) : 0);
  const blinds = how === "blinds";
  const aside = how === "slide" ? SCREEN[0] - whole((SCREEN[0] * seen) / of) : 0;
  const shift = p.out > 0 ? 0 - aside : aside;
  const white = how === "white" || (how !== "black" && !blinds && p.skip > 0 && movie.white);
  return {
    scene: p.scene,
    picture: s.pictures.length > 1 ? whole(p.at / s.every) % s.pictures.length : 0,
    x: place(0),
    y: place(1),
    shift: shift || 0,
    fade,
    white,
    open: blinds ? whole((16 * seen) / of) : 16,
    shown: seen !== 0 || fades || how === "cut",
    figure: s.figure && figureAt(s.figure, p.at, shift, fade > 0 || blinds),
    arrow: s.arrow && p.at >= s.enter && p.out === 0 && p.skip === 0 ? s.arrow[1] + BOUNCE[whole(p.at / 8) % 4] : null,
  };
}

/** The drawings of a scene, once the browser has them. */
export interface SceneArt {
  pictures: CanvasImageSource[];
  words: CanvasImageSource | null;
  poses: CanvasImageSource[];
}

/** The arrow of the console: light, with a dark edge. */
const ARROW = ["22222222", "21111112", "21111112", "02111120", "02111120", "00211200", "00211200", "00022000"];

/** Paints a frame as the console does. */
export function paint(ctx: CanvasRenderingContext2D, s: ShownScene, art: SceneArt, f: Frame) {
  const [w, h] = SCREEN;
  ctx.imageSmoothingEnabled = false;
  ctx.globalAlpha = 1;
  ctx.fillStyle = "#000";
  ctx.fillRect(0, 0, w, h);
  if (f.shown) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(Math.max(0, f.shift), 0, w - Math.abs(f.shift), h);
    ctx.clip();
    ctx.drawImage(art.pictures[f.picture], f.shift - f.x - s.left, -f.y - s.above);
    if (f.figure && s.figure) {
      const { pose, flip, x, solid } = f.figure;
      ctx.save();
      ctx.globalAlpha = solid / 16;
      ctx.translate(flip ? x + s.figure.width : x, s.figure.top);
      if (flip) ctx.scale(-1, 1);
      ctx.drawImage(art.poses[pose], 0, 0);
      ctx.restore();
    }
    if (art.words) ctx.drawImage(art.words, f.shift, 0);
    if (f.arrow !== null && s.arrow) {
      const [left, top] = [s.arrow[0], f.arrow];
      ARROW.forEach((row, y) =>
        [...row].forEach((n, x) => {
          if (n === "0") return;
          ctx.fillStyle = n === "1" ? "#fff" : "#212131";
          ctx.fillRect(left + x, top + y, 1, 1);
        }),
      );
    }
    ctx.restore();
  }
  if (f.open < 16) {
    ctx.fillStyle = "#000";
    for (let y = 0; y < h; y += 16) ctx.fillRect(0, y + f.open, w, 16 - f.open);
  }
  if (f.fade > 0) {
    ctx.globalAlpha = f.fade / 16;
    ctx.fillStyle = f.white ? "#fff" : "#000";
    ctx.fillRect(0, 0, w, h);
    ctx.globalAlpha = 1;
  }
}
