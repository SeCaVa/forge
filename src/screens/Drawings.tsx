import { useEffect, useMemo, useState } from "react";
import { api, type DrawingsView, type GameData, type MineDrawn, type Subject, type TrainerMaterial } from "../lib/api";
import { backTakes, heroPart, subjectKey, subjectName, type Names } from "../lib/drawings";
import { placeName } from "../lib/places";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import { Playing, scaleFor } from "../components/PixelEditor";
import type { Look } from "../components/useLoops";
import { t } from "../i18n";

interface Props {
  root: string;
  /** `null` while it is being read. */
  view: DrawingsView | null;
  /** How the things that move by themselves do it, by sprite. */
  loops: Record<string, Look>;
  data: GameData | null;
  onDraw: () => void;
  onOpen: (subject: Subject) => void;
  /** To say how a Pokémon moves; without one, it is asked which. */
  onMotion: (species: string | null) => void;
  /** To make something that moves by itself, or to change one of the person's: its drawings or its pace. */
  onLoop: (editing?: MineDrawn, at?: "draw" | "pace") => void;
  /** To put one of those on a map. */
  onPut: (id: string) => void;
  /** Something has been taken away, given back or has another name. */
  onChanged: () => void;
}

const NAME_MAX = 30;

/** What the person has drawn, in words. */
export function drawingsLine(view: DrawingsView): string {
  const [mine, changed] = [view.mine.length, view.changed.length];
  const parts = [
    mine > 0 && t(mine === 1 ? "journey.drawingsMineOne" : "journey.drawingsMine", { n: mine }),
    changed > 0 && t(changed === 1 ? "journey.drawingsChangedOne" : "journey.drawingsChanged", { n: changed }),
  ].filter((p): p is string => !!p);
  if (parts.length === 0) return t("journey.original");
  return t("journey.drawingsList", { list: parts.length === 1 ? parts[0] : t("journey.coverAnd", { list: parts[0], last: parts[1] }) });
}

const subjectOf = (m: MineDrawn): Subject => ({ kind: m.kind === "trainer" ? "trainer" : "person", id: m.id });

