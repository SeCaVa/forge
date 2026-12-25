import { useEffect, useRef, type CSSProperties } from "react";
import { part } from "../lib/ownPaint";
import type { OwnParts, OwnPreview } from "../lib/api";

/** The poses of a piece one after the other, at the pace they will have. */
export function MovingPicture({ strip, poses, every, width, height }: { strip: string; poses: number; every: number; width: number; height: number }) {
  const style = {
    width,
    height,
    backgroundImage: `url(${strip})`,
    backgroundSize: `${width * poses}px ${height}px`,
    animation: `own-poses ${(every * poses) / 60}s steps(${poses}) infinite`,
    "--strip": `-${width * poses}px`,
  } as CSSProperties;
  return <div className="pixel own-moving" style={style} />;
}

/** A shape with every kind of edge: `x` where there is ground. */
const SHAPE = ["........", ".xxxxxx.", ".xxxxxx.", ".xx..xx.", ".xxxxxx.", ".xxxxxx.", "........"];

/** A ground with edges as it will be painted, for the person to see whether each one is in its place. */
export function EdgedSample({ shown, parts }: { shown: OwnPreview; parts: OwnParts }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [w, h] = [SHAPE[0].length, SHAPE.length];
  useEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    let live = true;
    const img = new Image();
    img.onload = () => {
      if (!live) return;
      g.clearRect(0, 0, w * 16, h * 16);
      SHAPE.forEach((row, y) =>
        [...row].forEach((c, x) => {
          if (c !== "x") return;
          const [sx, sy] = parts[part((dx, dy) => SHAPE[y + dy]?.[x + dx] === "x")] ?? parts.c;
          g.drawImage(img, sx * 16, sy * 16, 16, 16, x * 16, y * 16, 16, 16);
        }),
      );
    };
    img.src = shown.imagen;
    return () => {
      live = false;
    };
  }, [shown, parts, w, h]);
  return (
    <div className="own-picture">
      <canvas ref={canvas} className="pixel" width={w * 16} height={h * 16} style={{ width: w * 32, height: h * 32 }} />
    </div>
  );
}
