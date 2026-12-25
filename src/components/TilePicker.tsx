import { useLayoutEffect, useRef, useState } from "react";
import type { MapView } from "../lib/api";
import { t } from "../i18n";

export interface Cell {
  x: number;
  y: number;
}

/** Zoom that shows a small map whole; a big one scrolls. `room`: the width there is for it, once it is known. */
function fit(view: MapView, room?: number): number {
  const maxW = room ?? Math.min(window.innerWidth * 0.96, 760) - 80;
  const maxH = window.innerHeight * 0.86 - 400;
  for (const z of [3, 2]) {
    if (view.width * 16 * z <= maxW && view.height * 16 * z <= maxH) return z;
  }
  return view.width * 32 <= maxW && view.height <= 24 ? 2 : 1;
}

/** A map you click to choose a tile. Tiles that work as doors are outlined. */
interface Props {
  view: MapView;
  value: Cell | null;
  onPick: (c: Cell) => void;
  /** Choosing a tile that has nothing to do with doors: they are not marked. */
  plain?: boolean;
  /** People already standing on the map, drawn where they are. */
  people?: { x: number; y: number; title: string; image?: string }[];
  /** A picture for the chosen tile (the person being placed) instead of the plain mark. */
  figure?: string;
  /** Every chosen tile, when more than one can be (`value` is then the last one touched, or nothing). */
  marks?: Cell[];
  /** Tiles that something else already uses, drawn dimmer and told what they are for. */
  others?: { x: number; y: number; title: string }[];
}

export default function TilePicker({ view, value, onPick, plain, people, figure, marks, others }: Props) {
  const [zoom, setZoom] = useState(() => fit(view));
  const [hover, setHover] = useState<Cell | null>(null);
  // The window it opens in can be wider than the narrowest one: the zoom is chosen again with the width it really has.
  const canvas = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const wide = canvas.current?.clientWidth ?? 0;
    if (wide > 32) setZoom(fit(view, wide - 32));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const size = 16 * zoom;
  // What is already chosen is seen without looking for it in a map that does not fit.
  useLayoutEffect(() => {
    const c = canvas.current;
    if (c && value) c.scrollTo((value.x + 0.5) * size - c.clientWidth / 2, (value.y + 0.5) * size - c.clientHeight / 2);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [size]);
  const cellOf = (e: React.MouseEvent<HTMLDivElement>): Cell => {
    const r = e.currentTarget.getBoundingClientRect();
    return {
      x: Math.min(view.width - 1, Math.max(0, Math.floor((e.clientX - r.left) / size))),
      y: Math.min(view.height - 1, Math.max(0, Math.floor((e.clientY - r.top) / size))),
    };
  };
  const box = (c: Cell) => ({ left: c.x * size, top: c.y * size, width: size, height: size });
  // Nothing is drawn off the picture: what a file edited by hand left outside the map is told where it is listed.
  const inside = (c: Cell) => c.x >= 0 && c.y >= 0 && c.x < view.width && c.y < view.height;
  const doors: Cell[] = [];
  if (!plain) {
    view.door.forEach((d, i) => {
      if (d === 1) doors.push({ x: i % view.width, y: Math.floor(i / view.width) });
    });
  }

  return (
    <div className="tile-picker">
      <div className="tile-bar">
        <span className="muted small">
          {hover ? t("tilePicker.cell", { x: hover.x, y: hover.y }) : marks ? "" : value ? t("tilePicker.chosen", { x: value.x, y: value.y }) : t("tilePicker.none")}
        </span>
        <div className="zoom" data-browse>
          {[1, 2, 3].map((z) => (
            <button key={z} className={z === zoom ? "active" : ""} onClick={() => setZoom(z)}>
              {z}×
            </button>
          ))}
        </div>
      </div>
      <div className="canvas" ref={canvas}>
        <div
          className="stage placing"
          style={{ width: view.width * size, height: view.height * size }}
          onClick={(e) => onPick(cellOf(e))}
          onMouseMove={(e) => setHover(cellOf(e))}
          onMouseLeave={() => setHover(null)}
        >
          <img className="pixel" src={view.imagen} width={view.width * size} height={view.height * size} alt={view.name} draggable={false} />
          {doors.map((c) => (
            <span key={`d${c.x},${c.y}`} className="marker door" style={box(c)} />
          ))}
          {view.events
            .filter((e) => e.kind === "warp" && !plain)
            .map((e, i) => (
              <span key={`w${i}`} className="marker warp" style={box(e)} title={t("tilePicker.hasDoor")} />
            ))}
          {people?.filter(inside).map((p, i) => (
            <span key={`p${i}`} className="npc" title={p.title} style={box(p)}>
              {p.image && <img className="pixel" src={p.image} alt="" style={{ scale: `${zoom}` }} />}
            </span>
          ))}
          {others?.filter(inside).map((o, i) => (
            <span key={`o${i}`} className="marker other" title={o.title} style={box(o)} />
          ))}
          {marks?.filter(inside).map((c) => (
            <span key={`m${c.x},${c.y}`} className="marker chosen" style={box(c)} />
          ))}
          {hover && <span className="marker hover" style={box(hover)} />}
          {value && !marks && (
            <span className={figure ? "npc active" : "marker chosen"} style={box(value)}>
              {figure && <img className="pixel" src={figure} alt="" style={{ scale: `${zoom}` }} />}
            </span>
          )}
        </div>
      </div>
      {!plain && (
        <div className="legend">
          <span>
            <i className="door" /> {t("tilePicker.legendDoor")}
          </span>
          <span>
            <i className="warp" /> {t("tilePicker.legendWarp")}
          </span>
          <span>
            <i className="chosen" /> {t("tilePicker.legendChosen")}
          </span>
        </div>
      )}
    </div>
  );
}
