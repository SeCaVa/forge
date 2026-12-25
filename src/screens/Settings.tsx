import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { api, inTauri, type NewVersion, type Settings, type Version } from "../lib/api";
import { LANGUAGES, t, type Language } from "../i18n";
import { chooseFolder } from "../lib/folder";
import { chooseLanguage } from "../lib/language";
import ErrorBox from "../components/ErrorBox";
import NewVersionBanner from "../components/NewVersion";

type PathKey = "emulator_path" | "base_rom_emerald" | "base_rom_firered" | "projects_dir" | "wsl_distro";

interface Props {
  version: Version | null;
  newer: NewVersion | null;
  onFound: (v: NewVersion | null) => void;
  /** Forge is doing something that must not be cut short, and says what. */
  wait: string | null;
}

export default function SettingsScreen({ version, newer, onFound, wait }: Props) {
  const [s, setS] = useState<Settings | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [logPath, setLogPath] = useState("");
  /** Looking for a newer Forge: before, at it, and with nothing found. */
  const [look, setLook] = useState<"no" | "looking" | "newest">("no");

  useEffect(() => {
    api.readSettings().then(setS).catch(setError);
    api.logPath().then(setLogPath);
  }, []);
  // Without what was saved there is nothing to show: saving from here would write over it.
  if (!s) return <div className="page">{error ? <ErrorBox error={error} /> : t("common.loading")}</div>;

  const set = (k: PathKey, v: string) => {
    setSaved(false);
    // «Copiar como ruta de acceso» gives it between quotes.
    const path = v.replace(/^\s*"(.*)"\s*$/, "$1");
    setS({ ...s, [k]: path.trim() === "" ? null : path });
  };

  const pick = async (k: PathKey, filters?: { name: string; extensions: string[] }[]) => {
    if (!inTauri) return;
    const folder = k === "projects_dir";
    const chosen = await (folder ? chooseFolder() : open({ multiple: false, directory: false, filters }));
    if (typeof chosen === "string") set(k, chosen);
  };

  /** At once, and apart from the rest, that may be half written. */
  const speak = (lang: Language | null) => {
    setError(null);
    chooseLanguage(lang)
      .then(() => setS((now) => now && { ...now, language: lang }))
      .catch(setError);
  };

  const save = async () => {
    setError(null);
    try {
      await api.saveSettings(s);
      // The folder of the projects may have been written another way when saving it.
      setS(await api.readSettings());
      setSaved(true);
    } catch (e) {
      setError(e);
    }
  };

  const lookForNewer = async () => {
    setError(null);
    setLook("looking");
    try {
      const found = await api.newVersion();
      onFound(found);
      setLook(found ? "no" : "newest");
    } catch (e) {
      setError(e);
      setLook("no");
    }
  };

  const gba = [{ name: t("settings.gbaRom"), extensions: ["gba"] }];
  const field = (k: PathKey, label: string, help?: string, filters?: typeof gba, choose = true) => (
    <label className="field" key={k} data-setting={k}>
      <span>{label}</span>
      <div className="row">
        <input value={s[k] ?? ""} onChange={(e) => set(k, e.target.value)} />
        {choose && inTauri && <button onClick={() => pick(k, filters)}>{t("settings.choose")}</button>}
      </div>
      {help && <small className="muted">{help}</small>}
    </label>
  );

  return (
    <div className="page narrow">
      <h1>{t("settings.title")}</h1>
      <ErrorBox error={error} />
      <label className="field" data-setting="language">
        <span>{t("settings.language")}</span>
        <select value={s.language ?? ""} onChange={(e) => speak((e.target.value || null) as Language | null)}>
          <option value="">{t("settings.languageSystem")}</option>
          {Object.entries(LANGUAGES).map(([id, name]) => (
            <option key={id} value={id} lang={id}>
              {name}
            </option>
          ))}
        </select>
        <small className="muted">{t("settings.languageHelp")}</small>
      </label>
      {field("emulator_path", t("settings.emulator"), t("settings.emulatorHelp"))}
      {field("base_rom_emerald", t("settings.baseEmerald"), t("settings.baseHelp"), gba)}
      {field("base_rom_firered", t("settings.baseFirered"), t("settings.baseHelp"), gba)}
      {field("projects_dir", t("settings.projectsDir"), t("settings.projectsDirHelp"))}
      {field("wsl_distro", t("settings.distro"), undefined, undefined, false)}
      <label className="field" data-setting="log">
        <span>{t("settings.log")}</span>
        <div className="row">
          <input value={logPath} readOnly />
          {inTauri && <button onClick={() => revealItemInDir(logPath).catch(setError)}>{t("settings.openLog")}</button>}
        </div>
        <small className="muted">{t("settings.logHelp")}</small>
      </label>
      {version && (
        <div className="field">
          <span>{t("version.title")}</span>
          <p>{t("version.current", { version: version.actual })}</p>
          {newer && <NewVersionBanner found={newer} wait={wait} />}
          {version.se_actualiza ? (
            <>
              <div className="row">
                <button disabled={look === "looking"} onClick={lookForNewer}>
                  {t("version.look")}
                </button>
                {look !== "no" && <span className="muted">{t(`version.${look}`)}</span>}
              </div>
              <label className="follow-ask">
                <input
                  type="checkbox"
                  checked={!s.no_look_for_versions}
                  onChange={(e) => {
                    setSaved(false);
                    setS({ ...s, no_look_for_versions: !e.target.checked });
                  }}
                />
                {t("version.always")}
              </label>
            </>
          ) : (
            <small className="muted">{t("version.trial")}</small>
          )}
        </div>
      )}
      <div className="row">
        <button className="primary" onClick={save}>
          {t("settings.save")}
        </button>
        {saved && <span className="muted">{t("settings.saved")}</span>}
      </div>
    </div>
  );
}
