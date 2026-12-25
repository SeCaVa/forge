// A drawing that moves by itself: from one pose come the ones that follow it, and after the last one comes the first again.
// Nothing here touches the screen or the files, so it can be tested alone.
//
// Every point of the new poses is one of the first, put in another place: no colour is ever mixed with another. What does
// not fit in the sheet is made shorter or narrower by the middle, where it is seen the least, and never cut by the edge.
import { ROW, used, type Colour, type Drawing, type Pose, type Rect } from "./pixels";

export const EFFECTS = ["breathe", "bounce", "float", "sway", "wave", "shake", "pulse", "spin", "shine", "blink"] as const;
export type Effect = (typeof EFFECTS)[number];
export const FORCES = ["small", "medium", "big"] as const;
export type Force = (typeof FORCES)[number];

/** Which row of the first pose is each one of the new. -1: none. */
type Line = (at: number) => number;

/** What is going to move, and how it is. */
interface Body {
  w: number;
  h: number;
  pose: Pose;
  /** Where there is something. */
  at: Rect;
  right: number;
  bottom: number;
  /** Nothing is see-through, and nothing closes it: what goes out by one side comes in by the other. */
  whole: boolean;
  /** The points next to something see-through. */
  edge: Uint8Array;
  /** The colour most of those have. */
  line: number;
  /** They are a line: darker than what they have inside. */
  lined: boolean;
  /** It goes on below the sheet, as somebody seen from the waist up: no line closes it there. */
  cut: boolean;
}

/** Whole points. What is just between two goes to the far one on the way there and to the near one on the way back. */
const points = (much: number, k: number, n: number) => Math.sign(much) * (k * 2 <= n ? Math.floor(Math.abs(much) + 0.5) : Math.ceil(Math.abs(much) - 0.5));
/** There and back, from 0 to 1. */
const rise = (k: number, n: number) => (n === 2 ? k : n === 3 ? [0, 1, 0.5][k] : (1 - Math.cos((2 * Math.PI * k) / n)) / 2);
/** To one side and to the other, from -1 to 1. */
const swing = (k: number, n: number) => (n === 2 ? k : Math.sin((2 * Math.PI * k) / n));
const modulo = (a: number, b: number) => ((a % b) + b) % b;
const between = (a: number, least: number, most: number) => Math.max(least, Math.min(most, a));

/** The points beside one, by a side or by a corner too. */
function near(i: number, w: number, h: number, corners: boolean): number[] {
  const [x, y] = [i % w, Math.floor(i / w)];
  const all: number[] = [];
  for (let dy = -1; dy <= 1; dy++)
    for (let dx = -1; dx <= 1; dx++) if ((corners ? dx || dy : !dx !== !dy) && x + dx >= 0 && x + dx < w && y + dy >= 0 && y + dy < h) all.push(i + dy * w + dx);
  return all;
}

/** The points around the sheet, if they are the line of a box that takes all of it. */
function frameOf(pose: Pose, w: number, h: number): Uint8Array | null {
  const ring = pose.map((_, i) => (i % w === 0 || i % w === w - 1 || i < w || i >= w * (h - 1) ? 1 : 0));
  const line = pose[0];
  const [out, inside] = [1, 0].map((side) => pose.filter((_, i) => ring[i] === side));
  const share = (of: Pose) => of.filter((c) => c === line).length / of.length;
  return line && share(out) === 1 && share(inside) < 0.25 ? ring : null;
}

function bodyOf(d: Drawing, pose: Pose): Body | null {
  const at = used(d, pose);
  if (!at) return null;
  const { width: w, height: h } = d;
  const frame = frameOf(pose, w, h);
  const edge = frame ?? pose.map((c, i) => (c && near(i, w, h, false).some((j) => !pose[j]) ? 1 : 0));
  const times = new Array<number>(d.colours.length).fill(0);
  pose.forEach((c, i) => edge[i] && times[c]++);
  const line = times.indexOf(Math.max(...times));
  const beside = [...pose.keys()].flatMap((i) => (edge[i] ? near(i, w, h, false).filter((j) => pose[j] && !edge[j]).map((j) => light(d.colours[pose[i]]) < light(d.colours[pose[j]])) : []));
  const lined = beside.filter((dark) => dark).length * 2 >= beside.length;
  const floor = pose.subarray((h - 1) * w).filter((c) => c);
  const cut = floor.length > 0 && floor.filter((c) => c === line).length * 2 < floor.length;
  return { w, h, pose, at, right: at.x + at.w - 1, bottom: at.y + at.h - 1, whole: !frame && !pose.includes(0), edge, line, lined, cut };
}

