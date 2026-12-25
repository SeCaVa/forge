import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode } from "react";
import {
  Past,
  ROW,
  alikeAt,
  between,
  box,
  brush,
  change,
  clear,
  clip,
  copy,
  counts,
  dot,
  flip,
  fromHex,
  inside,
  mirrored,
  nearest,
  oneList,
  oval,
  painted,
  pale,
  patchAt,
  push,
  putDown,
  quarter,
  sameColour,
  seenAs,
  stroke,
  toHex,
  topple,
  twinned,
  withColours,
  withPose,
  type After,
  type Colour,
  type Drawing,
  type Held,
  type Patch,
  type Point,
  type Pose,
  type Rect,
  type Square,
} from "../lib/pixels";
import { together } from "../lib/animate";
import { t } from "../i18n";
import MoveTools, { type Strip } from "./MoveTools";

export type Tool = "pencil" | "eraser" | "fill" | "pick" | "line" | "box" | "oval" | "select";

/** One of the things the drawing does in the game: which poses follow one another, and for how long. */
export interface Move {
  name: string;
  steps: { pose: number; flip?: boolean; ms: number }[];
}

interface Props {
  drawing: Drawing;
  onChange: (d: Drawing) => void;
  /** What each pose is, in the order of the drawing. */
  poses: string[];
  /** What to see it doing. Without any, it stays still. */
  moves?: Move[];
  /** Why its colours are the ones there are, when they cannot be changed. */
  fixed?: string;
  /** How many colours there are to draw with, with the one that is not seen. */
  most?: number;
  /** What the colours are called each time it is seen, when there is more than one (see `seenAs`). */
  looks?: string[];
  /** Colours the game sets by itself: they are there to draw with, but how they look is not up to the person. */
  set?: number[];
  /** The ones of those that go with another one. */
  after?: After[];
  /** Squares that are the same one in the game: what is drawn in one is drawn in the other. */
  twins?: [Square, Square][];
  /** What each pose is part of: the ones with the same word are one thing that moves, and Forge can make some out of others. */
  groups?: string[];
  /** Puts something that moves, brought by the person, in the poses that go together. Without it, that is not offered. */
  strip?: Strip;
  /** What is brought like that can have more poses than the drawing, up to these, or fewer: the drawing follows it. */
  grow?: number;
  /** How long each of those poses was seen in what was brought, if it says it: in milliseconds, and which poses they are. */
  onTimes?: (ms: number[], these: number[]) => void;
  /** Parts of the sheet with a meaning of their own, each with a sign that is only seen here. */
  marks?: (Rect & { sign: string })[];
  /** What the game puts behind it, when it is always the same. */
  back?: string;
  /** Other ways of starting a pose (an image of the person's): buttons that give back what the drawing is from then on. */
  bring?: { label: string; help: string; get: (now: Drawing, pose: number) => Promise<Drawing | null> }[];
  /** What goes under the colours. `to`: the drawing from then on, as one more step. */
  children?: (now: Drawing, to: (d: Drawing) => void) => ReactNode;
}

/** What was last copied: it outlives the window, so that it can be put in another drawing. */
let copied: { patch: Patch; colours: Colour[] } | null = null;

const TOOLS: { tool: Tool; key: string; sign: string }[] = [
  { tool: "pencil", key: "b", sign: "✏" },
  { tool: "eraser", key: "e", sign: "▱" },
  { tool: "fill", key: "g", sign: "◧" },
  { tool: "pick", key: "i", sign: "⌖" },
  { tool: "line", key: "l", sign: "╱" },
  { tool: "box", key: "r", sign: "▭" },
  { tool: "oval", key: "o", sign: "◯" },
  { tool: "select", key: "s", sign: "⬚" },
];
const SIZES = [1, 2, 3, 4];
/** Screen pixels for each point of the drawing. */
const ZOOMS = [1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40];
/** From here on, a line between a point and the next one helps more than it hides. */
const LINES_FROM = 6;
/** The same for the squares of 8×8, that say where a thing ends and which colours go together. */
const SQUARES_FROM = 16;
/** Room for how it looks in the game, in screen pixels. */
const SEEN: [number, number] = [212, 136];

