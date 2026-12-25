// The language of Forge, as it is kept in the settings.
import { chosenLanguage, setLanguage, type Language } from "../i18n";
import { api, type Settings } from "./api";

/** Puts Forge in the language that was chosen, if one was. What keeps the settings from being read, whoever needs them says. */
export const knownLanguage = (): Promise<void> =>
  api
    .readSettings()
    .then((s) => setLanguage(chosenLanguage(s.language)))
    .catch(() => {});

/** Puts Forge in a language, or in that of the system, now and from now on. Answers the settings as they are kept. */
export async function chooseLanguage(lang: Language | null): Promise<Settings> {
  setLanguage(chosenLanguage(lang));
  const s = { ...(await api.readSettings()), language: lang };
  await api.saveSettings(s);
  return s;
}
