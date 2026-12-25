import type { ReactNode } from "react";
import { t } from "../i18n";

/** Something that went well, told over a corner of the screen: what is being done under it does not move. */
export default function GoodNews({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  return (
    <div className="banner ok good-news" role="status">
      <button className="ghost small" onClick={onClose} title={t("common.close")} aria-label={t("common.close")}>
        ×
      </button>
      {children}
    </div>
  );
}
