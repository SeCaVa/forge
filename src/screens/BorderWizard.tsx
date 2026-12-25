import { useEffect, useState } from "react";
import ErrorBox from "../components/ErrorBox";
import { StampPicture, type Tiles } from "../components/Stamp";
import Wizard from "../components/Wizard";
import { api, type MapBorder, type NewBorder, type Piece } from "../lib/api";
import { stampFromPiece, type Stamp } from "../lib/paint";
import { t } from "../i18n";

interface Props {
  root: string;
  map: string;
  tiles: Tiles;
  onClose: () => void;
}

/** What to put around: one of the pieces, one square, or what the game had. */
type Way = "piece" | "square" | "back";

/** A stamp repeated as it will be around the map. */
function repeated(stamp: Stamp, side: number): Stamp {
  const [width, height] = [stamp.width, stamp.height].map((n) => n * Math.ceil(side / n));
  return { width, height, blocks: Array.from({ length: width * height }, (_, i) => stamp.blocks[(Math.floor(i / width) % stamp.height) * stamp.width + ((i % width) % stamp.width)]) };
}

/** «Borde del mapa»: what is seen beyond the edge of a map, chosen by pressing a piece or a square. */
export default function BorderWizard({ root, map, tiles, onClose }: Props) {
  const [step, setStep] = useState(0);
  const [now, setNow] = useState<MapBorder | null>(null);
  const [way, setWay] = useState<Way>("piece");
  const [chosen, setChosen] = useState<{ stamp: Stamp; border: NewBorder } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  useEffect(() => {
    let live = true;
    api
      .readBorder(root, map)
      .then((b) => live && setNow(b))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map]);

  const { palette, own } = tiles;
  const side = now?.lado ?? 2;
  // A piece with nothing in a corner has no ground there unless it is one of theirs, which takes the one of the map.
  const pieces = palette.pieces.filter((p) => p.width <= side && p.height <= side && (p.mine !== null || p.blocks.every((b) => b >= 0)));
  const squares = palette.ids.map((_, e) => e).filter((e) => !own?.hidden.has(palette.ids[e]) && palette.used[e] > 0);

  const pickPiece = (p: Piece) => {
    const rows = Array.from({ length: p.height }, (_, y) => p.blocks.slice(y * p.width, (y + 1) * p.width));
    setChosen({ stamp: stampFromPiece(p), border: p.id !== null ? { pieza: p.id } : { casillas: rows } });
  };
  const pickSquare = (e: number) => setChosen({ stamp: { width: 1, height: 1, blocks: [palette.usual[e]] }, border: { casillas: [[palette.usual[e]]] } });

  const last = way === "back" ? 1 : 2;
  const next = async () => {
    if (step < last) return setStep(step + 1);
    setBusy(true);
    setError(null);
    try {
      if (way === "back") await api.dropBorder(root, map);
      else if (chosen) await api.setBorder(root, map, chosen.border);
      setNow(await api.readBorder(root, map));
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const picture = now && <img className="pixel border-now" src={now.imagen} alt="" width={128} height={128} />;

  if (done)
    return (
      <Wizard
        guide="border"
        title={t("ownMaps.border.title")}
        step={null}
        total={3}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("ownTiles.undo.paint")}
          </button>
        }
      >
        <div className="banner ok">{t("ownMaps.border.done")}</div>
        {picture}
      </Wizard>
    );

  return (
    <Wizard
      guide="border"
      title={t("ownMaps.border.title")}
      step={step}
      total={last + 1}
      onClose={onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={next}
      nextLabel={step === last ? t(way === "back" ? "ownMaps.border.goBack" : "ownMaps.border.put") : undefined}
      nextDisabled={!now || (step === 1 && way !== "back" && !chosen)}
      busy={busy}
    >
      {step === 0 && (
        <>
          <h3>{t("ownMaps.border.ask")}</h3>
          <p className="muted small">{t("ownMaps.border.help")}</p>
          {picture}
          <div className="choices">
            {(["piece", "square", ...(now?.mio ? (["back"] as const) : [])] as const).map((w) => (
              <button
                key={w}
                className={way === w ? "choice active" : "choice"}
                onClick={() => {
                  if (way !== w) setChosen(null);
                  setWay(w);
                }}
              >
                <strong>{t(`ownMaps.border.${w}`)}</strong>
                <small className="muted">{t(`ownMaps.border.${w}Help`)}</small>
              </button>
            ))}
          </div>
          <ErrorBox error={error} />
        </>
      )}

      {step === 1 && way === "piece" && (
        <>
          <h3>{t("ownMaps.border.pressPiece")}</h3>
          <p className="muted small">{t(pieces.length ? "ownMaps.border.fits" : "ownMaps.border.none", { n: side })}</p>
          <div className="piece-list border-list">
            {pieces.map((p, k) => (
              <button key={p.id ?? k} className={chosen?.stamp.blocks === p.blocks ? "piece active" : "piece"} title={p.mine ?? t("paint.piece", { w: p.width, h: p.height })} onClick={() => pickPiece(p)}>
                <StampPicture stamp={stampFromPiece(p)} tiles={tiles} scale={2} />
              </button>
            ))}
          </div>
        </>
      )}

      {step === 1 && way === "square" && (
        <>
          <h3>{t("ownMaps.border.pressSquare")}</h3>
          <div className="piece-list border-list">
            {squares.map((e) => (
              <Square key={e} tiles={tiles} block={palette.usual[e]} active={chosen?.stamp.blocks[0] === palette.usual[e]} onPick={() => pickSquare(e)} />
            ))}
          </div>
        </>
      )}

      {step === 1 && way === "back" && (
        <>
          <h3>{t("ownMaps.border.backAsk")}</h3>
          <p>{t("ownMaps.border.backWhat")}</p>
          <ErrorBox error={error} />
        </>
      )}

      {step === 2 && chosen && (
        <>
          <h3>{t("ownMaps.border.check")}</h3>
          <StampPicture stamp={repeated(chosen.stamp, 6)} tiles={tiles} scale={2} />
          <p className="muted small">{t("ownMaps.border.checkHelp")}</p>
          <ErrorBox error={error} />
        </>
      )}
    </Wizard>
  );
}

function Square({ tiles, block, active, onPick }: { tiles: Tiles; block: number; active: boolean; onPick: () => void }) {
  const [stamp] = useState<Stamp>(() => ({ width: 1, height: 1, blocks: [block] }));
  return (
    <button className={active ? "piece active" : "piece"} onClick={onPick}>
      <StampPicture stamp={stamp} tiles={tiles} scale={2} />
    </button>
  );
}
