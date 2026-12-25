import { useEffect, useRef, useState } from "react";
import { api, type Game, type NewGame, type NewGameView, type Project, type SpeechText } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import GameBoxes from "../components/GameBoxes";
import Wizard from "../components/Wizard";
import { told, useTextCheck, type Told } from "../components/useChecked";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import type { Preview } from "../scene/model";
import { playerTag } from "../lib/tongue";

interface Props {
  project: Project;
  game: NewGameView;
  onClose: () => void;
  onSaved: (settings: NewGame) => void;
}

const RIVAL = "{RIVAL}";

/** The speech, moment by moment: each screen of the wizard has the texts of one. */
export const MOMENTS: Record<Game, { id: string; texts: string[] }[]> = {
  emerald: [
    { id: "welcome", texts: ["welcome"] },
    { id: "pokemon", texts: ["pokemon"] },
    { id: "world", texts: ["world"] },
    { id: "who", texts: ["and_you", "boy_or_girl", "boy", "girl"] },
    { id: "name", texts: ["your_name", "so_its"] },
    { id: "bye", texts: ["youre", "ready"] },
  ],
  firered: [
    { id: "hello", texts: ["welcome"] },
    { id: "creatures", texts: ["this_world", "inhabited", "study"] },
    { id: "you", texts: ["yourself", "boy_or_girl", "boy", "girl"] },
    { id: "name", texts: ["your_name", "so_its"] },
    { id: "rival", texts: ["rival", "rival_again", "rival_sure", "rival_right"] },
    { id: "bye", texts: ["ready"] },
  ],
};
/** The texts shown once the player has a name. */
const NAMED = ["so_its", "youre", "rival", "rival_again", "rival_sure", "rival_right", "ready"];
/** The texts shown once the rival has a name too, in the game whose professor asks for it. */
const RIVAL_NAMED = ["rival_sure", "rival_right", "ready"];

/** Why the game cannot take a text, if so. */
function problem(text: SpeechText, value: string, p: Preview | null): string | null {
  if (!p || value.trim() === "") return null;
  if (p.bad_char) return t("text.bad", { c: p.bad_char });
  if (text.max_width !== null) return p.width > text.max_width || p.boxes.length > 1 || (p.boxes[0]?.length ?? 0) > 1 ? t("speechWizard.tooWide") : null;
  return p.bytes > p.max_bytes ? t("speechWizard.tooLong", { n: p.bytes, max: p.max_bytes }) : null;
}

interface FieldProps {
  root: string;
  text: SpeechText;
  value: string;
  /** The rival has a name of their own in this game. */
  rival: boolean;
  onChange: (v: string) => void;
  onTold: (id: string, state: Told) => void;
}

/** One text of the speech: what the person types and how the game will show it. */
function Field({ root, text, value, rival, onChange, onTold }: FieldProps) {
  const { found: preview, settled } = useTextCheck(root, value);
  const area = useRef<HTMLTextAreaElement>(null);
  const word = text.max_width !== null;
  const mine = value.trim() !== "" && value.trim() !== text.game;
  const wrong = problem(text, value, preview);
  // An empty one stays as the game has it.
  const state = told(!mine || settled, mine && wrong !== null);
  useEffect(() => onTold(text.id, state), [text.id, state, onTold]);

  const insert = (tag: string) => {
    const el = area.current;
    const [a, b] = el ? [el.selectionStart, el.selectionEnd] : [value.length, value.length];
    onChange(value.slice(0, a) + tag + value.slice(b));
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(a + tag.length, a + tag.length);
    });
  };

  return (
    <div className={word ? "speech-field word" : "speech-field"} data-text={text.id}>
      <div className="speech-head">
        <strong>{t(`speechWizard.texts.${text.id}`)}</strong>
        <span className={mine ? "tag mine" : "tag"}>{t(mine ? "speechWizard.isMine" : "speechWizard.isOriginal")}</span>
        {mine && (
          <button className="link" onClick={() => onChange(text.game)}>
            {t("speechWizard.restore")}
          </button>
        )}
      </div>
      {word ? (
        <input value={value} maxLength={12} onChange={(e) => onChange(e.target.value)} />
      ) : (
        <textarea ref={area} rows={Math.min(7, Math.max(2, value.split("\n").length + 1))} value={value} onChange={(e) => onChange(e.target.value)} />
      )}
      {!word && NAMED.includes(text.id) && (
        <div className="row">
          <button className="small" onClick={() => insert(playerTag())}>
            {t("speechWizard.player")}
          </button>
          {rival && RIVAL_NAMED.includes(text.id) && (
            <button className="small" onClick={() => insert(RIVAL)}>
              {t("speechWizard.rival")}
            </button>
          )}
        </div>
      )}
      {value.trim() === "" && <p className="muted small">{t("speechWizard.empty")}</p>}
      {wrong && <p className="error-text small">{wrong}</p>}
      {!word && preview && value.trim() !== "" && (
        <GameBoxes preview={preview} />
      )}
    </div>
  );
}

