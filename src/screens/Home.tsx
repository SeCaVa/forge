import { useEffect, useState } from "react";
import { api, inTauri, type NewVersion, type PackFound, type Project, type Recent } from "../lib/api";
import { chooseFile } from "../lib/files";
import { chooseFolder } from "../lib/folder";
import { cardFor } from "../lib/firstSteps";
import { openGuide } from "../lib/guide";
import { chooseLanguage } from "../lib/language";
import { useWorking } from "../lib/useProgress";
import { LANGUAGES, language, t, type Language } from "../i18n";
import ErrorBox from "../components/ErrorBox";
import NewVersionBanner from "../components/NewVersion";
import NewProjectWizard from "./NewProjectWizard";
import UnpackWizard from "./UnpackWizard";

interface Props {
  /** Whether the PC has what Forge needs, as far as it is known. */
  env: "checking" | "ready" | "missing";
  /** Why the project that was open has been closed, if Forge had to close it. */
  problem?: unknown;
  /** There is a newer Forge than this one. */
  newer?: NewVersion | null;
  onOpen: (p: Project) => void;
  onSetup: () => void;
}

export default function Home({ env, problem, newer, onOpen, onSetup }: Props) {
  /** `null` until they have been read: which card goes first depends on them. */
  const [recent, setRecent] = useState<Recent[] | null>(null);
  const [path, setPath] = useState("");
  /** Nobody has said in which language they want Forge: it has just arrived, or it only spoke Spanish until now. */
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  /** The PC being prepared, or a game being made: a new version would cut them short. */
  const working = useWorking();
  const [error, setError] = useState<unknown>(null);
  const [creating, setCreating] = useState(false);
  /** The file of a project that has been chosen, and what is in it. */
  const [packed, setPacked] = useState<{ file: string; found: PackFound } | null>(null);

  useEffect(() => {
    api
      .readSettings()
      .then((s) => {
        setRecent(s.recent);
        setAsking(!s.language);
      })
      .catch((e) => {
        setRecent([]);
        setError(e);
      });
  }, []);

  const speak = (lang: Language) => {
    setError(null);
    chooseLanguage(lang)
      .then(() => setAsking(false))
      .catch(setError);
  };

  const run = async (task: () => Promise<Project>) => {
    setBusy(true);
    setError(null);
    try {
      onOpen(await task());
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const choose = async () => {
    const folder = await chooseFolder();
    if (folder) await run(() => api.openProject(folder));
  };

  const unpack = async () => {
    const file = await chooseFile(t("copias.llevar.tipo"), "zip");
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      setPacked({ file, found: await api.packLook(file) });
    } finally {
      setBusy(false);
    }
  };

  /** Off the list, and nothing else: the project stays where it is. */
  const forget = async (root: string) => {
    setError(null);
    try {
      const s = await api.readSettings();
      s.recent = s.recent.filter((r) => r.root !== root);
      await api.saveSettings(s);
      setRecent(s.recent);
    } catch (e) {
      setError(e);
    }
  };

  /** The last one that was opened, to go on with it, and the rest. With none yet, a new one comes first. */
  const [last, ...others] = (recent ?? []) as [Recent | undefined, ...Recent[]];
  const listed = (r: Recent, first = false) => (
    <li key={r.root}>
      <button className={first ? "primary" : ""} disabled={busy} onClick={() => run(() => api.openProject(r.root))}>
        <strong>{r.name}</strong>
        <small>{r.root}</small>
      </button>
      <button className="ghost" disabled={busy} title={t("home.forget")} aria-label={t("home.forgetOf", { name: r.name })} onClick={() => forget(r.root)}>
        ✕
      </button>
    </li>
  );

  const mine = (
    <section key="mine" className="card">
      <h2>{t(last ? "home.continue" : "home.recent")}</h2>
      {last ? (
        <ul className="recent">{listed(last, true)}</ul>
      ) : (
        <>
          <p className="muted">{t("home.noRecent")}</p>
          <p>{t("guia.ui.first")}</p>
          <button id="home-guide" onClick={() => openGuide()}>
            {t("guia.ui.firstOpen")}
          </button>
        </>
      )}
      {others.length > 0 && (
        <>
          <h3>{t("home.others")}</h3>
          <ul className="recent">{others.map((r) => listed(r))}</ul>
        </>
      )}
    </section>
  );
  const fresh = (
    <section key="new" className="card">
      <h2>{t("home.new")}</h2>
      <p className="muted">{t("home.newHelp")}</p>
      <button className="primary" id="project-new" disabled={busy || env !== "ready"} onClick={() => setCreating(true)}>
        {t("home.create")}
      </button>
      {env === "checking" && <p className="muted">{t("home.checking")}</p>}
    </section>
  );

  return (
    <div className="page">
      <header className="hero">
        <h1>{t("nav.home")}</h1>
        <p>{t("app.tagline")}</p>
      </header>

      {asking && (
        <div className="banner" id="home-language">
          <span>{t("home.language")}</span>
          {Object.entries(LANGUAGES).map(([id, name]) => (
            <button key={id} lang={id} data-language={id} className={id === language() ? "primary" : ""} onClick={() => speak(id as Language)}>
              {name}
            </button>
          ))}
        </div>
      )}
      {newer && <NewVersionBanner found={newer} wait={busy || working || env === "checking" ? t("version.waitBusy") : null} />}
      {env === "missing" && (
        <div className="banner warn">
          <span>{t("home.notReady")}</span>
          <button onClick={onSetup}>{t("home.goSetup")}</button>
        </div>
      )}
      {!!problem && !error && (
        <div className="banner warn" role="alert">
          {t("home.closedAgain")}
        </div>
      )}
      <ErrorBox error={error ?? problem} />

      <div className="cards">{recent && (last ? [mine, fresh] : [fresh, mine])}</div>

      <section className="other-ways">
        <h2>{t("home.elsewhere")}</h2>
        <div>
          <h3>{t("copias.traer.titulo")}</h3>
          <p className="muted">{t("copias.traer.ayuda")}</p>
          <button id="open-packed" disabled={busy || env !== "ready"} onClick={() => unpack().catch(setError)}>
            📦 {t("copias.traer.boton")}
          </button>
        </div>
        <div>
          <h3>{t("home.open")}</h3>
          <p className="muted">{t("home.openHelp")}</p>
          <div className="row">
            <input value={path} aria-label={t("home.open")} placeholder={t("home.openPlaceholder")} onChange={(e) => setPath(e.target.value)} />
            <button disabled={busy || !path.trim()} onClick={() => run(() => api.openProject(path.trim()))}>
              {t("home.openButton")}
            </button>
            {inTauri && (
              <button disabled={busy} onClick={() => choose().catch(setError)}>
                {t("home.chooseFolder")}
              </button>
            )}
          </div>
        </div>
      </section>
      {creating && (
        <NewProjectWizard
          onClose={() => setCreating(false)}
          onCreated={(p) => {
            cardFor(p.root, !last);
            onOpen(p);
          }}
        />
      )}
      {packed && <UnpackWizard {...packed} onClose={() => setPacked(null)} onCreated={onOpen} />}
    </div>
  );
}
