import { useEffect, useState } from "react";
import { api, onVersionProgress, type NewVersion } from "../lib/api";
import { t } from "../i18n";
import ErrorBox from "./ErrorBox";

interface Props {
  found: NewVersion;
  /** Forge is doing something that must not be cut short, and says what. */
  wait?: string | null;
}

/** «Hay una versión nueva de Forge»: what it brings and the button that puts it in place of this one. */
export default function NewVersionBanner({ found, wait }: Props) {
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<number | null>(null);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    const off = onVersionProgress(({ bytes, total }) => setDone(total ? Math.min(100, Math.floor((bytes * 100) / total)) : null));
    return () => void off.then((stop) => stop());
  }, []);

  const put = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.putNewVersion();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="banner ok new-version" role="status">
      <strong>{t("version.found", { version: found.version })}</strong>
      <button className="primary" disabled={busy || !!wait} onClick={put}>
        {t("version.put")}
      </button>
      <small>{wait ?? (busy ? (done === null ? t("version.downloading") : t("version.downloaded", { n: done })) : t("version.putHelp"))}</small>
      {found.novedades.trim() && (
        <details>
          <summary>{t("version.news")}</summary>
          <p className="news">{found.novedades.trim()}</p>
        </details>
      )}
      <ErrorBox error={error} />
    </div>
  );
}
