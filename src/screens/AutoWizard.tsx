import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type MapView, type Project } from "../lib/api";
import { happensToSteps, personId, personName, type Auto, type Happens, type Issue, type Npc, type Step as SceneStep, type Tile } from "../scene/model";
import { whatLine } from "../components/AutoList";
import ErrorBox from "../components/ErrorBox";
import NeedsField, { condOf, needsOf } from "../components/NeedsField";
import TalkField from "../components/TalkField";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import { told, useTextCheck, type Told } from "../components/useChecked";
import { ground } from "../lib/tiles";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import { issueText } from "../lib/issues";
import { tGame } from "../lib/tongue";

/** What happens: one of the usual things, or a scene made block by block. */
export type AutoKind = Happens["kind"] | "blocks";

export type Step = "when" | "tiles" | "name" | "does" | "needs" | "words" | "heroName" | "extra" | "once" | "summary";

const KINDS: { kind: AutoKind; icon: string }[] = [
  { kind: "tell", icon: "💬" },
  { kind: "hero", icon: "🧑" },
  { kind: "stop", icon: "🚧" },
  { kind: "blocks", icon: "🧩" },
];
const NAME_MAX = 30;
const TEXTS_MAX = 5;
/** Tiles one scene can start on: what the check of the scenes takes. */
export const TILES_MAX = 256;
/** Width of an answer of the menu, in the game's pixels: what the check of the scenes takes. */
const ANSWER_WIDTH = 120;

interface Props {
  project: Project;
  /** The place where it happens. */
  map: string;
  /** What already happens by itself in that place. */
  autos: Auto[];
  /** The people of the place, to see them on the map. */
  people: Npc[];
  /** Pictures of the people, by sprite. */
  pictures: Record<string, string>;
  data: GameData | null;
  /** The marks the author's scenes put. */
  marks: string[];
  /** One of that place that is being changed instead of added. */
  editing?: Auto;
  /** Something the check found wrong in the one being changed: the wizard opens where it is mended. */
  fix?: Issue;
  onClose: () => void;
  /** Told when it is saved, with what the check of the scenes found; the wizard stays open on its last screen. */
  onSaved: (map: string, auto: Auto, issues: Issue[]) => void;
  /** The person wants to go on block by block. */
  onBlocks: (map: string, auto: string) => void;
}

/** The step where a problem of a scene made step by step is mended. `null`: nowhere in particular. */
export function stepOfAutoIssue(issue: Pick<Issue, "step" | "code">): Step | null {
  if (["auto_no_tiles", "auto_tiles_many", "auto_outside", "auto_same_tile"].includes(issue.code)) return "tiles";
  if (issue.code === "stop_needs_tiles") return "when";
  const where = issue.step ?? "";
  if (where === "needs") return "needs";
  if (/^texts(\.\d+)?$/.test(where) || where === "ask" || where === "text") return "words";
  if (/^(before|after)\.\d+$/.test(where)) return "extra";
  return null;
}

const same = (a: Tile, b: Tile) => a.x === b.x && a.y === b.y;

/**
 * What a click on a tile does to the tiles a scene starts on: one of its own goes, a free one is added, and
 * one that another scene starts on is left alone (`theirs` says whose it is).
 */
export function clicked(tiles: Tile[], taken: (Tile & { auto: Auto })[], c: Tile): { tiles: Tile[]; theirs: Auto | null } {
  if (tiles.some((x) => same(x, c))) return { tiles: tiles.filter((x) => !same(x, c)), theirs: null };
  const theirs = taken.find((o) => same(o, c))?.auto ?? null;
  return { tiles: theirs ? tiles : [...tiles, { x: c.x, y: c.y }], theirs };
}