/** How many points it moves, for a drawing of 64×64. In a small one they are fewer, but more than with less force. */
const amount = (b: Body, force: Force, of: [number, number, number], side = Math.max(b.w, b.h)) => {
  const n = FORCES.indexOf(force);
  return Math.max(n + 1, Math.round((of[n] * Math.min(64, side)) / 64));
};

const light = (c: Colour) => 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];

/** The pose with each point where `from` says, by its place in the first one. If it has a line around, it goes on without gaps:
 * what was inside and is now at the edge takes the colour of the edge next to it. */
function put(d: Drawing, b: Body, from: (x: number, y: number) => number): Pose {
  const { w, h } = b;
  const place = Array.from(b.pose, (_, i) => from(i % w, Math.floor(i / w)));
  const [out, edge] = [b.pose, b.edge].map((of) => Uint8Array.from(place, (s) => (s < 0 ? 0 : of[s])));
  const filled = (of: Pose, i: number) => near(i, w, h, false).filter((j) => of[j]);
  // A point that has been left alone on the outside goes in.
  const loose = place.flatMap((s, i) => (edge[i] && near(i, w, h, false).length === 4 && filled(out, i).length === 1 && filled(b.pose, s).length > 1 ? [i] : []));
  for (const i of loose) {
    const [inner] = filled(out, i);
    if (inner === undefined) continue;
    [out[inner], edge[inner], out[i], edge[i]] = [out[i], 1, 0, 0];
  }
  let left = !b.lined ? [] : place.flatMap((_, i) => (out[i] && !edge[i] && filled(out, i).length < near(i, w, h, false).length ? [i] : []));
  while (left.length > 0) {
    // All the ones that touch it at once, or it would run along to one side.
    const dyed = left.flatMap((i) => {
      const line = near(i, w, h, true).filter((j) => edge[j]);
      return line.length > 0 ? [[i, out[line.reduce((a, j) => (light(d.colours[out[j]]) < light(d.colours[out[a]]) ? j : a))]] as const] : [];
    });
    if (dyed.length === 0) break;
    dyed.forEach(([i, c]) => ([out[i], edge[i]] = [c, 1]));
    left = left.filter((i) => !edge[i]);
  }
  return out;
}

/** The rows and the columns that can go, or be there twice, without it being noticed: each is like the next one. They are
 * spread between `from` and `to`, and the ones that are noticed the least come first. */
function spare(many: number, from: number, to: number, unlike: (n: number) => number): number[] {
  const most = Math.min(many, to - from);
  const picked = Array.from({ length: Math.max(0, most) }, (_, k) => {
    const [first, end] = [k, k + 1].map((n) => from + Math.floor(((to - from) * n) / most));
    const far = (n: number) => Math.abs(n - (first + end - 1) / 2);
    let best = first;
    for (let n = first + 1; n < end; n++) if (unlike(n) < unlike(best) || (unlike(n) === unlike(best) && far(n) < far(best))) best = n;
    return best;
  });
  return picked.sort((a, b) => unlike(a) - unlike(b));
}

/** How many points change from a row to the next one. */
const unlikeRow = ({ pose, w, h }: Body) => (y: number) => {
  let n = 0;
  if (y + 1 < h) for (let x = 0; x < w; x++) if (pose[y * w + x] !== pose[(y + 1) * w + x]) n++;
  return n;
};
/** The same from a column to the next one, and in the ones that are as far from the other side. */
const unlikeColumns = ({ pose, w, h, at, right }: Body) => (x: number) => {
  let n = 0;
  for (const c of [x, at.x + right - x - 1]) for (let y = 0; y < h; y++) if (pose[y * w + c] !== pose[y * w + c + 1]) n++;
  return n;
};

/** The drawing from one row to another. If they are fewer than it has, some go, of the part of it that is said. */
function rows(b: Body, top: number, bottom: number, [from, to] = [0.35, 0.85]): Line {
  const { at } = b;
  const fewer = at.h - (bottom - top + 1);
  // The ones that go in a small movement go too in a bigger one.
  const gone = new Set(spare(Math.max(4, fewer), at.y + Math.max(1, Math.floor(at.h * from)), Math.min(b.bottom, at.y + Math.max(2, Math.ceil(at.h * to))), unlikeRow(b)).slice(0, Math.max(0, fewer)));
  const kept = Array.from({ length: at.h }, (_, n) => at.y + n).filter((y) => !gone.has(y));
  return (y) => (y < top ? (b.whole ? kept[0] : -1) : y > bottom ? (b.whole || b.cut ? kept[kept.length - 1] : -1) : kept[y - top]);
}

