import { useEffect, useState } from "react";
import { api, type Drawing, type GameData, type Looks, type MapView, type NewDrawn, type Project, type Room } from "../lib/api";
import { BALL, itemName, stands, thingAt, thingLine, thingName, THING_ICON, type ThingKind } from "../lib/things";
import { personName, type Holds, type Issue, type Npc, type Step as SceneStep, type Thing } from "../scene/model";
import ErrorBox from "../components/ErrorBox";
import Picker from "../components/Picker";
import TalkField from "../components/TalkField";
import { spriteOf } from "../components/ThingList";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import type { Told } from "../components/useChecked";
import { issueText } from "../lib/issues";
import { enterPicks, finder } from "../lib/search";
import { ground } from "../lib/tiles";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import { tGame } from "../lib/tongue";

export type Step = "spot" | "words" | "item" | "how" | "look" | "drawing" | "summary";

interface Props {
  project: Project;
  data: GameData;
  /** Pictures of what stands on the maps, by sprite. */
  pictures: Record<string, string>;
  map: string;
  /** What is being put. */
  kind: ThingKind;
  people: Npc[];
  /** What there is already in that place. */
  things: Thing[];
  /** How much more the game can remember. */
  room?: Room;
  /** One of that place that is being changed instead of put. */
  editing?: Thing;
  /** A tile chosen beforehand, by clicking on the map. */
  at?: Cell;
  /** The question it opens on, when only that is going to be changed. */
  start?: Step;
  /** Something the check found wrong in the one being changed: the wizard opens where it is mended. */
  fix?: Issue;
  onClose: () => void;
  /** Told when it is saved, with what the check of the scenes found; the wizard stays open on its last screen. */
  onSaved: (map: string, thing: Thing, issues: Issue[]) => void;
  /** The person wants to go on block by block. */
  onBlocks: (map: string, thing: string) => void;
  /** To draw something new without leaving: `made` is told what. */
  onDraw?: (make: NewDrawn, made: (id: string) => void) => void;
}

/** The step where a problem of a thing is mended. `null`: nowhere in particular. */
export function stepOfThingIssue(issue: Pick<Issue, "step" | "code">): Step | null {
  if (["thing_outside", "thing_on_person", "thing_same_tile", "thing_taken"].includes(issue.code)) return "spot";
  // With no marks left of its kind, an object can still lie the other way.
  if (issue.code === "hidden_full") return "how";
  const where: Record<string, Step> = { text: "words", item: "item", sprite: "look" };
  return where[issue.step ?? ""] ?? null;
}

/** What stops a thing from being on a tile. `null`: nothing. */
export type Clash = { by: "person" | "thing"; name: string } | { by: "game" } | null;

/** `seen`: it stands on the map, so what the game only answers with there does not get in its way. */
export function clashAt(cell: Cell, seen: boolean, people: Npc[], others: Thing[], view: Pick<MapView, "events">): Clash {
  const here = (e: Cell) => e.x === cell.x && e.y === cell.y;
  const who = people.find(here);
  if (who) return { by: "person", name: personName(who) };
  const what = others.find(here);
  if (what) return { by: "thing", name: thingName(what) };
  return !seen && view.events.some((e) => e.kind === "sign" && here(e)) ? { by: "game" } : null;
}

