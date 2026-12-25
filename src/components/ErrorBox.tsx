import { isForgeError } from "../lib/api";
import { t, has } from "../i18n";

/** A failure in plain words. */
export function errorText(error: unknown): string {
  const code = isForgeError(error) ? error.code : "internal";
  return has(`errors.${code}`) ? t(`errors.${code}`) : t("errors.internal");
}

/** Explains a failure in plain words, with the raw detail tucked away. */
export default function ErrorBox({ error }: { error: unknown }) {
  if (!error) return null;
  const detail = isForgeError(error) ? error.detail : String(error);
  return (
    <div className="banner error" role="alert">
      <strong>{errorText(error)}</strong>
      {detail && (
        <details>
          <summary>{t("common.details")}</summary>
          <code>{detail}</code>
        </details>
      )}
    </div>
  );
}
