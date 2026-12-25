import { useEffect, useState } from "react";
import { confirmAsk } from "../lib/ask";
import { bare, blank, CELL, centred, cut, drawingOf, listIn, MOST_CELLS, onCells, pngOf, readPoints, withCells, withoutBackground, withPoses } from "../lib/drawnImage";
import { sameDrawing, type Drawing } from "../lib/pixels";
import { t } from "../i18n";
import ErrorBox from "./ErrorBox";
import PixelEditor from "./PixelEditor";
import Wizard from "./Wizard";

/** An image there is already, to go on with it. */
export interface Touch {
  /** A data URL, with its poses side by side. */
  image: string;
  poses?: number;
  /** The colour around it is not part of it. */
  noBack?: boolean;
  /** Where the sheet begins in it, when it has more than what fits. */
  from?: [number, number];
  /** The one it was made of, when this one is how the game shows it. If it is of the size of the sheet it is opened
   * itself: it still says its colours, and what was left unpainted. */
  source?: string;
}

/** What was drawn, as images that go on like the ones picked from a file. */
export interface Drawn {
  /** All its poses side by side. */
  image: string;
  /** Each of them alone. */
  poses: string[];
  /** It was drawn as a ground with edges. */
  edged: boolean;
}

interface Props {
  what: "piece" | "logo" | "back" | "scene";
  /** Points it has. Without them it is for the squares of a map, and how many is the first question. */
  size?: [number, number];
  touch: Touch | null;
  /** To make it move: how many poses is the first question. */
  moving?: boolean;
  /** Frames each pose is seen. */
  every?: number;
  /** It is a ground with edges. */
  edged?: boolean;
  onClose: () => void;
  /** It stays open until what was drawn has been taken, with the reason if it cannot be. */
  onDone: (drawn: Drawn) => void | Promise<void>;
}

const SIZES = { one: [1, 1], two: [2, 2], tree: [2, 3], house: [6, 6], edges: [3, 3], corners: [5, 3] } as const;
type Size = keyof typeof SIZES | "other";
const EDGED: readonly Size[] = ["edges", "corners"];
/** Which part of a ground goes on each square, seen from its middle. The inner corners have what is not ground on the other side. */
const PARTS: Partial<Record<Size, string[]>> = { edges: ["↖↑↗", "←●→", "↙↓↘"], corners: ["↖↑↗◤◥", "←●→◣◢", "↙↓↘●●"] };
/** The most poses the game has time to change. */
const POSES = [2, 3, 4];

/** Its squares of the map, with what goes on each. */
const marks = ({ width, height }: Drawing, ground?: string[]) =>
  Array.from({ length: (width * height) / CELL ** 2 }, (_, n) => {
    const [x, y] = [n % (width / CELL), Math.floor(n / (width / CELL))];
    return { x: x * CELL, y: y * CELL, w: CELL, h: CELL, sign: ground ? [...ground[y]][x] : "" };
  });

/** The squares of a map something takes, `side` points each. */
function Squares({ w, h, side }: { w: number; h: number; side: number }) {
  return <i className="size-squares" style={{ width: w * side + 1, height: h * side + 1, backgroundSize: `${side}px ${side}px` }} aria-hidden />;
}

/** The button that opens it, for the ones who have no file. */
export function DrawButton({ touch, label, disabled, onClick }: { touch: boolean; label?: string; disabled?: boolean; onClick: () => void }) {
  return (
    <button data-draw={touch ? "touch" : "new"} disabled={disabled} onClick={onClick}>
      ✏ {label ?? t(touch ? "drawImage.touch" : "drawImage.open")}
    </button>
  );
}

