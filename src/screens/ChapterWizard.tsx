import { useEffect, useState } from "react";
import { api, type Chapter, type MapEntry, type MapView, type Story } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import Wizard from "../components/Wizard";
import { placeName } from "../lib/places";
import { t } from "../i18n";

/** A new chapter, the name and the note of one, or one more place for it. */
export type ChapterMode = { kind: "new" } | { kind: "edit"; chapter: Chapter } | { kind: "place"; chapter: Chapter };

type Step = "name" | "note" | "where";
type Where = "new" | "existing" | "later";

const NAME_MAX = 40;
const NOTE_MAX = 400;

interface Props {
  root: string;
  story: Story;
  maps: MapEntry[];
  mode: ChapterMode;
  onClose: () => void;
  /** The story as it was kept. `newPlaceFor`: the chapter that is waiting for a place that has to be made now. */
  onSaved: (story: Story, newPlaceFor?: string) => void;
}

/** «Capítulo»: what it is called, what happens in it and where. One question at a time. */
export default function ChapterWizard({ root, story, maps, mode, onClose, onSaved }: Props) {
  const had = mode.kind === "new" ? null : mode.chapter;
  const [at, setAt] = useState(0);
  const [name, setName] = useState(mode.kind === "edit" ? mode.chapter.name : "");
  const [note, setNote] = useState(mode.kind === "edit" ? mode.chapter.note : "");
  const [where, setWhere] = useState<Where>("new");
  const [map, setMap] = useState("");
  const [view, setView] = useState<MapView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const steps: Step[] = mode.kind === "new" ? ["name", "note", "where"] : mode.kind === "edit" ? ["name", "note"] : ["where"];
  const step = steps[Math.min(at, steps.length - 1)];
  const last = at === steps.length - 1;

  // The picture of the place, to see which one it is.
  useEffect(() => {
    if (where !== "existing" || !map || view?.name === map) return;
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => live && setView(v))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, where, map, view?.name]);

  const typed = name.split(/\s+/).filter(Boolean).join(" ");
  const placed = new Set(story.chapters.flatMap((c) => c.places));
  const free = maps.filter((m) => !placed.has(m.name));

  const ready: Record<Step, boolean> = {
    name: typed !== "" && [...typed].length <= NAME_MAX,
    note: [...note.trim()].length <= NOTE_MAX,
    where: where !== "existing" || map !== "",
  };

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const places = where === "existing" && step === "where" ? [map] : [];
      if (mode.kind === "place" && where === "new") {
        onSaved(story, mode.chapter.id);
        return;
      }
      const chapters =
        mode.kind === "new"
          ? [...story.chapters, { id: "", name: typed, note: note.trim(), places }]
          : story.chapters.map((c) => (c.id !== had?.id ? c : mode.kind === "edit" ? { ...c, name: typed, note: note.trim() } : { ...c, places: [...c.places, ...places] }));
      const kept = await api.saveStory(root, { ...story, chapters });
      const made = mode.kind === "new" ? kept.chapters[kept.chapters.length - 1]?.id : undefined;
      onSaved(kept, where === "new" && step === "where" ? made : undefined);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = () => {
    setError(null);
    if (last) void save();
    else setAt(at + 1);
  };

  const title = mode.kind === "new" ? t("chapterWizard.title") : mode.kind === "edit" ? t("chapterWizard.titleEdit", { name: mode.chapter.name }) : t("chapterWizard.titlePlace", { name: mode.chapter.name });
  const shownName = mode.kind === "place" ? mode.chapter.name : typed;

  return (
    <Wizard
      guide="story"
      title={title}
      step={at}
      total={steps.length}
      wide={step === "where"}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={!last ? undefined : mode.kind === "edit" ? t("chapterWizard.saveEdit") : step === "where" && where === "new" ? t("chapterWizard.saveNewPlace") : mode.kind === "place" ? t("chapterWizard.savePlace") : t("chapterWizard.save")}
      nextDisabled={!ready[step]}
      busy={busy}
    >
      {step === "name" && (
        <>
          <h3>{t("chapterWizard.askName")}</h3>
          <p className="muted small">{t("chapterWizard.nameHelp")}</p>
          <input id="chapter-name" autoFocus maxLength={NAME_MAX} placeholder={t("chapterWizard.namePlaceholder")} value={name} onChange={(e) => setName(e.target.value)} />
        </>
      )}

      {step === "note" && (
        <>
          <h3>{t("chapterWizard.askNote", { name: typed })}</h3>
          <p className="muted small">{t("chapterWizard.noteHelp")}</p>
          <textarea id="chapter-note" className="note" autoFocus rows={5} maxLength={NOTE_MAX} placeholder={t("chapterWizard.notePlaceholder")} value={note} onChange={(e) => setNote(e.target.value)} />
        </>
      )}

      {step === "where" && (
        <>
          <h3>{t("chapterWizard.askWhere", { name: shownName })}</h3>
          <p className="muted small">{t("chapterWizard.whereHelp")}</p>
          <div className="choices">
            <button className={where === "new" ? "choice active" : "choice"} data-where="new" onClick={() => setWhere("new")}>
              <strong>✨ {t("chapterWizard.where.new")}</strong>
              <small className="muted">{t("chapterWizard.where.newHelp")}</small>
            </button>
            <button className={where === "existing" ? "choice active" : "choice"} data-where="existing" onClick={() => setWhere("existing")}>
              <strong>🗺 {t("chapterWizard.where.existing")}</strong>
              <small className="muted">{t("chapterWizard.where.existingHelp")}</small>
            </button>
            {mode.kind === "new" && (
              <button className={where === "later" ? "choice active" : "choice"} data-where="later" onClick={() => setWhere("later")}>
                <strong>⏳ {t("chapterWizard.where.later")}</strong>
                <small className="muted">{t("chapterWizard.where.laterHelp")}</small>
              </button>
            )}
          </div>
          {where === "existing" && (
            <>
              <MapPick short maps={free} value={map} onPick={setMap} />
              {map && (
                <figure className="map-preview">
                  {view?.name === map ? <img className="pixel" src={view.imagen} alt={placeName(map)} /> : <span className="muted small">{t("newMap.loading")}</span>}
                  <figcaption className="muted small">{placeName(map)}</figcaption>
                </figure>
              )}
            </>
          )}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