/** Everything the person has drawn for the game, and the way to draw something more. */
export default function Drawings({ root, view, loops, data, onDraw, onOpen, onMotion, onLoop, onPut, onChanged }: Props) {
  const [looks, setLooks] = useState<Record<string, string>>({});
  const [material, setMaterial] = useState<TrainerMaterial | null>(null);
  const [naming, setNaming] = useState<{ id: string; name: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  // How each one looks by now: they may have just been drawn.
  useEffect(() => {
    if (!view) return;
    const all = [...view.mine.map(subjectOf), ...view.changed];
    if (all.length === 0) return setLooks({});
    let live = true;
    api
      .drawingPictures(root, all)
      .then((list) => live && setLooks(Object.fromEntries(list.flatMap((p, i) => (p ? [[subjectKey(all[i]), p]] : [])))))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, view]);

  // The names of the trainers are only needed when one of them is on the list.
  const trainers = !!view?.changed.some((s) => s.kind === "trainer" && !heroPart(s, view));
  useEffect(() => {
    if (!trainers || material) return;
    let live = true;
    api
      .trainerMaterial(root)
      .then((m) => live && setMaterial(m))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, trainers, material]);

  const names: Names = useMemo(() => ({ sprites: data?.sprites ?? [], species: data?.species ?? [], items: data?.items ?? [], trainers: material?.kit.pics ?? [], backdrops: view?.backdrops ?? [] }), [data, material, view]);

  if (!view || !data) return <p className="muted mons">{t("journey.loading")}</p>;

  const act = async (what: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await what();
      onChanged();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const rename = () => {
    const who = naming && view.mine.find((m) => m.id === naming.id);
    if (!who || !naming) return;
    const name = naming.name.trim();
    setNaming(null);
    if (name && name !== who.name) void act(() => api.renameDrawing(root, who.kind, who.id, name));
  };
  const remove = async (m: MineDrawn) => {
    if (await confirmAsk(t("drawings.removeAsk", { name: m.name }))) await act(() => api.removeDrawing(root, m.kind, m.id));
  };
  const giveBack = async (s: Subject, name: string) => {
    let takes = "";
    setError(null);
    try {
      takes = backTakes(s, await api.openDrawing(root, s), names);
    } catch {
      // One that cannot be opened can still go back.
    }
    if (await confirmAsk([t("drawings.originalAsk", { name }), takes].filter(Boolean).join("\n\n"))) await act(() => api.giveBackDrawing(root, s));
  };

  const look = (s: Subject, moving = false) => {
    const loop = moving && s.kind === "person" ? loops[s.id] : undefined;
    if (loop)
      return (
        <span className="drawn-look">
          <Playing drawing={loop.drawing} move={loop.move} scale={scaleFor(loop.drawing, [96, 96])} />
        </span>
      );
    const src = looks[subjectKey(s)];
    return <span className="drawn-look">{src && <img className="pixel" src={src} alt="" />}</span>;
  };
  const nothing = view.mine.length === 0 && view.changed.length === 0;

  return (
    <section className="mons drawings">
      <header>
        <div>
          <p className="lead">{t(!nothing ? "drawings.intro" : view.berries.length > 0 ? "drawings.introEmpty" : "drawings.introEmptyNoBerries")}</p>
        </div>
        <div className="actions">
          <button className="primary" id="draw-new" onClick={onDraw}>
            + {t("drawings.add")}
          </button>
          <button id="motion-new" onClick={() => onMotion(null)}>
            {t("motion.new")}
          </button>
          <button id="loop-new" disabled={!view.available || view.room_people === 0} onClick={() => onLoop()}>
            {t("loop.add")}
          </button>
        </div>
      </header>
      {!view.available && <p className="warn-text">{t("drawings.missing")}</p>}
      <ErrorBox error={error} />

      {view.follow !== null && (
        <label className="follow-ask" id="drawings-follow">
          <input type="checkbox" checked={view.follow} disabled={busy} onChange={(e) => void act(() => api.setFollow(root, e.target.checked))} />
          <span>
            <strong>{t("drawings.follow")}</strong>
            <small className="muted">{t("drawings.followHelp")}</small>
          </span>
        </label>
      )}

      <h3>{t("drawings.mine")}</h3>
      {view.mine.length === 0 && <p className="muted">{t("drawings.mineNone")}</p>}
      <ul className="mon-list">
        {view.mine.map((m) => (
          <li key={m.id} data-mine={m.id}>
            {look(subjectOf(m), !!m.moving)}
            <div>
              {naming?.id === m.id ? (
                <form
                  className="row"
                  onSubmit={(e) => {
                    e.preventDefault();
                    rename();
                  }}
                >
                  <input autoFocus maxLength={NAME_MAX} aria-label={t("drawings.rename")} value={naming.name} onChange={(e) => setNaming({ ...naming, name: e.target.value })} onKeyDown={(e) => e.key === "Escape" && setNaming(null)} />
                  <button className="small primary" disabled={naming.name.trim() === ""}>
                    {t("drawings.keepName")}
                  </button>
                </form>
              ) : (
                <h3>{m.name}</h3>
              )}
              <p className="muted small">{t(m.moving?.poses === 1 ? "drawings.kind.still" : `drawings.kind.${m.kind}`)}</p>
              <p className="small" title={m.maps.map(placeName).join("\n")}>
                {m.maps.length === 0 ? t(`drawings.unused.${m.kind}`) : m.maps.length === 1 ? t("drawings.usedOne", { map: placeName(m.maps[0]) }) : t("drawings.used", { n: m.maps.length })}
              </p>
            </div>
            <div className="actions">
              <button disabled={busy} onClick={() => (m.moving ? onLoop(m, "draw") : onOpen(subjectOf(m)))}>
                {t("drawings.draw")}
              </button>
              {m.moving && (
                <>
                  <button disabled={busy} data-pace={m.id} onClick={() => onLoop(m, "pace")}>
                    {t("loop.edit")}
                  </button>
                  <button disabled={busy} data-put={m.id} onClick={() => onPut(m.id)}>
                    {t("loop.put")}
                  </button>
                </>
              )}
              <button className="ghost" disabled={busy} onClick={() => setNaming({ id: m.id, name: m.name })}>
                {t("drawings.rename")}
              </button>
              <button className="ghost danger" disabled={busy} onClick={() => void remove(m)}>
                {t("drawings.remove")}
              </button>
            </div>
          </li>
        ))}
      </ul>

      <h3>{t("drawings.changed")}</h3>
      {view.changed.length === 0 && <p className="muted">{t("drawings.changedNone")}</p>}
      <ul className="mon-list">
        {view.changed.map((s) => {
          const name = subjectName(s, view, names);
          return (
            <li key={subjectKey(s)} data-changed={subjectKey(s)}>
              {look(s)}
              <div>
                <h3>{name}</h3>
              </div>
              <div className="actions">
                <button disabled={busy} onClick={() => onOpen(s)}>
                  {t("drawings.redraw")}
                </button>
                {s.kind === "pokemon" && (s.which === "battle" || s.which === "female") && (
                  <button disabled={busy} data-motion={s.id} onClick={() => onMotion(s.id)}>
                    {t("motion.open")}
                  </button>
                )}
                <button className="ghost" disabled={busy} onClick={() => void giveBack(s, name)}>
                  {t("drawings.original")}
                </button>
              </div>
            </li>
          );
        })}
      </ul>
      <p className="muted small">{t("drawings.monsNote")}</p>
    </section>
  );
}
