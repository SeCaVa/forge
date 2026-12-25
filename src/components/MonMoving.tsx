import { useEffect, useMemo, useRef } from "react";
import type { MonBeat } from "../lib/api";
import type { Colour, Pose } from "../lib/pixels";
import { lasts, paint, poseAt, RATE, ROOM, stateAt } from "../lib/motion";

/** What it waits before it does it again, in pictures. */
const REST = 45;
const calm = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

interface Props {
  /** Its poses: the two from the front, or the one from behind. */
  poses: Pose[];
  colours: Colour[];
  beats?: MonBeat[];
  /** The movement, as the engine calls it. */
  front: string;
  wait?: number;
  scale?: number;
  /** Another number does it again from the start. */
  run?: number;
  className?: string;
}

const NONE: MonBeat[] = [];

/** A Pokémon coming out, over and over, as it is seen in the game. */
export default function MonMoving({ poses, colours, beats = NONE, front, wait = 0, scale = 1, run = 0, className }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const whole = useMemo(() => lasts({ beats, front, wait }), [beats, front, wait]);

  useEffect(() => {
    const it = canvas.current;
    const g = it?.getContext("2d");
    if (!it || !g) return;
    const image = g.createImageData(ROOM, ROOM);
    let [last, seen] = ["", true];
    const show = (tick: number) => {
      const pose = poseAt(beats, tick);
      const at = stateAt(front, tick - wait);
      const now = JSON.stringify([pose, at]);
      if (now === last) return;
      last = now;
      paint(image.data, poses[pose] ?? poses[0], colours, at);
      g.putImageData(image, 0, 0);
    };
    show(0);
    // Whoever does not want things to move sees it once, when they ask for it.
    const once = calm();
    if (whole === 0 || (once && run === 0)) return;
    const watch = typeof IntersectionObserver === "function" ? new IntersectionObserver((all) => (seen = all[all.length - 1].isIntersecting)) : null;
    watch?.observe(it);
    let start = performance.now();
    let turn = requestAnimationFrame(function tick(now) {
      const at = Math.max(0, Math.floor(((now - start) * RATE) / 1000));
      if (at > whole + REST) {
        if (once) return;
        start = now;
      }
      if (seen) show(at);
      turn = requestAnimationFrame(tick);
    });
    return () => {
      cancelAnimationFrame(turn);
      watch?.disconnect();
    };
  }, [poses, colours, beats, front, wait, whole, run]);

  return <canvas ref={canvas} className={`pixel ${className ?? ""}`} width={ROOM} height={ROOM} style={{ width: ROOM * scale, height: ROOM * scale }} aria-hidden />;
}
