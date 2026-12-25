import { useEffect, useRef, useState } from "react";
import { api, type Backdrop, type BackdropsView, type Ground, type MapEntry, type OpenedSheet, type Sheet, type Subject } from "../lib/api";
import { groundName, losers, NAME_MAX, NOWHERE, spotsOf, whereLines, type Where } from "../lib/backdrops";
import { fromSheet } from "../lib/drawings";
import { asPng } from "../lib/image";
import { placeName } from "../lib/places";
import { OneAsk, TickAsk } from "../components/Asks";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import { PosePicture } from "../components/PixelEditor";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  view: BackdropsView;
  /** The one to change, or `null` for a new one. */
  editing: Backdrop | null;
  maps: MapEntry[];
  onClose: () => void;
  onSaved: () => void;
  /** To draw it point by point. */
  onDraw: (subject: Subject) => void;
}

/** Where its drawing comes from. `same`: the one it has. */
type From = "same" | "image" | "game" | "blank";
type Step = "name" | "from" | "again" | "grounds" | "places" | "look";
type Seen = Partial<Record<Ground, Sheet>>;

/** What is seen of it in a battle, with the box where the battle is told under it. */
export function BackdropPicture({ sheet, scale = 1 }: { sheet: Sheet; scale?: number }) {
  const drawing = fromSheet(sheet);
  return <PosePicture drawing={drawing} pose={drawing.poses[0]} scale={scale} className="mundo-backdrop" />;
}