/** One of the two answers of «¿eres chico o chica?»: it has to fit in the game's menu and be written with its letters. */
function AnswerField({ root, id, label, value, onChange, onTold }: { root: string; id: string; label: string; value: string; onChange: (v: string) => void; onTold: (id: string, state: Told) => void }) {
  const typed = value.trim();
  const { found, settled } = useTextCheck(root, typed);
  const bad = found?.bad_char;
  const wide = found !== null && found.width > ANSWER_WIDTH;
  const state = typed === "" ? "wrong" : told(settled, !!bad || wide);

  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => onTold(id, state), [id, state]);
  // An answer that goes away has no problems left.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => () => onTold(id, "fine"), [id]);

  return (
    <label className="answer-field">
      {label}
      <input id={id} maxLength={40} value={value} onChange={(e) => onChange(e.target.value)} />
      {typed === "" && <span className="error-text small">{t("autoWizard.hero.answerEmpty")}</span>}
      {bad && <span className="error-text small">{t("text.bad", { c: bad })}</span>}
      {!bad && wide && <span className="error-text small">{t("autoWizard.hero.answerLong")}</span>}
    </label>
  );
}

/** Messages told one after another: each is typed as it is read, with the game's boxes next to it. */
function Messages({
  root,
  id,
  texts,
  least,
  one,
  add,
  onChange,
  onTold,
}: {
  root: string;
  id: string;
  texts: string[];
  /** How many there have to be: none can be left when it is 0. */
  least: number;
  /** What a single message is called. */
  one: string;
  add: string;
  onChange: (texts: string[]) => void;
  onTold: (id: string, state: Told) => void;
}) {
  return (
    <>
      <div className="say-list">
        {texts.map((text, i) => (
          <TalkField
            key={i}
            root={root}
            id={`${id}-${i}`}
            label={texts.length === 1 ? one : t("personWizard.sayN", { n: i + 1 })}
            value={text}
            autoFocus={i === 0 && least > 0}
            onChange={(v) => onChange(texts.map((x, j) => (j === i ? v : x)))}
            onTold={onTold}
            extra={
              texts.length > least ? (
                <button className="small ghost" onClick={() => onChange(texts.filter((_, j) => j !== i))}>
                  {t("personWizard.sayRemove")}
                </button>
              ) : undefined
            }
          />
        ))}
      </div>
      {texts.length < TEXTS_MAX && (
        <div>
          <button className="small" id={`${id}-add`} onClick={() => onChange([...texts, ""])}>
            + {add}
          </button>
        </div>
      )}
    </>
  );
}