/** A name the person decides or leaves for the player to type: what is asked and whether the game can take it. */
function useName(root: string, had: string | null | undefined, max: number) {
  const [mode, setMode] = useState<"typed" | "fixed">(had ? "fixed" : "typed");
  const [name, setName] = useState(had ?? "");
  const fixed = mode === "fixed" ? name.trim() : "";
  // The name has to be made of letters the game has.
  const { found, settled } = useTextCheck(root, fixed);
  const bad = fixed === "" ? null : (found?.bad_char ?? null);
  const long = [...fixed].length > max;
  const checking = fixed !== "" && !long && !settled;
  const wrong = mode === "fixed" && (fixed === "" || long || (!checking && bad !== null));
  return { mode, setMode, name, setName, fixed, long, bad, wrong, checking, max, chosen: mode === "fixed" ? fixed : null };
}

interface NameStepProps {
  of: ReturnType<typeof useName>;
  ask: string;
  typedHelp: string;
  fixedHelp: string;
}

/** The question of a name: the player types it, or the person decides it. */
function NameStep({ of, ask, typedHelp, fixedHelp }: NameStepProps) {
  return (
    <>
      <h3>{ask}</h3>
      <div className="choices">
        <button className={of.mode === "typed" ? "choice active" : "choice"} onClick={() => of.setMode("typed")}>
          <strong>⌨ {t("speechWizard.none.typed")}</strong>
          <small className="muted">{typedHelp}</small>
        </button>
        <button className={of.mode === "fixed" ? "choice active" : "choice"} onClick={() => of.setMode("fixed")}>
          <strong>✍ {t("speechWizard.none.fixed")}</strong>
          <small className="muted">{fixedHelp}</small>
        </button>
      </div>
      {of.mode === "fixed" && (
        <>
          <div className="row">
            <label>
              {t("speechWizard.none.nameLabel")} <input className="hero-name" autoFocus value={of.name} maxLength={12} onChange={(e) => of.setName(e.target.value)} />
            </label>
            <span className="muted small">{t("speechWizard.none.nameHint", { n: of.max })}</span>
          </div>
          {of.long && <p className="error-text small">{t("speechWizard.none.nameLong", { n: of.max })}</p>}
          {!of.long && of.bad !== null && <p className="error-text small">{t("text.bad", { c: of.bad })}</p>}
        </>
      )}
    </>
  );
}