/** All of it higher, or lower. Without room, what stands out waits at the edge for the rest. */
function lifted(b: Body, up: number): Line {
  if (b.whole) return (y) => modulo(y + up, b.h);
  return rows(b, Math.max(0, b.at.y - up), Math.min(b.h - 1, b.bottom - up));
}

/** Where a row of the first pose begins and ends. */
function ends(b: Body, y: number): [number, number] {
  let [l, r] = [0, b.w - 1];
  while (l < r && !b.pose[y * b.w + l]) l++;
  while (r > l && !b.pose[y * b.w + r]) r--;
  return [l, r];
}

/** Each row moved to the right as much as it says. One without room keeps its edge, and what is next to it goes behind. */
function slid(b: Body, way: Line, by: (y: number) => number) {
  const row = Array.from({ length: b.h }, (_, y) => {
    const s = way(y);
    return s < 0 ? null : { s, dx: by(s), ends: ends(b, s) };
  });
  return (x: number, y: number): number => {
    const r = row[y];
    if (!r) return -1;
    if (b.whole) return r.s * b.w + modulo(x - r.dx, b.w);
    const [l, e] = r.ends;
    const [first, last] = [Math.max(0, l + r.dx), Math.min(b.w - 1, e + r.dx)];
    if (x < first || x > last) return -1;
    return r.s * b.w + (x === first ? l : x === last ? e : x - r.dx);
  };
}

/** How far it can go to each side: as much as it was asked, unless there is no room for it. With hardly any, it goes anyway. */
function reach(most: number, left: number, right: number): [number, number] {
  const [a, z] = [Math.min(most, left), Math.min(most, right)];
  return Math.max(a, z) * 2 < most ? [most, most] : [a, z];
}
/** There and back between the two. With room at one side only, it goes just to that one. */
function sway(k: number, n: number, [left, right]: [number, number]): number {
  if (!left || !right) return points((right - left) * rise(k, n), k, n);
  const s = swing(k, n);
  return points(s * (s < 0 ? left : right), modulo(k * 2, n), n);
}

/** Turned around its middle: as wide as `wide` says, from 1 to -1, that is seen in a mirror. */
function turned(b: Body, way: Line, wide: number) {
  const { w, at, right } = b;
  const middle = (at.x + right) / 2;
  const thin = Math.max(3, Math.round(at.w * 0.1)) / at.w;
  const s = (wide < 0 ? -1 : 1) * Math.min(1, Math.max(Math.abs(wide), thin));
  /** The point that far from the middle, the same to both sides. */
  const point = (v: number) => middle + Math.sign(v) * (Number.isInteger(middle) ? Math.round(Math.abs(v)) : Math.floor(Math.abs(v)) + 0.5);
  const row = Array.from({ length: b.h }, (_, y) => {
    const from = way(y);
    if (from < 0) return null;
    const [l, r] = ends(b, from);
    const [a, z] = [point((l - middle) * s), point((r - middle) * s)];
    return { from, l, r, a, z };
  });
  return (x: number, y: number): number => {
    const r = row[y];
    if (!r || x < Math.min(r.a, r.z) || x > Math.max(r.a, r.z)) return -1;
    return r.from * w + (x === r.a ? r.l : x === r.z ? r.r : between(point((x - middle) / s), r.l, r.r));
  };
}

/** Taller and wider, or shorter and narrower, by these many points. Its feet stay where they are. */
function grown(b: Body, tall: number, wide: number) {
  const { at, w } = b;
  const twice = new Set(spare(Math.max(8, tall), at.y + 1, b.bottom, unlikeRow(b)).slice(0, Math.max(0, tall)));
  const short = tall < 0 ? rows(b, at.y - tall, b.bottom, [0, 1]) : null;
  const high = Array.from({ length: at.h }, (_, n) => at.y + n).flatMap((y) => (twice.has(y) ? [y, y] : [y]));
  const top = b.bottom - high.length + 1;
  const half = Math.floor(at.w / 2);
  const sides = new Set(
    spare(Math.max(4, Math.abs(wide)), at.x + 1, at.x + half, unlikeColumns(b))
      .slice(0, Math.abs(wide))
      .flatMap((x) => [x, at.x + b.right - x]),
  );
  const across = Array.from({ length: at.w }, (_, n) => at.x + n).flatMap((x) => (!sides.has(x) ? [x] : wide > 0 ? [x, x] : []));
  const left = at.x - (across.length - at.w) / 2;
  return (x: number, y: number): number => {
    const from = short ? short(y) : (high[y - top] ?? -1);
    const col = across[x - left] ?? (b.whole ? x : undefined);
    if (col === undefined || (from < 0 && !b.whole)) return -1;
    return (from < 0 ? y : from) * w + col;
  };
}

