import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, inTauri, LOOK_AGAIN, type EnvReport, type NewVersion, type Project, type Version } from "./lib/api";
import { confirmAsk } from "./lib/ask";
import { somethingUnsaved } from "./lib/unsaved";
import { somethingGoing, useWorking } from "./lib/useProgress";
import { GUIDE, HELP, partOf, PLACES, pointAt, type PartId, type Place } from "./lib/guide";
import type { Section } from "./lib/sections";
import { language, onLanguage, t } from "./i18n";
import Guide, { type Reading } from "./screens/Guide";
import Home from "./screens/Home";
import Setup, { type SetupState } from "./screens/Setup";
import SettingsScreen from "./screens/Settings";
import ProjectScreen, { type Visiting } from "./screens/Project";
import ErrorBoundary from "./components/ErrorBoundary";
import { errorText } from "./components/ErrorBox";
import HelpWindow from "./components/HelpWindow";
import NavItem from "./components/NavItem";
import ProgressBar from "./components/ProgressBar";
import ProjectNav from "./components/ProjectNav";
import { windowOpen } from "./components/useModal";

/** «Mis juegos», where the open project is seen while there is one, and the two that can be over it. */
type Screen = "home" | "setup" | "settings";

/** Opens links in the user's browser; inside the app window they would replace Forge. */
function external(e: React.MouseEvent<HTMLAnchorElement>) {
  if (!inTauri) return;
  e.preventDefault();
  openUrl(e.currentTarget.href).catch((err) => api.logError(`enlace: ${err}`));
}

