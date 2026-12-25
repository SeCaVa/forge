import { useEffect, useRef, useState, type MouseEvent } from "react";
import type { ShownMovie, ShownScene } from "../lib/api";
import { advance, frameAt, paint, press, RATE, SCREEN, START, type Playing, type SceneArt } from "../lib/movie";
import { best } from "../lib/movieDraft";
import { t } from "../i18n";

/** Frames a scene that waits for a button waits when it is only being looked at, and the ones there are between two times. */
const PATIENCE = 120;
const PAUSE = 30;

const loaded = (src: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = reject;
    img.src = src;
  });

/** The drawings of each scene, that are only read once. */
const kept = new WeakMap<ShownScene, Promise<SceneArt>>();
function artOf(s: ShownScene): Promise<SceneArt> {
  let art = kept.get(s);
  if (!art) {
    const all = [...s.pictures, ...(s.figure?.poses ?? []), ...(s.words ? [s.words] : [])].map(loaded);
    art = Promise.all(all).then((img) => {
      const n = s.pictures.length;
      return { pictures: img.slice(0, n), poses: img.slice(n, n + (s.figure?.poses.length ?? 0)), words: s.words ? img[img.length - 1] : null };
    });
    kept.set(s, art);
  }
  return art;
}

/** The drawings of a movie, once they are all there. */
function useArt(scenes: ShownScene[]): { scenes: ShownScene[]; art: SceneArt[] } | null {
  const [ready, setReady] = useState<{ scenes: ShownScene[]; art: SceneArt[] } | null>(null);
  useEffect(() => {
    let live = true;
    Promise.all(scenes.map(artOf)).then(
      (art) => live && setReady({ scenes, art }),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [scenes]);
  return ready;
}

const calm = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** One scene, quiet, at its best moment. */
export function SceneThumb({ scene }: { scene: ShownScene }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [scenes, setScenes] = useState([scene]);
  if (scenes[0] !== scene) setScenes([scene]);
  const ready = useArt(scenes);
  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx || ready?.scenes[0] !== scene) return;
    const alone = { scenes: ready.scenes, bytes: 0, frames: 0, skip: false, white: false };
    paint(ctx, scene, ready.art[0], frameAt(alone, best(scene)));
  }, [ready, scene]);
  return <canvas ref={canvas} className="movie-thumb pixel" width={SCREEN[0]} height={SCREEN[1]} aria-hidden="true" />;
}

interface Props {
  movie: ShownMovie;
  /** Over and over, without waiting for anybody: to look at a scene while it is being made. */
  loop?: boolean;
  /** The screen is for choosing a point of it, and not a button to press. */
  onPoint?: (x: number, y: number) => void;
  label: string;
}

/** A movie as the game plays it, with its times and its letters. Pressing the screen is pressing a button. */
export default function MoviePlayer({ movie, loop, onPoint, label }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const at = useRef<Playing>(START);
  /** Frames since it had nothing else to show. */
  const idle = useRef(0);
  const [playing, setPlaying] = useState(() => !calm());
  const [scene, setScene] = useState(0);
  const [over, setOver] = useState(false);
  const ready = useArt(movie.scenes);
  const shown = ready && { ...movie, scenes: ready.scenes };
  const now = useRef(shown);
  now.current = shown;

  const draw = () => {
    const ctx = canvas.current?.getContext("2d");
    const m = now.current;
    if (!ctx || !m || !ready) return;
    if (at.current.over) {
      ctx.fillStyle = m.white && at.current.skip > 0 ? "#fff" : "#000";
      ctx.fillRect(0, 0, ...SCREEN);
      return;
    }
    // One with fewer scenes than before starts again.
    if (at.current.scene >= m.scenes.length) at.current = START;
    paint(ctx, m.scenes[at.current.scene], ready.art[at.current.scene], frameAt(m, at.current));
  };
  const drawing = useRef(draw);
  drawing.current = draw;

  // What is being made changes under it: it is seen at once, wherever it was.
  useEffect(() => {
    drawing.current();
  }, [ready]);

  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let owed = 0;
    let turn = 0;
    const step = () => {
      const m = now.current;
      if (!m || m.scenes.length === 0) return;
      let p = at.current;
      if (p.scene >= m.scenes.length) p = START;
      if (p.over) {
        idle.current += 1;
        if (loop && idle.current > PAUSE) [p, idle.current] = [START, 0];
      } else {
        const s = m.scenes[p.scene];
        if (loop && s.wait && p.out === 0 && p.at > Math.max(s.enter + s.stay, s.enter + PATIENCE)) p = press(m, p, "go");
        if (!p.over) p = advance(m, p);
      }
      at.current = p;
    };
    const tick = (time: number) => {
      // After a while without being looked at it goes on from where it was.
      owed += Math.min(100, time - last) * (RATE / 1000);
      last = time;
      for (; owed >= 1; owed -= 1) step();
      drawing.current();
      setScene(at.current.scene);
      setOver(at.current.over);
      turn = requestAnimationFrame(tick);
    };
    turn = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(turn);
  }, [playing, loop]);

  const again = () => {
    [at.current, idle.current] = [START, 0];
    setOver(false);
    setScene(0);
    setPlaying(true);
    drawing.current();
  };

  const pressed = (e: MouseEvent<HTMLCanvasElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    if (onPoint) {
      const point = (side: 0 | 1, from: number, size: number) => Math.max(0, Math.min(SCREEN[side] - 1, Math.floor(((side === 0 ? e.clientX : e.clientY) - from) * (SCREEN[side] / size))));
      onPoint(point(0, box.left, box.width), point(1, box.top, box.height));
      return;
    }
    if (loop) return;
    if (over) return again();
    if (now.current) at.current = press(now.current, at.current, "go");
  };

  const waits = !loop && !over && !!movie.scenes[scene]?.wait;
  return (
    <figure className="movie-player" data-browse>
      <canvas
        ref={canvas}
        className={onPoint ? "pixel placing" : "pixel"}
        width={SCREEN[0]}
        height={SCREEN[1]}
        role="img"
        aria-label={label}
        data-scene={scene}
        data-over={over}
        onClick={pressed}
      />
      <figcaption className="row">
        <button onClick={() => (over ? again() : setPlaying(!playing))}>{over ? `↻ ${t("movie.player.again")}` : playing ? `⏸ ${t("movie.player.pause")}` : `▶ ${t("movie.player.play")}`}</button>
        {!loop && !over && (
          <button className="ghost" onClick={again}>
            ⏮ {t("movie.player.start")}
          </button>
        )}
        <span className="muted small">
          {onPoint ? t("movie.player.point") : loop ? "" : over ? t("movie.player.over") : waits ? t("movie.player.waits") : t("movie.player.at", { n: scene + 1, total: movie.scenes.length })}
        </span>
      </figcaption>
    </figure>
  );
}
