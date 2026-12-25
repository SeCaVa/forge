import { useEffect, useRef, useState } from "react";
import { api, type PackedProject, type PackPlan } from "../lib/api";
import { listed, size } from "../lib/copies";
import { chooseWhere } from "../lib/files";
import { useProgress } from "../lib/useProgress";
import ErrorBox from "../components/ErrorBox";
import ProgressBar from "../components/ProgressBar";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  name: string;
  /** Writes what is still only on screen: the file is of what is in the files. */
  flush: () => Promise<void>;
  onClose: () => void;
}

/** «Guardar el proyecto en un archivo»: who it is for, if that makes a difference, and where it goes. */
export default function PackWizard({ root, name, flush, onClose }: Props) {
  const [plan, setPlan] = useState<PackPlan | null>(null);
  /** With what is in the folder of the project and is not of the game. */
  const [loose, setLoose] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [made, setMade] = useState<PackedProject | null>(null);
  const [step, setStep] = useState(0);
  /** The base game is only downloaded when the project no longer knows which one it was. */
  const downloading = useProgress("download") !== null;
  const flushing = useRef(flush);
  flushing.current = flush;

  useEffect(() => {
    flushing
      .current()
      .then(() => api.packPlan(root))
      .then(setPlan)
      .catch(setError);
  }, [root]);

  const asks = !!plan && plan.loose.length > 0;
  const total = asks ? 2 : 1;
  const last = step === total - 1;

  const save = async () => {
    setError(null);
    const where = await chooseWhere(name, t("copias.llevar.tipo"), "zip").catch(setError);
    if (!where) return;
    setBusy(true);
    try {
      await flush();
      setMade(await api.packSave(root, where, asks && loose));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const wait = (text: string) => (downloading ? <ProgressBar task="download" title={text} note={t("progress.download.note")} /> : <p className="muted">{text}</p>);

  return (
    <Wizard
      guide="file"
      title={t("copias.llevar.titulo")}
      step={made || !plan ? null : step}
      total={total}
      busy={busy}
      onClose={onClose}
      onBack={step > 0 ? () => setStep(step - 1) : undefined}
      onNext={last ? () => void save() : () => setStep(step + 1)}
      nextLabel={last ? t("copias.llevar.elegir") : undefined}
      footer={
        made || !plan ? (
          <button className={made ? "primary" : ""} onClick={onClose}>
            {t("copias.cerrar")}
          </button>
        ) : undefined
      }
    >
      {!plan && !error && wait(t("copias.llevar.mirando"))}

      {plan && !made && asks && step === 0 && (
        <>
          <h3>{t("copias.llevar.pregunta")}</h3>
          <div className="choices">
            <button className={loose ? "choice active" : "choice"} onClick={() => setLoose(true)}>
              <strong>{t("copias.llevar.paraMi")}</strong>
              <small className="muted">
                {t("copias.llevar.paraMiAyuda", { cosas: listed([...plan.loose.slice(0, 4), ...(plan.loose.length > 4 ? [t("copias.mas", { n: plan.loose.length - 4 })] : [])]) })}
              </small>
            </button>
            <button className={loose ? "choice" : "choice active"} onClick={() => setLoose(false)}>
              <strong>{t("copias.llevar.paraOtro")}</strong>
              <small className="muted">{t("copias.llevar.paraOtroAyuda")}</small>
            </button>
          </div>
        </>
      )}

      {plan && !made && last && (
        <>
          <h3>{t("copias.llevar.preguntaDonde")}</h3>
          <p>{plan.whole ? t("copias.llevar.queLlevaTodo") : t(plan.files === 1 ? "copias.llevar.queLlevaUno" : "copias.llevar.queLleva", { n: plan.files })}</p>
          <p>{t("copias.llevar.sinCopias")}</p>
          <div className="banner warn">{t("copias.llevar.aviso")}</div>
          {busy && wait(t("copias.llevar.guardando"))}
        </>
      )}

      {made && (
        <>
          <div className="banner ok">
            <strong>{t("copias.llevar.hecho")}</strong> <code>{made.path}</code>
            <span>{t("copias.llevar.tamano", { tamano: size(made.bytes) })}</span>
          </div>
          <p>{t("copias.llevar.seguir")}</p>
          <div className="banner warn">{t("copias.llevar.aviso")}</div>
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
