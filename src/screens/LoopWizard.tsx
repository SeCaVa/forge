import { useEffect, useMemo, useRef, useState } from "react";
import { api, type DrawingsView, type GameData, type MineDrawn, type MonBeat, type OpenedSheet } from "../lib/api";
import { floorOf, fromSheet, moveNames, poseNames, toSheet } from "../lib/drawings";
import { beatsFrom, beatsOf, COUNTS, LOOP_SIZES, plays, repaced, stepsOf, unseen, USUAL, withCount } from "../lib/loops";
import { sameBeats } from "../lib/motion";
import { sameDrawing, type Drawing } from "../lib/pixels";
import { enterPicks, finder } from "../lib/search";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import PaceAsk, { CountAsk } from "../components/PaceAsk";
import PixelEditor, { Playing, PosePicture, scaleFor } from "../components/PixelEditor";
import Wizard from "../components/Wizard";
import { useBring } from "../components/useBring";
import { t } from "../i18n";

type Step = "from" | "size" | "count" | "draw" | "pace" | "name";

interface Props {
  root: string;
  data: GameData;
  view: DrawingsView;
  /** Pictures of what stands on the maps, by sprite. */
  pictures: Record<string, string>;
  /** One of the person's that is changed, instead of a new one. */
  editing?: MineDrawn;
  /** What is going to be changed of it. */
  at?: "draw" | "pace";
  onClose: () => void;
  /** Told each time it is saved, and whether it is a new one; the window stays open on its last screen. */
  onSaved: (id: string, made: boolean) => void;
  /** On to a map with it. Without it, that is where it was asked from. */
  onPut?: (id: string) => void;
}

const NAME_MAX = 30;
const PICTURES = 400;
/** What is chosen to start from nothing. */
const BLANK = "";
/** What a new one has until it is said: enough to see it move, and not much to draw. */
const COUNT = 4;

const painted = (d: Drawing) => d.poses.some((p) => p.some((c) => c !== 0));