/** «Poner un cartel, un objeto…»: where it is, what it holds and how it is seen. */
export default function ThingWizard({ project, data, pictures, map, kind, people, things, room, editing: had, at: given, start, fix, onClose, onSaved, onBlocks, onDraw }: Props) {
  const root = project.root;
  const editing = had !== undefined;
  const others = things.filter((it) => it.id !== had?.id);
  const holds = had?.does ?? null;
  const object = holds?.kind === "item" ? holds : null;

  const [view, setView] = useState<MapView | null>(null);
  const [cell, setCell] = useState<Cell | null>(had ? { x: had.x, y: had.y } : given ? { x: given.x, y: given.y } : null);
  const [text, setText] = useState(holds?.kind === "sign" ? holds.text : tGame("cosas.sample.sign"));
  const [item, setItem] = useState(object?.item ?? "");
  const [amountText, setAmountText] = useState(String(object?.amount ?? 1));
  const [hidden, setHidden] = useState(object?.hidden ?? false);
  const [sprite, setSprite] = useState(object?.sprite ?? BALL);
  const [filter, setFilter] = useState("");
  const [looks, setLooks] = useState<Looks | null>(null);
  /** Nothing until it is chosen: `drawing` is what is proposed then. */
  const [said, setDrawing] = useState<Drawing | null>(had?.painted ? { kind: "keep" } : editing ? { kind: "bare" } : null);
  const [picking, setPicking] = useState(false);
  const [states, setStates] = useState<Record<string, Told>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ thing: Thing; issues: Issue[] } | null>(null);

  /** What the map's graphics have to draw this with. */
  const drawings = (kind === "sign" ? looks?.signs : kind === "pc" ? looks?.pcs : undefined) ?? [];
  const drawn = kind === "sign" || kind === "pc";
  const steps: Step[] = [
    "spot",
    ...(kind === "sign" ? (["words"] as Step[]) : []),
    ...(kind === "item" ? (["item", "how"] as Step[]) : []),
    ...(kind === "item" && !hidden ? (["look"] as Step[]) : []),
    ...(drawn ? (["drawing"] as Step[]) : []),
    "summary",
  ];
  const [at, setAt] = useState(() => {
    const mend = start ?? (fix ? stepOfThingIssue(fix) : null);
    if (mend && steps.includes(mend)) return steps.indexOf(mend);
    // Changing one starts at what it holds; one put on a tile of the map, too.
    return editing || given ? 1 : 0;
  });
  const step = steps[Math.min(at, steps.length - 1)];

  useEffect(() => {
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        setCell((c) => (c && c.x >= 0 && c.y >= 0 && c.x < v.width && c.y < v.height ? c : null));
        // Clicked on the map where it cannot go: that is asked first after all.
        if (given && clashAt(given, kind === "item", people, others, v)) setAt(0);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root, map]);

  useEffect(() => {
    if (!drawn) return;
    let live = true;
    api
      .thingLooks(root, map)
      .then((found) => live && setLooks(found))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, drawn]);

  const amountOk = /^\d+$/.test(amountText.trim()) && Number(amountText) >= 1 && Number(amountText) <= 99;
  const does = (): Holds | null => {
    if (kind === "sign") return { kind, text: text.trim() };
    if (kind === "pc") return { kind };
    return kind === "item" ? { kind, item, amount: Number(amountText), hidden, sprite: hidden || sprite === BALL ? null : sprite } : null;
  };
  const thing = (c: Cell): Thing => {
    const scene: SceneStep[] = had?.scene ?? (kind === "look" ? [{ type: "say", speaker: null, text: tGame("cosas.sample.look") }] : []);
    const d = does();
    return { id: had?.id ?? "", x: c.x, y: c.y, ...(d ? { does: d } : {}), ...(scene.length > 0 ? { scene } : {}) };
  };

  const seen = kind === "item" && !hidden;
  const clash = view && cell ? clashAt(cell, seen, people, others, view) : null;
  const clashText = clash && (clash.by === "game" ? t("cosas.wizard.spotGame") : t("cosas.wizard.spotTaken", { name: clash.name }));
  const spot = view && cell ? ground(view, cell) : null;
  // On something the map has already (a wall, a shelf) it can be read as it is.
  const drawing: Drawing = said ?? (drawings.length > 0 && spot === "land" ? { kind: "paint", block: drawings[0].block } : { kind: "bare" });
  const door = view && cell ? view.events.some((e) => e.kind === "warp" && e.x === cell.x && e.y === cell.y) || view.door[cell.y * view.width + cell.x] === 1 : false;
  // What it takes of the game to remember that it was taken: the ones that had it already keep it.
  const left = (hide: boolean) => (object?.hidden === hide ? 1 : 0) + ((hide ? room?.hidden : room?.marks) ?? 1);
  const full = kind === "item" && left(hidden) <= 0;

  const ready: Record<Step, boolean> = {
    spot: view !== null && cell !== null && !clash,
    words: states.sign !== "wrong",
    item: item !== "" && amountOk,
    // Hidden, it is the tile that answers: the game may have something there already.
    how: !full && !clash,
    look: sprite !== "",
    drawing: looks !== null,
    summary: cell !== null && !clash,
  };

  const report = (id: string, state: Told) => setStates((s) => ((s[id] ?? "fine") === state ? s : { ...s, [id]: state }));

  const save = async () => {
    if (!cell) return;
    setBusy(true);
    setError(null);
    try {
      const put = await api.putThing(root, map, thing(cell), drawn ? drawing : { kind: "keep" });
      // Saved already: a check that fails is told, but the thing is there.
      let found: Issue[] = [];
      try {
        found = await api.checkScenes(root);
      } catch (e) {
        setError(e);
      }
      const kept = put.scenes.things?.find((it) => it.id === put.id) ?? { ...thing(cell), id: put.id };
      onSaved(map, kept, found);
      setDone({ thing: kept, issues: found.filter((i) => i.map === map && i.thing === put.id) });
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = () => {
    setError(null);
    if (step === "summary") void save();
    else setAt(at + 1);
  };

  const title = editing ? t("cosas.wizard.titleEdit", { name: thingAt(had) }) : `${THING_ICON[kind]} ${t(`cosas.add.${kind}`)}`;

  if (done) {
    const mustFix = done.issues.some((i) => i.stops);
    return (
      <Wizard
        guide="things"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {kind === "look" && (
              <button className="primary" id="thing-blocks" onClick={() => onBlocks(map, done.thing.id)}>
                🧩 {t("personWizard.openBlocks")}
              </button>
            )}
            <button className={kind === "look" ? "" : "primary"} onClick={onClose}>
              {t("personWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t(editing ? "cosas.wizard.doneEdit" : "cosas.wizard.done", { map: placeName(map) })}</div>
        {done.issues.length > 0 && (
          <div className={`banner ${mustFix ? "error" : "warn"}`} role="alert">
            <strong>{t(mustFix ? "personWizard.doneIssues" : "build.scenesOdd")}</strong>
            <ul className="issues">
              {done.issues.map((i, n) => (
                <li key={n}>{issueText(i)}</li>
              ))}
            </ul>
          </div>
        )}
        <p className="muted small">{t(`cosas.wizard.after.${kind === "item" && hidden ? "hidden" : kind}`)}</p>
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const spriteFound = finder(filter);
  const sprites = data.sprites.filter((s) => s.id !== BALL && pictures[s.id] && spriteFound(s.name, s.english));
  const ball = data.sprites.find((s) => s.id === BALL);
  const shownSprites = ball && pictures[BALL] && spriteFound(ball.name, ball.english) ? [ball, ...sprites] : sprites;
  const chosen = drawing.kind === "paint" ? drawings.find((d) => d.block === drawing.block)?.imagen : undefined;
  /** What the chosen tile is marked with on the map. */
  const figure = seen ? pictures[spriteOf({ does: does() })] : chosen;

  return (
    <>
      <Wizard
        guide="things"
        title={title}
        step={at}
        total={steps.length}
        wide={step === "spot" || step === "words" || step === "look" || step === "summary" ? "extra" : true}
        onClose={onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t(editing ? "personWizard.saveEdit" : "personWizard.save") : undefined}
        nextDisabled={!ready[step]}
        checking={step === "words" && states.sign === "checking"}
        busy={busy}
      >
        {step === "spot" &&
          (view ? (
            <>
              <h3>{t("cosas.wizard.askSpot", { map: placeName(map) })}</h3>
              <p className="muted small">{t(`cosas.wizard.spotHelp.${kind}`)}</p>
              <TilePicker
                plain
                view={view}
                value={cell}
                onPick={setCell}
                figure={figure}
                people={[
                  ...people.map((n) => ({ x: n.x, y: n.y, title: personName(n), image: pictures[n.sprite] })),
                  ...others.filter(stands).map((it) => ({ x: it.x, y: it.y, title: thingAt(it), image: pictures[spriteOf(it)] })),
                ]}
                others={[
                  ...others.filter((it) => !stands(it)).map((it) => ({ x: it.x, y: it.y, title: thingAt(it) })),
                  ...view.events.filter((e) => e.kind === "sign" && !seen).map((e) => ({ x: e.x, y: e.y, title: t("cosas.wizard.theirs") })),
                ]}
              />
              {clash && <div className="banner error">{clashText}</div>}
              {!clash && door && <div className="banner warn">{t("cosas.wizard.spotDoor")}</div>}
              {!clash && !door && spot === "wall" && seen && <div className="banner warn">{t("cosas.wizard.spotWall")}</div>}
              {!clash && !door && spot === "water" && <div className="banner warn">{t("cosas.wizard.spotWater")}</div>}
              {!clash && !door && spot && spot !== "water" && !(spot === "wall" && seen) && <div className="banner ok">{t("cosas.wizard.spotOk")}</div>}
            </>
          ) : (
            <p className="muted">{t("newMap.loading")}</p>
          ))}

        {step === "words" && (
          <>
            <h3>{t("cosas.wizard.askWords")}</h3>
            <p className="muted small">{t("cosas.wizard.wordsHelp")}</p>
            <TalkField root={root} id="sign" label={t("cosas.wizard.words")} value={text} autoFocus onChange={setText} onTold={report} />
          </>
        )}

        {step === "item" && (
          <>
            <h3>{t("cosas.wizard.askItem")}</h3>
            <div className="row">
              <button id="pick-item" className={item ? "" : "primary"} onClick={() => setPicking(true)}>
                {item ? itemName(data, item) : t("personWizard.pickItem")}
              </button>
              <label>
                {t("personWizard.amount")} <input className="amount" inputMode="numeric" value={amountText} onChange={(e) => setAmountText(e.target.value)} />
              </label>
              {!amountOk && <span className="error-text small">{t("personWizard.amountLimit")}</span>}
            </div>
            <p className="muted small">{t("cosas.wizard.itemHelp")}</p>
          </>
        )}

        {step === "how" && (
          <>
            <h3>{t("cosas.wizard.askHow")}</h3>
            <div className="choices">
              {([false, true] as const).map((hide) => (
                <button key={String(hide)} className={hidden === hide ? "choice active" : "choice"} data-hidden={String(hide)} onClick={() => setHidden(hide)}>
                  <strong>
                    {hide ? "🔎" : "👀"} {t(hide ? "cosas.wizard.hidden" : "cosas.wizard.seen")}
                  </strong>
                  <small className="muted">{t(hide ? "cosas.wizard.hiddenHelp" : "cosas.wizard.seenHelp")}</small>
                </button>
              ))}
            </div>
            {clash && <div className="banner error">{clashText}</div>}
            {full ? <div className="banner error">{t(hidden ? "cosas.room.noHidden" : "cosas.room.none")}</div> : left(hidden) <= 30 && <p className="muted small">{t("cosas.room.left", { n: left(hidden) })}</p>}
          </>
        )}

        {step === "look" && (
          <>
            <h3>{t("cosas.wizard.askLook")}</h3>
            <p className="muted small">{t("cosas.wizard.lookHelp")}</p>
            <input data-browse autoFocus placeholder={t("picker.search")} value={filter} onChange={(e) => setFilter(e.target.value)} onKeyDown={enterPicks(filter, shownSprites[0]?.id, sprite, setSprite)} />
            <div className="pick-grid look-grid">
              {onDraw && filter.trim() === "" && (
                <button className="draw-new" id="draw-person" onClick={() => onDraw("person", setSprite)}>
                  <span className="no-picture" aria-hidden>
                    ✏
                  </span>
                  <span>{t("cosas.wizard.drawNew")}</span>
                </button>
              )}
              {shownSprites.map((s) => (
                <button key={s.id} className={s.id === sprite ? "active" : ""} data-sprite={s.id} onClick={() => setSprite(s.id)} title={s.name}>
                  <img className="pixel" src={pictures[s.id]} alt="" />
                  <span>{s.name}</span>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "drawing" && (
          <>
            <h3>{t(`cosas.wizard.askDrawing.${kind}`)}</h3>
            <p className="muted small">{t("cosas.wizard.drawingHelp")}</p>
            {looks ? (
              <div className="choices drawings-of">
                {had?.painted && (
                  <button className={drawing.kind === "keep" ? "choice active" : "choice"} data-drawing="keep" onClick={() => setDrawing({ kind: "keep" })}>
                    <strong>{t("cosas.wizard.keep")}</strong>
                    <small className="muted">{t("cosas.wizard.keepHelp")}</small>
                  </button>
                )}
                {drawings.map((d, i) => (
                  <button
                    key={d.block}
                    className={drawing.kind === "paint" && drawing.block === d.block ? "choice active" : "choice"}
                    data-drawing={d.block}
                    onClick={() => setDrawing({ kind: "paint", block: d.block })}
                  >
                    <img className="pixel" src={d.imagen} alt="" />
                    <small className="muted">{drawings.length > 1 ? t(`cosas.wizard.paintOne.${kind}`, { n: i + 1 }) : t("cosas.wizard.paint")}</small>
                  </button>
                ))}
                <button className={drawing.kind === "bare" ? "choice active" : "choice"} data-drawing="bare" onClick={() => setDrawing({ kind: "bare" })}>
                  <strong>{t("cosas.wizard.bare")}</strong>
                  <small className="muted">{t("cosas.wizard.bareHelp")}</small>
                </button>
              </div>
            ) : (
              <p className="muted">{t("newMap.loading")}</p>
            )}
            {looks && drawings.length === 0 && <div className="banner info">{t(`cosas.wizard.noDrawing.${kind}`)}</div>}
          </>
        )}

        {step === "summary" && cell && (
          <>
            <h3>{t("cosas.wizard.summary")}</h3>
            <div className="with-preview">
              <dl className="summary">
                <dt>{t("cosas.wizard.sumWhat")}</dt>
                <dd>{thingName({ does: does() })}</dd>
                <dt>{t("personWizard.sumWhere")}</dt>
                <dd>{t("cosas.wizard.sumSpot", { map: placeName(map), x: cell.x, y: cell.y })}</dd>
                {kind !== "look" && kind !== "pc" && (
                  <>
                    <dt>{t(kind === "sign" ? "cosas.wizard.sumSays" : "cosas.wizard.sumItem")}</dt>
                    <dd>{kind === "sign" ? text.trim() : thingLine(thing(cell), data)}</dd>
                  </>
                )}
                {(drawn || seen) && (
                  <>
                    <dt>{t("cosas.wizard.sumLook")}</dt>
                    <dd className="sum-who">
                      {figure && <img className="pixel" src={figure} alt="" />}
                      {seen ? (data.sprites.find((s) => s.id === sprite)?.name ?? "") : t(drawing.kind === "bare" ? "cosas.wizard.sumBare" : drawing.kind === "keep" ? "cosas.wizard.keep" : "cosas.wizard.painted")}
                    </dd>
                  </>
                )}
              </dl>
              {view && (
                <figure className="map-preview start-preview">
                  <div className="start-stage">
                    <img className="pixel" src={view.imagen} alt={placeName(map)} />
                    <span className="start-dot" style={{ left: `${((cell.x + 0.5) / view.width) * 100}%`, top: `${((cell.y + 0.5) / view.height) * 100}%` }} />
                  </div>
                </figure>
              )}
            </div>
            {clash && <div className="banner error">{clashText}</div>}
            <p className="muted small">{t(kind === "look" ? "cosas.wizard.noteLook" : "cosas.wizard.note")}</p>
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && (
        <Picker
          title={t("personWizard.pickItem")}
          items={data.items.map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value={item}
          onPick={(id) => {
            setItem(id);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}

