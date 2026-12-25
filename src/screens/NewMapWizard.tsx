import { useEffect, useMemo, useRef, useState } from "react";
import { api, type Game, type MapEntry, type MapView } from "../lib/api";
import { fitsGame, internalName, KINDS, SIDE, SIZES, tallestFor, templateFor, validSide, type Kind } from "../lib/mapNames";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import Wizard from "../components/Wizard";
import { placeName } from "../lib/places";
import { useOwnGroup } from "./OwnGroupSteps";
import { t } from "../i18n";

interface Props {
  root: string;
  game: Game;
  maps: MapEntry[];
  /** The map open behind the wizard, offered as «like this one». */
  current: string | null;
  onClose: () => void;
  /** The map exists now. `next` is what the user wants to do with it first. */
  onCreated: (name: string, next: "open" | "door" | "paint" | "place") => void;
}

type Source = Kind | "current" | "other";
type Start = "copy" | "empty";

/** «Mapa nuevo», one question at a time: name, kind of place, its graphics, how it starts. */
export default function NewMapWizard({ root, game, maps, current, onClose, onCreated }: Props) {
  const [step, setStep] = useState(0);
  const [title, setTitle] = useState("");
  const [source, setSource] = useState<Source | null>(null);
  const [other, setOther] = useState("");
  /** Painted with the person's own images, not with the ones of the kind of place. */
  const [own, setOwn] = useState(false);
  const [chosenStart, setStart] = useState<Start>("copy");
  // With the person's graphics there is nothing of the template's to copy: its own things would be gone.
  const start: Start = own ? "empty" : chosenStart;
  const [size, setSize] = useState<string>("medium");
  const [custom, setCustom] = useState({ width: "20", height: "20" });
  const [preview, setPreview] = useState<MapView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  /** A name the game cannot take although no map in sight has it: one of its own maps, of either game, reads the same. */
  const [clash, setClash] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const called = title.trim().split(/\s+/).join(" ");
  const name = internalName(title);
  const taken = maps.find((m) => m.name.toLowerCase() === name.toLowerCase());
  const kinds = useMemo(() => KINDS.map((k) => ({ kind: k, template: templateFor(k, maps, game) })).filter((k) => k.template), [maps, game]);
  const template =
    source === "current" ? current : source === "other" ? other || null : (kinds.find((k) => k.kind === source)?.template ?? null);

  /** With which of their images, asked in as many screens as it takes. */
  const group = useOwnGroup(root, own ? template : null, false);
  const steps = ["name", "kind", "tiles", ...(own ? group.steps : []), "start", "summary"];
  const TOTAL = steps.length;
  const at = steps[step];

  useEffect(() => {
    if (step === 0) input.current?.focus();
  }, [step]);

  // Picture of the map the new one starts from.
  useEffect(() => {
    setPreview(null);
    if (!template) return;
    let alive = true;
    api
      .viewMap(root, template)
      .then((v) => alive && setPreview(v))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [root, template]);

  const dims =
    start === "copy"
      ? preview && { width: preview.width, height: preview.height }
      : size === "custom"
        ? { width: Number(custom.width), height: Number(custom.height) }
        : SIZES.find((s) => s.id === size)!;
  const sidesOk = !!dims && validSide(dims.width) && validSide(dims.height);
  // Each side may be fine and the whole map still be more than the game can hold.
  const dimsOk = sidesOk && fitsGame(dims.width, dims.height);

  // A copy takes its size from the template, so it does not wait for the picture.
  const ready =
    at === "name"
      ? name !== "" && !taken && clash !== name
      : at === "kind"
        ? template !== null
        : at === "tiles"
          ? !own || group.read
          : at === "start"
            ? start === "copy" || dimsOk
            : at === "summary" || group.ready(at);

  /** Leaves the name only if the project can take it: the engine has maps that are not in the list. */
  const leaveName = async () => {
    setBusy(true);
    try {
      if (await api.mapNameFree(root, name)) setStep(1);
      else setClash(name);
    } catch {
      // The creation itself checks it again and says what is wrong.
      setStep(1);
    } finally {
      setBusy(false);
    }
  };

  const create = async () => {
    if (!template) return;
    setBusy(true);
    setError(null);
    try {
      const own_group = own ? await group.take() : null;
      await api.createMap(root, { name, title: called, width: dims?.width ?? 0, height: dims?.height ?? 0, template, copy: start === "copy", own, own_group });
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const like = placeName(template ?? "");
  const sourceLabel = source === "current" || source === "other" ? t("newMap.likeMap", { map: like }) : source ? t(`newMap.kind.${source}`) : "";

  if (done) {
    // An empty map has no door to link yet: painting comes first.
    const first = start === "empty" ? "paint" : "door";
    const offer = (next: "door" | "paint") => (
      <button key={next} className={next === first ? "primary" : ""} onClick={() => onCreated(name, next)}>
        {t(next === "paint" ? "newMap.paintIt" : "newMap.linkDoor")}
      </button>
    );
    return (
      <Wizard
        guide={own ? "whole" : "town"}
        title={t("newMap.title")}
        step={null}
        total={TOTAL}
        onClose={() => onCreated(name, "open")}
        footer={
          <>
            <button className="ghost" onClick={() => onCreated(name, "open")}>
              {t("newMap.openIt")}
            </button>
            {first === "paint" ? [offer("door"), offer("paint")] : [offer("paint"), offer("door")]}
          </>
        }
      >
        <div className="banner ok">{t("newMap.created", { name: called })}</div>
        <p>{t(own ? "newMap.whatNextOwn" : start === "empty" ? "newMap.whatNextEmpty" : "newMap.whatNext")}</p>
        <p className="muted small">
          {t("newMap.signNote")}{" "}
          <button className="link" id="new-map-place" onClick={() => onCreated(name, "place")}>
            {t("newMap.nameIt")}
          </button>
        </p>
      </Wizard>
    );
  }

  return (
    <Wizard
      guide={own ? "whole" : "town"}
      title={t("newMap.title")}
      step={step}
      total={TOTAL}
      onClose={onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={step === TOTAL - 1 ? create : step === 0 ? leaveName : () => setStep(step + 1)}
      nextLabel={step === TOTAL - 1 ? t("newMap.create") : undefined}
      nextDisabled={!ready}
      busy={busy}
    >
      {at === "name" && (
        <>
          <h3>{t("newMap.askName")}</h3>
          <input
            ref={input}
            value={title}
            maxLength={60}
            placeholder={t("newMap.namePlaceholder")}
            onChange={(e) => setTitle(e.target.value)}
          />
          <p className="muted small">{t("newMap.nameHelp")}</p>
          {taken && <div className="banner warn">{t("newMap.taken", { name: placeName(taken.name) })}</div>}
          {!taken && clash === name && <div className="banner warn">{t("newMap.takenByGame", { name: called })}</div>}
        </>
      )}

      {at === "kind" && (
        <>
          <h3>{t("newMap.askKind")}</h3>
          <p className="muted small">{t("newMap.kindHelp")}</p>
          <div className="choices">
            {kinds.map(({ kind, template: tpl }) => (
              <button key={kind} className={source === kind ? "choice active" : "choice"} onClick={() => setSource(kind)}>
                <strong>{t(`newMap.kind.${kind}`)}</strong>
                <small className="muted">{t("newMap.looksLike", { map: placeName(tpl ?? "") })}</small>
              </button>
            ))}
            {current && (
              <button className={source === "current" ? "choice active" : "choice"} onClick={() => setSource("current")}>
                <strong>{t("newMap.kind.current")}</strong>
                <small className="muted">{placeName(current)}</small>
              </button>
            )}
            <button className={source === "other" ? "choice active" : "choice"} onClick={() => setSource("other")}>
              <strong>{t("newMap.kind.other")}</strong>
              <small className="muted">{other ? placeName(other) : t("newMap.otherHelp")}</small>
            </button>
          </div>
          {source === "other" && (
            <MapPick short maps={maps} value={other} onPick={setOther} current={current} />
          )}
          {template && (
            <figure className="map-preview">
              {preview ? <img className="pixel" src={preview.imagen} alt={like} /> : <span className="muted small">{t("newMap.loading")}</span>}
              <figcaption className="muted small">{t("newMap.previewOf", { map: like })}</figcaption>
            </figure>
          )}
        </>
      )}

      {at === "tiles" && (
        <>
          <h3>{t("newMap.askTiles")}</h3>
          <div className="choices">
            <button className={!own ? "choice active" : "choice"} onClick={() => setOwn(false)}>
              <strong>{t("newMap.tiles.game")}</strong>
              <small className="muted">{t("newMap.tiles.gameHelp", { map: like })}</small>
            </button>
            <button className={own ? "choice active" : "choice"} onClick={() => setOwn(true)}>
              <strong>🖼 {t("newMap.tiles.own")}</strong>
              <small className="muted">{t("newMap.tiles.ownHelp")}</small>
            </button>
          </div>
          {own && <p className="muted small">{t("newMap.tiles.ownNote", { map: like })}</p>}
        </>
      )}

      {own && group.view(at)}

      {at === "start" && (
        <>
          <h3>{t(own ? "newMap.askSize" : "newMap.askStart")}</h3>
          {own ? (
            <p className="muted small">{t("newMap.start.ownHelp")}</p>
          ) : (
            <div className="choices">
              <button className={start === "copy" ? "choice active" : "choice"} onClick={() => setStart("copy")}>
                <strong>{t("newMap.start.copy", { map: like })}</strong>
                <small className="muted">{t("newMap.start.copyHelp")}</small>
              </button>
              <button className={start === "empty" ? "choice active" : "choice"} onClick={() => setStart("empty")}>
                <strong>{t("newMap.start.empty")}</strong>
                <small className="muted">{t("newMap.start.emptyHelp")}</small>
              </button>
            </div>
          )}
          {start === "copy" && preview && <p className="muted small">{t("newMap.sizeIs", { width: preview.width, height: preview.height })}</p>}
          {start === "empty" && (
            <>
              {!own && <h3>{t("newMap.askSize")}</h3>}
              <div className="choices">
                {SIZES.map((s) => (
                  <button key={s.id} className={size === s.id ? "choice active" : "choice"} onClick={() => setSize(s.id)}>
                    <strong>{t(`newMap.size.${s.id}`)}</strong>
                    <small className="muted">
                      {t(`newMap.size.${s.id}Help`)} · {s.width}×{s.height}
                    </small>
                  </button>
                ))}
                <button className={size === "custom" ? "choice active" : "choice"} onClick={() => setSize("custom")}>
                  <strong>{t("newMap.size.custom")}</strong>
                  <small className="muted">{t("newMap.size.customHelp")}</small>
                </button>
              </div>
              {size === "custom" && (
                <div className="row">
                  <label>
                    {/* Taking the keyboard brings it into sight in a low window. */}
                    {t("newMap.width")} <input autoFocus type="number" min={SIDE.min} max={SIDE.max} value={custom.width} onChange={(e) => setCustom({ ...custom, width: e.target.value })} />
                  </label>
                  <label>
                    {t("newMap.height")} <input type="number" min={SIDE.min} max={SIDE.max} value={custom.height} onChange={(e) => setCustom({ ...custom, height: e.target.value })} />
                  </label>
                  {!sidesOk && <span className="error-text small">{t("newMap.sizeLimits", { min: SIDE.min, max: SIDE.max })}</span>}
                  {sidesOk && !dimsOk && <span className="error-text small">{t("newMap.sizeTooBig", { width: dims.width, max: tallestFor(dims.width) })}</span>}
                </div>
              )}
            </>
          )}
        </>
      )}

      {at === "summary" && (
        <>
          <h3>{t("newMap.summary")}</h3>
          <dl className="summary">
            <dt>{t("newMap.sumName")}</dt>
            <dd>{called}</dd>
            <dt>{t("newMap.sumKind")}</dt>
            <dd>
              {sourceLabel} <small className="muted">{source !== "current" && source !== "other" ? t("newMap.looksLike", { map: like }) : ""}</small>
            </dd>
            <dt>{t("newMap.sumTiles")}</dt>
            <dd>{own ? t("ownMaps.group.sum", { name: group.title }) : t("newMap.tiles.game")}</dd>
            <dt>{t("newMap.sumStart")}</dt>
            <dd>
              {start === "copy" ? t("newMap.start.copy", { map: like }) : t("newMap.start.empty")}
              {dims && (
                <small className="muted">
                  {" "}
                  · {dims.width}×{dims.height}
                </small>
              )}
            </dd>
          </dl>
          <p className="muted small">{t("newMap.summaryHelp")}</p>
          <ErrorBox error={error} />
        </>
      )}
    </Wizard>
  );
}
