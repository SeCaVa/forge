import { useEffect, useSyncExternalStore } from "react";
import { heardNow, hush, listen, watchHeard } from "../lib/listen";
import { errorText } from "./ErrorBox";
import { t } from "../i18n";

interface Props {
  /** What tells it from anything else that can be heard: two buttons with the same one are the same. */
  id: string;
  /** What is heard, for whoever does not see the button. */
  name: string;
  /** Brings the sound. */
  get: () => Promise<string>;
  /** With words next to the sign. */
  label?: string;
  disabled?: boolean;
}

/** ▶: hears a song, a sound or a cry, and stops it. Hearing is no answer to any question. */
export default function Listen({ id, name, get, label, disabled }: Props) {
  const heard = useSyncExternalStore(watchHeard, heardNow);
  const state = heard?.key === id ? heard.state : null;
  // What is no longer on the screen is no longer heard.
  useEffect(() => () => hush(id), [id]);
  const words = t(state === "playing" || state === "loading" ? "sonido.stop" : "sonido.listen", { name });
  return (
    <button
      type="button"
      className={`listen ${state ?? ""}`}
      data-browse
      data-listen={id}
      disabled={disabled}
      aria-label={words}
      title={state === "failed" ? `${t("sonido.failed")} ${errorText(heard?.error)}` : words}
      onClick={(e) => {
        e.stopPropagation();
        void listen(id, get);
      }}
    >
      <span aria-hidden>{state === "loading" ? "…" : state === "playing" ? "■" : state === "failed" ? "⚠" : "▶"}</span>
      {label && ` ${state === "playing" ? t("sonido.stopShort") : label}`}
    </button>
  );
}
