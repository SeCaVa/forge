import { useCallback, useEffect, useState } from "react";
import { api, type Backdrop, type BackdropsView, type ClassesView, type MapEntry, type OwnClass, type WordsView } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import type { Start } from "../lib/drawings";
import { placeName } from "../lib/places";
import { wordsChanged, wordsLine } from "../lib/words";
import BackdropWizard, { WhereList } from "./BackdropWizard";
import ClassWizard from "./ClassWizard";
import { Stage, type StageIs } from "./Journey";
import WordsWizard from "./WordsWizard";
import { t } from "../i18n";
import { quoted } from "../lib/format";

interface Props extends StageIs {
  root: string;
  maps: MapEntry[];
  /** Something has been drawn in the window of the drawings: another number each time. */
  drawn: unknown;
  onDraw: (start: Start) => void;
  /** There is something more to draw, or something less. */
  onChanged: () => void;
  onError: (e: unknown) => void;
}

type Open = { kind: "words" } | { kind: "backdrop"; editing: Backdrop | null } | { kind: "class"; editing: OwnClass | null };

/** The stage «Tu mundo»: what its things are called, its own kinds of trainer and what is seen behind the battles. */
export default function World({ root, n, state, onMine, maps, drawn, onDraw, onChanged, onError }: Props) {
  const [words, setWords] = useState<WordsView | null>(null);
  const [backdrops, setBackdrops] = useState<BackdropsView | null>(null);
  const [classes, setClasses] = useState<ClassesView | null>(null);
  /** What the kinds of the game are called, once one of the person's own has the music of one of them. */
  const [known, setKnown] = useState<Record<string, string>>({});
  const [pictures, setPictures] = useState<Record<string, string>>({});
  const [open, setOpen] = useState<Open | null>(null);
  const [busy, setBusy] = useState(false);

  const readWords = useCallback(() => api.readWords(root).then(setWords).catch(onError), [root, onError]);
  const readClasses = useCallback(async () => {
    try {
      const view = await api.readClasses(root);
      setClasses(view);
      if (view.classes.some((c) => c.like)) setKnown(Object.fromEntries((await api.trainerMaterial(root)).kit.classes.map((c) => [c.id, c.name])));
    } catch (e) {
      onError(e);
    }
  }, [root, onError]);
  const readBackdrops = useCallback(async () => {
    try {
      const view = await api.readBackdrops(root);
      setBackdrops(view);
      const looks = await api.drawingPictures(root, view.backdrops.map((b) => ({ kind: "backdrop", id: b.id })));
      setPictures(Object.fromEntries(view.backdrops.flatMap((b, i) => (looks[i] ? [[b.id, looks[i]!]] : []))));
    } catch (e) {
      onError(e);
    }
  }, [root, onError]);
  useEffect(() => void readWords(), [readWords]);
  useEffect(() => void readClasses(), [readClasses]);
  useEffect(() => void readBackdrops(), [readBackdrops, drawn]);
  const close = () => setOpen(null);

  const remove = async (what: "backdrops" | "classes", one: { id: string; name: string }) => {
    if (!(await confirmAsk(t(`mundo.${what}.removeAsk`, { name: one.name })))) return;
    setBusy(true);
    try {
      if (what === "classes") {
        await api.removeClass(root, one.id);
        return await readClasses();
      }
      await api.removeBackdrop(root, one.id);
      await readBackdrops();
      onChanged();
    } catch (e) {
      onError(e);
    } finally {
      setBusy(false);
    }
  };

  const mine = backdrops?.backdrops ?? [];
  const kinds = classes?.classes ?? [];
  const something = words && (wordsChanged(words) || kinds.length > 0 || mine.length > 0);
  useEffect(() => {
    if (something !== null) onMine(something);
  }, [something, onMine]);
  const line = (what: "backdrops" | "classes", n: number) => n > 0 && t(`mundo.${what}.${n === 1 ? "lineOne" : "line"}`, { n });
  const now = [words && wordsLine(words), line("classes", kinds.length), line("backdrops", mine.length)].filter(Boolean).join(" ");
  return (
    <Stage
      n={n}
      state={state}
      id="world"
      now={words ? now : t("journey.loading")}
      more={
        (mine.length > 0 || kinds.length > 0) && (
          <ul className="mon-list mundo-mine">
            {kinds.map((c) => (
              <li key={c.id} data-class={c.id}>
                <div />
                <div>
                  <h3>{c.name}</h3>
                  <p className="muted small">{t("mundo.classes.said", { money: t(`mundo.classes.money.${c.money}`).toLowerCase(), music: c.like ? quoted(known[c.like] ?? "…") : t("mundo.classes.music.any").toLowerCase() })}</p>
                  <p className="muted small">{c.maps.length === 0 ? t("mundo.classes.unused") : c.maps.length === 1 ? t("mundo.classes.usedOne", { map: placeName(c.maps[0]) }) : t("mundo.classes.used", { n: c.maps.length })}</p>
                </div>
                <div className="actions">
                  <button className="small" disabled={busy} onClick={() => setOpen({ kind: "class", editing: { id: c.id, name: c.name, money: c.money, like: c.like } })}>
                    {t("mundo.change")}
                  </button>
                  <button className="small ghost danger" disabled={busy || c.maps.length > 0} title={c.maps.length > 0 ? t("errors.class_used") : undefined} onClick={() => void remove("classes", c)}>
                    {t("mundo.remove")}
                  </button>
                </div>
              </li>
            ))}
            {mine.map((b) => (
              <li key={b.id} data-backdrop={b.id}>
                {pictures[b.id] ? <img className="pixel mundo-thumb" src={pictures[b.id]} alt="" /> : <span className="mundo-thumb" aria-hidden />}
                <div>
                  <h3>{b.name}</h3>
                  <WhereList spots={b.spots} />
                </div>
                <div className="actions">
                  <button className="small" disabled={busy} onClick={() => onDraw({ kind: "subject", subject: { kind: "backdrop", id: b.id } })}>
                    {t("mundo.backdrops.retouch")}
                  </button>
                  <button className="small" disabled={busy} onClick={() => setOpen({ kind: "backdrop", editing: b })}>
                    {t("mundo.change")}
                  </button>
                  <button className="small ghost danger" disabled={busy} onClick={() => void remove("backdrops", b)}>
                    {t("mundo.remove")}
                  </button>
                </div>
              </li>
            ))}
          </ul>
        )
      }
    >
      <button className="primary" id="open-words" onClick={() => setOpen({ kind: "words" })} disabled={!words?.available}>
        {t("mundo.openWords")}
      </button>
      <button id="open-class" onClick={() => setOpen({ kind: "class", editing: null })} disabled={!classes?.available || classes.room === 0}>
        {t("mundo.openClass")}
      </button>
      <button id="open-backdrop" onClick={() => setOpen({ kind: "backdrop", editing: null })} disabled={!backdrops?.available || backdrops.room === 0}>
        {t("mundo.openBackdrop")}
      </button>
      <button id="open-world-drawings" onClick={() => onDraw({ kind: "films", what: "world" })} disabled={!drawn}>
        {t("mundo.openDrawings")}
      </button>
      {open?.kind === "words" && words && <WordsWizard root={root} view={words} onClose={close} onSaved={() => void readWords()} />}
      {open?.kind === "class" && classes && <ClassWizard root={root} editing={open.editing} letters={classes.name_length} onClose={close} onSaved={() => void readClasses()} />}
      {open?.kind === "backdrop" && backdrops && (
        <BackdropWizard
          root={root}
          view={backdrops}
          editing={open.editing}
          maps={maps}
          onClose={close}
          onSaved={() => {
            void readBackdrops();
            onChanged();
          }}
          onDraw={(subject) => {
            close();
            onDraw({ kind: "subject", subject });
          }}
        />
      )}
    </Stage>
  );
}