/** How many times its size a drawing is shown to fit there: whole times, unless it is bigger than that. */
export function scaleFor(d: Pick<Drawing, "width" | "height">, [w, h]: [number, number]): number {
  const most = Math.min(w / d.width, h / d.height);
  return most >= 1 ? Math.floor(most) : most;
}
const BEHIND = ["#f8f8f8", "#78c850", "#6890f0", "#303040"];

/** A pose as it looks, `scale` times its size. */
export function PosePicture({ drawing, pose, look = 0, scale, className, style }: { drawing: Drawing; pose: Pose; look?: number; scale: number; className?: string; style?: CSSProperties }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const { width, height } = drawing;
  useLayoutEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    const image = g.createImageData(width, height);
    image.data.set(painted(drawing, pose, look));
    g.putImageData(image, 0, 0);
  }, [drawing, pose, look, width, height]);
  return <canvas ref={canvas} className={`${scale < 1 ? "" : "pixel"} ${className ?? ""}`} width={width} height={height} style={{ width: width * scale, height: height * scale, ...style }} aria-hidden />;
}

/** The drawing doing one of the things it does in the game. */
export function Playing({ drawing, move, look, scale, still }: { drawing: Drawing; move: Move; look?: number; scale: number; still?: boolean }) {
  const [step, setStep] = useState(0);
  const now = move.steps[step % move.steps.length];
  useEffect(() => setStep(0), [move]);
  useEffect(() => {
    if (still || move.steps.length < 2) return;
    const wait = window.setTimeout(() => setStep((n) => (n + 1) % move.steps.length), now.ms);
    return () => window.clearTimeout(wait);
  }, [move, now, step, still]);
  const pose = drawing.poses[now.pose] ?? drawing.poses[0];
  return <PosePicture drawing={drawing} pose={pose} look={look} scale={scale} style={now.flip ? { transform: "scaleX(-1)" } : undefined} />;
}