/** «Algo que pasa solo»: when a scene starts with nobody being spoken to, and what happens in it. */
export default function AutoWizard({ project, map, autos, people, pictures, data, marks, editing: had, fix, onClose, onSaved, onBlocks }: Props) {
  const root = project.root;
  const editing = had !== undefined;
  const hadDoes = had?.does ?? null;
  const sample = (key: string) => tGame(`autoWizard.sample.${key}`);
  const others = useMemo(() => autos.filter((a) => a.id !== had?.id), [autos, had?.id]);
  const arriving = others.find((a) => a.when.kind === "arrive");

  const [view, setView] = useState<MapView | null>(null);
  const [when, setWhen] = useState<"arrive" | "tiles">(had?.when.kind ?? (arriving ? "tiles" : "arrive"));
  const [tiles, setTiles] = useState<Tile[]>(had?.when.kind === "tiles" ? had.when.tiles : []);
  /** The scene that already starts on the tile clicked last, when one does. */
  const [takenBy, setTakenBy] = useState<Auto | null>(null);
  const [name, setName] = useState(had ? personName(had) : "");
  const [kind, setKind] = useState<AutoKind>(hadDoes?.kind ?? (had ? "blocks" : "tell"));
  const [once, setOnce] = useState(had?.once ?? true);

  const [texts, setTexts] = useState<string[]>(hadDoes?.kind === "tell" && hadDoes.texts.length > 0 ? hadDoes.texts : [sample("tell")]);
  const hero = hadDoes?.kind === "hero" ? hadDoes : null;
  const [before, setBefore] = useState<string[]>(hero?.before ?? []);
  const [ask, setAsk] = useState(hero?.ask ?? sample("ask"));
  const [boy, setBoy] = useState(hero?.boy ?? sample("boy"));
  const [girl, setGirl] = useState(hero?.girl ?? sample("girl"));
  const [askName, setAskName] = useState(hero?.name ?? true);
  const [after, setAfter] = useState<string[]>(hero?.after ?? [sample("after")]);

  const stop = hadDoes?.kind === "stop" ? hadDoes : null;
  const [needs, setNeeds] = useState(() => needsOf(stop?.needs ?? null));
  const [stopText, setStopText] = useState(stop?.text ?? tGame("cosas.sample.stop"));

  const [states, setStates] = useState<Record<string, Told>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ auto: Auto; issues: Issue[] } | null>(null);

  const steps: Step[] = [
    "when",
    ...(when === "tiles" ? (["tiles"] as Step[]) : []),
    "name",
    "does",
    ...(kind === "stop" ? (["needs"] as Step[]) : []),
    ...(kind !== "blocks" ? (["words"] as Step[]) : []),
    ...(kind === "hero" ? (["heroName", "extra"] as Step[]) : []),
    ...(when === "tiles" && kind !== "stop" ? (["once"] as Step[]) : []),
    "summary",
  ];
  // Changing one starts at what happens in it, or where something has to be mended.
  const [at, setAt] = useState(() => {
    if (!editing) return 0;
    const mend = fix ? stepOfAutoIssue(fix) : null;
    return steps.indexOf(mend && steps.includes(mend) ? mend : "does");
  });
  const step = steps[Math.min(at, steps.length - 1)];

  useEffect(() => {
    if (view?.name === map) return;
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        // Tiles kept from before the map was made smaller are not on it any more.
        setTiles((list) => list.filter((c) => c.x >= 0 && c.y >= 0 && c.x < v.width && c.y < v.height));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, view?.name]);

  /** Where the other scenes of the place start, each tile with the scene it belongs to. */
  const taken = useMemo(() => others.flatMap((a) => (a.when.kind === "tiles" ? a.when.tiles.map((c) => ({ x: c.x, y: c.y, auto: a })) : [])), [others]);
  const grounds = view ? tiles.map((c) => ground(view, c)) : [];

  const click = (c: Cell) => {
    const now = clicked(tiles, taken, c);
    setTakenBy(now.theirs);
    setTiles(now.tiles);
  };
  // A file changed by hand can bring a tile that another scene starts on too, or one that is not on the map.
  const clash = taken.find((o) => tiles.some((c) => same(o, c)))?.auto ?? null;
  const outside = view !== null && had?.when.kind === "tiles" && had.when.tiles.some((c) => c.x < 0 || c.y < 0 || c.x >= view.width || c.y >= view.height);

  const typedName = name.trim();
  /** What is said in a step: any of it that is known to be wrong, or still being looked at. */
  const some = (state: Told, prefix: string) => Object.entries(states).some(([id, s]) => s === state && id.startsWith(prefix));
  const words = `${kind}-`;
  // It turns the player back: with nobody walking there is nothing to turn.
  const wayless = kind === "stop" && when === "arrive";
  const ready: Record<Step, boolean> = {
    when: true,
    tiles: view?.name === map && tiles.length > 0 && tiles.length <= TILES_MAX && !clash,
    name: typedName !== "" && [...typedName].length <= NAME_MAX,
    does: !wayless,
    needs: data !== null && condOf(needs) !== null,
    words: !some("wrong", words),
    heroName: true,
    extra: !some("wrong", "extra-"),
    once: true,
    summary: true,
  };

  const report = (id: string, state: Told) => setStates((s) => ((s[id] ?? "fine") === state ? s : { ...s, [id]: state }));
  const kept = (list: string[]) => list.map((s) => s.trim()).filter((s) => s !== "");

  const does = (): Happens | null => {
    switch (kind) {
      case "tell":
        return { kind, texts: kept(texts) };
      case "hero":
        return { kind, before: kept(before), ask: ask.trim(), boy: boy.trim(), girl: girl.trim(), name: askName, after: kept(after) };
      case "stop": {
        const asked = condOf(needs);
        return asked && { kind, needs: asked, text: stopText.trim() };
      }
      case "blocks":
        return null;
    }
  };

  /** The blocks it keeps: the ones it had, or the usual thing it did turned into blocks. */
  const blocks = (): SceneStep[] => {
    if (kind !== "blocks") return had?.scene ?? [];
    if (had && had.scene.length > 0) return had.scene;
    if (hadDoes) return happensToSteps(hadDoes);
    return [{ type: "say", speaker: null, text: sample("tell") }];
  };

  const made = (id: string): Auto => ({
    id,
    name: typedName,
    when: when === "arrive" ? { kind: "arrive" } : { kind: "tiles", tiles },
    // On arriving it is always once.
    once: when === "arrive" ? true : kind === "stop" ? false : once,
    does: does(),
    scene: blocks(),
  });

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      // The file may have changed since the wizard opened: the scene goes into what is there now.
      const scenes = await api.readScenes(root, map);
      const list = scenes.autos ?? [];
      const auto = made(had?.id ?? personId(typedName, list.map((a) => a.id), "escena"));
      await api.saveScenes(root, map, { ...scenes, autos: had ? list.map((a) => (a.id === had.id ? auto : a)) : [...list, auto] });
      // Saved already: a check that fails is told, but the scene is there.
      let found: Issue[] = [];
      try {
        found = await api.checkScenes(root);
      } catch (e) {
        setError(e);
      }
      onSaved(map, auto, found);
      setDone({ auto, issues: found.filter((i) => i.map === map && i.auto === auto.id) });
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

  const title = t(editing ? "autoWizard.titleEdit" : "autoWizard.title", { name: had ? personName(had) : "" });

  if (done) {
    const mustFix = done.issues.some((i) => i.stops);
    return (
      <Wizard
        guide="alone"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {kind === "blocks" && (
              <button className="primary" onClick={() => onBlocks(map, done.auto.id)}>
                🧩 {t("autoWizard.openBlocks")}
              </button>
            )}
            <button className={kind === "blocks" ? "" : "primary"} onClick={onClose}>
              {t("autoWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t(editing ? "autoWizard.doneEdit" : "autoWizard.done", { name: personName(done.auto), map: placeName(map) })}</div>
        {done.issues.length > 0 && (
          <div className={`banner ${mustFix ? "error" : "warn"}`} role="alert">
            <strong>{t(mustFix ? "autoWizard.doneIssues" : "build.scenesOdd")}</strong>
            <ul className="issues">
              {done.issues.map((i, n) => (
                <li key={n}>{issueText(i)}</li>
              ))}
            </ul>
          </div>
        )}
        <p className="muted small">{t(kind === "blocks" ? "autoWizard.doneBlocks" : "autoWizard.doneNote")}</p>
        {kind === "hero" && <p className="muted small">{t("autoWizard.heroStart")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  return (
    <Wizard
      guide="alone"
      title={title}
      step={at}
      total={steps.length}
      wide={step === "tiles" || step === "words" || step === "extra" || step === "summary" ? "extra" : true}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t(editing ? "autoWizard.saveEdit" : "autoWizard.save") : undefined}
      nextDisabled={!ready[step]}
      checking={(step === "words" && some("checking", words)) || (step === "extra" && some("checking", "extra-"))}
      busy={busy}
    >
      {step === "when" && (
        <>
          <h3>{t("autoWizard.askWhen", { map: placeName(map) })}</h3>
          <p className="muted small">{t("autoWizard.whenHelp")}</p>
          <div className="choices">
            <button className={when === "arrive" ? "choice active" : "choice"} data-when="arrive" onClick={() => setWhen("arrive")}>
              <strong>🚪 {t("autoWizard.when.arrive")}</strong>
              <small className="muted">{t("autoWizard.when.arriveHelp")}</small>
            </button>
            <button className={when === "tiles" ? "choice active" : "choice"} data-when="tiles" onClick={() => setWhen("tiles")}>
              <strong>👣 {t("autoWizard.when.tiles")}</strong>
              <small className="muted">{t("autoWizard.when.tilesHelp")}</small>
            </button>
          </div>
          {when === "arrive" && arriving && <div className="banner warn">{t("autoWizard.arriveTaken", { name: personName(arriving) })}</div>}
        </>
      )}

      {step === "tiles" &&
        (view?.name === map ? (
          <>
            <h3>{t("autoWizard.askTiles", { map: placeName(map) })}</h3>
            <p className="muted small">{t("autoWizard.tilesHelp")}</p>
            <TilePicker
              key={view.name}
              plain
              view={view}
              value={null}
              marks={tiles}
              onPick={click}
              people={people.map((n) => ({ x: n.x, y: n.y, title: personName(n), image: pictures[n.sprite] }))}
              others={taken.map((o) => ({ x: o.x, y: o.y, title: t("project.autoHere", { name: personName(o.auto) }) }))}
            />
            <div className="row tiles-count">
              <span id="tiles-count">{tiles.length === 0 ? t("autoWizard.tilesNone") : tiles.length === 1 ? t("autoWizard.tilesOne") : t("autoWizard.tilesCount", { n: tiles.length })}</span>
              {tiles.length > 0 && (
                <button
                  className="small ghost"
                  id="tiles-clear"
                  onClick={() => {
                    setTiles([]);
                    setTakenBy(null);
                  }}
                >
                  {t("autoWizard.tilesClear")}
                </button>
              )}
            </div>
            {takenBy && <div className="banner error">{t("autoWizard.tileTaken", { name: personName(takenBy) })}</div>}
            {clash && !takenBy && <div className="banner error">{t("autoWizard.tilesClash", { name: personName(clash) })}</div>}
            {outside && <div className="banner warn">{t("autoWizard.tilesOutside")}</div>}
            {tiles.length > TILES_MAX && <div className="banner error">{t("autoWizard.tilesMany", { max: TILES_MAX })}</div>}
            {grounds.includes("wall") && <div className="banner warn">{t("autoWizard.tilesBlocked")}</div>}
            {grounds.includes("water") && <div className="banner warn">{t("autoWizard.tilesWater")}</div>}
          </>
        ) : (
          <p className="muted">{t("newMap.loading")}</p>
        ))}

      {step === "name" && (
        <>
          <h3>{t("autoWizard.askName")}</h3>
          <p className="muted small">{t("autoWizard.nameHelp")}</p>
          <input
            id="auto-name"
            autoFocus
            maxLength={NAME_MAX}
            placeholder={t("autoWizard.namePlaceholder")}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </>
      )}

      {step === "does" && (
        <>
          <h3>{t("autoWizard.askDoes", { name: typedName })}</h3>
          <div className="choices">
            {KINDS.map(({ kind: k, icon }) => (
              <button key={k} className={kind === k ? "choice active" : "choice"} data-kind={k} onClick={() => setKind(k)}>
                <strong>
                  {icon} {t(k === "stop" ? "cosas.auto.stop" : `autoWizard.does.${k}`)}
                </strong>
                <small className="muted">{t(k === "stop" ? "cosas.auto.stopHelp" : `autoWizard.does.${k}Help`)}</small>
              </button>
            ))}
          </div>
          {wayless && <div className="banner error">{t("cosas.auto.stopTiles")}</div>}
        </>
      )}

      {step === "needs" && data && (
        <>
          <h3>{t("cosas.needs.ask")}</h3>
          <NeedsField root={root} data={data} needs={needs} onChange={setNeeds} marks={marks} onError={setError} />
        </>
      )}

      {step === "words" && kind === "stop" && (
        <>
          <h3>{t("cosas.auto.askWords")}</h3>
          <p className="muted small">{t("cosas.auto.wordsHelp")}</p>
          <TalkField root={root} id="stop-text" label={t("cosas.auto.words")} value={stopText} autoFocus onChange={setStopText} onTold={report} />
        </>
      )}

      {step === "words" && kind === "tell" && (
        <>
          <h3>{t("autoWizard.askTell")}</h3>
          <p className="muted small">{t("autoWizard.tellHelp")}</p>
          <Messages root={root} id="tell" texts={texts} least={1} one={t("autoWizard.tellOne")} add={t("personWizard.sayAdd")} onChange={setTexts} onTold={report} />
        </>
      )}

      {step === "words" && kind === "hero" && (
        <>
          <h3>{t("autoWizard.askHero")}</h3>
          <p className="muted small">{t("autoWizard.heroHelp")}</p>
          <TalkField root={root} id="hero-ask" label={t("autoWizard.hero.ask")} value={ask} autoFocus onChange={setAsk} onTold={report} />
          <div className="row answers">
            <AnswerField root={root} id="hero-boy" label={t("autoWizard.hero.boy")} value={boy} onChange={setBoy} onTold={report} />
            <AnswerField root={root} id="hero-girl" label={t("autoWizard.hero.girl")} value={girl} onChange={setGirl} onTold={report} />
          </div>
        </>
      )}

      {step === "heroName" && (
        <>
          <h3>{t("autoWizard.askHeroName")}</h3>
          <div className="choices">
            <button className={askName ? "choice active" : "choice"} data-name="yes" onClick={() => setAskName(true)}>
              <strong>⌨️ {t("autoWizard.hero.name")}</strong>
              <small className="muted">{t("autoWizard.hero.nameHelp")}</small>
            </button>
            <button className={!askName ? "choice active" : "choice"} data-name="no" onClick={() => setAskName(false)}>
              <strong>{t("autoWizard.hero.noName")}</strong>
              <small className="muted">{t("autoWizard.hero.noNameHelp")}</small>
            </button>
          </div>
        </>
      )}

      {step === "extra" && (
        <>
          <h3>{t("autoWizard.askHeroExtra")}</h3>
          <p className="muted small">{t("autoWizard.heroExtraHelp")}</p>
          <h4>{t("autoWizard.hero.before")}</h4>
          <p className="muted small">{t("autoWizard.hero.beforeHelp")}</p>
          <Messages root={root} id="extra-before" texts={before} least={0} one={t("autoWizard.tellOne")} add={t("autoWizard.extraAdd")} onChange={setBefore} onTold={report} />
          <h4>{t("autoWizard.hero.after")}</h4>
          <p className="muted small">{t("autoWizard.hero.afterHelp")}</p>
          <Messages root={root} id="extra-after" texts={after} least={0} one={t("autoWizard.tellOne")} add={t("autoWizard.extraAdd")} onChange={setAfter} onTold={report} />
        </>
      )}

      {step === "once" && (
        <>
          <h3>{t("autoWizard.askOnce")}</h3>
          <div className="choices">
            <button className={once ? "choice active" : "choice"} data-once="once" onClick={() => setOnce(true)}>
              <strong>{t("autoWizard.once.once")}</strong>
              <small className="muted">{t("autoWizard.once.onceHelp")}</small>
            </button>
            <button className={!once ? "choice active" : "choice"} data-once="always" onClick={() => setOnce(false)}>
              <strong>{t("autoWizard.once.always")}</strong>
              <small className="muted">{t("autoWizard.once.alwaysHelp")}</small>
            </button>
          </div>
        </>
      )}

      {step === "summary" && (
        <>
          <h3>{t(editing ? "autoWizard.summaryEdit" : "autoWizard.summary")}</h3>
          <div className="with-preview">
            <dl className="summary">
              <dt>{t("autoWizard.sumName")}</dt>
              <dd>{typedName}</dd>
              <dt>{t("autoWizard.sumWhere")}</dt>
              <dd>{placeName(map)}</dd>
              <dt>{t("autoWizard.sumWhen")}</dt>
              <dd>{when === "arrive" ? t("autoWizard.sumWhenArrive") : tiles.length === 1 ? t("autoWizard.sumWhenTilesOne") : t("autoWizard.sumWhenTiles", { n: tiles.length })}</dd>
              {when === "tiles" && (
                <>
                  <dt>{t("autoWizard.sumOnce")}</dt>
                  <dd>{t(once && kind !== "stop" ? "autoWizard.once.once" : "autoWizard.once.always")}</dd>
                </>
              )}
              <dt>{t("autoWizard.sumDoes")}</dt>
              <dd className="sum-what">{kind === "blocks" ? t("autoWizard.does.blocks") : whatLine({ does: does(), scene: [] }, data)}</dd>
            </dl>
            {view && (
              <figure className="map-preview start-preview">
                <div className="start-stage">
                  <img className="pixel" src={view.imagen} alt={placeName(map)} />
                  {when === "tiles" && tiles.map((c) => <span key={`${c.x},${c.y}`} className="start-dot" style={{ left: `${((c.x + 0.5) / view.width) * 100}%`, top: `${((c.y + 0.5) / view.height) * 100}%` }} />)}
                </div>
              </figure>
            )}
          </div>
          {kind === "hero" && <div className="banner info">{t("autoWizard.heroStart")}</div>}
          <p className="muted small">{t("autoWizard.noteTest")}</p>
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
