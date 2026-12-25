import { askHelp, partOf, partTitle, type PartId } from "../lib/guide";
import { t } from "../i18n";

/** The «?» of a stage or of a window: the bit of the guide that tells about it opens on top, and nothing is lost. */
export default function HelpMark({ about }: { about: PartId }) {
  const says = t("guia.ui.help", { what: partTitle(partOf(about).chapter.id, about) });
  return (
    <button type="button" className="help-mark" data-help={about} title={says} aria-label={says} onClick={() => askHelp(about)}>
      ?
    </button>
  );
}