/** «Un fondo de combate»: its drawing, and in which battles it comes out. */
export default function BackdropWizard({ root, view, editing, maps, onClose, onSaved, onDraw }: Props) {
  const [at, setAt] = useState(0);
  const [name, setName] = useState(editing?.name ?? "");
  const [from, setFrom] = useState<From>(editing ? "same" : "image");
  const [image, setImage] = useState<{ sheet: Sheet; notes: string[] } | null>(null);
  const [ground, setGround] = useState<Ground | null>(null);
  /** How the game has each of the grounds, and the one that is being changed. */
  const [seen, setSeen] = useState<Seen>({});
  const [had, setHad] = useState<OpenedSheet | null>(null);
  const [blank, setBlank] = useState<Sheet | null>(null);
  const [again, setAgain] = useState<"keep" | "change">(editing ? "keep" : "change");
  const [where, setWhere] = useState<Where>(NOWHERE);
  const [everywhere, setEverywhere] = useState<"all" | "some">("all");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<Backdrop | null>(null);
  const file = useRef<HTMLInputElement>(null);

  const steps: Step[] = ["name", "from", ...(editing ? (["again"] as const) : []), ...(again === "change" ? (["grounds", "places"] as const) : []), "look"];
  const step = steps[Math.min(at, steps.length - 1)];
  const spots = again === "keep" && editing ? editing.spots : spotsOf({ ...where, places: everywhere === "all" ? [] : where.places });
  const sheet = from === "image" ? (image?.sheet ?? null) : from === "game" ? ((ground && seen[ground]) ?? null) : from === "blank" ? blank : (had?.sheet ?? null);

  useEffect(() => {
    if (editing) api.openDrawing(root, { kind: "backdrop", id: editing.id }).then(setHad).catch(setError);
  }, [root, editing]);
  // One after the other: all of them at once would keep the machine busy for nothing if another answer is given.
  useEffect(() => {
    if (step !== "from" || (from !== "game" && from !== "blank")) return;
    let live = true;
    const read = async () => {
      if (from === "blank") return void (blank ?? setBlank((await api.startBackdrop(root, null)).sheet));
      for (const g of view.grounds) {
        if (!live) return;
        if (seen[g]) continue;
        const { sheet } = await api.startBackdrop(root, g);
        if (live) setSeen((all) => ({ ...all, [g]: sheet }));
      }
    };
    read().catch((e) => live && setError(e));
    return () => {
      live = false;
    };
    // What has been seen already is only there to not ask for it twice.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root, step, from]);

  const bring = async (picked: File | undefined) => {
    if (!picked) return;
    setBusy(true);
    setError(null);
    try {
      const got = await api.backdropFromImage(await asPng(picked, { big: "drawing_image_big", bad: "drawing_image_bad" }));
      const n = got.notes;
      setImage({
        sheet: got.sheet,
        notes: [n.smaller && "smaller", n.fewer_colours && "fewer", n.fewer_squares && "squares"].filter((k): k is string => !!k).map((k) => t(`drawWizard.notes.${k}`)),
      });
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = async () => {
    setError(null);
    if (step !== "look") return setAt(at + 1);
    setBusy(true);
    try {
      const { backdrop } = await api.saveBackdrop(root, { id: editing?.id ?? "", name: name.trim(), spots }, from === "same" ? null : sheet);
      onSaved();
      setDone(backdrop);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t(editing ? "mundo.backdrops.titleEdit" : "mundo.backdrops.titleNew");
  if (done) {
    return (
      <Wizard
        guide="backdrop"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            <button id="backdrop-draw" onClick={() => onDraw({ kind: "backdrop", id: done.id })}>
              {t("mundo.backdrops.retouch")}
            </button>
            <button className="primary" onClick={onClose}>
              {t("mundo.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("mundo.backdrops.done", { name: done.name })}</div>
        {sheet && <BackdropPicture sheet={sheet} scale={2} />}
        <p>{t("mundo.backdrops.doneHelp")}</p>
      </Wizard>
    );
  }

  const goOn: Record<Step, boolean> = {
    name: name.trim() !== "" && [...name.trim()].length <= NAME_MAX,
    from: !!sheet,
    again: true,
    grounds: true,
    places: everywhere === "all" || where.places.length > 0,
    look: true,
  };
  const lost = losers(spots, view.backdrops.filter((b) => b.id !== editing?.id));

  return (
    <Wizard guide="backdrop" title={title} step={at} total={steps.length} wide onClose={onClose} onBack={at > 0 ? () => setAt(at - 1) : undefined} onNext={next} nextLabel={step === "look" ? t("mundo.save") : undefined} nextDisabled={!goOn[step]} busy={busy}>
      {step === "name" && (
        <>
          <h3>{t("mundo.backdrops.name.ask")}</h3>
          <p className="muted small">{t("mundo.backdrops.name.help")}</p>
          <input id="backdrop-name" autoFocus maxLength={NAME_MAX} aria-label={t("mundo.backdrops.name.ask")} placeholder={t("mundo.backdrops.name.placeholder")} value={name} onChange={(e) => setName(e.target.value)} />
        </>
      )}

      {step === "from" && (
        <>
          <h3>{t("mundo.backdrops.from.ask")}</h3>
          <OneAsk<From>
            value={from}
            onPick={(f) => {
              setError(null);
              setFrom(f);
            }}
            list={(editing ? (["same", "image", "game"] as const) : (["image", "game", "blank"] as const)).map((id) => ({ id, name: t(`mundo.backdrops.from.${id}`), help: t(`mundo.backdrops.from.${id}Help`) }))}
          />
          {from === "image" && (
            <>
              <button id="backdrop-pick" className={image ? "" : "primary"} disabled={busy} onClick={() => file.current?.click()}>
                {t(image ? "mundo.backdrops.from.other" : "mundo.backdrops.from.pick")}
              </button>
              <input
                ref={file}
                className="file-hidden"
                id="backdrop-image"
                data-browse
                type="file"
                accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
                onChange={(e) => {
                  void bring(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              {image?.notes.map((n) => (
                <p key={n} className="draw-note small">
                  {n}
                </p>
              ))}
            </>
          )}
          {from === "game" ? (
            <div className="part-grid films">
              {view.grounds.map((g) => (
                <button key={g} className={g === ground ? "active" : ""} data-ground={g} disabled={!seen[g]} onClick={() => setGround(g)}>
                  {seen[g] ? <BackdropPicture sheet={seen[g]!} scale={0.75} /> : <span className="no-picture" aria-hidden />}
                  <strong>{capital(groundName(g))}</strong>
                </button>
              ))}
            </div>
          ) : (
            sheet && <BackdropPicture sheet={sheet} scale={2} />
          )}
        </>
      )}

      {step === "again" && editing && (
        <>
          <h3>{t("mundo.backdrops.again.ask")}</h3>
          <WhereList spots={editing.spots} />
          <OneAsk value={again} onPick={setAgain} list={(["keep", "change"] as const).map((id) => ({ id, name: t(`mundo.backdrops.again.${id}`) }))} />
        </>
      )}

      {step === "grounds" && (
        <>
          <h3>{t("mundo.backdrops.grounds.ask")}</h3>
          <p className="muted small">{t("mundo.backdrops.grounds.help")}</p>
          <TickAsk<Ground> value={where.grounds} onChange={(grounds) => setWhere({ ...where, grounds })} list={view.grounds.map((id) => ({ id, name: capital(groundName(id)), help: t(`mundo.backdrops.groundHelp.${id}`) }))} />
        </>
      )}

      {step === "places" && (
        <>
          <h3>{t("mundo.backdrops.places.ask")}</h3>
          <OneAsk value={everywhere} onPick={setEverywhere} list={(["all", "some"] as const).map((id) => ({ id, name: t(`mundo.backdrops.places.${id}`), help: t(`mundo.backdrops.places.${id}Help`) }))} />
          {everywhere === "some" && (
            <>
              <div className="row">
                {where.places.map((map) => (
                  <button key={map} className="small active" data-chosen={map} title={t("mundo.backdrops.places.remove")} onClick={() => setWhere({ ...where, places: where.places.filter((m) => m !== map) })}>
                    {placeName(map)} ✕
                  </button>
                ))}
                {where.places.length === 0 && <span className="muted small">{t("mundo.backdrops.places.pick")}</span>}
              </div>
              <MapPick short maps={maps} value="" onPick={(map) => setWhere({ ...where, places: where.places.includes(map) ? where.places : [...where.places, map] })} />
            </>
          )}
        </>
      )}

      {step === "look" && (
        <>
          <h3>{t("mundo.backdrops.look.ask", { name: name.trim() })}</h3>
          {sheet && <BackdropPicture sheet={sheet} scale={2} />}
          <WhereList spots={spots} />
          {lost.length > 0 && <p className="warn-text small">{t(lost.length === 1 ? "mundo.backdrops.look.lostOne" : "mundo.backdrops.look.lost", { list: lost.join(", ") })}</p>}
          <p className="muted small">{t("mundo.backdrops.look.help")}</p>
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function WhereList({ spots }: { spots: Backdrop["spots"] }) {
  if (spots.length === 0) return <p className="muted small">{t("mundo.backdrops.where.none")}</p>;
  return (
    <ul className="mundo-list small">
      {whereLines(spots).map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  );
}