/** «Una cosa que se mueve»: what it starts from, how many drawings it has, each of them, and at what pace they go. */
export default function LoopWizard({ root, data, view, pictures, editing, at: first, onClose, onSaved, onPut }: Props) {
  const had = editing?.moving;
  const [from, setFrom] = useState<string | null>(null);
  const [size, setSize] = useState(LOOP_SIZES[0].size);
  const [query, setQuery] = useState("");
  const [count, setCount] = useState(had?.poses ?? COUNT);
  const [beats, setBeats] = useState<MonBeat[]>(() => had?.beats ?? beatsOf(COUNT, USUAL));
  /** What was opened, and what it was asked for with: another answer asks again. */
  const [loaded, setLoaded] = useState<{ key: string; opened: OpenedSheet; was: Drawing } | null>(null);
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  /** How many times the sheet has been put again with another number of drawings. */
  const [sheets, setSheets] = useState(0);
  const [notes, setNotes] = useState<string[]>([]);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);

  const steps: Step[] = editing ? ["count", "draw", "pace"] : ["from", ...(from === BLANK ? (["size"] as const) : []), "count", "draw", "pace", "name"];
  // One drawing alone has no pace.
  if (count === 1) steps.splice(steps.indexOf("pace"), 1);
  const [at, setAt] = useState(() => (first ? Math.max(0, steps.indexOf(first)) : 0));
  const step = steps[Math.min(at, steps.length - 1)];
  const key = editing ? editing.id : `${from}:${from ? "" : size.join("x")}`;
  const ready = loaded?.key === key ? loaded : null;
  const typed = name.trim();
  const about = editing?.name ?? typed;

  const needed = !!editing || step === "draw";
  useEffect(() => {
    if (!needed || ready) return;
    let live = true;
    setDrawing(null);
    setNotes([]);
    setError(null);
    (editing ? api.openDrawing(root, { kind: "person", id: editing.id }) : api.startThing(root, from || null, size))
      .then((opened) => {
        if (!live) return;
        const was = withCount(fromSheet(opened.sheet), count);
        setLoaded({ key, opened, was });
        setDrawing(was);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root, needed, key, ready]);

  // Also when another answer has been given meanwhile and it is not of the one that is asked for any more.
  const changed = !!loaded && !!drawing && !sameDrawing(loaded.was, drawing);
  const paced = !!had && !(count === had.poses && sameBeats(beats, had.beats));
  const { input, image, out, strip } = useBring({ opened: ready?.opened ?? null, floor: (now, pose) => (ready ? floorOf(now, pose, ready.opened) : null), name: about, onNotes: setNotes, onError: setError });

  /** The pace each drawing had while it was being made: undoing what was brought gives it back too. */
  const paces = useRef(new WeakMap<Drawing, MonBeat[]>());
  /** What was just brought says how long each picture is seen. */
  const times = useRef<MonBeat[] | null>(null);
  useEffect(() => {
    if (step === "draw" && drawing) paces.current.set(drawing, beats);
    // Only as the sheet is put: from then on each one is told when it is drawn.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step, ready, sheets]);
  const drawn = (d: Drawing) => {
    const n = d.poses.length;
    const now = paces.current.get(d) ?? times.current ?? (plays(beats, n) ? beats : repaced(beats, count, n));
    times.current = null;
    paces.current.set(d, now);
    setDrawing(d);
    setCount(n);
    setBeats(now);
    setError(null);
  };

  /** Another number of drawings, with the ones there are and at the same pace. */
  const having = (n: number) => {
    setDrawing((d) => d && withCount(d, n));
    // They are not something drawn: with nothing else there is nothing to lose.
    setLoaded((l) => l && { ...l, was: withCount(l.was, n) });
    setBeats((b) => repaced(b, drawing?.poses.length ?? count, n));
    setSheets((s) => s + 1);
  };

  const goOn: Record<Step, boolean> = {
    from: from !== null,
    size: true,
    count: true,
    draw: !!ready && !!drawing && painted(drawing),
    pace: !!drawing && unseen(beats, count).length === 0,
    name: typed !== "" && [...typed].length <= NAME_MAX,
  };

  const keep = async () => {
    if (!ready || !drawing) return;
    setBusy(true);
    setError(null);
    try {
      const sheet = toSheet(drawing, []);
      if (editing) await api.saveThing(root, editing.id, sheet, beats);
      const made = editing ? null : await api.newThing(root, typed, sheet, beats);
      const id = made && "id" in made ? made.id : editing!.id;
      setDone(id);
      onSaved(id, !editing);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = async () => {
    setError(null);
    // Another answer opens another drawing, and there is only one sheet.
    if (steps[at + 1] === "draw" && changed && !ready && !(await confirmAsk(t("drawWizard.otherAsk")))) return;
    if (step === "count" && drawing && ready && count !== drawing.poses.length) {
      // Fewer drawings: the last ones go, and with them what had been drawn there.
      const kept = drawing.poses[count - 1];
      const lost = drawing.poses.slice(count).some((p) => p.some((c, i) => c !== 0 && c !== kept?.[i]));
      if (lost && !(await confirmAsk(t(count === 1 ? "loop.count.lostOne" : "loop.count.lost", { n: count })))) return;
      having(count);
    } else if (step === "count" && !(drawing && ready)) setBeats((b) => (plays(b, count) ? b : beatsOf(count, USUAL)));
    if (at >= steps.length - 1) return void keep();
    setQuery("");
    setAt(at + 1);
  };

  const move = useMemo(() => ({ name: t("loop.seen"), steps: stepsOf(beats) }), [beats]);
  const title = t(about && (editing || done) ? "loop.titleOf" : "loop.title", { name: about });

  if (done && drawing) {
    return (
      <Wizard
        guide="loop"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {onPut && (
              <button className={editing ? "" : "primary"} id="loop-put" onClick={() => onPut(done)}>
                {t("loop.put")}
              </button>
            )}
            <button className={editing || !onPut ? "primary" : ""} onClick={onClose}>
              {t("drawWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t(editing ? "drawWizard.done" : "drawWizard.doneNew", { name: about })}</div>
        <div className="drawn-seen">
          <Playing drawing={drawing} move={move} scale={scaleFor(drawing, [192, 192])} />
        </div>
        <p>{t(editing ? "drawWizard.doneNote.old" : onPut ? (count === 1 ? "drawWizard.doneNote.stillThing" : "drawWizard.doneNote.thing") : "drawWizard.doneNote.picked")}</p>
      </Wizard>
    );
  }

  const seeds = () => {
    const [can, walks] = [new Set(view.seeds), new Set(view.walkers)];
    const found = finder(query);
    const fit = data.sprites.filter((s) => can.has(s.id) && found(s.name, undefined, s.id));
    // The things go first: hardly anybody begins one from a person.
    const all = [...fit.filter((s) => !walks.has(s.id)), ...fit.filter((s) => walks.has(s.id))];
    const blank = query.trim() ? [] : [{ id: BLANK, name: t("drawWizard.from.blank") }];
    return (
      <>
        <input id="draw-search" data-browse autoFocus placeholder={t("picker.search")} value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={enterPicks(query, all[0]?.id, from ?? "", setFrom)} />
        <div className="pick-grid look-grid">
          {[...blank, ...all.slice(0, PICTURES)].map((x) => (
            <button key={x.id} className={x.id === from ? "active" : ""} data-pick={x.id} title={x.name} onClick={() => setFrom(x.id)}>
              {pictures[x.id] ? <img className="pixel" src={pictures[x.id]} alt="" /> : <span className="no-picture" aria-hidden />}
              <span>{x.name}</span>
            </button>
          ))}
        </div>
        {all.length === 0 && <p className="muted small">{t("drawWizard.who.nobody")}</p>}
      </>
    );
  };

  return (
    <Wizard
      guide="loop"
      title={title}
      step={at}
      total={steps.length}
      wide={step === "draw" ? "sheet" : step === "pace" ? "extra" : true}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={at < steps.length - 1 ? undefined : t(editing ? "drawWizard.save" : "drawWizard.create")}
      nextDisabled={!goOn[step]}
      busy={busy}
      unsaved={changed || paced}
    >
      {step === "from" && (
        <>
          <h3>{t("drawWizard.from.ask")}</h3>
          <p className="muted small">{t("loop.from")}</p>
          {seeds()}
        </>
      )}

      {step === "size" && (
        <>
          <h3>{t("drawWizard.size.ask")}</h3>
          <div className="choices loop-sizes">
            {LOOP_SIZES.map((s) => (
              <button key={s.key} className={size[0] === s.size[0] && size[1] === s.size[1] ? "choice active" : "choice"} data-size={s.key} onClick={() => setSize(s.size)}>
                <SizeFigure size={s.size} />
                <strong>{t(`loop.size.${s.key}`)}</strong>
                <small className="muted">{t(`loop.size.${s.key}Help`)}</small>
              </button>
            ))}
          </div>
          <p className="muted small">{t("loop.sizeNote")}</p>
        </>
      )}

      {step === "count" && <CountAsk count={count} onChange={setCount} />}

      {step === "draw" && (
        <>
          <div className="draw-head">
            <h3>{t("drawWizard.draw.ask")}</h3>
          </div>
          {notes.map((x) => (
            <p key={x} className="draw-note small">
              {x}
            </p>
          ))}
          <ErrorBox error={error} />
          {ready && drawing ? (
            <PixelEditor
              key={`${key}:${sheets}`}
              drawing={drawing}
              onChange={drawn}
              poses={drawing.poses.length > 1 ? drawing.poses.map((_, n) => t("loop.nth", { n: n + 1 })) : poseNames(ready.opened.poses)}
              moves={drawing.poses.length > 1 ? [move] : moveNames([])}
              groups={drawing.poses.map(() => "loop")}
              strip={strip}
              grow={COUNTS.length}
              onTimes={(ms) => (times.current = beatsFrom(ms))}
              bring={[image, ...out]}
            />
          ) : (
            !error && <p className="muted">{t("drawWizard.loading")}</p>
          )}
          {input}
        </>
      )}

      {step === "pace" && (drawing ? <PaceAsk drawing={drawing} beats={beats} onChange={setBeats} /> : !error && <p className="muted">{t("drawWizard.loading")}</p>)}

      {step === "name" && (
        <>
          <h3>{t("drawWizard.name.ask")}</h3>
          <p className="muted small">{t("drawWizard.name.help")}</p>
          <div className="person-name">
            {drawing && <PosePicture drawing={drawing} pose={drawing.poses[0]} scale={scaleFor(drawing, [64, 64])} />}
            <input id="draw-name" autoFocus maxLength={NAME_MAX} placeholder={t("loop.namePlaceholder")} value={name} onChange={(e) => setName(e.target.value)} />
          </div>
        </>
      )}

      {step !== "draw" && <ErrorBox error={error} />}
    </Wizard>
  );
}

/** How big it is next to somebody, over the tiles of the ground. */
function SizeFigure({ size: [w, h] }: { size: [number, number] }) {
  const [wide, high] = [96, 64];
  const left = Math.floor((wide - 16 - w) / 2);
  return (
    <svg className="loop-size" viewBox={`0 0 ${wide} ${high}`} aria-hidden>
      {Array.from({ length: (wide / 16) * (high / 16) }, (_, n) => {
        const [x, y] = [n % (wide / 16), Math.floor(n / (wide / 16))];
        return <rect key={n} x={x * 16} y={y * 16} width="16" height="16" fill={(x + y) % 2 ? "#cfe6bb" : "#dcefcb"} />;
      })}
      <rect x={left} y={high - h} width={w} height={h} rx="3" fill="#4aa3a2" />
      <g transform={`translate(${wide - 16} ${high - 24})`} fill="#5b6472">
        <circle cx="8" cy="6" r="5" />
        <rect x="3" y="11" width="10" height="12" rx="3" />
      </g>
    </svg>
  );
}