export default function App() {
  // All of it is said again when the language changes.
  const tongue = useSyncExternalStore(onLanguage, language);
  const [screen, setScreen] = useState<Screen>("home");
  const [project, setProject] = useState<Project | null>(null);
  const [env, setEnv] = useState<EnvReport | null>(null);
  /** Whether the PC is being looked at, that may take a few seconds: nothing is said of it until then. */
  const [checking, setChecking] = useState(true);
  const [envError, setEnvError] = useState<unknown>(null);
  /** «Preparar mi PC» at work, and how it went. It goes on while the person looks at other screens. */
  const [setup, setSetup] = useState<SetupState>({ busy: false, reboot: false, error: null });
  /** Grows each time the open project is opened again in place: its screen starts anew, with nothing of before. */
  const [opened, setOpened] = useState(0);
  /** The project was opened again because Forge finished an earlier change behind what was on screen. */
  const [behind, setBehind] = useState(false);
  /** Why the project could not be opened again when it had to be: it has been closed, and Home says so. */
  const [lost, setLost] = useState<unknown>(null);
  const [version, setVersion] = useState<Version | null>(null);
  const working = useWorking();
  /** The newer Forge there is, if one has been found. */
  const [newer, setNewer] = useState<NewVersion | null>(null);
  /** «Guía» is on screen. The open project waits behind, as it was. */
  const [guiding, setGuiding] = useState(false);
  const [reading, setReading] = useState<Reading>({ chapter: "start" });
  /** What a «?» asked for, and whether a window waits behind it. */
  const [help, setHelp] = useState<{ about: PartId; over: boolean } | null>(null);
  /** Takes the open project to where something is done, or to one of its sections. */
  const visiting = useRef<Visiting | null>(null);
  /** The section the open project is at, that says it. */
  const [at, setAt] = useState<Section>("route");

  const refreshEnv = async () => {
    setChecking(true);
    setEnvError(null);
    try {
      setEnv(await api.checkEnv());
    } catch (e) {
      setEnv(null);
      setEnvError(e);
    } finally {
      setChecking(false);
    }
  };
  const prepare = async () => {
    setSetup({ busy: true, reboot: false, error: null });
    try {
      const reboot = await api.prepareEnv();
      setSetup({ busy: false, reboot, error: null });
    } catch (error) {
      setSetup({ busy: false, reboot: false, error });
    }
    // Even if it failed: part of it may be there now.
    void refreshEnv();
  };
  useEffect(() => {
    // Without the network there is nothing to say: whoever looks for it in «Ajustes» is told why it cannot be.
    const look = async () => {
      const [v, s] = await Promise.all([api.version(), api.readSettings()]);
      setVersion(v);
      if (v.se_actualiza && !s.no_look_for_versions) setNewer(await api.newVersion());
    };
    look().catch(() => {});
    refreshEnv();
    // Errors outside React's render (promises, event handlers) go to forge.log too.
    const onError = (e: ErrorEvent) => api.logError(`${e.message} @ ${e.filename}:${e.lineno}`);
    const onRejection = (e: PromiseRejectionEvent) => api.logError(`promesa: ${JSON.stringify(e.reason)}`);
    window.addEventListener("error", onError);
    window.addEventListener("unhandledrejection", onRejection);
    return () => {
      window.removeEventListener("error", onError);
      window.removeEventListener("unhandledrejection", onRejection);
    };
  }, []);

  const root = project?.root;
  useEffect(() => {
    if (!root) return;
    // Not for a project that has been closed meanwhile, or changed for another.
    let alive = true;
    /** How many times it has been asked for, and whether it is being opened right now. */
    let asked = 0;
    let opening = false;
    /** What there is to say on the screen that stays, kept while one opening follows another. */
    let late = false;
    let written = 0;
    const again = async (e: Event) => {
      asked++;
      late ||= (e as CustomEvent<string>).detail === "behind";
      // Asked for again while it is being opened: it is opened once more after that, because the first time
      // may have read the project before whatever this one is about. One screen stays, and it says it all.
      if (opening) return;
      opening = true;
      try {
        let p: Project;
        let served: number;
        do {
          served = asked;
          p = await api.openProject(root);
          written += p.finished ?? 0;
        } while (alive && served < asked);
        if (!alive) return;
        setBehind(late);
        setProject({ ...p, finished: written });
        setOpened((n) => n + 1);
      } catch (failed) {
        if (!alive) return;
        // What is on screen shows the project as it was before Forge wrote behind it, and nothing can be
        // saved from there. It is closed, with the reason: from Home it is one click to open it again.
        setLost(failed);
        setProject(null);
        setBehind(false);
        setGuiding(false);
        setScreen("home");
      } finally {
        opening = false;
        late = false;
        written = 0;
      }
    };
    window.addEventListener(LOOK_AGAIN, again);
    return () => {
      alive = false;
      window.removeEventListener(LOOK_AGAIN, again);
    };
  }, [root]);

  // What the open project has read is called as in the language of before: it is opened again, in the new one.
  const spoken = useRef(tongue);
  useEffect(() => {
    if (spoken.current === tongue) return;
    spoken.current = tongue;
    if (root) window.dispatchEvent(new CustomEvent(LOOK_AGAIN));
  }, [tongue, root]);

  /** What the open project has to do before it is left: save what is only on screen. */
  const leaving = useRef<(() => Promise<void>) | null>(null);
  /** The person is being asked whether to leave. */
  const asking = useRef(false);
  const sure = async (text: string) => {
    asking.current = true;
    try {
      return await confirmAsk(text);
    } finally {
      asking.current = false;
    }
  };
  /** Saves it. `false` if there is something that cannot be saved and the person would rather stay. */
  const saved = async () => {
    if (somethingUnsaved() && !(await sure(t("wizard.leaveAsk")))) return false;
    if (!leaving.current) return true;
    // What is being typed counts when the box is left, and then it takes a moment to reach the screen.
    (document.activeElement as HTMLElement | null)?.blur();
    await new Promise((done) => setTimeout(done));
    try {
      await leaving.current?.();
      return true;
    } catch (e) {
      return sure(t("project.leaveUnsaved", { why: errorText(e) }));
    }
  };
  /** Leaves what is on screen, with everything of the open project saved, if there is one. */
  const leave = async (s: Screen) => {
    if (await saved()) go(s);
  };
  /** Before the window goes, and with it whatever is being made. */
  const closable = async () => !(somethingGoing() && !(await sure(t("project.closeWorking")))) && (await saved());
  const beforeClosing = useRef(closable);
  beforeClosing.current = closable;
  useEffect(() => {
    if (!inTauri) return;
    // Closing the window a second time while it is still saving closes it whatever happens, but not over a question.
    let closing = false;
    const off = getCurrentWindow().onCloseRequested(async (e) => {
      if (closing) {
        if (asking.current) e.preventDefault();
        return;
      }
      closing = true;
      if (!(await beforeClosing.current())) e.preventDefault();
      closing = false;
    });
    return () => void off.then((stop) => stop());
  }, []);

  useEffect(() => {
    const onHelp = (e: Event) => setHelp({ about: (e as CustomEvent<PartId>).detail, over: windowOpen() });
    const onGuide = (e: Event) => {
      const about = (e as CustomEvent<PartId | undefined>).detail;
      const at = about && partOf(about);
      setHelp(null);
      setReading(at ? { chapter: at.chapter.id, part: about } : { chapter: "start" });
      setGuiding(true);
    };
    window.addEventListener(HELP, onHelp);
    window.addEventListener(GUIDE, onGuide);
    return () => {
      window.removeEventListener(HELP, onHelp);
      window.removeEventListener(GUIDE, onGuide);
    };
  }, []);

  /** «Llévame allí»: to the screen where it is done, or to its place in the open project. */
  const visit = async (place: Place) => {
    const to = PLACES[place];
    setHelp(null);
    if ("screen" in to) {
      if (!(await saved())) return;
      go(to.screen);
      pointAt(to.point);
    } else {
      toProject();
      visiting.current?.place(place);
    }
  };

  /** The open project is what is on screen again. */
  const toProject = () => {
    setGuiding(false);
    setScreen("home");
  };
  /** «Mis juegos» closes the open project. The other two are only over it, as the guide is, and it waits behind. */
  const go = (s: Screen) => {
    setGuiding(false);
    if (s === "home") {
      setProject(null);
      setBehind(false);
    }
    setLost(null);
    setScreen(s);
  };
  const open = (p: Project) => {
    setBehind(false);
    setLost(null);
    setAt("route");
    setProject(p);
    // What has changed since the last copy is kept, behind: if it cannot be, the list of copies says why.
    api.copyOnOpen(p.root).catch(() => {});
  };

  /** What is on screen, whatever waits behind it. */
  const shown = guiding ? "guide" : project && screen === "home" ? "project" : screen;
  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="brand">
          <img src="/icono.svg" alt="" width={36} height={36} />
          <div>
            <strong>{t("app.name")}</strong>
            <small>{version ? `v${version.actual}` : "\u00a0"}</small>
          </div>
        </div>
        {project && (
          <ProjectNav
            project={project}
            at={at}
            behind={shown !== "project"}
            onGo={(s) => {
              toProject();
              visiting.current?.section(s);
            }}
          />
        )}
        <div className={project ? "nav-forge apart" : "nav-forge"}>
          <NavItem id="nav-home" icon="📁" here={shown === "home"} onClick={() => leave("home")}>
            {t("nav.home")}
          </NavItem>
          <NavItem id="nav-guide" icon="❔" here={shown === "guide"} onClick={() => setGuiding(true)}>
            {t("guia.ui.nav")}
          </NavItem>
          <NavItem id="nav-settings" icon="⚙️" here={shown === "settings"} onClick={() => leave("settings")}>
            {t("nav.settings")}
          </NavItem>
          <NavItem id="nav-setup" icon="🛠️" here={shown === "setup"} onClick={() => leave("setup")}>
            {t("nav.setup")}
            {env && !env.ready && !setup.busy && <span className="dot" aria-hidden />}
            {setup.busy && <ProgressBar small task="setup" title={t("progress.setup.title")} />}
          </NavItem>
        </div>
        <footer className="support">
          <span>{t("footer.support")}</span>
          <a href="https://ko-fi.com/secava" target="_blank" rel="noreferrer" onClick={external}>
            Ko-fi
          </a>
          <a href="https://www.patreon.com/secava" target="_blank" rel="noreferrer" onClick={external}>
            Patreon
          </a>
          <a href="https://github.com/sponsors/SeCaVa" target="_blank" rel="noreferrer" onClick={external}>
            GitHub Sponsors
          </a>
        </footer>
      </nav>
      <main className="content">
        {guiding && (
          <ErrorBoundary onReset={() => setGuiding(false)}>
            <Guide at={reading} onAt={setReading} project={project?.manifest.name ?? null} onVisit={visit} onBack={toProject} />
          </ErrorBoundary>
        )}
        {project && (
          <div className="behind-guide" hidden={shown !== "project"}>
            <ErrorBoundary onReset={() => go("home")}>
              <ProjectScreen key={opened} project={project} behind={behind} leaving={leaving} visiting={visiting} onSection={setAt} />
            </ErrorBoundary>
          </div>
        )}
        <div className="behind-guide" hidden={guiding}>
          <ErrorBoundary onReset={project ? toProject : () => go("home")}>
            {screen === "setup" ? (
              <Setup env={env} checking={checking} problem={envError} state={setup} onPrepare={prepare} onRefresh={refreshEnv} />
            ) : screen === "settings" ? (
              <SettingsScreen version={version} newer={newer} onFound={setNewer} wait={setup.busy ? t("version.waitSetup") : working ? t("version.waitGame") : null} />
            ) : project ? null : (
              <Home env={env?.ready ? "ready" : checking ? "checking" : "missing"} problem={lost} newer={newer} onOpen={open} onSetup={() => go("setup")} />
            )}
          </ErrorBoundary>
        </div>
      </main>
      {help && <HelpWindow key={help.about} about={help.about} open={project !== null} onVisit={help.over ? undefined : visit} onClose={() => setHelp(null)} />}
    </div>
  );
}
