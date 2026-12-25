import { useState } from "react";
import { api, type RulesView } from "../lib/api";
import { answersOf, DIFFICULTIES, leadersNow, levelOf, levelsProblem, rulesOf, ruleSteps, ruleWords, topicsOf, type Answers, type Difficulty, type HmWay, type RuleStep, type Wits } from "../lib/rules";
import { OneAsk, Summary, TickAsk } from "../components/Asks";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  view: RulesView;
  onClose: () => void;
  onSaved: (view: RulesView) => void;
}

const WITS: (Wits | "game")[] = ["game", "simple", "clever", "expert"];
const HMS: HmWay[] = ["free", "forget", "both"];

/** «Las reglas»: what of the game is not as in the original one, and how. */
export default function RulesWizard({ root, view, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [a, setA] = useState<Answers>(() => answersOf(view));
  /** The levels are the person's, and not the ones of the leaders, that go by the difficulty. */
  const [typed, setTyped] = useState(!!view.rules.cap);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const steps = ruleSteps(a);
  const step = steps[Math.min(at, steps.length - 1)];
  const set = (more: Partial<Answers>) => setA((all) => ({ ...all, ...more }));

  const leaders = leadersNow(view, levelOf(a));
  const levels = typed ? a.levels : leaders;
  const setLevels = (now: string[]) => {
    setTyped(true);
    set({ levels: now });
  };
  const wrong = levelsProblem(levels);
  const rules = rulesOf({ ...a, levels }, view);
  const words = ruleWords(rules);

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      onSaved({ ...view, rules: await api.saveRules(root, rules) });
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
        guide="rules"
        title={t("datos.rules.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("datos.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(words.length === 0 ? "datos.rules.doneOriginal" : "datos.rules.done")}</div>
        <p>{t("datos.rules.whereNow")}</p>
      </Wizard>
    );
  }

  const answers = <T extends string>(key: string, ids: readonly T[]) => ids.map((id) => ({ id, name: t(`datos.rules.${key}.${id}`), help: t(`datos.rules.${key}.${id}Help`) }));
  const yes = (key: string) => answers(key, ["game", "mine"] as const);

  return (
    <Wizard
      guide="rules"
      title={t("datos.rules.title")}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t("datos.save") : undefined}
      nextDisabled={step === "cap" && !!wrong}
      busy={busy}
    >
      <h3>{t(`datos.rules.${step}.ask`)}</h3>
      <Question step={step} />

      {step === "what" && (
        <TickAsk
          value={a.topics}
          onChange={(topics) => set({ topics })}
          list={topicsOf(view).map((x) => ({
            id: x,
            name: x === "follow" ? t(view.follows ? "datos.rules.what.followOff" : "datos.rules.what.followOn") : t(`datos.rules.what.${x}`),
            help: t(x === "follow" ? (view.follows ? "datos.rules.what.followOffHelp" : "datos.rules.what.followOnHelp") : `datos.rules.what.${x}Help`),
          }))}
        />
      )}

      {step === "difficulty" && <OneAsk<Difficulty> list={answers("difficulty", DIFFICULTIES)} value={a.difficulty} onPick={(difficulty) => set({ difficulty })} />}

      {step === "wits" && <OneAsk<Wits | "game"> list={answers("wits", WITS)} value={a.wits ?? "game"} onPick={(w) => set({ wits: w === "game" ? null : w })} />}

      {step === "items" && <OneAsk list={yes("items")} value={a.no_items ? "mine" : "game"} onPick={(x) => set({ no_items: x === "mine" })} />}

      {step === "level" && (
        <>
          <div className="row">
            {[-25, 0, 10, 25, 50].map((n) => (
              <button key={n} className={n === a.level ? "small active" : "small"} data-level={n} onClick={() => set({ level: n })}>
                {n === 0 ? t("datos.rules.level.same") : t(n > 0 ? "datos.rules.level.more" : "datos.rules.level.less", { n: Math.abs(n) })}
              </button>
            ))}
          </div>
          <input type="range" id="rules-level" aria-label={t("datos.rules.level.ask")} min={-50} max={100} step={5} value={a.level} onChange={(e) => set({ level: Number(e.target.value) })} />
          <p>
            <strong>{a.level === 0 ? t("datos.rules.level.same") : t(a.level > 0 ? "datos.rules.level.more" : "datos.rules.level.less", { n: Math.abs(a.level) })}</strong>{" "}
            <span className="muted small">{t("datos.rules.level.leaders", { first: leaders[0], last: leaders[8] })}</span>
          </p>
        </>
      )}

      {step === "bag" && <OneAsk list={yes("bag")} value={a.no_bag ? "mine" : "game"} onPick={(x) => set({ no_bag: x === "mine" })} />}

      {step === "cap" && (
        <>
          <div className="row">
            <button className="small" id="cap-leaders" onClick={() => setTyped(false)}>
              {t("datos.rules.cap.leaders")}
            </button>
            {[-2, 2].map((n) => (
              <button key={n} className="small" onClick={() => setLevels(levels.map((l) => String(Math.min(100, Math.max(2, (Number(l) || 2) + n)))))}>
                {t(n > 0 ? "datos.rules.cap.up" : "datos.rules.cap.down")}
              </button>
            ))}
          </div>
          <div className="datos-levels">
            {levels.map((l, i) => (
              <label key={i}>
                <span>{t(i === 0 ? "datos.rules.cap.none" : i === 1 ? "datos.rules.cap.one" : "datos.rules.cap.badges", { n: i })}</span>
                <input className="amount" inputMode="numeric" data-badges={i} value={l} onChange={(e) => setLevels(levels.map((x, j) => (j === i ? e.target.value : x)))} />
              </label>
            ))}
          </div>
          {wrong ? <p className="warn-text small">{t(`datos.rules.issue.${wrong}`)}</p> : <p className="muted small">{t("datos.rules.cap.after")}</p>}
        </>
      )}

      {step === "capHow" && <OneAsk list={answers("capHow", ["none", "little"] as const)} value={a.little ? "little" : "none"} onPick={(x) => set({ little: x === "little" })} />}

      {step === "share" && <OneAsk list={answers("share", ["team", "item"] as const)} value={a.share} onPick={(share) => set({ share })} />}

      {step === "hms" && <OneAsk<HmWay> list={answers("hms", HMS)} value={a.hms} onPick={(hms) => set({ hms })} />}

      {step === "poison" && <OneAsk list={answers("poison", ["up_to_one", "faint"] as const)} value={a.poison} onPick={(poison) => set({ poison })} />}

      {step === "shiny" && (
        <OneAsk
          list={view.shinies.map((n) => ({ id: String(n), name: t("datos.rules.shiny.one", { n }), help: t("datos.rules.shiny.times", { n: 8192 / n }) }))}
          value={String(a.shiny)}
          onPick={(n) => set({ shiny: Number(n) })}
        />
      )}

      {step === "speed" && <OneAsk list={answers("speed", ["fast", "fastest"] as const)} value={a.speed} onPick={(speed) => set({ speed })} />}

      {step === "summary" && (
        <>
          {words.length > 0 && <Summary rows={words.map(([topic, said]) => [t(`datos.rules.topic.${topic}`), said])} />}
          <p className="muted small">{t(words.length > 0 ? "datos.rules.summary.rest" : "datos.rules.summary.nothing")}</p>
        </>
      )}
      {step === "level" ? <HighNote more={a.level} /> : null}
      <ErrorBox error={error} />
    </Wizard>
  );
}

/** What it is about, under the question. */
function Question({ step }: { step: RuleStep }) {
  if (step === "summary") return null;
  return <p className="muted small">{t(`datos.rules.${step}.help`)}</p>;
}

/** Rivals with a level the person's Pokémon can hardly have. */
function HighNote({ more }: { more: number }) {
  return more >= 50 ? <p className="warn-text small">{t("datos.rules.level.high")}</p> : null;
}
