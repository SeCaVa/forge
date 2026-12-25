import { useEffect, useRef, useState } from "react";
import { api, type Chapter, type GameData, type MapEntry, type MapView, type Story, type StoryView } from "../lib/api";
import { personName, type Auto, type Issue, type Npc, type Thing } from "../scene/model";
import ChapterWizard, { type ChapterMode } from "./ChapterWizard";
import { doesLine } from "./PersonWizard";
import { issueText } from "../lib/issues";
import AutoList from "../components/AutoList";
import ThingList from "../components/ThingList";
import ErrorBox from "../components/ErrorBox";
import { placeName } from "../lib/places";
import { counted, countsText, madeText, roomText, thingAt } from "../lib/things";
import { t } from "../i18n";

interface Props {
  root: string;
  /** `null` while it is being read. */
  story: StoryView | null;
  maps: MapEntry[];
  data: GameData | null;
  /** Pictures of the people, by sprite. */
  pictures: Record<string, string>;
  /** What the last check found wrong in the scenes. */
  issues: Issue[];
  /** Asks before something that cannot be undone. */
  confirm: (text: string) => Promise<boolean>;
  /** The story was kept. */
  onStory: (story: Story) => void;
  /** A place has to be made for this chapter. */
  onNewPlace: (chapter: string) => void;
  onAddPerson: (map: string) => void;
  /** `fix`: what is wrong in them, to open where it is mended. */
  onEditPerson: (map: string, npc: Npc, fix?: Issue) => void;
  onRemovePerson: (map: string, npc: Npc) => void;
  /** The place whose drawing changed last with something that was put on it, and how many times one did. */
  redrawn: { map: string; times: number };
  /** «Poner algo»: a sign, an object, a PC… */
  onAddThing: (map: string) => void;
  onEditThing: (map: string, it: Thing, fix?: Issue) => void;
  onThingBlocks: (map: string, it: Thing) => void;
  onRemoveThing: (map: string, it: Thing) => void;
  /** «Algo que pasa solo» in a place. */
  onAddAuto: (map: string) => void;
  /** Chooses the wild Pokémon of a place. */
  onWild: (map: string) => void;
  /** Changes the name of a place, its music, its weather… */
  onPlace: (map: string) => void;
  /** Looks at what the game has there, to change it or take it out. */
  onBase: (map: string) => void;
  onEditAuto: (map: string, auto: Auto, fix?: Issue) => void;
  /** On with one made block by block. */
  onAutoBlocks: (map: string, auto: Auto) => void;
  onRemoveAuto: (map: string, auto: Auto) => void;
  onOpenMap: (map: string) => void;
}

/** How many people stand in a list of places and how many things happen there by themselves, in words. */
export function storyLine(view: StoryView): string {
  const chapters = view.story.chapters;
  if (chapters.length === 0) {
    const all = <T,>(of: Record<string, T[]>) => Object.values(of).flat();
    const loose = madeText({ npcs: all(view.people), autos: all(view.autos), things: all(view.things) });
    return loose ? t("story.lineLoose", { what: loose }) : t("story.lineEmpty");
  }
  const places = chapters.flatMap((c) => c.places);
  const people = places.reduce((n, p) => n + (view.people[p]?.length ?? 0), 0);
  const autos = places.reduce((n, p) => n + (view.autos[p]?.length ?? 0), 0);
  return t(autos > 0 ? "story.lineAutos" : "story.line", {
    chapters: t(chapters.length === 1 ? "story.chaptersOne" : "story.chaptersCount", { n: chapters.length }),
    places: t(places.length === 1 ? "story.placesOne" : "story.placesCount", { n: places.length }),
    people: t(people === 1 ? "story.peopleOne" : "story.peopleCount", { n: people }),
    autos: t(autos === 1 ? "story.autosOne" : "story.autosCount", { n: autos }),
  });
}

