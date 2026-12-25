import { Fragment, useEffect, useRef, useState } from "react";
import { api, type MenuScreen, type Menus, type MenusView, type MenuWord, type Project, type TextSpeed, type When } from "../lib/api";
import { bagName, changedParts, COLOURS, improvable, partly, partsOf, plainMenus, tight, unwritten, USUAL, type MenuPart } from "../lib/menus";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { told, useChecked, useTextCheck, type Told } from "../components/useChecked";
import { language, t } from "../i18n";
import MenusTones from "./MenusTones";

interface Props {
  project: Project;
  menus: MenusView;
  onClose: () => void;
  onSaved: (settings: Menus) => void;
}

/** What is drawn next to each question. */
const SCREENS: Record<string, MenuScreen[]> = {
  mainWords: ["first"],
  savedWords: ["first"],
  colour: ["first"],
  frame: ["first"],
  pauseWords: ["pause"],
  pokedex: ["pause"],
  pokenav: ["pause"],
  lineWords: ["options"],
  answerWords: ["options"],
  battleWords: ["battle"],
  safariWords: ["safari"],
};
const FIRST_BOTH: MenuScreen[] = ["first", "pause"];

interface FieldProps {
  root: string;
  word: MenuWord;
  value: string;
  onChange: (v: string) => void;
  onTold: (id: string, state: Told) => void;
}

/** One word of a menu: what it is for, what the person types and whether the game can take it. */
function WordField({ root, word, value, onChange, onTold }: FieldProps) {
  const typed = value.trim();
  const own = unwritten(word);
  const mine = typed !== "" && typed !== own;
  const { found, settled } = useTextCheck(root, typed);
  // Signs the game uses for its own orders are known without asking.
  const odd = /[{}\\$]/.exec(typed)?.[0];
  const bad = odd ?? found?.bad_char;
  const most = word.max_letters;
  const long = most !== null && [...typed].length > most;
  const wrong = !mine ? null : bad ? t("text.bad", { c: bad }) : long ? t("menusWizard.tooLong", { n: most }) : found && found.width > word.max_width ? t("menusWizard.tooWide") : null;
  const state = told(!mine || odd !== undefined || long || settled, wrong !== null);

  useEffect(() => onTold(word.id, state), [word.id, state, onTold]);

  return (
    <div className="word-field" data-word={word.id}>
      <div className="what">
        <label htmlFor={`word-${word.id}`}>{t(`menusWizard.words.${word.id}`)}</label>
        <span className={mine ? "tag mine" : "tag"}>{t(mine ? "menusWizard.isMine" : word.said !== null ? "menusWizard.isWorld" : "menusWizard.isOriginal")}</span>
        {mine && (
          <button className="link small" onClick={() => onChange(own)}>
            {t("menusWizard.restore")}
          </button>
        )}
      </div>
      <input id={`word-${word.id}`} value={value} maxLength={24} placeholder={own} onChange={(e) => onChange(e.target.value)} />
      {wrong && <p className="error-text small">{wrong}</p>}
    </div>
  );
}

interface ChoiceProps<T> {
  label: string;
  value: T;
  options: { value: T; text: string }[];
  onPick: (v: T) => void;
}

/** One line of the game's options: its name and the values to choose from. */
function OptionRow<T extends string | boolean>({ label, value, options, onPick }: ChoiceProps<T>) {
  return (
    <div className="option-row">
      <span className="label">{label}</span>
      <div className="seg">
        {options.map((o) => (
          <button key={String(o.value)} className={o.value === value ? "active" : ""} onClick={() => onPick(o.value)}>
            {o.text}
          </button>
        ))}
      </div>
    </div>
  );
}