/** A sheet of squared paper: the tools, the colours, every pose and how it all looks in the game. */
export default function PixelEditor({ drawing, onChange, poses, moves = [], fixed, most, looks = [], set = [], after = [], twins, groups = [], strip, grow, onTimes, marks = [], back, bring = [], children }: Props) {
  const [past, setPast] = useState(() => Past.of(drawing));
  const now = past.now;
  const [tool, setTool] = useState<Tool>("pencil");
  const [size, setSize] = useState(1);
  const [colour, setColour] = useState(1);
  /** Which of the times it is seen its colours are shown as. */
  const [look, setLook] = useState(0);
  const [filled, setFilled] = useState(false);
  const [everywhere, setEverywhere] = useState(false);
  const [mirror, setMirror] = useState(false);
  const [under, setUnder] = useState(false);
  const [chosen, setAt] = useState(0);
  // Going back can leave fewer poses than there were.
  const at = Math.min(chosen, now.poses.length - 1);
  const [move, setMove] = useState(0);
  const [still, setStill] = useState(false);
  const [behind, setBehind] = useState(() => back ?? BEHIND[pale(drawing, drawing.poses[0]) ? BEHIND.length - 1 : 0]);
  /** `null`: as big as it fits. */
  const [zoom, setZoom] = useState<number | null>(null);
  const [room, setRoom] = useState({ w: 480, h: 480 });
  const [hover, setHover] = useState<Point | null>(null);
  /** The pose while something is being drawn on it: not a step yet. */
  const [live, setLive] = useState<Pose | null>(null);
  const [picked, setPicked] = useState<Rect | null>(null);
  /** What is being moved, over what there was under it: it can go on moving without taking that along. */
  const lifted = useRef<(Held & { made: Pose }) | null>(null);
  /** What the pointer is doing. `live` and `rect` are the pose and the place of what is moved by now: the hand goes faster than the screen, so what counts is this and not what was last shown. */
  const drag = useRef<{ from: Point; last: Point; base: Pose; colour: number; moving: Rect | null; live: Pose | null; rect: Rect | null } | null>(null);
  const board = useRef<HTMLDivElement>(null);
  const around = useRef<HTMLDivElement>(null);
  const [hex, setHex] = useState<string | null>(null);

  const saved = now.poses[at] ?? now.poses[0];
  const pose = live ?? saved;
  const colours = seenAs(now, look);
  const usedTimes = useMemo(() => counts(now), [now]);
  const grouped = groups.join();
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const these = useMemo(() => together(groups, at), [grouped, at]);

  const tell = useRef(onChange);
  tell.current = onChange;
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else tell.current(now);
  }, [now]);

  // As big as it fits, in whole points.
  useLayoutEffect(() => {
    const el = around.current;
    if (!el) return;
    const measure = () => setRoom({ w: el.clientWidth - 24, h: el.clientHeight - 24 });
    measure();
    const look = new ResizeObserver(measure);
    look.observe(el);
    return () => look.disconnect();
  }, []);
  const fits = Math.max(ZOOMS[0], ...ZOOMS.filter((z) => z * now.width <= room.w && z * now.height <= room.h));
  const scale = zoom ?? fits;
  const closer = (by: number) => {
    const next = ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.indexOf(scale) + by))];
    setZoom(next === fits ? null : next);
  };

  /** One more step, with the squares that go together. */
  const to = (d: Drawing) => {
    lifted.current = null;
    setPast((p) => p.to(twins ? twinned(now, d, twins) : d));
  };
  /** The pose as the console can show it. `lead`: the colour it was painted with. */
  const fit = (next: Pose, lead = 0) => oneList(now, saved, next, lead);
  const draw = (next: Pose, lead = 0) => to(withPose(now, at, fit(next, lead)));
  const go = (n: number) => {
    lifted.current = null;
    setLive(null);
    // The other one has nothing out of the sheet.
    setPicked((r) => r && clip(now, r));
    setAt(n);
  };
  /** What was chosen is no longer where it was. */
  const letGo = () => {
    lifted.current = null;
    setLive(null);
    setPicked(null);
  };
  const undo = () => {
    letGo();
    setPast((p) => p.undo());
  };
  const redo = () => {
    letGo();
    setPast((p) => p.redo());
  };

  /** Takes what is chosen off the sheet, or goes on holding it if it was already. */
  const lift = (r: Rect) => {
    const held = lifted.current;
    if (held && held.made === saved) return held;
    return { from: now, base: clear(now, saved, r), patch: copy(now, saved, r), made: saved };
  };
  const drop = (held: Held, r: Rect) => {
    const next = putDown(held, at, r, twins);
    setPast((p) => p.to(next));
    lifted.current = { ...held, made: next.poses[at] };
    setPicked(r);
  };
  const nudge = (dx: number, dy: number) => {
    if (picked) drop(lift(picked), { ...picked, x: picked.x + dx, y: picked.y + dy });
    else draw(push(now, saved, dx, dy));
  };

  const whole = { x: 0, y: 0, w: now.width, h: now.height };
  const take = () => {
    // What is held is copied whole, also the part that is out of the sheet.
    const held = picked ? lift(picked).patch : copy(now, saved, whole);
    copied = { patch: held, colours: now.colours };
    setCanPaste(true);
  };
  const [canPaste, setCanPaste] = useState(copied !== null);
  const paste = () => {
    if (!copied) return;
    // Its colours are looked for among those of this drawing.
    const turn = copied.colours.map((c, i) => (i === 0 ? 0 : now.colours[i] && sameColour(now.colours[i], c) ? i : nearest(now.colours, c)));
    const patch = { ...copied.patch, px: copied.patch.px.map((c) => turn[c] ?? c) };
    const r = { x: picked?.x ?? 0, y: picked?.y ?? 0, w: patch.w, h: patch.h };
    setTool("select");
    drop({ from: now, base: saved, patch }, r);
  };
  /** What is held goes away and leaves what there was under it. */
  const wipe = () => {
    if (!picked) return draw(clear(now, saved, whole));
    const next = putDown(lift(picked), at, null, twins);
    lifted.current = null;
    setPast((p) => p.to(next));
    if (!clip(now, picked)) setPicked(null);
  };
  const empty = (p: Pose) => !p.some((c) => c !== 0);
  const bare = now.poses.filter(empty).length;
  const fillBare = () => to({ ...now, poses: now.poses.map((p) => (empty(p) ? saved : p)) });
  const turnIt = (how: (p: Patch) => Patch) => {
    if (picked) {
      const held = lift(picked);
      const patch = how(held.patch);
      // It turns around its centre, and four times leave it where it was.
      const [x, y] = [picked.x + Math.trunc((picked.w - patch.w) / 2), picked.y + Math.trunc((picked.h - patch.h) / 2)];
      return drop({ ...held, patch }, { x, y, w: patch.w, h: patch.h });
    }
    draw(change(now, saved, how));
  };

  const use = (next: Tool) => {
    setTool(next);
    setLive(null);
    drag.current = null;
    if (next !== "select") {
      setPicked(null);
      lifted.current = null;
    }
  };

  const pointAt = (e: PointerEvent<HTMLDivElement>): Point => {
    const r = e.currentTarget.getBoundingClientRect();
    return [Math.floor((e.clientX - r.left) / scale), Math.floor((e.clientY - r.top) / scale)];
  };
  const inSheet = ([x, y]: Point) => x >= 0 && y >= 0 && x < now.width && y < now.height;
  const pickAt = (p: Point) => {
    if (!inSheet(p)) return;
    const c = pose[p[1] * now.width + p[0]];
    setColour(c);
    if (tool === "pick" || tool === "eraser") use(c === 0 ? "eraser" : "pencil");
  };
  const pour = (p: Point) => {
    const points = everywhere ? alikeAt(now, saved, p) : patchAt(now, saved, p);
    draw(dot(now, saved, points, colour), colour);
  };
  const both = (points: Point[]) => mirrored(points, now.width, mirror);
  const shape = (a: Point, b: Point): Point[] => (tool === "line" ? stroke(a, b, size) : tool === "box" ? box(a, b, filled, size) : oval(a, b, filled, size));

  const down = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.button !== 2) return;
    const p = pointAt(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.focus({ preventScroll: true });
    if (e.button === 2 || tool === "pick") return pickAt(p);
    if (tool === "fill") return pour(p);
    if (tool === "select") {
      const moving = picked && inside(picked, p) ? picked : null;
      drag.current = { from: p, last: p, base: saved, colour, moving, live: null, rect: null };
      if (moving) lifted.current = lift(moving);
      else {
        lifted.current = null;
        setPicked(null);
      }
      return;
    }
    const c = tool === "eraser" ? 0 : colour;
    const points = tool === "pencil" || tool === "eraser" ? brush(p[0], p[1], size) : shape(p, p);
    const made = fit(dot(now, saved, both(points), c), c);
    drag.current = { from: p, last: p, base: saved, colour: c, moving: null, live: made, rect: null };
    setLive(made);
  };
  /** The pointer has got here, with the button held. */
  const follow = (p: Point) => {
    const d = drag.current;
    if (!d || (d.last[0] === p[0] && d.last[1] === p[1])) return;
    if (tool === "select") {
      if (d.moving) {
        const held = lifted.current!;
        d.rect = { ...d.moving, x: d.moving.x + p[0] - d.from[0], y: d.moving.y + p[1] - d.from[1] };
        d.live = putDown(held, at, d.rect, twins).poses[at];
        setPicked(d.rect);
      } else setPicked(clip(now, between(d.from, p)));
    } else if (tool === "pencil" || tool === "eraser") d.live = fit(dot(now, d.live ?? d.base, both(stroke(d.last, p, size)), d.colour), d.colour);
    else d.live = fit(dot(now, d.base, both(shape(d.from, p)), d.colour), d.colour);
    if (d.live) setLive(d.live);
    d.last = p;
  };
  const track = (e: PointerEvent<HTMLDivElement>) => {
    const p = pointAt(e);
    if (!hover || hover[0] !== p[0] || hover[1] !== p[1]) setHover(p);
    follow(p);
  };
  const up = (e: PointerEvent<HTMLDivElement>) => {
    // One that is taken away by the system says nothing of where it was.
    if (e.type === "pointerup") follow(pointAt(e));
    const d = drag.current;
    drag.current = null;
    setLive(null);
    if (!d?.live) return;
    if (d.rect) drop(lifted.current!, d.rect);
    else draw(d.live, d.colour);
  };

  /** What the keyboard does on the sheet, for who draws without a mouse. */
  const press = (p: Point) => {
    if (tool === "pick") pickAt(p);
    else if (tool === "fill") pour(p);
    else if (tool === "pencil" || tool === "eraser") {
      const c = tool === "eraser" ? 0 : colour;
      draw(dot(now, saved, both(brush(p[0], p[1], size)), c), c);
    }
  };

  const onKey = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    // Another window is over this one: the keys are for it.
    if (board.current?.closest<HTMLElement>(".modal-back")?.inert) return;
    if (el instanceof HTMLInputElement && el.type !== "checkbox") return;
    if (el instanceof HTMLSelectElement || el instanceof HTMLTextAreaElement) return;
    const took = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    const key = e.key.toLowerCase();
    if (e.ctrlKey || e.metaKey) {
      // In the middle of a stroke there is nothing whole to take back yet.
      if (drag.current) return;
      if (key === "z" && !e.shiftKey) undo();
      else if (key === "y" || key === "z") redo();
      else if (key === "c") take();
      else if (key === "x") {
        take();
        wipe();
      } else if (key === "v") paste();
      else if (key === "a") {
        use("select");
        setPicked({ x: 0, y: 0, w: now.width, h: now.height });
      } else return;
      return took();
    }
    if (e.altKey) return;
    if (key === "escape" && picked) {
      lifted.current = null;
      setPicked(null);
      return took();
    }
    if ((key === "delete" || key === "backspace") && picked) {
      wipe();
      return took();
    }
    const way = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] }[key];
    const onSheet = document.activeElement === board.current;
    if (way && (picked || onSheet)) {
      if (picked) nudge(way[0], way[1]);
      else {
        const [x, y] = hover ?? [Math.floor(now.width / 2), Math.floor(now.height / 2)];
        setHover([Math.min(now.width - 1, Math.max(0, x + way[0])), Math.min(now.height - 1, Math.max(0, y + way[1]))]);
      }
      return took();
    }
    if (onSheet && (key === " " || key === "enter") && hover) {
      press(hover);
      return took();
    }
    const other = TOOLS.find((x) => x.key === key);
    if (other) {
      use(other.tool);
      return took();
    }
    if (key === "+" || key === "-") {
      closer(key === "+" ? 1 : -1);
      return took();
    }
  };
  const keys = useRef(onKey);
  keys.current = onKey;
  useEffect(() => {
    // Before anybody else: with something chosen, Escape lets go of it and does not close the window.
    const heard = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener("keydown", heard, true);
    return () => window.removeEventListener("keydown", heard, true);
  }, []);

  const place = (r: Rect): CSSProperties => ({ left: r.x * scale, top: r.y * scale, width: r.w * scale, height: r.h * scale });
  const drawsPoints = tool !== "select" && tool !== "pick" && tool !== "fill";
  const pen = hover && !drag.current?.moving && { x: hover[0] - (drawsPoints ? Math.floor((size - 1) / 2) : 0), y: hover[1] - (drawsPoints ? Math.floor((size - 1) / 2) : 0), w: drawsPoints ? size : 1, h: drawsPoints ? size : 1 };
  const lines = [8, 1].filter((n) => n * scale >= (n === 1 ? LINES_FROM : SQUARES_FROM));
  const grid: CSSProperties = {
    backgroundImage: lines
      .flatMap((n) => ["to right", "to bottom"].map((way) => `linear-gradient(${way}, rgba(90, 100, 130, ${n === 8 ? 0.55 : 0.18}) 1px, transparent 1px)`))
      .join(", "),
    backgroundSize: lines
      .flatMap((n) => [`${n * scale}px ${n * scale}px`, `${n * scale}px ${n * scale}px`])
      .join(", "),
  };
  const dye = (c: Colour, typed: string | null = null) => {
    setHex(typed);
    lifted.current = null;
    setPast((p) => p.to(withColours(now, look, colour, c, after), `${look} ${colour}`));
  };
  const going = after.find((a) => a.at === colour);
  const lighter = (by: number) => dye(colours[colour].map((v) => v + by) as Colour);
  const doing = moves[move] ?? moves[0];
  const shown = live ? withPose(now, at, live) : now;
  const thumb = scaleFor(now, [Math.max(48, Math.min(now.width, 80)), 48]);
  const sight = scaleFor(now, SEEN);
  /** The colours by the list they are of, without the see-through one of all but the first. */
  const palette = Array.from({ length: Math.ceil(colours.length / ROW) }, (_, list) => colours.slice(0, most ?? colours.length).flatMap((c, n) => (Math.floor(n / ROW) === list && (n === 0 || n % ROW !== 0) ? [{ c, n }] : [])));

  return (
    <div className="pixels" data-browse>
      <div className="pixels-tools">
        <div className="pixels-kit" role="toolbar" aria-label={t("draw.tools")}>
          {TOOLS.map((x) => (
            <button key={x.tool} className={tool === x.tool ? "active" : ""} aria-pressed={tool === x.tool} title={`${t(`draw.toolHelp.${x.tool}`)} (${x.key.toUpperCase()})`} onClick={() => use(x.tool)}>
              <i aria-hidden>{x.sign}</i> {t(`draw.tool.${x.tool}`)}
            </button>
          ))}
        </div>
        {drawsPoints && (
          <div className="pixels-sizes" role="group" aria-label={t("draw.size")}>
            <span className="small">{t("draw.size")}</span>
            {SIZES.map((n) => (
              <button key={n} className={size === n ? "active" : ""} aria-pressed={size === n} aria-label={t("draw.sizeOf", { n })} title={t("draw.sizeOf", { n })} onClick={() => setSize(n)}>
                <i style={{ width: n * 4, height: n * 4 }} aria-hidden />
              </button>
            ))}
          </div>
        )}
        {(tool === "box" || tool === "oval") && (
          <label className="radio">
            <input type="checkbox" checked={filled} onChange={(e) => setFilled(e.target.checked)} /> {t("draw.filled")}
          </label>
        )}
        {tool === "fill" && (
          <label className="radio">
            <input type="checkbox" checked={everywhere} onChange={(e) => setEverywhere(e.target.checked)} /> {t("draw.everywhere")}
          </label>
        )}
        {drawsPoints && (
          <label className="radio" title={t("draw.mirrorHelp")}>
            <input type="checkbox" checked={mirror} onChange={(e) => setMirror(e.target.checked)} /> {t("draw.mirror")}
          </label>
        )}
        {now.poses.length > 1 && (
          <label className="radio" title={t("draw.underHelp")}>
            <input type="checkbox" checked={under} onChange={(e) => setUnder(e.target.checked)} /> {t("draw.under")}
          </label>
        )}
        <div className="pixels-acts">
          <button className="small" onClick={() => turnIt(flip)}>⇋ {t("draw.flip")}</button>
          <button className="small" onClick={() => turnIt(topple)}>⇵ {t("draw.topple")}</button>
          {(picked || now.width === now.height) && <button className="small" onClick={() => turnIt(quarter)}>↻ {t("draw.quarter")}</button>}
          <button className="small" onClick={take} title="Ctrl+C">{t("draw.copy")}</button>
          <button className="small" onClick={paste} disabled={!canPaste} title="Ctrl+V">{t("draw.paste")}</button>
          <button className="small" onClick={wipe}>{t(picked ? "draw.wipePart" : "draw.wipe")}</button>
          <div className="pixels-push" role="group" aria-label={t(picked ? "draw.pushPart" : "draw.push")}>
            <span className="small">{t(picked ? "draw.pushPart" : "draw.push")}</span>
            {([["◀", -1, 0, "left"], ["▲", 0, -1, "up"], ["▼", 0, 1, "down"], ["▶", 1, 0, "right"]] as const).map(([sign, dx, dy, way]) => (
              <button key={way} className="small" aria-label={t(`draw.way.${way}`)} title={t(`draw.way.${way}`)} onClick={() => nudge(dx, dy)}>
                {sign}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="pixels-middle">
        <div className="pixels-bar">
          <div className="zoom tight">
            <button onClick={undo} disabled={!past.canUndo} title="Ctrl+Z">↶ {t("paint.undo")}</button>
            <button onClick={redo} disabled={!past.canRedo} title="Ctrl+Y">↷ {t("paint.redo")}</button>
          </div>
          {bring.map((b) => (
            <button
              key={b.label}
              className="small"
              title={b.help}
              onClick={async () => {
                const next = await b.get(now, at);
                if (next) to(next);
              }}
            >
              {b.label}
            </button>
          ))}
          <div className="zoom" role="group" aria-label={t("draw.zoom")}>
            <button onClick={() => closer(-1)} aria-label={t("draw.zoomOut")} title={t("draw.zoomOut")}>−</button>
            <button onClick={() => setZoom(null)} className={zoom === null ? "active" : ""}>{t("draw.zoomFit")}</button>
            <button onClick={() => closer(1)} aria-label={t("draw.zoomIn")} title={t("draw.zoomIn")}>＋</button>
          </div>
        </div>
        <div className="pixels-around" ref={around}>
          <div
            ref={board}
            className={`pixels-sheet ${tool}`}
            role="application"
            aria-label={t("draw.sheet", { pose: poses[at] ?? "", x: hover ? hover[0] + 1 : "–", y: hover ? hover[1] + 1 : "–" })}
            tabIndex={0}
            style={{ width: now.width * scale, height: now.height * scale }}
            onPointerDown={down}
            onPointerMove={track}
            onPointerUp={up}
            onPointerCancel={up}
            onPointerLeave={() => !drag.current && setHover(null)}
            onContextMenu={(e) => e.preventDefault()}
          >
            {under && now.poses.length > 1 && <PosePicture drawing={now} pose={now.poses[at === 0 ? now.poses.length - 1 : at - 1]} look={look} scale={scale} className="under" />}
            <PosePicture drawing={now} pose={pose} look={look} scale={scale} className="top" />
            <span className="lines" style={grid} />
            {marks.map((m) => (
              <span key={`${m.x},${m.y}`} className="mark" style={{ ...place(m), fontSize: Math.min(m.w, m.h) * scale * 0.4 }}>
                {m.sign}
              </span>
            ))}
            {mirror && drawsPoints && <span className="middle" style={{ left: (now.width * scale) / 2 }} />}
            {pen && inSheet(hover!) && <span className="pen" style={place(pen)} />}
            {picked && <span className="chosen" style={place(picked)} />}
          </div>
        </div>
        {bare > 0 && now.poses.length > 1 && (
          <p className="pixels-bare small">
            {t(bare === 1 ? "draw.bareOne" : "draw.bare", { n: bare })}{" "}
            {!empty(saved) && (
              <button className="small" id="fill-bare" onClick={fillBare}>
                {t("draw.fillBare")}
              </button>
            )}
          </p>
        )}
        {(now.poses.length > 1 || (grow && strip)) && (
          <div className="pixels-row">
            <div className="pixels-poses" role="tablist" aria-label={t("draw.poses")}>
              {now.poses.map((p, n) => (
                <button key={n} role="tab" aria-selected={n === at} className={n === at ? "active" : ""} onClick={() => go(n)}>
                  <PosePicture drawing={now} pose={n === at ? pose : p} look={look} scale={thumb} />
                  <small>{poses[n]}</small>
                </button>
              ))}
            </div>
            {(these.length > 1 || grow) && <MoveTools now={now} these={these} names={poses} moves={moves} look={look} behind={behind} strip={strip} grow={grow} onTimes={onTimes} onUse={to} />}
          </div>
        )}
      </div>

      <div className="pixels-side">
        <section>
          <h4>{t("draw.seen")}</h4>
          <div className="pixels-seen" style={{ background: behind }}>
            {doing ? <Playing drawing={shown} move={doing} look={look} scale={sight} still={still} /> : <PosePicture drawing={shown} pose={pose} look={look} scale={sight} />}
          </div>
          <div className="pixels-behind" role="group" aria-label={t("draw.behind")}>
            {(back ? [] : BEHIND).map((c, n) => (
              <button key={c} className={behind === c ? "active" : ""} style={{ background: c }} aria-pressed={behind === c} aria-label={t("draw.behindOf", { n: n + 1 })} title={t("draw.behind")} onClick={() => setBehind(c)} />
            ))}
            {doing && doing.steps.length > 1 && (
              <button className="small" onClick={() => setStill(!still)}>
                {still ? "▶" : "❚❚"} {t(still ? "draw.play" : "draw.stop")}
              </button>
            )}
          </div>
          {moves.length > 1 && (
            <select value={move} onChange={(e) => setMove(Number(e.target.value))} aria-label={t("draw.moves")} data-browse>
              {moves.map((m, n) => (
                <option key={m.name} value={n}>
                  {m.name}
                </option>
              ))}
            </select>
          )}
        </section>
        <section>
          <h4>{t("draw.colours")}</h4>
          {looks.length > 1 && (
            <div className="zoom tight times" role="group" aria-label={t("draw.looks")}>
              {looks.map((name, n) => (
                <button key={name} className={look === n ? "active" : ""} aria-pressed={look === n} data-look={n} onClick={() => setLook(n)}>
                  {name}
                </button>
              ))}
            </div>
          )}
          {palette.map((list, k) => (
            <div key={k} className={`pixels-colours ${k > 0 ? "more" : ""}`} role="group" aria-label={palette.length > 1 ? t("draw.list", { n: k + 1 }) : t("draw.colours")}>
              {list.map(({ c, n }) => (
                <button
                  key={n}
                  className={`${n === 0 ? "none" : ""} ${colour === n ? "active" : ""}`}
                  style={n === 0 ? undefined : { background: toHex(c) }}
                  aria-pressed={colour === n}
                  aria-label={n === 0 ? t("draw.none") : t("draw.colourOf", { n, hex: toHex(c) })}
                  title={n === 0 ? t("draw.none") : usedTimes[n] ? toHex(c) : t("draw.unused", { hex: toHex(c) })}
                  onClick={() => {
                    setColour(n);
                    setHex(null);
                    if (tool === "eraser" || tool === "pick" || tool === "select") use("pencil");
                  }}
                >
                  {n > 0 && !usedTimes[n] && <i aria-hidden />}
                </button>
              ))}
            </div>
          ))}
          {palette.length > 1 && <p className="muted small">{t("draw.listsHelp")}</p>}
          {fixed ? (
            <p className="muted small">{fixed}</p>
          ) : colour === 0 ? (
            <p className="muted small">{t("draw.noneHelp")}</p>
          ) : set.includes(colour) ? (
            <p className="muted small">{going ? t("draw.afterHelp", { n: going.of }) : t("draw.setHelp")}</p>
          ) : (
            <>
              <div className="pixels-look">
                <input type="color" value={toHex(colours[colour])} aria-label={t("draw.change")} onChange={(e) => dye(fromHex(e.target.value)!)} />
                <input
                  className="hex"
                  value={hex ?? toHex(colours[colour])}
                  aria-label={t("draw.hex")}
                  maxLength={7}
                  onChange={(e) => {
                    setHex(e.target.value);
                    const c = fromHex(e.target.value);
                    // Three letters are also the beginning of six.
                    if (c && e.target.value.replace("#", "").length === 6) dye(c, e.target.value);
                  }}
                  onBlur={() => setHex(null)}
                  // It is for this box: the window would take it for «go on».
                  onKeyDown={(e) => {
                    if (e.key !== "Enter") return;
                    e.preventDefault();
                    e.currentTarget.blur();
                  }}
                />
                <button className="small" onClick={() => lighter(16)} title={t("draw.lighter")} aria-label={t("draw.lighter")}>＋</button>
                <button className="small" onClick={() => lighter(-16)} title={t("draw.darker")} aria-label={t("draw.darker")}>−</button>
              </div>
              <p className="muted small">{t(palette.length > 1 ? "draw.changeHelpLists" : "draw.changeHelp")}</p>
            </>
          )}
          {children?.(now, to)}
        </section>
      </div>
    </div>
  );
}