/** «Historia»: the game told in chapters, each with its places and the people in them. */
export default function StoryScreen({
  root,
  story: view,
  maps,
  data,
  pictures,
  issues,
  confirm,
  onStory,
  onNewPlace,
  onAddPerson,
  onEditPerson,
  onRemovePerson,
  redrawn,
  onAddThing,
  onEditThing,
  onThingBlocks,
  onRemoveThing,
  onAddAuto,
  onWild,
  onPlace,
  onBase,
  onEditAuto,
  onAutoBlocks,
  onRemoveAuto,
  onOpenMap,
}: Props) {
  const [wizard, setWizard] = useState<ChapterMode | null>(null);
  const [thumbs, setThumbs] = useState<Record<string, MapView>>({});
  const seen = useRef(new Set<string>());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const story = view?.story ?? null;
  const wanted = story ? story.chapters.flatMap((c) => c.places).join("|") : "";

  // The picture of every place of the story, one after another.
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    void (async () => {
      for (const place of wanted.split("|")) {
        if (seen.current.has(place)) continue;
        seen.current.add(place);
        try {
          const v = await api.viewMap(root, place);
          setThumbs((all) => ({ ...all, [place]: v }));
        } catch {
          // A place without a picture still shows its name and its people.
        }
        if (!live) return;
      }
    })();
    return () => {
      live = false;
    };
  }, [root, wanted]);

  // One that has just been drawn on is looked at again.
  useEffect(() => {
    if (!redrawn.map || !seen.current.has(redrawn.map)) return;
    let live = true;
    api
      .viewMap(root, redrawn.map)
      .then((v) => live && setThumbs((all) => ({ ...all, [redrawn.map]: v })))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [root, redrawn]);

  if (!view || !story) {
    return (
      <section className="journey story">
        <p className="lead">{t("journey.loading")}</p>
      </section>
    );
  }

  const keep = async (chapters: Chapter[]) => {
    setBusy(true);
    setError(null);
    try {
      onStory(await api.saveStory(root, { ...story, chapters }));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const move = (i: number, by: number) => {
    const list = [...story.chapters];
    const [c] = list.splice(i, 1);
    list.splice(i + by, 0, c);
    void keep(list);
  };

  const remove = async (c: Chapter) => {
    if (!(await confirm(t("story.removeAsk", { name: c.name })))) return;
    void keep(story.chapters.filter((x) => x.id !== c.id));
  };

  const takeOut = async (c: Chapter, place: string) => {
    if (!(await confirm(t("story.takeOutAsk", { place: placeName(place), name: c.name })))) return;
    void keep(story.chapters.map((x) => (x.id === c.id ? { ...x, places: x.places.filter((p) => p !== place) } : x)));
  };

  const placed = new Set(story.chapters.flatMap((c) => c.places));
  // What was made here and is in no chapter yet: places of the author's, and places with people or scenes of theirs.
  const loose = [...new Set([...maps.filter((m) => m.own).map((m) => m.name), ...Object.keys(view.people).filter((p) => view.people[p].length > 0), ...Object.keys(view.autos), ...Object.keys(view.things)])].filter(
    (p) => !placed.has(p),
  );
  const fighters = Object.values(view.people).reduce((n, list) => n + list.filter((p) => p.does?.kind === "battle").length, 0);

  const everything = countsText(counted(Object.values(view.things).flat(), Object.values(view.people).flat()));

  const person = (place: string, n: Npc) => {
    const wrong = issues.filter((i) => i.map === place && i.npc === n.id);
    return (
      <li key={n.id} className={wrong.length > 0 ? "person wrong" : "person"} data-person={n.id}>
        <span className="person-pic">{pictures[n.sprite] && <img className="pixel" src={pictures[n.sprite]} alt="" />}</span>
        <div className="person-text">
          <strong>{personName(n)}</strong>
          <span className="muted whole">{doesLine(n, data)}</span>
          {wrong.map((i, k) => (
            <span key={k} className="error-text small">
              ⚠ {issueText(i)}
            </span>
          ))}
        </div>
        <button className="small" onClick={() => onEditPerson(place, n, wrong[0])}>
          {t("journey.change")}
        </button>
        <button className="small ghost danger" onClick={() => onRemovePerson(place, n)}>
          {t("story.remove")}
        </button>
      </li>
    );
  };

  return (
    <section className="journey story">
      <p className="lead">{t("story.intro")}</p>
      {fighters > 0 && <p className="muted small">{t("story.trainers", { used: fighters, n: view.trainer_room })}</p>}
      {everything && (
        <p className="muted small" id="story-things">
          {t("cosas.count.all", { what: everything })}
        </p>
      )}
      {roomText(view.room) && <div className={`banner ${view.room.marks === 0 ? "error" : "warn"}`}>{roomText(view.room)}</div>}
      <ErrorBox error={error} />

      {story.chapters.length === 0 && (
        <div className="story-empty">
          <p>{t("story.empty")}</p>
          <button className="primary" id="chapter-first" onClick={() => setWizard({ kind: "new" })}>
            + {t("story.first")}
          </button>
        </div>
      )}

      <ol className="chapters">
        {story.chapters.map((c, i) => (
          <li key={c.id} className="chapter-card" data-chapter={c.id}>
            <header>
              <span className="stage-n" aria-hidden>
                {i + 1}
              </span>
              <div className="stage-text">
                <h3>{c.name}</h3>
                {c.note && <p className="muted note">{c.note}</p>}
              </div>
              <div className="chapter-actions">
                <button className="small" onClick={() => setWizard({ kind: "edit", chapter: c })}>
                  ✎ {t("story.edit")}
                </button>
                <button className="small" disabled={busy || i === 0} onClick={() => move(i, -1)} title={t("story.up")} aria-label={t("story.up")}>
                  ↑
                </button>
                <button className="small" disabled={busy || i === story.chapters.length - 1} onClick={() => move(i, 1)} title={t("story.down")} aria-label={t("story.down")}>
                  ↓
                </button>
                <button className="small ghost danger" disabled={busy} onClick={() => remove(c)}>
                  {t("story.remove")}
                </button>
              </div>
            </header>

            {c.places.length === 0 && <p className="muted">{t("story.noPlaces")}</p>}
            {c.places.map((place) => {
              const v = thumbs[place];
              const people = view.people[place] ?? [];
              const autos = view.autos[place] ?? [];
              const things = view.things[place] ?? [];
              return (
                <div key={place} className="place" data-place={place}>
                  <figure className="place-thumb">
                    {v ? (
                      <div className="start-stage">
                        <img className="pixel" src={v.imagen} alt={placeName(place)} />
                        {autos.flatMap((a) =>
                          a.when.kind === "tiles"
                            ? a.when.tiles.map((c) => (
                                <span
                                  key={`${a.id}:${c.x},${c.y}`}
                                  className="auto-spot"
                                  title={t("project.autoHere", { name: personName(a) })}
                                  style={{ left: `${(c.x / v.width) * 100}%`, top: `${(c.y / v.height) * 100}%`, width: `${100 / v.width}%`, height: `${100 / v.height}%` }}
                                />
                              ))
                            : [],
                        )}
                        {things.map((it) => (
                          <span
                            key={it.id}
                            className="auto-spot thing"
                            title={thingAt(it)}
                            style={{ left: `${(it.x / v.width) * 100}%`, top: `${(it.y / v.height) * 100}%`, width: `${100 / v.width}%`, height: `${100 / v.height}%` }}
                          />
                        ))}
                        {people.map((n) => (
                          <span key={n.id} className="start-dot" title={personName(n)} style={{ left: `${((n.x + 0.5) / v.width) * 100}%`, top: `${((n.y + 0.5) / v.height) * 100}%` }} />
                        ))}
                      </div>
                    ) : (
                      <span className="muted small">{t("newMap.loading")}</span>
                    )}
                  </figure>
                  <div className="place-body">
                    <div className="place-head">
                      <strong title={place}>{placeName(place)}</strong>
                      <button className="small" onClick={() => onOpenMap(place)}>
                        🗺 {t("story.openMap")}
                      </button>
                      <button className="small ghost" disabled={busy} onClick={() => takeOut(c, place)}>
                        {t("story.takeOut")}
                      </button>
                    </div>
                    {people.length === 0 ? <p className="muted small">{t("story.noPeople")}</p> : <ul className="people">{people.map((n) => person(place, n))}</ul>}
                    <ThingList
                      place={place}
                      things={things}
                      people={people}
                      data={data}
                      pictures={pictures}
                      issues={issues}
                      issueText={issueText}
                      onEdit={(it, fix) => onEditThing(place, it, fix)}
                      onBlocks={(it) => onThingBlocks(place, it)}
                      onRemove={(it) => onRemoveThing(place, it)}
                    />
                    <AutoList
                      place={place}
                      autos={autos}
                      data={data}
                      issues={issues}
                      issueText={issueText}
                      onEdit={(a, fix) => onEditAuto(place, a, fix)}
                      onBlocks={(a) => onAutoBlocks(place, a)}
                      onRemove={(a) => onRemoveAuto(place, a)}
                    />
                    <div className="place-add">
                      <button className="primary small" data-add-person={place} onClick={() => onAddPerson(place)}>
                        + {t("story.addPerson")}
                      </button>
                      <button className="small" data-add-thing={place} onClick={() => onAddThing(place)} title={t("cosas.add.openHelp")}>
                        🎒 {t("cosas.add.openStory")}
                      </button>
                      <button className="small" data-add-auto={place} onClick={() => onAddAuto(place)}>
                        ⚡ {t("story.addAuto")}
                      </button>
                      <button className="small" data-wild-of={place} onClick={() => onWild(place)} title={t("wild.openHelp")}>
                        🌿 {t("wild.open")}
                      </button>
                      <button className="small" data-place-of={place} onClick={() => onPlace(place)} title={t("place.openHelp")}>
                        🪧 {t("place.open")}
                      </button>
                      <button className="small" data-base-of={place} onClick={() => onBase(place)} title={t("base.openHelp")}>
                        🎭 {t("base.open")}
                      </button>
                    </div>
                  </div>
                </div>
              );
            })}
            <div>
              <button className={c.places.length === 0 ? "primary" : ""} data-add-place={c.id} onClick={() => setWizard({ kind: "place", chapter: c })}>
                + {t("story.addPlace")}
              </button>
            </div>
          </li>
        ))}
      </ol>

      {story.chapters.length > 0 && (
        <button className="primary" id="chapter-add" onClick={() => setWizard({ kind: "new" })}>
          + {t("story.addChapter")}
        </button>
      )}

      {loose.length > 0 && story.chapters.length > 0 && (
        <p className="muted small loose">
          {t(loose.length === 1 ? "story.looseOne" : "story.loose", {
            list: loose.slice(0, 6).map(placeName).join(", ") + (loose.length > 6 ? ` ${t("story.looseMore", { n: loose.length - 6 })}` : ""),
          })}
        </p>
      )}

      {wizard && (
        <ChapterWizard
          root={root}
          story={story}
          maps={maps}
          mode={wizard}
          onClose={() => setWizard(null)}
          onSaved={(kept, newPlaceFor) => {
            setWizard(null);
            onStory(kept);
            if (newPlaceFor) onNewPlace(newPlaceFor);
          }}
        />
      )}
    </section>
  );
}
