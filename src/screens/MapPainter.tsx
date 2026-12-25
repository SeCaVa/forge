import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type MutableRefObject } from "react";
import { drawCell, drawEntry, LOOK, poseAt, readTiles, StampPicture, type Tiles } from "../components/Stamp";
import { api, LOOK_AGAIN, type MapEntry, type MapView, type Piece } from "../lib/api";
import { lay, layers, mend, pendingOwn, read, spread, type Edged } from "../lib/ownPaint";
import {
  History,
  TILE,
  blocksWay,
  fill,
  line,
  merge,
  patch,
  pending,
  place,
  shown,
  snap,
  stampFromMap,
  stampFromPalette,
  stampFromPiece,
  type Board,
  type Change,
  type Filter,
  type Stamp,
} from "../lib/paint";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import BorderWizard from "./BorderWizard";

type Tool = "brush" | "fill" | "pick";
type Saving = "saved" | "waiting" | "saving" | "failed";

/** Something that stands on the map (a person, a door, a sign), shown so it is not painted over by mistake. */
export interface Mark {
  x: number;
  y: number;
  colour: string;
  title: string;
}

interface Props {
  root: string;
  view: MapView;
  maps: MapEntry[];
  zoom: number;
  marks: Mark[];
  /**
   * While painting, holds the function that saves the strokes not written
   * yet. It fails with the reason if they could not be saved.
   */
  flushRef: MutableRefObject<(() => Promise<void>) | null>;
  onError: (e: unknown) => void;
  /** Leaves the brush and opens «Unir puertas». */
  onLinkDoors: () => void;
  /** Leaves the brush. */
  onDone: () => void;
  /** The map got a drawing of its own: the list of maps must be read again. */
  onLayoutChanged: () => Promise<void>;
  /** Opens «Subir o dibujar una imagen mía», or the same questions for one of their pieces, to change it. */
  onOwnTiles: (piece?: Piece) => void;
}

/**
 * What was last chosen to paint with. It outlives the screen so that a house
 * copied in one map can be painted in another drawn with the same tiles.
 */
let carried: { tiles: string; stamp: Stamp } | null = null;
/** A piece to have in hand the next time the brush opens on this map: the one just made from the person's image. */
let wanted: { root: string; map: string; piece: Piece } | null = null;

export function paintNext(root: string, map: string, piece: Piece) {
  wanted = { root, map, piece };
}

/** What was in hand is painted with squares that may be of something else now: one of the person's pieces has changed or gone. */
export function dropCarried() {
  carried = null;
}

