import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { api, type MapView } from "../lib/api";
import { placeName } from "../lib/places";
import { ground } from "../lib/tiles";
import { t } from "../i18n";
import ErrorBox from "./ErrorBox";
import TilePicker, { type Cell } from "./TilePicker";
import { useModal } from "./useModal";

interface Props {
  root: string;
  map: string;
  value: Cell | null;
  onPick: (c: Cell) => void;
  onClose: () => void;
}

/** The tile of a map where a step takes the player, chosen on its drawing. */
export default function TileAsk({ root, map, value, onPick, onClose }: Props) {
  const [view, setView] = useState<MapView | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [cell, setCell] = useState(value);
  const back = useModal(onClose);

  useEffect(() => {
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => live && setView(v))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map]);

  const inside = view && cell && cell.x < view.width && cell.y < view.height ? cell : null;
  const spot = view && inside && ground(view, inside);
  // The game does leave the player on doors, to walk out of them.
  const door = view?.events.some((e) => e.kind === "warp" && e.x === cell?.x && e.y === cell?.y);

  return createPortal(
    <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal tile-ask" role="dialog" aria-modal="true" aria-label={t("tileAsk.title")} tabIndex={-1}>
        <header>
          <h2>{t("tileAsk.title")}</h2>
          <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        <p>{t("tileAsk.ask", { map: placeName(map) })}</p>
        <ErrorBox error={error} />
        {!view && !error && <p className="muted">{t("newMap.loading")}</p>}
        {view && <TilePicker view={view} value={inside} onPick={setCell} />}
        {spot === "wall" && !door && <div className="banner warn">{t("tileAsk.wall")}</div>}
        {spot === "water" && <div className="banner warn">{t("tileAsk.water")}</div>}
        {spot && (spot === "land" || (spot === "wall" && door)) && <div className="banner ok">{t("tileAsk.ok")}</div>}
        <footer>
          <button className="ghost" onClick={onClose}>
            {t("common.cancel")}
          </button>
          <button className="primary" disabled={!inside} onClick={() => inside && onPick(inside)}>
            {t("tileAsk.use")}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
