import { useEffect, useRef, useState } from "react";
import { api, type Base, type Game, type Project } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import ProgressBar from "../components/ProgressBar";
import Wizard from "../components/Wizard";
import { language, t } from "../i18n";

export const NAME_MAX = 40;
const TOTAL = 4;
const GAMES: Game[] = ["emerald", "firered"];
/** The first one is the one that is chosen from the start: whoever has Forge in a language makes games in it. */
const bases = (): Base[] => (language() === "es" ? ["castellano", "ingles"] : ["ingles", "castellano"]);

/** The name as it is kept: no spaces around it, one between words. */
export function typedName(text: string): string {
  return text.split(/\s+/).filter(Boolean).join(" ");
}

/** A name with something in it that is not too long. */
export function validName(text: string): boolean {
  const name = typedName(text);
  // A name of signs alone would make a folder with no name of its own.
  return [...name].length <= NAME_MAX && /[\p{L}\p{N}]/u.test(name);
}

interface Props {
  onClose: () => void;
  onCreated: (p: Project) => void;
}

/** «Nuevo proyecto»: what the game is called, which game it starts from and in which language. One question at a time. */
export default function NewProjectWizard({ onClose, onCreated }: Props) {
  const [step, setStep] = useState(0);
  const [name, setName] = useState("");
  const [game, setGame] = useState<Game>("emerald");
  const [base, setBase] = useState<Base>(bases()[0]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (step === 0) input.current?.focus();
  }, [step]);

  const ready = step !== 0 || validName(name);

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      onCreated(await api.createProject(typedName(name), game, base));
    } catch (e) {
      setError(e);
      setBusy(false);
    }
  };

  return (
    <Wizard
      guide="project"
      title={t("newProject.title")}
      step={step}
      total={TOTAL}
      // The download cannot be stopped half-way: the window stays until it ends.
      onClose={busy ? () => {} : onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={step === TOTAL - 1 ? create : () => setStep(step + 1)}
      nextLabel={step === TOTAL - 1 ? t("newProject.create") : undefined}
      nextDisabled={!ready}
      busy={busy}
    >
      {step === 0 && (
        <>
          <h3>{t("newProject.askName")}</h3>
          <input
            ref={input}
            value={name}
            maxLength={NAME_MAX}
            placeholder={t("home.namePlaceholder")}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && ready && setStep(1)}
          />
          <p className="muted small">{t("newProject.nameHelp")}</p>
        </>
      )}

      {step === 1 && (
        <>
          <h3>{t("newProject.askGame")}</h3>
          <div className="choices">
            {GAMES.map((g) => (
              <button key={g} className={game === g ? "choice active" : "choice"} onClick={() => setGame(g)}>
                <strong>{t(`home.${g}`)}</strong>
                <small className="muted">{t(`newProject.gameHelp.${g}`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === 2 && (
        <>
          <h3>{t("newProject.askBase")}</h3>
          <div className="choices">
            {bases().map((b) => (
              <button key={b} className={base === b ? "choice active" : "choice"} onClick={() => setBase(b)}>
                <strong>{t(`newProject.base.${b}`)}</strong>
                <small className="muted">{t(`newProject.baseHelp.${b}`)}</small>
              </button>
            ))}
          </div>
          <p className="muted small">{t("newProject.baseNote")}</p>
        </>
      )}

      {step === 3 && (
        <>
          <h3>{t("newProject.summary")}</h3>
          <dl className="summary">
            <dt>{t("newProject.sumName")}</dt>
            <dd>{typedName(name)}</dd>
            <dt>{t("newProject.sumGame")}</dt>
            <dd>{t(`home.${game}`)}</dd>
            <dt>{t("newProject.sumBase")}</dt>
            <dd>{t(`newProject.base.${base}`)}</dd>
          </dl>
          {busy ? (
            <ProgressBar task="download" title={t("progress.download.title")} note={t("progress.download.note")} />
          ) : (
            <p className="muted small">{t("newProject.summaryHelp")}</p>
          )}
          <ErrorBox error={error} />
        </>
      )}
    </Wizard>
  );
}