const sameBlocks = (a: number[], b: number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

const FILTERS: Filter[] = ["pieces", "all", "common", "map", "doors"];
/** Pieces up to this many tiles per side are shown at twice their size, so a sign or a bush can be seen and pressed. */
const SMALL = 3;
/** Screen pixels per tile in the list of tiles. */
const SWATCH = 32;

/** «Pintar»: asks first if the drawing is shared, then loads the game's tiles. */
export default function MapPainter(props: Props) {
  const { root, view, maps, onError, onLayoutChanged } = props;
  const me = maps.find((m) => m.name === view.name);
  const others = me ? maps.filter((m) => m.layout === me.layout && m.name !== me.name) : [];
  const [together, setTogether] = useState(false);
  const [busy, setBusy] = useState(false);
  const [tiles, setTiles] = useState<Tiles | null>(null);
  const ask = others.length > 0 && !together;
  const fail = useRef(onError);
  fail.current = onError;

  useEffect(() => {
    if (ask) return;
    let alive = true;
    api
      .palette(root, view.name)
      .then(readTiles)
      .then((read) => alive && setTiles(read))
      .catch((e) => alive && fail.current(e));
    return () => {
      alive = false;
    };
  }, [root, view.name, ask]);

  const separate = async () => {
    setBusy(true);
    try {
      await api.ownLayout(root, view.name);
      await onLayoutChanged();
    } catch (e) {
      onError(e);
    } finally {
      setBusy(false);
    }
  };

  if (ask) {
    const names = others.slice(0, 6).map((m) => placeName(m.name));
    return (
      <div className="paint-ask">
        <h3>{t("paint.sharedTitle")}</h3>
        <p>{t(others.length === 1 ? "paint.sharedOne" : "paint.sharedMany", { map: placeName(view.name), n: others.length })}</p>
        <p className="muted small">
          {names.join(", ")}
          {others.length > names.length ? "…" : ""}
        </p>
        <div className="choices">
          <button className="choice" onClick={separate} disabled={busy}>
            <strong>{t("paint.onlyThis")}</strong>
            <small className="muted">{t("paint.onlyThisHelp")}</small>
          </button>
          <button className="choice" onClick={() => setTogether(true)} disabled={busy}>
            <strong>{t("paint.allOfThem")}</strong>
            <small className="muted">{t("paint.allOfThemHelp")}</small>
          </button>
        </div>
      </div>
    );
  }
  if (!tiles) return <p className="empty muted">{t("paint.loading")}</p>;
  return <Painter {...props} tiles={tiles} />;
}

/** A piece as it is painted: one that is a ground with edges, square by square with the edge that goes in each. */
function stampOf(piece: Piece, tiles: Tiles): Stamp {
  const edged = tiles.own?.edged.find((e) => e.id === piece.id);
  return edged ? { width: 1, height: 1, blocks: [edged.parts.c], piece: true, mine: true, edged: edged.id } : stampFromPiece(piece);
}

function Painter({ root, view, zoom, marks, tiles, flushRef, onError, onLinkDoors, onDone, onOwnTiles }: Props & { tiles: Tiles }) {
  const { palette, entryOf, own } = tiles;
  // Two projects call their sets of the person's graphics the same, and each has its own images in them.
  const tilesKey = [root, ...palette.tilesets].join("|");
  const [board] = useState<Board>(() => ({ width: view.width, height: view.height, blocks: Uint32Array.from(view.blocks, (b) => (own ? read(own, b) : b)) }));
  /** The blocks as they are in the project's files. */
  const [saved] = useState(() => Uint32Array.from(board.blocks));
  const [history] = useState(() => new History());
  const [tool, setTool] = useState<Tool>("brush");
  const [stamp, setStamp] = useState<Stamp | null>(() => {
    if (wanted?.root === root && wanted.map === view.name) carried = { tiles: tilesKey, stamp: stampOf(wanted.piece, tiles) };
    wanted = null;
    return carried?.tiles === tilesKey ? carried.stamp : null;
  });
  const [filter, setFilter] = useState<Filter>(palette.pieces.length || stamp?.mine ? "pieces" : "all");
  /** Grows with every change to the board, so what depends on it is drawn again. */
  const [rev, setRev] = useState(0);
  /** `rev` when the list of tiles was last asked for: «De este mapa» is not reshuffled at every stroke. */
  const [listed, setListed] = useState(0);
  const [saving, setSaving] = useState<Saving>("saved");
  const [showWalk, setShowWalk] = useState(false);
  const [hover, setHover] = useState<{ x: number; y: number } | null>(null);
  /** Rectangle being copied from the map. */
  const [copying, setCopying] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [doorHint, setDoorHint] = useState(false);
  const [nudge, setNudge] = useState(false);
  /** Choosing what goes around the map. */
  const [border, setBorder] = useState(false);
  /** Frames of the game since the brush opened, for what moves. */
  const clock = useRef(0);
  const mapCanvas = useRef<HTMLCanvasElement>(null);
  const overCanvas = useRef<HTMLCanvasElement>(null);
  const stroke = useRef<{ startX: number; startY: number; lastX: number; lastY: number; changes: Map<number, Change> } | null>(null);
  const timer = useRef<number | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());
  /** Why the last save failed, while what it tried to save is still pending. */
  const broken = useRef<unknown>(null);
  /**
   * The project is being opened again in front of the person because Forge has written behind this screen
   * (see `LOOK_AGAIN`): what is on this board was painted on the map as it was, and none of it is written
   * any more. Not by the timer, and not when the brush goes away with the screen.
   */
  const stale = useRef(false);
  const fail = useRef(onError);
  fail.current = onError;
  const size = 16 * zoom;

  useEffect(() => {
    const leave = () => {
      stale.current = true;
    };
    window.addEventListener(LOOK_AGAIN, leave);
    return () => window.removeEventListener(LOOK_AGAIN, leave);
  }, []);

  const choose = (s: Stamp) => {
    setStamp(s);
    setNudge(false);
    carried = { tiles: tilesKey, stamp: s };
  };

  const draw = useCallback(
    (cells: Iterable<number> | null) => {
      const g = mapCanvas.current?.getContext("2d");
      if (!g) return;
      const one = (i: number) => drawCell(g, tiles, board.blocks[i], (i % board.width) * 16, Math.floor(i / board.width) * 16, clock.current);
      if (cells) for (const i of cells) one(i);
      else for (let i = 0; i < board.blocks.length; i++) one(i);
    },
    [board, tiles],
  );

  useEffect(() => draw(null), [draw]);

  // What moves, as in the game: only the cells whose pose has changed are drawn again.
  useEffect(() => {
    if (!tiles.moving.size || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const began = performance.now() - (clock.current * 1000) / 60;
    const timer = window.setInterval(() => {
      const [was, now] = [clock.current, Math.floor(((performance.now() - began) * 60) / 1000)];
      clock.current = now;
      const moved = new Set<number>();
      for (const [id, m] of tiles.moving) if (poseAt(m, was) !== poseAt(m, now)) moved.add(id);
      if (!moved.size) return;
      draw([...board.blocks.keys()].filter((i) => layers(tiles.own, board.blocks[i]).some((id) => moved.has(id))));
    }, (LOOK * 1000) / 60);
    return () => window.clearInterval(timer);
  }, [tiles, board, draw]);

  // Over the map: where the way is blocked (if asked) and which tiles are doors.
  useEffect(() => {
    const g = overCanvas.current?.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, board.width * 16, board.height * 16);
    for (let i = 0; i < board.blocks.length; i++) {
      const [x, y] = [(i % board.width) * 16, Math.floor(i / board.width) * 16];
      if (showWalk && blocksWay(board.blocks[i])) {
        g.fillStyle = "rgba(220, 38, 38, 0.45)";
        g.fillRect(x, y, 16, 16);
      }
      const e = entryOf.get(board.blocks[i] & TILE);
      if (e !== undefined && palette.door[e] === 1) {
        g.strokeStyle = "#22c55e";
        g.lineWidth = 1;
        g.strokeRect(x + 0.5, y + 0.5, 15, 15);
      }
    }
  }, [board, entryOf, palette, showWalk, rev]);

  /** Writes to the project what has been painted since the last time. */
  const save = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    queue.current = queue.current.then(async () => {
      if (stale.current) return;
      const now = Uint32Array.from(board.blocks);
      const cells = own ? pendingOwn(own, board, saved) : pending(board, saved);
      broken.current = null;
      if (!cells.length) return setSaving("saved");
      setSaving("saving");
      try {
        if (own) await api.paintOwn(root, view.name, cells);
        else await api.paint(root, view.name, cells);
        saved.set(now);
        setSaving(pending(board, saved).length ? "waiting" : "saved");
      } catch (e) {
        broken.current = e;
        setSaving("failed");
        fail.current(e);
      }
    });
    return queue.current;
  }, [board, saved, own, root, view.name]);

  useEffect(() => {
    // For whoever needs the files up to date (compiling, leaving the brush):
    // it must not go on as if the strokes were saved when they are not.
    flushRef.current = async () => {
      await save();
      if (broken.current !== null) throw broken.current;
    };
    return () => {
      flushRef.current = null;
      void save();
    };
  }, [flushRef, save]);

  /** After the board changed: draw it and save it in a moment. */
  const changed = (changes: Change[] | number[]) => {
    const cells = changes.map((c) => (typeof c === "number" ? c : c.i));
    if (!cells.length) return;
    draw(cells);
    setRev((n) => n + 1);
    setSaving("waiting");
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(save, 600);
    const isDoor = (block: number) => palette.door[entryOf.get(block & TILE) ?? -1] === 1;
    if (changes.some((c) => typeof c !== "number" && isDoor(c.after) && !isDoor(c.before))) setDoorHint(true);
  };

  const undo = () => changed(history.undo(board));
  const redo = () => changed(history.redo(board));
  const sheet = useRef<HTMLDivElement>(null);
  const keys = useRef({ undo, redo });
  keys.current = { undo, redo };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      const k = e.key.toLowerCase();
      if (k !== "z" && k !== "y") return;
      // Another screen is over the project, and nobody would see what is undone.
      if (sheet.current?.closest("[hidden]")) return;
      e.preventDefault();
      // In the middle of a stroke there is nothing whole to take back yet.
      if (stroke.current) return;
      if (k === "y" || e.shiftKey) keys.current.redo();
      else keys.current.undo();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const cellAt = (e: React.PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const clamp = (v: number, max: number) => Math.min(max, Math.max(0, Math.floor(v / size)));
    return { x: clamp(e.clientX - r.left, board.width - 1), y: clamp(e.clientY - r.top, board.height - 1) };
  };

  // The person's pieces go on the ground there is; what was copied from the map, exactly as it was.
  const over = own && stamp?.mine ? (block: number, now: number) => lay(own, block, now) : undefined;
  const edged: Edged | undefined = own?.edged.find((e) => e.id === stamp?.edged);
  /** The grounds with edges that what was painted has cut. */
  const mended = (changes: Change[]) => (own?.edged.length && !stamp?.edged ? mend(own, board, changes.map((c) => c.i)) : []);

  /** One more step of a brush stroke: paints from where the pointer was to where it is. */
  const brushTo = (x: number, y: number) => {
    const s = stroke.current;
    if (!s || !stamp) return;
    const cells: number[] = [];
    const way = line(s.lastX, s.lastY, x, y);
    const strokes =
      own && edged
        ? [spread(own, board, edged, way.map(([lx, ly]) => ly * board.width + lx))]
        : way.map(([lx, ly]) => place(board, stamp, ...snap(stamp, s.startX, s.startY, lx, ly), over));
    for (const changes of [...strokes, mended(strokes.flat())]) {
      merge(s.changes, changes);
      for (const c of changes) cells.push(c.i);
    }
    [s.lastX, s.lastY] = [x, y];
    if (cells.length) {
      draw(cells);
      setRev((n) => n + 1);
    }
  };

  const down = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.button !== 2) return;
    const c = cellAt(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    if (e.button === 2 || tool === "pick") return setCopying({ x0: c.x, y0: c.y, x1: c.x, y1: c.y });
    if (!stamp) return setNudge(true);
    if (tool === "fill") {
      const all = new Map<number, Change>();
      const filled = own && edged ? spread(own, board, edged, patch(board, c.x, c.y)) : fill(board, stamp, c.x, c.y, over);
      merge(all, filled);
      merge(all, mended(filled));
      const changes = [...all.values()];
      history.push(changes);
      return changed(changes);
    }
    stroke.current = { startX: c.x, startY: c.y, lastX: c.x, lastY: c.y, changes: new Map() };
    brushTo(c.x, c.y);
  };

  const move = (e: React.PointerEvent<HTMLDivElement>) => {
    const c = cellAt(e);
    if (hover?.x !== c.x || hover?.y !== c.y) setHover(c);
    if (!copying) brushTo(c.x, c.y);
    else if (copying.x1 !== c.x || copying.y1 !== c.y) setCopying({ ...copying, x1: c.x, y1: c.y });
  };

  const up = () => {
    if (copying) {
      choose(stampFromMap(board, copying.x0, copying.y0, copying.x1, copying.y1));
      setCopying(null);
      if (tool === "pick") setTool("brush");
    }
    const s = stroke.current;
    stroke.current = null;
    if (s) {
      const changes = [...s.changes.values()];
      history.push(changes);
      changed(changes);
    }
  };

  // What the pointer would paint, or the rectangle being copied.
  const box = (x: number, y: number, w: number, h: number) => ({ left: x * size, top: y * size, width: w * size, height: h * size });
  let outline: CSSProperties | null = null;
  let ghost: CSSProperties | null = null;
  if (copying) {
    outline = box(Math.min(copying.x0, copying.x1), Math.min(copying.y0, copying.y1), Math.abs(copying.x1 - copying.x0) + 1, Math.abs(copying.y1 - copying.y0) + 1);
  } else if (hover) {
    if (tool === "brush" && stamp) {
      const s = stroke.current;
      const [gx, gy] = s ? snap(stamp, s.startX, s.startY, hover.x, hover.y) : [hover.x, hover.y];
      outline = box(gx, gy, stamp.width, stamp.height);
      if (!s) ghost = { left: gx * size, top: gy * size };
    } else outline = box(hover.x, hover.y, 1, 1);
  }

  const entries = useMemo(() => shown(palette, filter, board, own?.hidden), [palette, filter, board, own, listed]);
  const single = stamp?.entries?.length === 1 ? stamp.entries[0] : null;
  const hint = !stamp && tool !== "pick" ? "hintChoose" : tool === "brush" ? "hintBrush" : tool === "fill" ? "hintFill" : "hintPick";
  // Two steps, as in the wizards: choose what to paint, then paint. Copying from the map is a way of choosing.
  const step = !stamp || tool === "pick" ? 1 : 2;

  return (
    <div className="painter" ref={sheet}>
      {border && <BorderWizard root={root} map={view.name} tiles={tiles} onClose={() => setBorder(false)} />}
      <div className="paint-bar">
        <div className="zoom tight">
          {(["brush", "fill", "pick"] as const).map((k) => (
            <button
              key={k}
              className={tool === k ? "active" : ""}
              title={t(`paint.toolHelp.${k}`)}
              onClick={() => {
                setTool(k);
                setNudge(false);
              }}
            >
              {t(`paint.tool.${k}`)}
            </button>
          ))}
        </div>
        <div className="zoom tight">
          <button onClick={undo} disabled={!history.canUndo} title="Ctrl+Z">
            ↶ {t("paint.undo")}
          </button>
          <button onClick={redo} disabled={!history.canRedo} title="Ctrl+Y">
            ↷ {t("paint.redo")}
          </button>
        </div>
        <label className="radio">
          <input type="checkbox" checked={showWalk} onChange={(e) => setShowWalk(e.target.checked)} />
          {t("paint.showWalk")}
        </label>
        <button className="small" onClick={() => void save().then(() => broken.current === null && setBorder(true))}>
          ▦ {t("ownMaps.border.open")}
        </button>
        <div className="paint-end">
          <span className={`save-state ${saving}`} role="status">
            {saving === "saved" ? "✓ " : saving === "failed" ? "! " : ""}
            {t(`paint.${saving}`)}
            {saving === "failed" && (
              <button className="small" onClick={() => void save()}>
                {t("paint.retry")}
              </button>
            )}
          </span>
          <button className="primary small" onClick={onDone}>
            {t("paint.done")}
          </button>
        </div>
      </div>
      {/* One line that changes, so the map never jumps under the pointer. */}
      {doorHint ? (
        <div className="banner ok paint-hint">
          <span>{t("paint.doorPainted")}</span>
          <button className="small" onClick={onLinkDoors}>
            ⇄ {t("doorWizard.open")}
          </button>
          <button className="small ghost" onClick={() => setDoorHint(false)}>
            {t("paint.later")}
          </button>
        </div>
      ) : (
        <div className={`banner ${nudge && !stamp ? "warn" : "info"} paint-hint`}>
          <strong>{t("paint.stepOf", { n: step, title: t(`paint.step${step}`) })}</strong>
          <span>{t(`paint.${nudge && !stamp ? "nudge" : hint}`)}</span>
        </div>
      )}
      <div className="paint-body">
        <div className="canvas">
          <div
            className={`stage painting ${tool}`}
            style={{ width: board.width * size, height: board.height * size }}
            onPointerDown={down}
            onPointerMove={move}
            onPointerUp={up}
            onPointerCancel={up}
            onPointerLeave={() => setHover(null)}
            onContextMenu={(e) => e.preventDefault()}
          >
            <canvas ref={mapCanvas} className="pixel" width={board.width * 16} height={board.height * 16} style={{ width: board.width * size, height: board.height * size }} />
            <canvas ref={overCanvas} className="pixel over" width={board.width * 16} height={board.height * 16} style={{ width: board.width * size, height: board.height * size }} />
            {marks.map((m, i) => (
              <span key={i} className="marker faint" title={m.title} style={{ ...box(m.x, m.y, 1, 1), borderColor: m.colour }} />
            ))}
            {ghost && stamp && <StampPicture stamp={stamp} tiles={tiles} scale={zoom} bare={stamp.mine} className="ghost" style={ghost} />}
            {outline && <span className={`marker ${copying ? "chosen" : "hover"}`} style={outline} />}
          </div>
        </div>
        <aside className="palette">
          <section className="picked">
            <h3>{t("paint.chosen")}</h3>
            {stamp ? (
              <div className="picked-row">
                <StampPicture stamp={stamp} tiles={tiles} scale={Math.max(1, Math.min(3, Math.floor(96 / (16 * Math.max(stamp.width, stamp.height)))))} />
                <div className="small">
                  {stamp.width * stamp.height > 1 && <p>{t("paint.piece", { w: stamp.width, h: stamp.height })}</p>}
                  {!stamp.entries && <p className="muted">{t(stamp.edged ? "ownMaps.paint.edged" : stamp.mine ? "paint.fromMine" : stamp.piece ? "paint.fromPiece" : "paint.fromMap")}</p>}
                  {single !== null && (
                    <p className="muted">
                      {palette.door[single] === 1
                        ? t("paint.tileDoor")
                        : palette.used[single] === 0
                          ? t("paint.tileUnused")
                          : t(blocksWay(palette.usual[single]) ? "paint.tileSolid" : "paint.tileOpen")}
                    </p>
                  )}
                </div>
              </div>
            ) : (
              <p className="muted small">{t("paint.nothing")}</p>
            )}
            {stamp?.entries && (
              <div className="walk">
                <span className="small">{t("paint.walkAsk")}</span>
                <div className="zoom tight">
                  {(["usual", "open", "solid"] as const).map((w) => (
                    <button
                      key={w}
                      className={(stamp.walk ?? "usual") === w ? "active" : ""}
                      title={t(`paint.walkHelp.${w}`)}
                      onClick={() => choose(stampFromPalette(palette, stamp.entries!, stamp.width, w))}
                    >
                      {t(`paint.walk.${w}`)}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>
          <div className="filters">
            {FILTERS.map((f) => (
              <button
                key={f}
                className={filter === f ? "small active" : "small"}
                onClick={() => {
                  setFilter(f);
                  setListed(rev);
                }}
              >
                {t(`paint.filter.${f}`)}
              </button>
            ))}
          </div>
          {filter === "pieces" ? (
            <Pieces
              tiles={tiles}
              chosen={stamp?.piece ? stamp : null}
              onPick={(piece) => {
                choose(stampOf(piece, tiles));
                if (tool === "pick") setTool("brush");
              }}
              onUpload={() => onOwnTiles()}
              onChange={onOwnTiles}
            />
          ) : (
            <Swatches
              tiles={tiles}
              entries={entries}
              pieces={filter === "all"}
              chosen={stamp?.entries ?? null}
              onPick={(picked, width) => {
                choose(stampFromPalette(palette, picked, width, "usual"));
                if (tool === "pick") setTool("brush");
              }}
            />
          )}
          {(filter !== "pieces" || palette.pieces.some((p) => p.mine === null)) && (
            <p className="muted small tip">{t(filter === "pieces" ? "paint.tipWhole" : filter === "all" ? "paint.tipPieces" : "paint.tipCopy")}</p>
          )}
        </aside>
      </div>
      <div className="legend">
        <span>
          <i className="door" /> {t("tilePicker.legendDoor")}
        </span>
        {showWalk && (
          <span>
            <i className="blocked" /> {t("paint.legendBlocked")}
          </span>
        )}
        <span className="muted">{t("paint.legendMarks")}</span>
      </div>
    </div>
  );
}

/** The person's own pieces, then the whole things of the game (houses, trees…), buildings first. Click one to paint it in one go. */
function Pieces({
  tiles,
  chosen,
  onPick,
  onUpload,
  onChange,
}: {
  tiles: Tiles;
  chosen: Stamp | null;
  onPick: (piece: Piece) => void;
  onUpload: () => void;
  onChange: (piece: Piece) => void;
}) {
  const { pieces } = tiles.palette;
  const mine = pieces.filter((p) => p.mine !== null);
  const game = pieces.filter((p) => p.mine === null);
  const groups = [
    { title: "paint.piecesBuildings", list: game.filter((p) => p.door) },
    { title: "paint.piecesOther", list: game.filter((p) => !p.door) },
  ];
  const button = (piece: Piece, k: number) => (
    <button
      key={k}
      className={chosen && (chosen.edged ? chosen.edged === piece.id : sameBlocks(chosen.blocks, piece.blocks)) ? "piece active" : "piece"}
      title={piece.mine ?? t("paint.piece", { w: piece.width, h: piece.height })}
      onClick={() => onPick(piece)}
    >
      <StampPicture stamp={stampFromPiece(piece)} tiles={tiles} scale={piece.width <= SMALL && piece.height <= SMALL ? 2 : 1} />
      {piece.mine !== null && <small>{piece.mine}</small>}
    </button>
  );
  return (
    <div className="pieces">
      <section>
        <h4>{t("paint.piecesMine")}</h4>
        {mine.length > 0 && (
          <div className="piece-list">
            {mine.map((piece, k) => (
              <div key={piece.id ?? k} className="piece-mine">
                {button(piece, k)}
                <button className="link small" title={t("paint.changeHelp")} aria-label={t("paint.changeIt", { name: piece.mine ?? "" })} onClick={() => onChange(piece)}>
                  {t("paint.change")}
                </button>
              </div>
            ))}
          </div>
        )}
        <button className="small upload" onClick={onUpload}>
          ＋ {t("paint.upload")}
        </button>
        {mine.length === 0 && <p className="muted small">{t("paint.uploadHelp")}</p>}
      </section>
      {groups.map(
        (group) =>
          group.list.length > 0 && (
            <section key={group.title}>
              <h4>{t(group.title)}</h4>
              <div className="piece-list">{group.list.map(button)}</div>
            </section>
          ),
      )}
      {game.length === 0 && mine.length === 0 && <p className="muted small tip">{t("paint.noPieces")}</p>}
    </div>
  );
}

/** The list of tiles. Click one, or drag over several that go together. */
function Swatches({
  tiles,
  entries,
  pieces,
  chosen,
  onPick,
}: {
  tiles: Tiles;
  /** Palette entries to show, in order. */
  entries: number[];
  /** Whether dragging takes a rectangle of tiles (only when they are all shown, in the tileset's own order). */
  pieces: boolean;
  chosen: number[] | null;
  onPick: (entries: number[], width: number) => void;
}) {
  const { palette } = tiles;
  const columns = palette.columns;
  const rows = Math.max(1, Math.ceil(entries.length / columns));
  const canvas = useRef<HTMLCanvasElement>(null);
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);

  useEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, columns * 16, rows * 16);
    entries.forEach((e, k) => {
      const [x, y] = [(k % columns) * 16, Math.floor(k / columns) * 16];
      drawEntry(g, tiles, e, x, y);
      if (palette.door[e] === 1) {
        g.strokeStyle = "#22c55e";
        g.lineWidth = 1;
        g.strokeRect(x + 0.5, y + 0.5, 15, 15);
      }
    });
  }, [tiles, palette, entries, columns, rows]);

  const at = (e: React.PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const col = Math.min(columns - 1, Math.max(0, Math.floor((e.clientX - r.left) / SWATCH)));
    const row = Math.min(rows - 1, Math.max(0, Math.floor((e.clientY - r.top) / SWATCH)));
    return row * columns + col;
  };
  /** Corners of the rectangle between two positions of the grid. */
  const rect = (a: number, b: number) => {
    const [c0, c1] = [Math.min(a % columns, b % columns), Math.max(a % columns, b % columns)];
    const [r0, r1] = [Math.min(Math.floor(a / columns), Math.floor(b / columns)), Math.max(Math.floor(a / columns), Math.floor(b / columns))];
    return { c0, c1, r0, r1 };
  };
  const box = (c: number, r: number, w: number, h: number) => ({ left: c * SWATCH, top: r * SWATCH, width: w * SWATCH, height: h * SWATCH });

  const finish = () => {
    if (!drag) return;
    setDrag(null);
    const { c0, c1, r0, r1 } = rect(drag.from, drag.to);
    const picked: number[] = [];
    for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) picked.push(entries[r * columns + c]);
    // The last row may be short: then only the tile the drag began on.
    if (picked.some((e) => e === undefined)) {
      if (entries[drag.from] !== undefined) onPick([entries[drag.from]], 1);
    } else onPick(picked, c1 - c0 + 1);
  };

  const marked = new Set(chosen ?? []);
  const dragging = drag && rect(drag.from, drag.to);

  if (!entries.length) return <p className="muted small tip">{t("paint.noneShown")}</p>;
  return (
    <div className="swatches">
      <div
        className="stage"
        style={{ width: columns * SWATCH, height: rows * SWATCH }}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          const k = at(e);
          setDrag({ from: k, to: k });
        }}
        onPointerMove={(e) => {
          if (!drag || !pieces) return;
          const to = at(e);
          if (to !== drag.to) setDrag({ ...drag, to });
        }}
        onPointerUp={finish}
        onPointerCancel={() => setDrag(null)}
      >
        <canvas ref={canvas} className="pixel" width={columns * 16} height={rows * 16} style={{ width: columns * SWATCH, height: rows * SWATCH }} />
        {!dragging && entries.map((e, k) => (marked.has(e) ? <span key={k} className="marker chosen" style={box(k % columns, Math.floor(k / columns), 1, 1)} /> : null))}
        {dragging && <span className="marker chosen" style={box(dragging.c0, dragging.r0, dragging.c1 - dragging.c0 + 1, dragging.r1 - dragging.r0 + 1)} />}
      </div>
    </div>
  );
}