/** The colour that is a step lighter than each one: the most like it of the ones that have more light of every kind, that
 * is, no red that turns brown. If there is none, itself, or with `any` just the most like it. `way` -1: darker. */
function lighter(d: Drawing, way: 1 | -1, any = false): number[] {
  const painted = new Uint8Array(d.colours.length);
  for (const p of d.poses) for (const c of p) painted[c] = 1;
  const far = (a: Colour, b: Colour) => 3 * (a[0] - b[0]) ** 2 + 6 * (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;
  return d.colours.map((c, n) => {
    if (n % ROW === 0) return n;
    const all = d.colours.map((_, i) => i).filter((i) => i % ROW !== 0 && Math.floor(i / ROW) === Math.floor(n / ROW) && (light(d.colours[i]) - light(c)) * way > 6);
    const shades = all.filter((i) => any || d.colours[i].every((v, k) => (v - c[k]) * way > -16));
    const mine = shades.filter((i) => painted[i]);
    return (mine.length > 0 ? mine : any ? [] : shades).reduce((a, i) => (a === n || far(d.colours[i], c) < far(d.colours[a], c) ? i : a), n);
  });
}

/** Some of its points a step lighter. The line around it stays as it is. */
function lit(d: Drawing, b: Body, where: (x: number, y: number) => boolean): Pose {
  const { pose, edge, w } = b;
  const inside = pose.filter((c, i) => c && !edge[i]);
  const dark = (c: number) => light(d.colours[c]) < 64;
  // Its eyes and the lines it has inside do not shine, unless all of it is dark.
  const lines = inside.filter(dark).length * 3 < inside.length;
  const turns = (to: number[]) => inside.filter((c) => to[c] !== c).length;
  // One that is nearly all as light as can be goes a step darker instead.
  const ways = [lighter(d, 1), lighter(d, 1, true), lighter(d, -1), lighter(d, -1, true)];
  const other = ways.find((to) => turns(to) * 4 >= inside.length) ?? ways[1];
  return pose.map((c, i) => (c && !edge[i] && !(lines && dark(c)) && where(i % w, Math.floor(i / w)) ? other[c] : c));
}

type Step = (d: Drawing, b: Body, force: Force, k: number, n: number) => Pose;

const STEPS: Record<Effect, Step> = {
  // The top goes down, and what is under it gives way.
  breathe(d, b, force, k, n) {
    const down = points(Math.min(amount(b, force, [1, 2, 3]), Math.max(1, Math.floor(b.at.h / 5))) * rise(k, n), k, n);
    return put(d, b, slid(b, rows(b, b.at.y + down, b.bottom), () => 0));
  },
  // Up, and on its way down it lands on its feet a bit shorter than it is.
  bounce(d, b, force, k, n) {
    const high = amount(b, force, [4, 7, 11], b.h);
    if (n > 2 && k === n - 1 && !b.whole) return put(d, b, slid(b, rows(b, b.at.y + Math.min(force === "big" ? 2 : 1, Math.floor(b.at.h / 5)), b.bottom), () => 0));
    return put(d, b, slid(b, lifted(b, Math.round(high * (n === 2 ? k : Math.sin((Math.PI * k) / n)))), () => 0));
  },
  float(d, b, force, k, n) {
    const most = amount(b, force, [2, 3, 5], b.h);
    // With no floor to go under, it goes up and comes back.
    const room = b.h - 1 - b.bottom;
    const up = b.whole ? Math.round(most * swing(k, n)) : sway(k, n, room * 2 < most ? [0, most] : reach(most, room, b.at.y));
    return put(d, b, slid(b, lifted(b, up), () => 0));
  },
  sway(d, b, force, k, n) {
    const to = sway(k, n, b.whole ? [0, 0].map(() => amount(b, force, [2, 4, 6])) as [number, number] : reach(amount(b, force, [2, 4, 6]), b.at.x, b.w - 1 - b.right));
    return put(d, b, slid(b, (y) => y, (y) => Math.round((to * (b.bottom - y)) / Math.max(1, b.at.h - 1))));
  },
  wave(d, b, force, k, n) {
    const long = Math.max(10, b.at.h * 0.6);
    const much = Math.min(amount(b, force, [2, 3, 5]), long / 6) / 2;
    const turn = (2 * Math.PI * k) / n;
    return put(d, b, slid(b, (y) => y, (y) => {
      const at = (2 * Math.PI * (b.bottom - y)) / long;
      // What it stands on does not move.
      const free = b.whole ? 1 : Math.min(1, (b.bottom - y) / (b.at.h * 0.3));
      return Math.round(much * free * (Math.sin(at + turn) - Math.sin(at)));
    }));
  },
  shake(d, b, force, k) {
    const most = Math.min(amount(b, force, [1, 2, 3]), Math.max(1, b.at.w >> 3));
    const [left, right] = b.whole ? [most, most] : reach(most, b.at.x, b.w - 1 - b.right);
    const to = k === 0 ? 0 : k % 2 ? right || -left : left ? -left : 0;
    return put(d, b, slid(b, (y) => y, () => to));
  },
  pulse(d, b, force, k, n) {
    const { at } = b;
    const of = { small: 0.05, medium: 0.09, big: 0.14 }[force];
    const [tall, wide] = [Math.max(FORCES.indexOf(force) + 1, Math.round(at.h * of)), Math.max(1, Math.round((at.w * of) / 2))];
    const [over, beside] = [at.y, Math.min(at.x, b.w - 1 - b.right)];
    const s = over + beside === 0 && !b.whole ? -rise(k, n) : swing(k, n);
    const [up, out] = [points(s * tall, k, n), points(s * wide, k, n)];
    return put(d, b, grown(b, b.whole ? up : Math.min(up, over), b.whole ? out : Math.min(out, beside)));
  },
  spin(d, b, force, k, n) {
    if (force === "small") return put(d, b, turned(b, (y) => y, 1 - 0.5 * rise(k, n)));
    // With two there is only time for its side, and with three it does not get to go all the way round.
    const wide = n === 2 ? 0 : Math.cos((n === 3 ? Math.PI : 2 * Math.PI) * (k / n));
    const up = force === "big" ? Math.round(rise(k, n) * amount(b, "medium", [2, 4, 6], b.h)) : 0;
    return put(d, b, turned(b, up && !b.whole ? lifted(b, up) : (y) => y, wide));
  },
  // A slanted band that goes from one side to the other.
  shine(d, b, force, k, n) {
    const { at } = b;
    const all = at.w + at.h * 0.6;
    const wide = Math.max(2 + FORCES.indexOf(force), all * { small: 0.1, medium: 0.17, big: 0.24 }[force]);
    return lit(d, b, (x, y) => {
      const far = x - at.x + (y - at.y) * 0.6 - (all * k) / n;
      return Math.abs(far) * 2 < wide || (force === "big" && Math.abs(far - wide) * 6 < wide);
    });
  },
  // Lighter, only its edge, nothing: as far as the force says.
  blink(d, b, force, k, n) {
    const gone = points((FORCES.indexOf(force) + 1) * rise(k, n), k, n);
    if (gone === 0) return b.pose;
    if (gone === 1) return lit(d, b, () => true);
    // At the edge of the sheet there is nothing beside it: it is of its line if it has its colour.
    const line = (c: number, i: number) => b.edge[i] || (c === b.line && near(i, b.w, b.h, false).length < 4);
    return b.pose.map((c, i) => (gone === 2 && line(c, i) ? c : 0));
  },
};

/** `n` poses that follow one another over and over, out of one, that is the first of them just as it is. */
export function animated(d: Drawing, pose: Pose, effect: Effect, force: Force, n: number): Pose[] {
  const body = bodyOf(d, pose);
  return Array.from({ length: n }, (_, k) => (k === 0 || !body ? pose : STEPS[effect](d, body, force, k, n)));
}

/** The poses that are the same thing moving: the ones that go together with this one, in their order. */
export const together = (groups: string[], pose: number): number[] => groups.flatMap((g, n) => (g === groups[pose] ? [n] : []));

/** What would be lost by putting others in these: they have something, and it is not what the first one has. */
export const drawnApart = (d: Drawing, these: number[], first: Pose): boolean => these.some((n) => d.poses[n].some((c) => c !== 0) && d.poses[n].some((c, i) => c !== first[i]));

/** The drawing with other poses in these places, in their order. */
export const withPosesAt = (d: Drawing, these: number[], poses: Pose[]): Drawing => ({ ...d, poses: d.poses.map((p, n) => (these.includes(n) ? poses[these.indexOf(n)] : p)) });
