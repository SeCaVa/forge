import { useState } from "react";
import { api, type MapEntry, type MapView } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import { placeName } from "../lib/places";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The map the door starts from. */
  view: MapView;
  maps: MapEntry[];
  onClose: () => void;
  /** Two doors were written; the maps on screen should reload. */
  onLinked: () => void;
}

type Advice = { kind: "ok" | "warn" | "info" | "block"; text: string } | null;

/** What the game will do with a door on that tile. */
function advice(view: MapView, c: Cell | null): Advice {
  if (!c) return null;
  if (view.events.some((e) => e.kind === "warp" && e.x === c.x && e.y === c.y)) return { kind: "block", text: t("doorWizard.taken") };
  if (view.door.length === 0) return null; // the engine files did not say which tiles are doors
  if (view.door[c.y * view.width + c.x] === 1) return { kind: "ok", text: t("doorWizard.isDoor") };
  return { kind: view.door.includes(1) ? "warn" : "info", text: t(view.door.includes(1) ? "doorWizard.notDoor" : "doorWizard.noDoors") };
}

function Hint({ a }: { a: Advice }) {
  if (!a) return null;
  return <div className={`banner ${a.kind === "block" ? "error" : a.kind}`}>{a.text}</div>;
}

/** «Unir puertas»: click the tile here, choose the other map, click the tile there. */
export default function DoorWizard({ root, view, maps, onClose, onLinked }: Props) {
  const [step, setStep] = useState(0);
  const [from, setFrom] = useState<Cell | null>(null);
  const [dest, setDest] = useState("");
  const [destView, setDestView] = useState<MapView | null>(null);
  const [to, setTo] = useState<Cell | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const fromAdvice = advice(view, from);
  const toAdvice = destView ? advice(destView, to) : null;
  const sameTile = dest === view.name && from && to && from.x === to.x && from.y === to.y;

  const ready = [
    from !== null && fromAdvice?.kind !== "block",
    dest !== "",
    to !== null && toAdvice?.kind !== "block" && !sameTile,
    true,
  ][step];

  const next = async () => {
    setError(null);
    if (step === 1) {
      // Show the other map (this same one needs no loading).
      if (destView?.name !== dest) {
        setBusy(true);
        try {
          setDestView(dest === view.name ? view : await api.viewMap(root, dest));
          setTo(null);
        } catch (e) {
          setError(e);
          return;
        } finally {
          setBusy(false);
        }
      }
    }
    if (step === 3) {
      if (!from || !to) return;
      setBusy(true);
      try {
        // Elevation 0: the door works whatever height the player walks at.
        await api.linkDoors(root, { map: view.name, ...from, elevation: 0 }, { map: dest, ...to, elevation: 0 });
        setDone(true);
        onLinked();
      } catch (e) {
        setError(e);
      } finally {
        setBusy(false);
      }
      return;
    }
    setStep(step + 1);
  };

  const again = () => {
    setDone(false);
    setStep(0);
    setFrom(null);
    setTo(null);
    setDest("");
    setDestView(null);
  };

  if (done) {
    return (
      <Wizard
        guide="doors"
        title={t("doorWizard.title")}
        step={null}
        total={4}
        onClose={onClose}
        footer={
          <>
            <button className="ghost" onClick={again}>
              {t("doorWizard.another")}
            </button>
            <button className="primary" onClick={onClose}>
              {t("doorWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("doorWizard.linked", { a: placeName(view.name), b: placeName(dest) })}</div>
        <p>{t("doorWizard.tryIt")}</p>
      </Wizard>
    );
  }

  return (
    <Wizard
      guide="doors"
      title={t("doorWizard.title")}
      step={step}
      total={4}
      wide
      onClose={onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={next}
      nextLabel={step === 3 ? t("doorWizard.link") : undefined}
      nextDisabled={!ready}
      busy={busy}
    >
      {step === 0 && (
        <>
          <h3>{t("doorWizard.askFrom", { map: placeName(view.name) })}</h3>
          <p className="muted small">{t("doorWizard.fromHelp")}</p>
          <TilePicker view={view} value={from} onPick={setFrom} />
          <Hint a={fromAdvice} />
        </>
      )}

      {step === 1 && (
        <>
          <h3>{t("doorWizard.askDest")}</h3>
          <MapPick maps={maps} value={dest} onPick={setDest} current={view.name} />
        </>
      )}

      {step === 2 && destView && (
        <>
          <h3>{t("doorWizard.askTo", { map: placeName(destView.name) })}</h3>
          <p className="muted small">{t("doorWizard.toHelp")}</p>
          <TilePicker key={destView.name} view={destView} value={to} onPick={setTo} />
          <Hint a={sameTile ? { kind: "block", text: t("doorWizard.sameTile") } : toAdvice} />
        </>
      )}

      {step === 3 && from && to && (
        <>
          <h3>{t("doorWizard.summary")}</h3>
          <div className="door-pair">
            <div>
              <strong>{placeName(view.name)}</strong>
              <span className="muted">{t("doorWizard.summaryCell", { x: from.x, y: from.y })}</span>
            </div>
            <span className="arrows" aria-hidden>
              ⇄
            </span>
            <div>
              <strong>{placeName(dest)}</strong>
              <span className="muted">{t("doorWizard.summaryCell", { x: to.x, y: to.y })}</span>
            </div>
          </div>
          <p>{t("doorWizard.summaryHelp")}</p>
          {(fromAdvice?.kind === "warn" || fromAdvice?.kind === "info" || toAdvice?.kind === "warn" || toAdvice?.kind === "info") && (
            <div className="banner warn">{t("doorWizard.needsDoorTile")}</div>
          )}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
