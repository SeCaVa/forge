// The movies of the browser-only stand-in (see `mock.ts`): the same times and shapes as the game's, with the browser's
// own letters and never its drawings.
import type { Cover, Movie, MovieFront, MovieScene, ShownFigure, ShownMovie, ShownScene, Subject } from "./api";
import { FRAMES, SCREEN } from "./movie";

const [W, H] = SCREEN;
const CROSSING = 32;

interface World {
  /** How somebody looks: a picture. */
  seen: (who: Subject) => string | null;
  cover: () => Cover;
}

const refuse = (code: string, detail = "") => {
  throw { code, detail };
};

const loaded = (src: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject({ code: "movie_picture_bad", detail: "" });
    img.src = src;
  });

function board(w: number, h: number) {
  const c = document.createElement("canvas");
  [c.width, c.height] = [w, h];
  const g = c.getContext("2d");
  if (!g) throw { code: "movie_file", detail: "" };
  return { c, g };
}

function margins(s: MovieScene) {
  const n = s.motion === "still" ? 0 : s.points || 8;
  const none = { left: 0, right: 0, up: 0, down: 0, way: [[0, 0], [0, 0]] as ShownScene["way"] };
  switch (s.motion) {
    case "left":
      return { ...none, right: n, way: [[0, 0], [n, 0]] as ShownScene["way"] };
    case "right":
      return { ...none, left: n, way: [[0, 0], [-n, 0]] as ShownScene["way"] };
    case "up":
      return { ...none, down: n, way: [[0, 0], [0, n]] as ShownScene["way"] };
    case "down":
      return { ...none, up: n, way: [[0, 0], [0, -n]] as ShownScene["way"] };
    case "shake":
      return { ...none, left: n, right: n, up: n, down: n };
    default:
      return none;
  }
}

