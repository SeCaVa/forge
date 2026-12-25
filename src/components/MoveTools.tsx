import { useRef, useState } from "react";
import type { Drawing } from "../lib/pixels";
import { t } from "../i18n";
import AnimateAsk from "./AnimateAsk";
import type { Move } from "./PixelEditor";
import StripAsk from "./StripAsk";

/** The pictures of an image, one under another, put in these poses: how the drawing is with them, and what there is to say about it. */
export type Strip = (now: Drawing, these: number[], image: string) => Promise<{ drawing: Drawing; notes: string[] }>;

/** Some poses that are the same thing moving, and how they are seen. */
export interface Moving {
  now: Drawing;
  these: number[];
  /** What each pose of the drawing is. */
  names: string[];
  moves: Move[];
  look: number;
  behind: string;
}

interface Props extends Moving {
  strip?: Strip;
  /** See `StripAsk`. */
  grow?: number;
  onTimes?: (ms: number[], these: number[]) => void;
  onUse: (d: Drawing) => void;
}

/** How long each pose is seen when the game does not say it. */
const EACH = 150;

/** What the game does with these poses, or one after another if it does nothing with them. */
export function doing(moves: Move[], these: number[]): Move {
  const many = (m: Move) => new Set(m.steps.map((s) => s.pose).filter((n) => these.includes(n))).size;
  const most = moves.reduce<Move | null>((a, m) => (many(m) > (a ? many(a) : 0) ? m : a), null);
  return most ?? { name: "", steps: these.map((pose) => ({ pose, ms: EACH })) };
}

/** What is seen between them in the game, and is not one of them: somebody who walks stands still now and then. */
export function Between({ move, these, names }: { move: Move } & Pick<Moving, "these" | "names">) {
  const others = [...new Set(move.steps.map((s) => s.pose))].filter((n) => !these.includes(n));
  return others.length > 0 ? <p className="muted small">{t("draw.animate.between", { list: others.map((n) => names[n]).join(", ") })}</p> : null;
}

/** The buttons for the ones who cannot draw it moving: Forge moves the first pose, or an image has all of them. */
export default function MoveTools({ strip, grow, onTimes, onUse, ...moving }: Props) {
  const { now, these } = moving;
  const [animating, setAnimating] = useState(false);
  const [file, setFile] = useState<File | null>(null);
  const image = useRef<HTMLInputElement>(null);
  const first = these.find((n) => now.poses[n].some((c) => c !== 0));
  const use = (d: Drawing) => {
    setAnimating(false);
    setFile(null);
    onUse(d);
  };
  return (
    <div className="pixels-moving">
      {these.length > 1 && (
        <button className="small" id="draw-animate" disabled={first === undefined} title={t(first === undefined ? "draw.animate.openEmpty" : "draw.animate.openHelp")} onClick={() => setAnimating(true)}>
          ✨ {t("draw.animate.open")}
        </button>
      )}
      {strip && (
        <>
          <button className="small" id="draw-strip" title={t("draw.strip.openHelp")} onClick={() => image.current?.click()}>
            🎞 {t("draw.strip.open")}
          </button>
          <input
            ref={image}
            className="file-hidden"
            id="draw-strip-file"
            type="file"
            accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
            onChange={(e) => {
              setFile(e.target.files?.[0] ?? null);
              e.target.value = "";
            }}
          />
        </>
      )}
      {animating && first !== undefined && <AnimateAsk {...moving} first={now.poses[first]} onUse={use} onClose={() => setAnimating(false)} />}
      {strip && file && <StripAsk {...moving} file={file} strip={strip} grow={grow} onTimes={onTimes} onUse={use} onClose={() => setFile(null)} />}
    </div>
  );
}