/** «Partida nueva»: the professor's speech as the original game has it, rewritten moment by moment, or no professor at all. */
export default function SpeechWizard({ project, game, onClose, onSaved }: Props) {
  const root = project.root;
  const had = game.settings.speech;
  const hadHero = game.settings.hero;
  const [at, setAt] = useState(0);
  const [how, setHow] = useState<"original" | "custom" | "none">(hadHero ? "none" : Object.keys(had).length > 0 ? "custom" : "original");
  // Without the professor nobody asks the player who they are: the person says it.
  const [girl, setGirl] = useState<boolean | null>(hadHero ? hadHero.girl : null);
  const heroName = useName(root, hadHero?.name, game.name_length);
  // Nor who their rival is, in the game whose professor asks for that too.
  const rivalName = useName(root, hadHero?.rival, game.name_length);
  const [texts, setTexts] = useState<Record<string, string>>(() => Object.fromEntries(game.speech.map((s) => [s.id, had[s.id] ?? s.game])));
  const [states, setStates] = useState<Record<string, Told>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  const report = useRef((id: string, state: Told) => setStates((s) => (s[id] === state ? s : { ...s, [id]: state }))).current;

  const moments = MOMENTS[project.manifest.game];
  const steps = {
    original: ["how", "summary"],
    custom: ["how", ...moments.map((m) => m.id), "summary"],
    none: ["how", "hero", "heroName", ...(game.rival ? ["rivalName"] : []), "summary"],
  }[how];
  const step = steps[Math.min(at, steps.length - 1)];
  const moment = moments.find((m) => m.id === step);
  const byId = (id: string) => game.speech.find((s) => s.id === id);

  /** The texts that are the person's own: typed, and not just as the game has them. */
  const mine = (): Record<string, string> =>
    how === "original" ? {} : Object.fromEntries(game.speech.filter((s) => texts[s.id].trim() !== "" && texts[s.id].trim() !== s.game).map((s) => [s.id, texts[s.id]]));

  const next = async () => {
    setError(null);
    if (step !== "summary") {
      setAt(at + 1);
      return;
    }
    setBusy(true);
    try {
      // Without the professor the person's texts are kept for the day he comes back.
      const speech = how === "none" ? had : mine();
      const hero = how === "none" ? { girl: girl === true, name: heroName.chosen, ...(game.rival && { rival: rivalName.chosen }) } : null;
      onSaved(await api.saveNewGame(root, { ...game.settings, speech, hero }));
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (done) {
    return (
      <Wizard
        guide="speech"
        title={t("speechWizard.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("speechWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("speechWizard.done")}</div>
      </Wizard>
    );
  }

  const count = Object.keys(mine()).length;
  const before = Object.keys(had).length;

  return (
    <Wizard
      guide="speech"
      title={t("speechWizard.title")}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t("speechWizard.save") : undefined}
      nextDisabled={(moment?.texts.some((id) => states[id] === "wrong") ?? false) || (step === "hero" && girl === null) || (step === "heroName" && heroName.wrong) || (step === "rivalName" && rivalName.wrong)}
      checking={(moment?.texts.some((id) => states[id] === "checking") ?? false) || (step === "heroName" && heroName.checking) || (step === "rivalName" && rivalName.checking)}
      busy={busy}
    >
      {step === "how" && (
        <>
          <h3>{t("speechWizard.askHow")}</h3>
          <p className="muted small">{t("speechWizard.howHelp")}</p>
          <div className="choices">
            <button className={how === "original" ? "choice active" : "choice"} onClick={() => setHow("original")}>
              <strong>{t("speechWizard.how.original")}</strong>
              <small className="muted">{t("speechWizard.how.originalHelp")}</small>
            </button>
            <button className={how === "custom" ? "choice active" : "choice"} onClick={() => setHow("custom")}>
              <strong>✍ {t("speechWizard.how.custom")}</strong>
              <small className="muted">{t("speechWizard.how.customHelp")}</small>
            </button>
            <button className={how === "none" ? "choice active" : "choice"} onClick={() => setHow("none")}>
              <strong>⏭ {t("speechWizard.how.none")}</strong>
              <small className="muted">{t(`speechWizard.how.noneHelp.${project.manifest.game}`)}</small>
            </button>
          </div>
        </>
      )}

      {step === "hero" && (
        <>
          <h3>{t("speechWizard.none.askHero")}</h3>
          <p className="muted small">{t("speechWizard.none.heroHelp")}</p>
          <div className="choices">
            <button className={girl === false ? "choice active" : "choice"} onClick={() => setGirl(false)}>
              <strong>{t("speechWizard.none.boy")}</strong>
            </button>
            <button className={girl === true ? "choice active" : "choice"} onClick={() => setGirl(true)}>
              <strong>{t("speechWizard.none.girl")}</strong>
            </button>
          </div>
        </>
      )}

      {step === "heroName" && (
        <NameStep key="hero" of={heroName} ask={t("speechWizard.none.askName")} typedHelp={t("speechWizard.none.typedHelp")} fixedHelp={t("speechWizard.none.fixedHelp")} />
      )}

      {step === "rivalName" && (
        <NameStep
          key="rival"
          of={rivalName}
          ask={t("speechWizard.none.askRival")}
          typedHelp={t(heroName.mode === "typed" ? "speechWizard.none.rivalTypedBoth" : "speechWizard.none.rivalTypedHelp")}
          fixedHelp={t("speechWizard.none.rivalFixedHelp")}
        />
      )}

      {moment && (
        <>
          <h3>{t(`speechWizard.moments.${moment.id}`)}</h3>
          <p className="muted small">
            {t(`speechWizard.momentHelp.${moment.id}`)} {t("speechWizard.help")}
          </p>
          {moment.texts.map((id) => {
            const text = byId(id);
            return text ? <Field key={id} root={root} text={text} value={texts[id]} rival={game.rival} onChange={(v) => setTexts((all) => ({ ...all, [id]: v }))} onTold={report} /> : null;
          })}
        </>
      )}

      {step === "summary" && how === "none" && (
        <>
          <h3>{t("speechWizard.none.summary")}</h3>
          <p>{t("speechWizard.none.sumLead")}</p>
          <dl className="summary">
            <dt>{t("speechWizard.none.sumHero")}</dt>
            <dd>{t(girl ? "speechWizard.none.sumGirl" : "speechWizard.none.sumBoy")}</dd>
            <dt>{t("speechWizard.none.sumName")}</dt>
            <dd>{heroName.chosen ?? t("speechWizard.none.sumTyped")}</dd>
            {game.rival && (
              <>
                <dt>{t("speechWizard.none.sumRival")}</dt>
                <dd>{rivalName.chosen ?? t("speechWizard.none.sumTyped")}</dd>
              </>
            )}
          </dl>
          <p className="muted small">
            {game.settings.start ? t("speechWizard.none.startCustom", { map: placeName(game.settings.start.map) }) : t(`speechWizard.none.startOriginal.${project.manifest.game}`)}
            {before > 0 && ` ${t("speechWizard.none.kept")}`}
          </p>
        </>
      )}

      {step === "summary" && how !== "none" && (
        <>
          <h3>{t("speechWizard.summary")}</h3>
          {how === "original" ? (
            <p>
              {t("speechWizard.sumOriginal")} {before > 0 && t(before === 1 ? "speechWizard.sumBackOne" : "speechWizard.sumBack", { n: before })}
            </p>
          ) : count === 0 ? (
            <p>{t("speechWizard.sumNone")}</p>
          ) : (
            <>
              <p>{t("speechWizard.sumMine", { n: count, total: game.speech.length })}</p>
              <ul className="speech-list">
                {Object.keys(mine()).map((id) => (
                  <li key={id}>
                    <strong>{t(`speechWizard.texts.${id}`)}:</strong> <span>{texts[id].trim().replace(/\s*\n\s*\n\s*/g, " ⏎ ")}</span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
