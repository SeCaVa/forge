import { type EnvReport } from "../lib/api";
import { useLog } from "../lib/useLog";
import { t } from "../i18n";
import ErrorBox from "../components/ErrorBox";
import LogPanel from "../components/LogPanel";
import ProgressBar from "../components/ProgressBar";

export interface SetupState {
  busy: boolean;
  /** The computer has to restart to go on. */
  reboot: boolean;
  /** Why it could not be done. */
  error: unknown;
}

interface Props {
  /** What the PC has, if it is known. */
  env: EnvReport | null;
  /** It is being looked at right now. */
  checking: boolean;
  /** Why it could not be looked at. */
  problem: unknown;
  /** How the installation goes: it is not of this screen, that the person can leave in the middle of it. */
  state: SetupState;
  onPrepare: () => void;
  onRefresh: () => void;
}

export default function Setup({ env, checking, problem, state, onPrepare, onRefresh }: Props) {
  const { busy, reboot, error } = state;
  const log = useLog();

  const prepare = () => {
    log.clear();
    onPrepare();
  };

  const windows = env?.host.kind === "wsl";
  /** What the window that puts Ubuntu asks for. */
  const ubuntu = windows && env?.checks.some((c) => c.id === "distro" && !c.ok) && <p className={busy ? undefined : "muted"}>{t("setup.ubuntu")}</p>;
  return (
    <div className="page">
      <h1>{t("setup.title")}</h1>
      <p className="lead">{t("setup.intro")}</p>
      <ErrorBox error={error ?? problem} />
      {reboot && <div className="banner warn">{t("setup.reboot")}</div>}
      {env?.ready && <div className="banner ok">{t("setup.ready")}</div>}
      {busy && (
        <ProgressBar task="setup" title={t("progress.setup.title")} note={t("setup.preparing")}>
          {ubuntu}
        </ProgressBar>
      )}
      <ul className="checks">
        {env?.checks.map((c) => (
          <li key={c.id} className={c.ok ? "ok" : "missing"}>
            <span className="mark" aria-hidden>{c.ok ? "✓" : "✗"}</span>
            <span>{t(`env.checks.${c.id}`)}</span>
            {c.detail && <small>{c.detail}</small>}
          </li>
        ))}
      </ul>
      <div className="row">
        {!env?.ready && (
          <button className="primary" id="setup-go" disabled={busy || checking} onClick={prepare}>
            {t("setup.prepare")}
          </button>
        )}
        <button id="setup-look" disabled={busy || checking} onClick={onRefresh}>
          {t("setup.check")}
        </button>
      </div>
      {windows && !env?.ready && <p className="muted">{t("setup.admin")}</p>}
      {!busy && ubuntu}
      {checking && !busy && <p className="muted">{t("setup.checking")}</p>}
      {log.lines.length > 0 && <LogPanel lines={log.lines} />}
    </div>
  );
}
