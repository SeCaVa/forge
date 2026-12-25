import { useMemo, useState } from "react";
import { api, type Connection, type MapEntry, type MapView, type Side } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import Wizard from "../components/Wizard";
import { placeName } from "../lib/places";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The map whose edge is being connected. */
  view: MapView;
  maps: MapEntry[];
  /** Connections this map already has. */
  current: Connection[];
  onClose: () => void;
  onConnected: () => void;
}

const SIDES: Side[] = ["up", "left", "right", "down"];
const OPPOSITE: Record<Side, Side> = { up: "down", down: "up", left: "right", right: "left" };

/** Where the neighbour sits, in tiles, with this map at (0, 0). */
function place(side: Side, offset: number, a: MapView, b: MapView): { x: number; y: number } {
  if (side === "up") return { x: offset, y: -b.height };
  if (side === "down") return { x: offset, y: a.height };
  if (side === "left") return { x: -b.width, y: offset };
  return { x: a.width, y: offset };
}

/** Both maps drawn as they will touch in the game. */
function Pair({ a, b, side, offset }: { a: MapView; b: MapView; side: Side; offset: number }) {
  const p = place(side, offset, a, b);
  const [minX, minY] = [Math.min(0, p.x), Math.min(0, p.y)];
  const [w, h] = [Math.max(a.width, p.x + b.width) - minX, Math.max(a.height, p.y + b.height) - minY];
  const scale = Math.min(2, 660 / (w * 16), 300 / (h * 16));
  const box = (x: number, y: number, m: MapView) => ({
    left: (x - minX) * 16 * scale,
    top: (y - minY) * 16 * scale,
    width: m.width * 16 * scale,
    height: m.height * 16 * scale,
  });
  return (
    <div className="pair">
      <div className="pair-stage" style={{ width: w * 16 * scale, height: h * 16 * scale }}>
        <figure style={box(0, 0, a)}>
          <img className="pixel" src={a.imagen} alt={placeName(a.name)} draggable={false} />
          <figcaption>{placeName(a.name)}</figcaption>
        </figure>
        <figure className="other" style={box(p.x, p.y, b)}>
          <img className="pixel" src={b.imagen} alt={placeName(b.name)} draggable={false} />
          <figcaption>{placeName(b.name)}</figcaption>
        </figure>
      </div>
    </div>
  );
}