function words(s: MovieScene): { png: string; arrow: [number, number]; lines: number } | null {
  const lines = s.text.trim().split("\n").filter(Boolean);
  if (lines.length === 0) return null;
  if (/\{(JUGADOR|RIVAL)\}/.test(s.text)) refuse("movie_tag");
  const odd = /[^\p{L}\p{N}\s.,;:!¡?¿()'"«»…—–-]/u.exec(s.text);
  if (odd) refuse("movie_letter", odd[0]);
  if (lines.length > 4) refuse("movie_text_long", `${lines.length}/4`);
  const { c, g } = board(W, H);
  const tall = lines.length * 16;
  const top = s.place === "top" ? 8 : s.place === "middle" ? (H - tall) / 2 : H - tall - 8;
  if (s.box) {
    g.fillStyle = "#5a6a88";
    g.fillRect(0, top - 8, W, tall + 16);
    g.fillStyle = "#fff";
    g.fillRect(6, top - 2, W - 12, tall + 4);
  }
  g.font = "12px monospace";
  g.textAlign = s.box ? "left" : "center";
  g.lineWidth = 2;
  g.strokeStyle = s.dark ? "#e8e8e8" : "#212131";
  g.fillStyle = s.box ? "#606060" : s.dark ? "#21213a" : "#fff";
  lines.forEach((line, i) => {
    const at: [number, number] = [s.box ? 12 : W / 2, top + 12 + i * 16];
    if (!s.box) g.strokeText(line, ...at);
    g.fillText(line, ...at);
  });
  const wide = g.measureText(lines[lines.length - 1]).width;
  return { png: c.toDataURL(), arrow: [Math.round(Math.min(W - 12, (s.box ? 12 + wide : (W + wide) / 2) + 3)), top + (lines.length - 1) * 16 + 5], lines: lines.length };
}

async function figure(f: MovieFront, face: string | null, times: { enter: number; stay: number; leave: number }): Promise<ShownFigure> {
  if (!face) throw { code: "movie_front_gone", detail: "" };
  const img = await loaded(face);
  const [w, h] = [img.naturalWidth, img.naturalHeight];
  const total = times.enter + times.stay + times.leave;
  const out = total - times.leave;
  const place = f.x - w / 2;
  const [near, far] = f.from === "left" ? [-w, W] : [W, -w];
  const x = ({ stay: [place, place], appear: [place, place], cross: [near, far], arrive: [near, place], leave: [place, near] } as Record<string, [number, number]>)[f.how];
  const way = Math.abs(x[0] - x[1]);
  const spare = Math.floor(Math.max(0, out - times.enter - way) / 2);
  const when = {
    stay: [0, 0],
    appear: [Math.min(times.enter + 16, out), Math.min(times.enter + 48, out)],
    cross: [times.enter + spare, Math.min(times.enter + spare + way, out)],
    arrive: [Math.floor(times.enter / 2), Math.min(Math.floor(times.enter / 2) + way, out)],
    leave: [Math.max(times.enter, total - way), total],
  }[f.how] as [number, number];
  const still = [{ pose: 0, flip: false, frames: 60 }];
  return { poses: [face], width: w, height: h, walk: [], still, x, top: f.y - h, when, appears: f.how === "appear" };
}

export function movieHandlers(world: World) {
  const movies: Movie[] = [];
  const pictures: Record<string, string> = {};
  let made = 0;

  async function shown(s: MovieScene, picked: Record<string, string>): Promise<ShownScene> {
    const [enter, leave] = [s.enter, s.leave].map((c) => (c === "cut" ? 0 : CROSSING));
    const times = { enter, stay: Math.max(1, Math.round(s.seconds * FRAMES) - enter - leave), leave };
    const m = margins(s);
    const [w, h] = [W + m.left + m.right, H + m.up + m.down];
    const took: ShownScene["took"] = [];
    const seen: string[] = [];
    for (const name of s.pictures) {
      const src = picked[name] ?? pictures[name];
      if (!src) refuse("movie_picture_missing", name);
      const img = await loaded(src);
      const [fw, fh] = [img.naturalWidth, img.naturalHeight];
      const { c, g } = board(w, h);
      const k = Math.max(w / fw, h / fh);
      g.imageSmoothingEnabled = k < 1;
      g.drawImage(img, (w - fw * k) / 2, (h - fh * k) / 2, fw * k, fh * k);
      seen.push(c.toDataURL());
      took.push({ from_width: fw, from_height: fh, cut: Math.abs(fw * h - fh * w) > fw * 2, bigger: k > 1, edges: fw === W && fh === H && s.motion !== "still" });
    }
    if (seen.length === 0) {
      const { c, g } = board(w, h);
      g.fillStyle = s.colour ?? "#000000";
      g.fillRect(0, 0, w, h);
      seen.push(c.toDataURL());
    }
    const text = words(s);
    const front = s.front ? await figure(s.front, world.seen(s.front.who), times) : null;
    // The box takes a square around its lines, that start one square from the edge.
    const box = s.box && text ? { bottom: H - 16 - 16 * text.lines, middle: H, top: 128 }[s.place] : 128;
    return {
      ...times,
      wait: s.wait,
      enters: s.enter,
      leaves: s.leave,
      pictures: seen,
      width: w,
      height: h,
      left: m.left,
      above: m.up,
      every: Math.max(1, Math.round(s.every * FRAMES)),
      way: m.way,
      shake: s.motion === "shake" ? s.points || 2 : 0,
      words: text?.png ?? null,
      arrow: s.wait ? (text?.arrow ?? [224, 146]) : null,
      figure: front,
      bytes: 3000 + s.pictures.length * 40000,
      took,
      fewer_colours: false,
      apart: false,
      hard_to_read: false,
      floor: box,
      covered: !!front && s.box && !!text && s.place === "bottom" && front.top + front.height / 2 > box,
    };
  }

  const look = async (m: Movie, picked: Record<string, string>): Promise<ShownMovie> => {
    if (m.scenes.length === 0) refuse("movie_empty");
    if (m.scenes.length > 12) refuse("movie_scenes", `${m.scenes.length}/12`);
    const scenes: ShownScene[] = [];
    for (const s of m.scenes) scenes.push(await shown(s, picked));
    return { scenes, bytes: scenes.reduce((n, s) => n + s.bytes, 0), frames: scenes.reduce((n, s) => n + s.enter + s.stay + s.leave, 0), skip: m.skip, white: m.id === "intro" };
  };

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    peliculas_leer: () => ({ movies: structuredClone(movies), most_scenes: 12, most_pictures: 3, most_points: 40, most_shake: 4 }),
    pelicula_vista: (a) => look(a.pelicula as Movie, a.imagenes as Record<string, string>),
    pelicula_guardar: async (a) => {
      const m = structuredClone(a.pelicula) as Movie;
      const picked = a.imagenes as Record<string, string>;
      if (m.id !== "intro" && !m.name.trim()) refuse("movie_name");
      await look(m, picked);
      for (const s of m.scenes) {
        s.pictures = s.pictures.map((name) => {
          if (!picked[name]) return name;
          const kept = Object.keys(pictures).find((k) => pictures[k] === picked[name]) ?? `${(++made).toString(16).padStart(16, "0")}.png`;
          pictures[kept] = picked[name];
          return kept;
        });
      }
      if (!m.id) m.id = `pelicula${movies.length + 1}`;
      const at = movies.findIndex((o) => o.id === m.id);
      movies.splice(at < 0 ? movies.length : at, at < 0 ? 0 : 1, m);
      return structuredClone(m);
    },
    pelicula_quitar: (a) => {
      const at = movies.findIndex((m) => m.id === a.id);
      if (at < 0) refuse("movie_missing", String(a.id));
      if (a.id === "intro" && world.cover().own_intro) refuse("movie_used", "intro");
      movies.splice(at, 1);
    },
  };
  return { handlers, has: (id: string) => movies.some((m) => m.id === id) };
}