/** «Dibujarla aquí»: a picture that everywhere else comes from a file, drawn point by point. */
export default function DrawImage({ what, size, touch, moving, every = 16, edged, onClose, onDone }: Props) {
  /** It is the whole screen of the game, with black behind. */
  const screen = what === "back" || what === "scene";
  const first = moving ? "poses" : size ? null : "size";
  const steps = [...(first ? [first] : []), "draw"] as ("poses" | "size" | "draw")[];
  // One that is there already is what there is to see first.
  const [at, setAt] = useState(touch && !(moving && (touch.poses ?? 1) < 2) ? steps.length - 1 : 0);
  const step = steps[at];
  const [drawing, setDrawing] = useState<Drawing | null>(() => (touch || !size ? null : blank(...size)));
  /** As it was when it was opened. */
  const [was, setWas] = useState<Drawing | null>(null);
  const [fewer, setFewer] = useState(false);
  const [chosen, setChosen] = useState<Size>("one");
  const [cells, setCells] = useState<[number, number]>([1, 1]);
  const [poses, setPoses] = useState(Math.max(POSES[0], touch?.poses ?? 1));
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);

  // What there is to touch up. It is not asked for again: what is drawn from then on counts.
  useEffect(() => {
    if (!touch) return;
    let live = true;
    const read = async () => {
      const own = touch.source && (await readPoints(touch.source, screen));
      if (own && own.w === size?.[0] && own.h === size[1]) return { points: own, list: listIn(touch.source!) };
      return { points: await readPoints(touch.image, screen), list: listIn(touch.image), from: touch.from };
    };
    read()
      .then(({ points, list, from }) => {
        if (!live) return;
        // One that cannot be split in the poses that were said is one alone.
        const n = points.w % (touch.poses ?? 1) === 0 ? (touch.poses ?? 1) : 1;
        const got = drawingOf(touch.noBack ? withoutBackground(points, n) : points, n, list);
        const { drawing: d } = got;
        const now = !size ? onCells(d) : from ? cut(d, { x: from[0], y: from[1], w: size[0], h: size[1] }) : centred(d, ...size);
        const [w, h] = [now.width / CELL, now.height / CELL];
        const like = (Object.keys(SIZES) as (keyof typeof SIZES)[]).find((k) => SIZES[k][0] === w && SIZES[k][1] === h && EDGED.includes(k) === !!edged);
        setChosen(like ?? "other");
        setCells([w, h]);
        setFewer(got.fewer);
        setWas(now);
        setDrawing(now);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const ground = PARTS[chosen];
  const pick = (s: Size) => {
    setChosen(s);
    if (s !== "other") setCells([...SIZES[s]]);
  };

  /** The sheet as it was asked for, with what was drawn on the one before. */
  const prepare = async (): Promise<boolean> => {
    if (step === "poses") {
      const lost = drawing?.poses.slice(poses).some((p) => p.some((c, i) => c !== drawing.poses[0][i]));
      if (lost && !(await confirmAsk(t("drawImage.poses.lose")))) return false;
      if (drawing && drawing.poses.length !== poses) setDrawing(withPoses(drawing, poses));
    } else if (step === "size") {
      const [w, h] = [cells[0] * CELL, cells[1] * CELL];
      if (!drawing) setDrawing(blank(w, h));
      else if (drawing.width !== w || drawing.height !== h) {
        const next = withCells(drawing, w, h, !!ground);
        if (next.loses && !(await confirmAsk(t("drawImage.size.lose")))) return false;
        setDrawing(next.drawing);
      }
    }
    return true;
  };

  const still = !!drawing && !!moving && drawing.poses.every((p) => p.every((c, i) => c === drawing.poses[0][i]));
  const changed = !!drawing && (was ? !sameDrawing(was, drawing) : !bare(drawing));
  const next = async () => {
    if (step !== "draw") {
      if (await prepare()) setAt(at + 1);
    } else if (drawing) {
      setError(null);
      setBusy(true);
      try {
        await onDone({ image: pngOf(drawing), poses: drawing.poses.map((p) => pngOf(drawing, [p])), edged: !!ground });
      } catch (e) {
        setError(e);
      } finally {
        setBusy(false);
      }
    }
  };

  const more = (side: 0 | 1, by: number) => setCells((c) => c.map((n, i) => (i === side ? n + by : n)) as [number, number]);
  const counter = (side: 0 | 1) => {
    const name = t(side === 0 ? "drawImage.size.wide" : "drawImage.size.high");
    return (
      <div className="row seg" role="group" aria-label={name} data-side={side === 0 ? "wide" : "high"}>
        <span>{name}</span>
        <button aria-label={t("drawImage.size.less")} title={t("drawImage.size.less")} disabled={cells[side] <= 1} onClick={() => more(side, -1)}>
          −
        </button>
        <strong aria-live="polite">{cells[side]}</strong>
        <button aria-label={t("drawImage.size.more")} title={t("drawImage.size.more")} disabled={cells[side] >= MOST_CELLS} onClick={() => more(side, 1)}>
          ＋
        </button>
      </div>
    );
  };

  return (
    <Wizard
      guide="draw"
      title={t(`drawImage.title.${what}`)}
      step={at}
      total={steps.length}
      wide={step === "draw" ? "sheet" : true}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "draw" ? t("drawImage.use") : undefined}
      nextDisabled={(!!touch && !drawing) || (step === "draw" && (!changed || still || bare(drawing!)))}
      busy={busy}
      unsaved={changed}
    >
      {step === "size" && (
        <>
          <h3>{t("drawImage.size.ask")}</h3>
          <p className="muted small">{t("drawImage.size.help")}</p>
          <div className="choices size-choices">
            {([...Object.keys(SIZES), "other"] as Size[]).map((s) => {
              const [w, h] = s === "other" ? [4, 4] : SIZES[s];
              return (
                <button key={s} className={chosen === s ? "choice active" : "choice"} aria-pressed={chosen === s} data-size={s} onClick={() => pick(s)}>
                  <span>{s === "other" ? <b aria-hidden>?</b> : <Squares w={w} h={h} side={8} />}</span>
                  <strong>{t(`drawImage.size.${s}`)}</strong>
                  <small className="muted">{t(`drawImage.size.${s}Help`)}</small>
                </button>
              );
            })}
          </div>
          {chosen === "other" && (
            <div className="size-other">
              <div>
                {counter(0)}
                {counter(1)}
                <p className="muted small">{t("drawImage.size.points", { w: cells[0] * CELL, h: cells[1] * CELL, most: MOST_CELLS })}</p>
              </div>
              <Squares w={cells[0]} h={cells[1]} side={9} />
            </div>
          )}
        </>
      )}

      {step === "poses" && (
        <>
          <h3>{t("drawImage.poses.ask")}</h3>
          <p className="muted small">{t("drawImage.poses.help")}</p>
          <div className="choices">
            {POSES.map((n) => (
              <button key={n} className={poses === n ? "choice active" : "choice"} aria-pressed={poses === n} data-poses={n} onClick={() => setPoses(n)}>
                <strong>{t(`drawImage.poses.${n}`)}</strong>
                <small className="muted">{t(`drawImage.poses.${n}Help`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "draw" && (
        <>
          <h3>{t(`drawImage.ask.${what}`)}</h3>
          <p className="muted small">{t(ground ? (chosen === "corners" ? "drawImage.partsCorners" : "drawImage.parts") : `drawImage.help.${moving ? "moving" : what}`)}</p>
          {fewer && <p className="draw-note small">{t("drawImage.fewer")}</p>}
          {drawing ? (
            <PixelEditor
              drawing={drawing}
              onChange={setDrawing}
              poses={drawing.poses.map((_, n) => t("drawImage.pose", { n: n + 1 }))}
              moves={drawing.poses.length > 1 ? [{ name: t("ownMaps.moves.title"), steps: drawing.poses.map((_, pose) => ({ pose, ms: (every * 1000) / 60 })) }] : []}
              groups={drawing.poses.length > 1 ? drawing.poses.map(() => "turn") : undefined}
              marks={what === "piece" ? marks(drawing, ground) : []}
              back={screen ? "#000000" : undefined}
            />
          ) : (
            !error && <p className="muted">{t("drawWizard.loading")}</p>
          )}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