/** «Menús»: the first menu, the one of the START button and the options a new game starts with, as the original game has them or the person's way. */
export default function MenusWizard({ project, menus: view, onClose, onSaved }: Props) {
  const root = project.root;
  const had = view.settings;
  const gameColour = view.backdrop ?? "#000000";
  const [at, setAt] = useState(0);
  const [how, setHow] = useState<"original" | "custom">(changedParts(view).length > 0 ? "custom" : "original");
  const [parts, setParts] = useState<MenuPart[]>(() => (changedParts(view).length > 0 ? changedParts(view) : USUAL));
  const [words, setWords] = useState<Record<string, string>>(() => Object.fromEntries(view.words.map((w) => [w.id, had.words[w.id] ?? unwritten(w)])));
  const [backdrop, setBackdrop] = useState(had.backdrop ?? gameColour);
  const [pokedex, setPokedex] = useState<When>(had.pokedex);
  const [pokenav, setPokenav] = useState<When>(had.pokenav);
  const [frame, setFrame] = useState(had.frame ?? 1);
  const [speed, setSpeed] = useState<TextSpeed>(had.text_speed ?? "mid");
  const [stereo, setStereo] = useState(had.stereo);
  const [battleSet, setBattleSet] = useState(had.battle_set);
  const [noScene, setNoScene] = useState(had.no_battle_scene);
  const [tints, setTints] = useState(had.tints);
  const [frames, setFrames] = useState<string[]>([]);
  const [shown, setShown] = useState<Partial<Record<MenuScreen, string>>>({});
  const [states, setStates] = useState<Record<string, Told>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  const report = useRef((id: string, state: Told) => setStates((s) => (s[id] === state ? s : { ...s, [id]: state }))).current;

  const custom = how === "custom";
  const safari = view.words.some((w) => w.group === "safari");
  const has = (p: MenuPart) => parts.includes(p);
  const steps = !custom
    ? ["how", "summary"]
    : ["how", "what", ...(has("first") ? ["mainWords", "savedWords", "colour"] : []), ...(has("pause") ? ["pauseWords", "pokedex", ...(view.pokenav ? ["pokenav"] : [])] : []), ...(has("options") ? ["frame", "options"] : []), ...(has("screen") ? ["lineWords", "answerWords"] : []), ...(has("battle") ? ["battleWords", ...(safari ? ["safariWords"] : [])] : []), ...(has("tones") ? ["tones"] : []), "summary"];
  const step = steps[Math.min(at, steps.length - 1)];

  /** What would be kept: only what is not as the game has it, and of a part that is not ticked, what it had. */
  const mine: Menus = custom
    ? partly(view, parts, {
        format: had.format,
        words: Object.fromEntries(view.words.filter((w) => !["", unwritten(w)].includes(words[w.id].trim())).map((w) => [w.id, words[w.id].trim()])),
        backdrop: backdrop.toLowerCase() === gameColour ? null : backdrop.toLowerCase(),
        pokedex,
        pokenav,
        frame: frame === 1 ? null : frame,
        text_speed: speed === "mid" ? null : speed,
        stereo,
        battle_set: battleSet,
        no_battle_scene: noScene,
        tints,
      })
    : plainMenus(had.format);
  const draft = JSON.stringify(mine);

  useEffect(() => {
    api.menuFrames(root).then(setFrames).catch(setError);
  }, [root]);

  // The menus as the game would draw them, a moment after each change.
  const wanted = SCREENS[step] ?? (step === "summary" ? [...FIRST_BOTH, ...changedParts(view, mine).flatMap((p): MenuScreen[] => (p === "screen" ? ["options"] : p === "battle" ? ["battle"] : []))] : []);
  const wantedKey = wanted.join();
  useEffect(() => {
    if (wantedKey === "") return;
    let live = true;
    const timer = setTimeout(() => {
      for (const which of wantedKey.split(",") as MenuScreen[]) {
        api
          .menuPreview(root, JSON.parse(draft) as Menus, which)
          .then((picture) => live && setShown((s) => ({ ...s, [which]: picture })))
          .catch((e) => live && setError(e));
      }
    }, 150);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [root, draft, wantedKey]);

  const wordsOf = (group: MenuWord["group"], only?: string[]) => view.words.filter((w) => w.group === group && (!only || only.includes(w.id)) && (w.id !== "pokenav" || view.pokenav));
  const fields = (list: MenuWord[]) => list.map((w) => <WordField key={w.id} root={root} word={w} value={words[w.id]} onChange={(v) => setWords((all) => ({ ...all, [w.id]: v }))} onTold={report} />);
  /** Fills in Spanish the words of a screen that are still as the game has them. A game already in Spanish needs no such help, and who has Forge in English does not ask for it. */
  const spanish = (list: MenuWord[]) =>
    project.base !== "castellano" &&
    language() === "es" && (
      <div className="row">
        <button className="small" onClick={() => setWords((all) => ({ ...all, ...Object.fromEntries(list.filter((w) => ["", unwritten(w)].includes(all[w.id].trim())).map((w) => [w.id, t(`menusWizard.suggest.${w.id}`)])) }))}>
          {t("menusWizard.spanish")}
        </button>
        <span className="muted small">{t("menusWizard.spanishHelp")}</span>
      </div>
    );
  /** What reads better, where the words of the game do not read well. */
  const better = (list: MenuWord[]) => {
    const worse = improvable(list, words);
    return (
      worse.length > 0 && (
        <div className="row">
          <button className="small" id="better-words" onClick={() => setWords((all) => ({ ...all, ...Object.fromEntries(worse.map((w) => [w.id, w.better ?? w.game])) }))}>
            {t("menusWizard.better")}
          </button>
          <span className="muted small">{t("menusWizard.betterHelp", { list: worse.map((w) => t("menusWizard.betterOne", { from: w.game, to: w.better ?? w.game })).join(", ") })}</span>
        </div>
      )
    );
  };
  const bag = bagName(view, words);
  const screen = (which: MenuScreen) =>
    shown[which] && (
      <figure className={`menu-preview ${which}`}>
        <img src={shown[which]} width={480} height={320} alt={t(`menusWizard.preview.${which}`)} />
        {which === "first" && <figcaption className="muted small">{t("menusWizard.preview.firstNote")}</figcaption>}
      </figure>
    );
  const stepWords: Record<string, MenuWord[]> = { mainWords: wordsOf("main"), savedWords: wordsOf("saved"), pauseWords: wordsOf("pause"), lineWords: wordsOf("lines"), answerWords: wordsOf("answers"), battleWords: wordsOf("battle"), safariWords: wordsOf("safari") };
  // The answers of a line share its room: whether they fit is only known with all of them.
  const line = useChecked(step === "answerWords" ? draft : "", async (what) => (what === "" ? [] : await api.checkMenus(root, JSON.parse(what) as Menus)));
  const crowded = tight(line.found ?? [], stepWords.answerWords);
  const when = (value: When, set: (w: When) => void, what: "pokedex" | "pokenav") => (
    <div className="choices">
      {(["story", "start", "never"] as When[]).map((w) => (
        <button key={w} className={value === w ? "choice active" : "choice"} data-when={w} onClick={() => set(w)}>
          <strong>{t(`menusWizard.when.${w}`)}</strong>
          <small className="muted">{t(`menusWizard.when.${what}.${w}`)}</small>
        </button>
      ))}
    </div>
  );

  const next = async () => {
    setError(null);
    if (step !== "summary") {
      setAt(at + 1);
      return;
    }
    setBusy(true);
    try {
      onSaved(await api.saveMenus(root, mine));
      setDone(true);
    } catch (e) {
      setError(e);
      // A word the game cannot take: back to where it is written, which says what is wrong under it.
      const word = /^\w+/.exec(String((e as { detail?: unknown })?.detail))?.[0];
      const where = steps.findIndex((s) => stepWords[s]?.some((w) => w.id === word));
      if (where >= 0) setAt(where);
    } finally {
      setBusy(false);
    }
  };

  if (done) {
    return (
      <Wizard
        guide="menus"
        title={t("menusWizard.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("menusWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("menusWizard.done")}</div>
      </Wizard>
    );
  }

  const count = (group: MenuWord["group"][]) => view.words.filter((w) => group.includes(w.group) && w.id in mine.words).length;
  const wordsLine = (n: number) => (n === 0 ? null : t(n === 1 ? "menusWizard.sumWordsOne" : "menusWizard.sumWords", { n }));
  const list = (items: (string | null | false)[]) => items.filter((i): i is string => !!i).join(", ") || t("menusWizard.sumSame");
  const changed = changedParts(view, mine);
  const toned = view.rooms.filter((r) => mine.tints[r.id]);

  return (
    <Wizard
      guide="menus"
      title={t("menusWizard.title")}
      step={at}
      total={steps.length}
      wide="extra"
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t("menusWizard.save") : undefined}
      nextDisabled={(step === "what" && parts.length === 0) || (stepWords[step]?.some((w) => states[w.id] === "wrong") ?? false) || (step === "answerWords" && crowded.length > 0)}
      checking={stepWords[step]?.some((w) => states[w.id] === "checking") || (step === "answerWords" && !line.settled)}
      busy={busy}
    >
      {step === "how" && (
        <>
          <h3>{t("menusWizard.askHow")}</h3>
          <p className="muted small">{t("menusWizard.howHelp")}</p>
          <div className="choices">
            <button className={!custom ? "choice active" : "choice"} onClick={() => setHow("original")}>
              <strong>{t("menusWizard.how.original")}</strong>
              <small className="muted">{t("menusWizard.how.originalHelp")}</small>
            </button>
            <button className={custom ? "choice active" : "choice"} onClick={() => setHow("custom")}>
              <strong>✍ {t("menusWizard.how.custom")}</strong>
              <small className="muted">{t("menusWizard.how.customHelp")}</small>
            </button>
          </div>
        </>
      )}

      {step === "what" && (
        <>
          <h3>{t("menusWizard.askWhat")}</h3>
          <p className="muted small">{t("menusWizard.whatHelp")}</p>
          <div className="choices">
            {partsOf(view).map((p) => (
              <button key={p} className={has(p) ? "choice active" : "choice"} data-part={p} aria-pressed={has(p)} onClick={() => setParts(partsOf(view).filter((q) => (q === p ? !has(q) : has(q))))}>
                <strong>
                  {has(p) ? "☑" : "☐"} {t(`menusWizard.parts.${p}`)}
                </strong>
                <small className="muted">{t(p === "pause" && !view.pokenav ? "menusWizard.parts.pauseHelpNoNav" : `menusWizard.parts.${p}Help`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "mainWords" && (
        <>
          <h3>{t("menusWizard.askMain")}</h3>
          <p className="muted small">{t("menusWizard.wordsHelp")}</p>
          {spanish(wordsOf("main"))}
          <div className="with-preview">
            <div>
              <div className="word-fields">{fields(wordsOf("main", ["continue", "new_game", "option"]))}</div>
              <details className="more-words" open={wordsOf("main", ["mystery_gift", "mystery_events"]).some((w) => w.id in mine.words)}>
                <summary className="small">{t("menusWizard.more")}</summary>
                <div className="word-fields">{fields(wordsOf("main", ["mystery_gift", "mystery_events"]))}</div>
              </details>
            </div>
            {screen("first")}
          </div>
        </>
      )}

      {step === "savedWords" && (
        <>
          <h3>{t("menusWizard.askSaved")}</h3>
          <p className="muted small">{t("menusWizard.savedHelp")}</p>
          {spanish(wordsOf("saved"))}
          <div className="with-preview">
            <div className="word-fields">{fields(wordsOf("saved"))}</div>
            {screen("first")}
          </div>
        </>
      )}

      {step === "colour" && (
        <>
          <h3>{t("menusWizard.askColour")}</h3>
          <p className="muted small">{t("menusWizard.colourHelp")}</p>
          <div className="with-preview">
            <div>
              <div className="swatches-row">
            <button className={backdrop.toLowerCase() === gameColour ? "swatch active" : "swatch"} data-colour="game" onClick={() => setBackdrop(gameColour)}>
              <i style={{ background: gameColour }} />
              {t("menusWizard.colour.game")}
            </button>
            {COLOURS.map((c) => (
              <button key={c} className={backdrop.toLowerCase() === c ? "swatch active" : "swatch"} data-colour={c} aria-label={c} onClick={() => setBackdrop(c)}>
                <i style={{ background: c }} />
              </button>
            ))}
            <label className="swatch other">
              <input type="color" value={backdrop} onChange={(e) => setBackdrop(e.target.value)} />
              {t("menusWizard.colour.other")}
            </label>
              </div>
              <p className="muted small colour-note">{t("menusWizard.colour.note")}</p>
            </div>
            {screen("first")}
          </div>
        </>
      )}

      {step === "pauseWords" && (
        <>
          <h3>{t("menusWizard.askPause")}</h3>
          <p className="muted small">{t("menusWizard.pauseHelp")}</p>
          {spanish(wordsOf("pause"))}
          <div className="with-preview">
            <div className="word-fields">{fields(wordsOf("pause"))}</div>
            {screen("pause")}
          </div>
        </>
      )}

      {step === "pokedex" && (
        <>
          <h3>{t("menusWizard.askPokedex")}</h3>
          <div className="with-preview">
            {when(pokedex, setPokedex, "pokedex")}
            {screen("pause")}
          </div>
        </>
      )}

      {step === "pokenav" && (
        <>
          <h3>{t("menusWizard.askPokenav")}</h3>
          <div className="with-preview">
            {when(pokenav, setPokenav, "pokenav")}
            {screen("pause")}
          </div>
        </>
      )}

      {step === "frame" && (
        <>
          <h3>{t("menusWizard.askFrame")}</h3>
          <p className="muted small">{t("menusWizard.frameHelp", { n: view.frames })}</p>
          <div className="with-preview">
            <div className="frame-grid">
            {frames.map((picture, i) => (
              <button key={i} className={frame === i + 1 ? "frame-pick active" : "frame-pick"} data-frame={i + 1} aria-label={t("menusWizard.frameN", { n: i + 1 })} title={t("menusWizard.frameN", { n: i + 1 })} onClick={() => setFrame(i + 1)}>
                <span className="frame-back" style={{ background: mine.backdrop ?? gameColour }}>
                  <span className="frame-sample" style={{ borderImageSource: `url(${picture})` }} />
                </span>
              </button>
            ))}
            </div>
            {screen("first")}
          </div>
        </>
      )}

      {step === "options" && (
        <>
          <h3>{t("menusWizard.askOptions")}</h3>
          <p className="muted small">{t("menusWizard.optionsHelp")}</p>
          <div className="option-rows">
            <OptionRow label={t("menusWizard.opt.speed")} value={speed} options={view.speeds.map((s) => ({ value: s, text: t(`menusWizard.speed.${s}`) }))} onPick={setSpeed} />
            <OptionRow
              label={t("menusWizard.opt.scene")}
              value={noScene}
              options={[
                { value: false, text: t("menusWizard.scene.on") },
                { value: true, text: t("menusWizard.scene.off") },
              ]}
              onPick={setNoScene}
            />
            <OptionRow
              label={t("menusWizard.opt.style")}
              value={battleSet}
              options={[
                { value: false, text: t("menusWizard.style.shift") },
                { value: true, text: t("menusWizard.style.set") },
              ]}
              onPick={setBattleSet}
            />
            <OptionRow
              label={t("menusWizard.opt.sound")}
              value={stereo}
              options={[
                { value: false, text: t("menusWizard.sound.mono") },
                { value: true, text: t("menusWizard.sound.stereo") },
              ]}
              onPick={setStereo}
            />
          </div>
          <p className="muted small">{t("menusWizard.optionsOriginal")}</p>
        </>
      )}

      {step === "lineWords" && (
        <>
          <h3>{t("menusWizard.askLines")}</h3>
          <p className="muted small">{t("menusWizard.linesHelp")}</p>
          {spanish(stepWords.lineWords)}
          {better(stepWords.lineWords)}
          <div className="with-preview">
            <div className="word-fields">{fields(stepWords.lineWords)}</div>
            {screen("options")}
          </div>
        </>
      )}

      {step === "answerWords" && (
        <>
          <h3>{t("menusWizard.askAnswers")}</h3>
          <p className="muted small">{t("menusWizard.answersHelp")}</p>
          {spanish(stepWords.answerWords)}
          {better(stepWords.answerWords)}
          {crowded.map((i) => (
            <p key={i.words[0]} className="error-text small" data-tight={i.words[0]}>
              {t("menusWizard.tight", { list: i.words.map((id) => t("menusWizard.tightOne", { word: words[id].trim() })).join(", ") })}
            </p>
          ))}
          <div className="with-preview">
            <div className="word-fields">{fields(stepWords.answerWords)}</div>
            {screen("options")}
          </div>
        </>
      )}

      {step === "battleWords" && (
        <>
          <h3>{t("menusWizard.askBattle")}</h3>
          <p className="muted small">{t("menusWizard.battleHelp")}</p>
          {spanish(stepWords.battleWords)}
          {bag && (
            <div className="row">
              <button className="small" id="same-bag" onClick={() => setWords((all) => ({ ...all, battle_bag: bag }))}>
                {t("menusWizard.sameBag", { name: bag })}
              </button>
              <span className="muted small">{t("menusWizard.sameBagHelp")}</span>
            </div>
          )}
          <div className="with-preview">
            <div className="word-fields">{fields(stepWords.battleWords)}</div>
            {screen("battle")}
          </div>
        </>
      )}

      {step === "safariWords" && (
        <>
          <h3>{t("menusWizard.askSafari")}</h3>
          <p className="muted small">{t("menusWizard.safariHelp")}</p>
          {spanish(stepWords.safariWords)}
          {better(stepWords.safariWords)}
          <div className="with-preview">
            <div className="word-fields">{fields(stepWords.safariWords)}</div>
            {screen("safari")}
          </div>
        </>
      )}

      {step === "tones" && (
        <>
          <h3>{t("menusWizard.askTones")}</h3>
          <p className="muted small">{t("menusWizard.tonesHelp")}</p>
          <MenusTones root={root} view={view} menus={mine} onChange={setTints} onError={setError} />
        </>
      )}

      {step === "summary" && (
        <>
          <h3>{t("menusWizard.summary")}</h3>
          {!custom ? (
            <p>
              {t("menusWizard.sumOriginal")} {changedParts(view).length > 0 && t("menusWizard.sumBack")}
            </p>
          ) : changed.length === 0 ? (
            <p>{t("menusWizard.sumNone")}</p>
          ) : (
            <dl className="summary">
              <dt>{t("menusWizard.parts.first")}</dt>
              <dd>{list([wordsLine(count(["main", "saved"])), mine.backdrop !== null && t("menusWizard.sumColour")])}</dd>
              <dt>{t("menusWizard.parts.pause")}</dt>
              <dd>{list([wordsLine(count(["pause"])), pokedex !== "story" && t(`menusWizard.sum.pokedex.${pokedex}`), view.pokenav && pokenav !== "story" && t(`menusWizard.sum.pokenav.${pokenav}`)])}</dd>
              <dt>{t("menusWizard.parts.options")}</dt>
              <dd>
                {list([
                  mine.frame !== null && t("menusWizard.sum.frame", { n: frame }),
                  mine.text_speed !== null && t(`menusWizard.sum.speed.${speed}`),
                  noScene && t("menusWizard.sum.noScene"),
                  battleSet && t("menusWizard.sum.set"),
                  stereo && t("menusWizard.sum.stereo"),
                ])}
              </dd>
              {partsOf(view).includes("screen") && (
                <>
                  <dt>{t("menusWizard.parts.screen")}</dt>
                  <dd>{list([wordsLine(count(["lines", "answers"]))])}</dd>
                </>
              )}
              {partsOf(view).includes("battle") && (
                <>
                  <dt>{t("menusWizard.parts.battle")}</dt>
                  <dd>{list([wordsLine(count(["battle", "safari"]))])}</dd>
                </>
              )}
              {view.rooms.length > 0 && (
                <>
                  <dt>{t("menusWizard.parts.tones")}</dt>
                  <dd>{list([toned.length > 0 && t(toned.length === view.rooms.length ? "menusWizard.sum.tonesAll" : "menusWizard.sum.tones", { list: toned.map((r) => t(`menusWizard.rooms.${r.id}`)).join(", ") })])}</dd>
                </>
              )}
            </dl>
          )}
          <div className="both-previews">
            {wanted.map((which) => (
              <Fragment key={which}>{screen(which)}</Fragment>
            ))}
          </div>
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