/** «Conectar con otro mapa»: which edge, which neighbour, slide it into place. */
export default function ConnectWizard({ root, view, maps, current, onClose, onConnected }: Props) {
  const [step, setStep] = useState(0);
  const [side, setSide] = useState<Side | null>(null);
  const [other, setOther] = useState("");
  const others = useMemo(() => maps.filter((m) => m.name !== view.name), [maps, view.name]);
  const [otherView, setOtherView] = useState<MapView | null>(null);
  /** What the chosen neighbour is joined to already. */
  const [otherLinks, setOtherLinks] = useState<Connection[]>([]);
  const [offset, setOffset] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const nameOf = (id: string) => maps.find((m) => m.id === id)?.name ?? id;
  // Some maps of the games have more than one neighbour along a side.
  const existing = (s: Side) => current.filter((c) => c.direction === s).map((c) => nameOf(c.map));
  const listed = (which: string[]) => {
    const names = which.map((n) => (maps.some((m) => m.name === n) ? placeName(n) : t("mapTools.notHere")));
    return names.length > 1 ? `${names.slice(0, -1).join(", ")} ${t("resizeWizard.and")} ${names[names.length - 1]}` : (names[0] ?? "");
  };
  // Joining takes the whole edge of both maps: whoever was on the neighbour's facing side is let go too.
  const theirs = side ? otherLinks.filter((c) => c.direction === OPPOSITE[side] && nameOf(c.map) !== view.name).map((c) => nameOf(c.map)) : [];
  const along = side === "up" || side === "down";
  // Keep at least one tile of the two edges touching.
  const [lo, hi] = otherView ? (along ? [1 - otherView.width, view.width - 1] : [1 - otherView.height, view.height - 1]) : [0, 0];
  const move = (d: number) => setOffset(Math.max(lo, Math.min(hi, offset + d)));
  const centre = () => otherView && setOffset(Math.trunc(along ? (view.width - otherView.width) / 2 : (view.height - otherView.height) / 2));

  /** Another side or another neighbour starts from its own corner: how far the last one was slid says nothing here. */
  const start = (s: Side, m: string) => {
    if (s !== side || m !== other) setOffset(0);
    setSide(s);
    setOther(m);
  };

  const ready = [side !== null, other !== "", otherView !== null, true][step];

  const next = async () => {
    setError(null);
    if (step === 1 && otherView?.name !== other) {
      setBusy(true);
      try {
        const [picture, links] = await Promise.all([api.viewMap(root, other), api.readConnections(root, other)]);
        setOtherView(picture);
        setOtherLinks(links);
      } catch (e) {
        setError(e);
        return;
      } finally {
        setBusy(false);
      }
    }
    if (step === 3) {
      if (!side) return;
      setBusy(true);
      try {
        await api.connect(root, view.name, side, other, offset);
        setDone(true);
        onConnected();
      } catch (e) {
        setError(e);
      } finally {
        setBusy(false);
      }
      return;
    }
    setStep(step + 1);
  };

  if (done) {
    return (
      <Wizard
        guide="road"
        title={t("connectWizard.title")}
        step={null}
        total={4}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("doorWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("connectWizard.connected", { a: placeName(view.name), b: placeName(other) })}</div>
        <p>{t("connectWizard.tryIt")}</p>
      </Wizard>
    );
  }

  return (
    <Wizard
      guide="road"
      title={t("connectWizard.title")}
      step={step}
      total={4}
      wide
      onClose={onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={next}
      nextLabel={step === 3 ? t("connectWizard.connect") : undefined}
      nextDisabled={!ready}
      busy={busy}
    >
      {step === 0 && (
        <>
          <h3>{t("connectWizard.askSide", { map: placeName(view.name) })}</h3>
          <p className="muted small">{t("connectWizard.sideHelp")}</p>
          <div className="compass">
            {SIDES.map((s) => {
              const old = existing(s);
              return (
                <button key={s} className={`choice ${s} ${side === s ? "active" : ""}`} onClick={() => start(s, other)}>
                  <strong>{t(`mapTools.${s}`)}</strong>
                  <small className="muted">{old.length ? t("connectWizard.already", { map: listed(old) }) : t("connectWizard.free")}</small>
                </button>
              );
            })}
            <div className="centre">{placeName(view.name)}</div>
          </div>
          {side && existing(side).length > 0 && (
            <div className="banner warn">{t(existing(side).length > 1 ? "connectWizard.replaceSeveral" : "connectWizard.replace", { map: listed(existing(side)) })}</div>
          )}
        </>
      )}

      {step === 1 && (
        <>
          <h3>{t("connectWizard.askOther", { side: t(`connectWizard.sideOf.${side}`) })}</h3>
          <MapPick maps={others} value={other} onPick={(m) => side && start(side, m)} />
        </>
      )}

      {step === 2 && side && otherView && (
        <>
          <h3>{t("connectWizard.askPlace")}</h3>
          <p className="muted small">{t("connectWizard.placeHelp", { map: placeName(otherView.name) })}</p>
          <Pair a={view} b={otherView} side={side} offset={offset} />
          <div className="row slide">
            <button onClick={() => move(-1)} disabled={offset <= lo} aria-label={t(along ? "connectWizard.moveLeft" : "connectWizard.moveUp")}>
              {along ? "◀" : "▲"} {t(along ? "connectWizard.moveLeft" : "connectWizard.moveUp")}
            </button>
            <button onClick={() => move(1)} disabled={offset >= hi} aria-label={t(along ? "connectWizard.moveRight" : "connectWizard.moveDown")}>
              {t(along ? "connectWizard.moveRight" : "connectWizard.moveDown")} {along ? "▶" : "▼"}
            </button>
            <button className="ghost" onClick={centre}>
              {t("connectWizard.centre")}
            </button>
            <span className="muted small">{t(Math.abs(offset) === 1 ? "connectWizard.offsetOne" : "connectWizard.offset", { n: offset })}</span>
          </div>
          {theirs.length > 0 && <div className="banner warn">{t("connectWizard.replaceOther", { b: placeName(other), map: listed(theirs) })}</div>}
        </>
      )}

      {step === 3 && side && otherView && (
        <>
          <h3>{t("connectWizard.summary")}</h3>
          <Pair a={view} b={otherView} side={side} offset={offset} />
          <p>{t("connectWizard.summaryHelp", { a: placeName(view.name), b: placeName(other), side: t(`connectWizard.sideOf.${side}`) })}</p>
          {existing(side).filter((n) => n !== other).length > 0 && (
            <div className="banner warn">{t("connectWizard.replaceOther", { b: placeName(view.name), map: listed(existing(side).filter((n) => n !== other)) })}</div>
          )}
          {theirs.length > 0 && <div className="banner warn">{t("connectWizard.replaceOther", { b: placeName(other), map: listed(theirs) })}</div>}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
