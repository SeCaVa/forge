import { useState } from "react";
import { api, type WordKind, type WordsLook, type WordsView } from "../lib/api";
import { answersOf, asTitle, soundsFeminine, topicsOf, wordProblem, wordsOf, wordSteps, type TypedWord, type WordAnswers, type WordTopic } from "../lib/words";
import { TickAsk } from "../components/Asks";
import { useRead } from "../components/useRead";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  view: WordsView;
  onClose: () => void;
  onSaved: () => void;
}

/** «Las palabras del mundo»: what the things of the game are called. */
export default function WordsWizard({ root, view, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [a, setA] = useState<WordAnswers>(() => answersOf(view));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [look, setLook] = useState<WordsLook | null>(null);
  const [done, setDone] = useState(false);

  const steps = wordSteps(a, view);
  const step = steps[Math.min(at, steps.length - 1)];
  const known = view.known.find((k) => k.kind === step);
  const words = wordsOf(a, view);
  const nothing = Object.keys(words).length === 0;
  const wrong = wordProblem(step, a, view);
  const set = (more: Partial<WordAnswers>) => setA((all) => ({ ...all, ...more }));
  const type = (kind: WordKind, more: Partial<TypedWord>) => setA((all) => ({ ...all, words: { ...all.words, [kind]: { ...all.words[kind], ...more } } }));

  const next = async () => {
    setError(null);
    if (step !== "look") {
      setLook(null);
      return setAt(at + 1);
    }
    setBusy(true);
    try {
      await api.saveWords(root, words);
      onSaved();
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
        guide="words"
        title={t("mundo.words.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("mundo.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(nothing ? "mundo.words.doneOriginal" : "mundo.words.done")}</div>
        <p>{t("mundo.words.after")}</p>
      </Wizard>
    );
  }

  return (
    <Wizard
      guide="words"
      title={t("mundo.words.title")}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "look" ? t("mundo.save") : undefined}
      nextDisabled={!!wrong || (step === "look" && !nothing && (!look || look.issues.length > 0))}
      busy={busy}
    >
      {step === "what" && (
        <>
          <h3>{t("mundo.words.what.ask")}</h3>
          <p className="muted small">{t("mundo.words.what.help")}</p>
          <TickAsk<WordTopic>
            value={a.topics}
            onChange={(topics) => set({ topics })}
            list={topicsOf(view).map((id) => ({
              id,
              name: view.known.find((k) => k.kind === id)?.name ?? t(`mundo.words.what.${id}`),
              help: t(`mundo.words.what.${id}Help`),
            }))}
          />
        </>
      )}

      {known && <WordStep key={known.kind} known={known} spanish={view.spanish} typed={a.words[known.kind]} onType={(more) => type(known.kind, more)} />}

      {step === "title" && (
        <>
          <h3>{t("mundo.words.titleStep.ask")}</h3>
          <p className="muted small">{t("mundo.words.titleStep.help", { was: view.title })}</p>
          <input id="word-title" autoFocus aria-label={t("mundo.words.titleStep.ask")} value={a.title} maxLength={view.most_title} onChange={(e) => set({ title: asTitle(e.target.value) })} />
          <p className="muted small">{t("mundo.words.titleStep.letters", { n: a.title.length, most: view.most_title })}</p>
        </>
      )}

      {step === "others" && <OthersStep others={a.others} onChange={(others) => set({ others })} />}

      {step === "look" && (
        <>
          <h3>{t("mundo.words.look.ask")}</h3>
          {nothing ? <p>{t("mundo.words.look.nothing")}</p> : <LookStep root={root} words={words} look={look} onLook={setLook} onError={setError} />}
        </>
      )}

      {wrong && wrong !== "empty" && <p className="warn-text small">{t(`mundo.words.issue.${wrong}`, { most: view.most })}</p>}
      <ErrorBox error={error} />
    </Wizard>
  );
}

function WordStep({ known, spanish, typed, onType }: { known: WordsView["known"][number]; spanish: boolean; typed: TypedWord; onType: (more: Partial<TypedWord>) => void }) {
  const { kind, name } = known;
  const word = typed.one.trim();
  const she = typed.feminine ?? soundsFeminine(word);
  return (
    <>
      <h3>{t(`mundo.words.${kind}Ask`)}</h3>
      <p className="muted small">{t("mundo.words.one.help", { name })}</p>
      <label className="field">
        <span>{t(kind === "region" ? "mundo.words.one.region" : "mundo.words.one.one")}</span>
        <input id="word-one" autoFocus value={typed.one} placeholder={name} onChange={(e) => onType({ one: e.target.value })} />
      </label>
      {kind !== "region" && (
        <label className="field">
          <span>{t("mundo.words.one.many")}</span>
          <input id="word-many" value={typed.many} placeholder={t("mundo.words.one.auto")} onChange={(e) => onType({ many: e.target.value })} />
        </label>
      )}
      {kind === "trainer" && spanish && (
        <label className="field">
          <span>{t("mundo.words.one.her")}</span>
          <input id="word-her" value={typed.her} placeholder={t("mundo.words.one.auto")} onChange={(e) => onType({ her: e.target.value })} />
        </label>
      )}
      {spanish && word && (
        <>
          <p>{t("mundo.words.one.said")}</p>
          <div className="row">
            {[false, true].map((her) => (
              <button key={String(her)} className={her === she ? "small active" : "small"} data-her={her} aria-pressed={her === she} onClick={() => onType({ feminine: her })}>
                {t(her ? "mundo.words.one.la" : "mundo.words.one.el", { word })}
              </button>
            ))}
          </div>
        </>
      )}
      {kind === "region" && spanish && word && (
        <>
          <p>{t("mundo.words.one.region_said")}</p>
          <div className="row">
            {[false, true].map((article) => (
              <button key={String(article)} className={article === typed.article ? "small active" : "small"} data-article={article} aria-pressed={article === typed.article} onClick={() => onType({ article })}>
                {t(!article ? "mundo.words.one.bare" : she ? "mundo.words.one.withLa" : "mundo.words.one.withEl", { word })}
              </button>
            ))}
          </div>
        </>
      )}
    </>
  );
}

function OthersStep({ others, onChange }: { others: WordAnswers["others"]; onChange: (all: WordAnswers["others"]) => void }) {
  const rows = others.length > 0 ? others : [{ from: "", to: "" }];
  const put = (i: number, more: Partial<{ from: string; to: string }>) => onChange(rows.map((r, j) => (j === i ? { ...r, ...more } : r)));
  return (
    <>
      <h3>{t("mundo.words.othersStep.ask")}</h3>
      <p className="muted small">{t("mundo.words.othersStep.help")}</p>
      {rows.map((r, i) => (
        <div className="row mundo-swap" key={i}>
          <input data-from={i} aria-label={t("mundo.words.othersStep.from")} placeholder={t("mundo.words.othersStep.from")} value={r.from} onChange={(e) => put(i, { from: e.target.value })} />
          <span aria-hidden>→</span>
          <input data-to={i} aria-label={t("mundo.words.othersStep.to")} placeholder={t("mundo.words.othersStep.to")} value={r.to} onChange={(e) => put(i, { to: e.target.value })} />
          {rows.length > 1 && (
            <button className="ghost small" aria-label={t("mundo.words.othersStep.remove")} onClick={() => onChange(rows.filter((_, j) => j !== i))}>
              ✕
            </button>
          )}
        </div>
      ))}
      <button className="small" onClick={() => onChange([...rows, { from: "", to: "" }])}>
        {t("mundo.words.othersStep.add")}
      </button>
    </>
  );
}

function LookStep({ root, words, look, onLook, onError }: { root: string; words: ReturnType<typeof wordsOf>; look: WordsLook | null; onLook: (look: WordsLook) => void; onError: (e: unknown) => void }) {
  useRead(() => api.lookWords(root, words).then((l) => (onLook(l), l)), onError);
  if (!look) return <p className="muted">{t("mundo.words.look.reading")}</p>;
  if (look.issues.length > 0) {
    return (
      <>
        <p className="warn-text">{t("mundo.words.look.wrong")}</p>
        <ul className="mundo-list">
          {look.issues.map((i, n) => (
            <li key={n}>
              {t(`mundo.words.issue.${i.code}`, { most: 20 })} <span className="muted">{i.detail}</span>
            </li>
          ))}
        </ul>
      </>
    );
  }
  const list = (samples: WordsLook["samples"]) => (
    <ul className="mundo-samples">
      {samples.map((s, n) => (
        <li key={n}>
          <span className="muted small">{s.before}</span>
          <span>{s.after}</span>
        </li>
      ))}
    </ul>
  );
  return (
    <>
      <p>
        {t("mundo.words.look.changed", { n: look.changed })} {look.wrapped > 0 && t("mundo.words.look.wrapped", { n: look.wrapped })}
      </p>
      {list(look.samples)}
      <p className="muted small">{t("mundo.words.look.agree")}</p>
      {look.signs.length > 0 && <Signs signs={look.signs} />}
      {look.shortened.length > 0 && (
        <>
          <p>{t("mundo.words.look.shortened")}</p>
          {list(look.shortened)}
        </>
      )}
      {look.longest.length > 0 && (
        <details>
          <summary>{t("mundo.words.look.longer", { n: look.longer })}</summary>
          <p className="muted small">{t("mundo.words.look.longerHelp")}</p>
          {list(look.longest)}
        </details>
      )}
    </>
  );
}

/** Signs that are seen without asking for all of them. */
const FEW = 6;

/** What the engine has drawn with the words, as it was and as it will be, at the double of its size. */
function Signs({ signs }: { signs: WordsLook["signs"] }) {
  const pictures = (some: WordsLook["signs"]) => (
    <ul className="mundo-signs">
      {some.map((s, n) => (
        <li key={n}>
          {[s.before, s.after].map((src, i) => (
            <img key={i} className="pixel" src={src} alt={t(i ? "mundo.words.look.signAfter" : "mundo.words.look.signBefore")} onLoad={(e) => (e.currentTarget.width = e.currentTarget.naturalWidth * 2)} />
          ))}
        </li>
      ))}
    </ul>
  );
  // One alone is not worth a button.
  const few = signs.length === FEW + 1 ? signs.length : FEW;
  return (
    <>
      <p>{t("mundo.words.look.signs")}</p>
      {pictures(signs.slice(0, few))}
      {signs.length > few && (
        <details>
          <summary>{t("mundo.words.look.moreSigns", { n: signs.length - few })}</summary>
          {pictures(signs.slice(few))}
        </details>
      )}
    </>
  );
}
