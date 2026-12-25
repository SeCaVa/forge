import { useState } from "react";
import { api, type PackFound, type Project } from "../lib/api";
import { when } from "../lib/copies";
import ErrorBox from "../components/ErrorBox";
import ProgressBar from "../components/ProgressBar";
import Wizard from "../components/Wizard";
import { NAME_MAX, typedName, validName } from "./NewProjectWizard";
import { t } from "../i18n";

interface Props {
  /** The file that was chosen. */
  file: string;
  found: PackFound;
  onClose: () => void;
  onCreated: (p: Project) => void;
}

/** «Abrir un proyecto guardado en un archivo»: whether it is the one, and what it is called here. */
export default function UnpackWizard({ file, found, onClose, onCreated }: Props) {
  const [step, setStep] = useState(0);
  const [name, setName] = useState(found.suggested);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const open = async () => {
    setBusy(true);
    setError(null);
    try {
      onCreated(await api.packOpen(file, typedName(name)));
    } catch (e) {
      setError(e);
      setBusy(false);
    }
  };

  return (
    <Wizard
      guide="file"
      title={t("copias.traer.titulo")}
      step={step}
      total={2}
      busy={busy}
      onClose={onClose}
      onBack={step > 0 ? () => setStep(0) : undefined}
      onNext={step === 0 ? () => setStep(1) : () => void open()}
      nextLabel={step === 1 ? t("copias.traer.abrir") : undefined}
      nextDisabled={step === 1 && !validName(name)}
    >
      {step === 0 && (
        <>
          <h3>{t("copias.traer.preguntaEste")}</h3>
          <dl className="summary">
            <dt>{t("copias.traer.nombre")}</dt>
            <dd>{found.name}</dd>
            <dt>{t("copias.traer.juego")}</dt>
            <dd>{t(`home.${found.game}`)}</dd>
            <dt>{t("copias.traer.idioma")}</dt>
            <dd>{t(`newProject.base.${found.base}`)}</dd>
            <dt>{t("copias.traer.guardado")}</dt>
            <dd>{when(found.at)}</dd>
          </dl>
          <div className="banner warn">{t("copias.traer.aviso")}</div>
          {found.elsewhere && <div className="banner warn">{t("copias.traer.otroSitio", { sitio: found.elsewhere.replace(/^https:\/\//, "") })}</div>}
        </>
      )}

      {step === 1 && (
        <>
          <h3>{t("copias.traer.preguntaNombre")}</h3>
          <input autoFocus value={name} maxLength={NAME_MAX} onChange={(e) => setName(e.target.value)} disabled={busy} />
          <p className="muted small">{t("copias.traer.nombreAyuda")}</p>
          {busy ? (
            <ProgressBar task="download" title={t("copias.traer.abriendo")} note={t("progress.download.note")} start={found.whole ? t("progress.download.now.place") : undefined} />
          ) : (
            <p className="muted small">{t(found.whole ? "copias.traer.sinDescarga" : "copias.traer.descarga")}</p>
          )}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
