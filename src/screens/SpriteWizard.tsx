import { useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  type Choice,
  type DrawingsView,
  type GameData,
  type NewDrawn,
  type OpenedSheet,
  type Subject,
  type TrainerMaterial,
} from "../lib/api";
import {
  alsoDyed,
  asks,
  backTakes,
  CAN_BE_NEW,
  coloursOf,
  faceOf,
  fixedColours,
  floorOf,
  fromSheet,
  inList,
  isOne,
  isShared,
  listOf,
  lookNames,
  moveNames,
  nameOf,
  othersOf,
  ownMon,
  poseGroups,
  poseNames,
  reelKey,
  reelName,
  reelsOf,
  repainted,
  some,
  stands,
  stepsOf,
  subjectKey,
  subjectName,
  toSheet,
  whatsOf,
  type Names,
  type SpriteStep,
  type Start,
  type What,
} from "../lib/drawings";
import { sameDrawing, toHex, type Drawing } from "../lib/pixels";
import { confirmAsk } from "../lib/ask";
import { enterPicks, finder } from "../lib/search";
import ErrorBox from "../components/ErrorBox";
import SquareMeter from "../components/SquareMeter";
import PixelEditor, { Playing, PosePicture, scaleFor } from "../components/PixelEditor";
import { useBring } from "../components/useBring";
import Wizard from "../components/Wizard";
import { has, t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  view: DrawingsView;
  /** Pictures of the people of the maps, by sprite. */
  pictures: Record<string, string>;
  start: Start;
  /** The game goes straight to its title: what is drawn of the opening movie will not be seen. */
  noIntro: boolean;
  onClose: () => void;
  /** Told each time something is saved, and whether it is somebody new; the window stays open on its last screen. */
  onSaved: (subject: Subject, made: boolean) => void;
  /** The person wants a Pokémon that is not in the game: that one has a window of its own. */
  onNewMon: () => void;
  /** The same for what moves by itself. */
  onNewThing: () => void;
  /** Another drawing of the same Pokémon, when this was opened with just one. */
  onParts: (id: string) => void;
  /** To say how the Pokémon that has just been drawn moves. */
  onMotion: (species: string) => void;
}

/** How many are shown at once: of names, and of pictures. */
const LIMIT = 200;
const PICTURES = 400;
const NAME_MAX = 30;
const SIZES: { key: string; size: [number, number] }[] = [
  { key: "s16x32", size: [16, 32] },
  { key: "s16x16", size: [16, 16] },
  { key: "s32x32", size: [32, 32] },
];
/** What is chosen to start from nothing. */
const BLANK = "";
const WHAT_ICONS: Record<What, string> = { pokemon: "✨", person: "🧍", thing: "🎏", trainer: "⚔️", hero: "⭐", item: "🎒", berry: "🌱", film: "🎬", world: "🗡️" };

interface Loaded {
  /** What it was asked for with: another answer asks again. */
  key: string;
  opened: OpenedSheet;
  /** As it was when it was opened. */
  was: Drawing;
}

/** «Dibujar»: what to draw, drawing it point by point and, if it is somebody new, what they are called. */
export default function SpriteWizard({ root, data, view, pictures, start, noIntro, onClose, onSaved, onNewMon, onNewThing, onParts, onMotion }: Props) {
  const [at, setAt] = useState(0);
  const [what, setWhat] = useState<What | null>(start.kind === "films" ? (start.what ?? "film") : null);
  const [fresh, setFresh] = useState(false);
  const [who, setWho] = useState<string | null>(start.kind === "mon" ? ownOr(start.id) : null);
  const [part, setPart] = useState<Subject | null>(start.kind === "subject" ? start.subject : null);
  /** `null`: nothing chosen yet. */
  const [from, setFrom] = useState<string | null>(null);
  const [size, setSize] = useState<[number, number]>(SIZES[0].size);
  const [query, setQuery] = useState("");
  const [material, setMaterial] = useState<TrainerMaterial | null>(null);
  const [items, setItems] = useState<Record<string, string> | null>(null);
  /** How each thing that is told apart by its picture looks: what grows from the berries, and the parts of the films. */
  const [seen, setSeen] = useState<Record<string, string>>({});
  /** The drawings there are of who has been chosen, and how each looks. */
  const [parts, setParts] = useState<{ who: string; list: Subject[]; looks: (string | null)[] } | null>(null);
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [notes, setNotes] = useState<string[]>([]);
  /** One of a film has more different squares than the game can hold. */
  const [crowded, setCrowded] = useState(false);
  /** The first Pokémon goes behind the hero, as it is by now. */
  const [follows, setFollows] = useState(view.follow);
  const [apart, setApart] = useState(true);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ subject: Subject; made: boolean; name: string } | null>(null);
  /** The drawing before its list of colours was changed: going from one to another does not wear it out. */
  const unlisted = useRef<{ before: Drawing; now: Drawing } | null>(null);
  /** How many times the sheet has been put again from outside. */
  const [times, setTimes] = useState(0);

  const make: NewDrawn | null = start.kind === "make" ? start.make : start.kind === "any" && fresh && (what === "person" || what === "trainer") ? what : null;
  const names: Names = useMemo(() => ({ sprites: data.sprites, species: data.species, items: data.items, trainers: material?.kit.pics ?? [], backdrops: view.backdrops }), [data, material, view.backdrops]);

  /** What is going to be drawn, of what there is. */
  const subject: Subject | null = make ? null : part;
  const key = make ? `new:${make}:${from ?? "?"}:${size.join("x")}` : subject ? subjectKey(subject) : "";
  const ready = loaded?.key === key ? loaded : null;
  /** What has been drawn is not saved, whatever is being asked by now. */
  const pending = !!loaded && !!drawing && !sameDrawing(loaded.was, drawing);
  const shared = !!ready && !!drawing && !!subject && asks(subject) && ready.opened.tinted.length > 0 && repainted(ready.was, drawing);

  const steps = stepsOf({ start: start.kind, what, fresh, parts: parts && parts.who === who ? parts.list.length : what === "item" || what === "person" || what === "berry" ? 1 : 0, sized: make === "person" && from === BLANK, shared });
  const step = steps[Math.min(at, steps.length - 1)];

  // The trainers, and their pictures: the first time one is going to be chosen or named.
  const needsTrainers = what === "trainer" || make === "trainer" || (subject?.kind === "trainer" && !!subject.id);
  useEffect(() => {
    if (!needsTrainers || material) return;
    let live = true;
    api
      .trainerMaterial(root)
      .then((m) => live && setMaterial(m))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, needsTrainers, material]);

  useEffect(() => {
    if (what !== "item" || items) return;
    let live = true;
    api
      .drawingItems(root)
      .then((all) => live && setItems(all))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, what, items]);

  // One picture of each to choose by: only the first time they are asked for.
  const toSee = useMemo((): Subject[] => (what === "berry" ? view.berries.map((id) => ({ kind: "berry", id })) : what === "film" || what === "world" ? reelsOf(view, what).map(faceOf) : []), [what, view]);
  const lookAt = (all: Subject[]) =>
    api.drawingPictures(root, all).then((looks) => setSeen((had) => ({ ...had, ...Object.fromEntries(all.flatMap((s, n) => (looks[n] ? [[subjectKey(s), looks[n]!]] : []))) })));
  useEffect(() => {
    if (toSee.length > 0) lookAt(toSee).catch(setError);
  }, [root, toSee]);

  // Which drawings there are of who has been chosen.
  useEffect(() => {
    if (!who || parts?.who === who || make) return;
    let live = true;
    const list = async (): Promise<Subject[]> => {
      if (start.kind === "mon" || what === "pokemon") return (await api.drawingParts(root, who)).map((which) => ({ kind: "pokemon", id: who, which }));
      if (what === "hero") return view.heroes[who === "girl" ? 1 : 0].map((p) => p.subject);
      if (what === "trainer") return view.trainers.filter((x) => x.id === who);
      if (what === "film" || what === "world") return view.films.find((r) => reelKey(r) === who)?.pictures ?? [];
      return [{ kind: what === "item" || what === "berry" ? what : "person", id: who }];
    };
    setError(null);
    list()
      .then(async (all) => {
        const looks = all.length > 1 ? await api.drawingPictures(root, all) : [];
        if (!live) return;
        setParts({ who, list: all, looks });
        setPart((p) => (p && all.some((x) => subjectKey(x) === subjectKey(p)) ? p : (all[0] ?? null)));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, who, what, make, parts, start.kind, view]);

  // The drawing, once it is known which one.
  useEffect(() => {
    if (step !== "draw" || ready || key === "") return;
    let live = true;
    setDrawing(null);
    setNotes([]);
    setCrowded(false);
    setError(null);
    const get = make ? api.startDrawing(root, make, from || null, from ? null : make === "person" ? size : null) : api.openDrawing(root, subject!);
    get
      .then((opened) => {
        if (!live) return;
        const was = fromSheet(opened.sheet);
        unlisted.current = null;
        setLoaded({ key, opened, was });
        setDrawing(was);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, step, key, ready]);

  /** How each of the drawings of who has been chosen looks by now. */
  const lookAgain = () => {
    if (!parts || parts.list.length < 2) return;
    api
      .drawingPictures(root, parts.list)
      // They may come when the drawings on screen are already those of another one.
      .then((looks) => setParts((p) => (p && p.list === parts.list ? { ...p, looks } : p)))
      .catch(() => {});
  };

  const typed = name.trim();
  const kind = make ?? subject?.kind ?? "person";
  const full = (k: What) => (k === "person" ? view.room_people === 0 : k === "trainer" && view.room_trainers === 0);
  const about = subject ? subjectName(subject, view, names) : "";

  /** The names of these, without the one that is being drawn. */
  const others = (ids: string[]) => (subject ? othersOf(subject, ids, names) : []);
  /** The lists with what has been drawn, as it is by now. What was there is shown until it comes. */
  const listAgain = () => {
    if (kind === "trainer") api.trainerMaterial(root).then(setMaterial).catch(setError);
    if (kind === "item") api.drawingItems(root).then(setItems).catch(setError);
    if (toSee.length > 0) lookAt(toSee).catch(setError);
  };

  const goOn: Record<SpriteStep, boolean> = {
    what: what !== null && !(what === "thing" && full("person")),
    fresh: !fresh || (!!what && (what === "pokemon" || (view.available && !full(what)))),
    who: !!who && parts?.who === who && !!part,
    part: !!part && parts?.who === who,
    from: from !== null,
    size: true,
    draw: !!ready && !!drawing && (make ? drawing.poses.some((p) => p.some((c) => c !== 0)) : !crowded && !sameDrawing(ready.was, drawing)),
    colours: true,
    name: typed !== "" && [...typed].length <= NAME_MAX,
  };

  const keep = async () => {
    if (!ready || !drawing) return;
    setBusy(true);
    setError(null);
    try {
      const sheet = toSheet(drawing, ready.opened.lists);
      if (make) {
        const made = await api.newDrawing(root, make, typed, sheet);
        setDone({ subject: made, made: true, name: typed });
        listAgain();
        onSaved(made, true);
      } else if (subject) {
        const opened = await api.saveDrawing(root, subject, sheet, shared && apart);
        const was = fromSheet(opened.sheet);
        setLoaded({ key, opened, was });
        setDrawing(was);
        lookAgain();
        listAgain();
        setDone({ subject, made: false, name: about });
        onSaved(subject, false);
      }
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = async () => {
    setError(null);
    const newMon = step === "fresh" && fresh && what === "pokemon";
    const newThing = step === "what" && what === "thing";
    // Another answer opens another drawing, and there is only one sheet.
    if (pending && (newMon || newThing || (steps[at + 1] === "draw" && !ready)) && !(await confirmAsk(t("drawWizard.otherAsk")))) return;
    if (newMon) return onNewMon();
    if (newThing) return onNewThing();
    if (at >= steps.length - 1) return void keep();
    setQuery("");
    setAt(at + 1);
  };

  /** Back to a question, with nothing answered from it on. */
  const again = (to: "start" | "part") => {
    setDone(null);
    setError(null);
    setLoaded(null);
    setDrawing(null);
    setNotes([]);
    setName("");
    setQuery("");
    setFrom(null);
    if (to === "part") return setAt(steps.indexOf("part"));
    setWhat(start.kind === "films" ? (start.what ?? "film") : null);
    setFresh(false);
    setWho(null);
    setPart(null);
    setParts(null);
    setAt(0);
  };

  const leaveAsItCame = async () => {
    if (!subject || !ready || !(await confirmAsk([t("drawWizard.backAsk"), backTakes(subject, ready.opened, names)].filter(Boolean).join("\n\n")))) return;
    setBusy(true);
    setError(null);
    try {
      const opened = await api.giveBackDrawing(root, subject);
      const was = fromSheet(opened.sheet);
      unlisted.current = null;
      // Another key would be another drawing: this one is opened again as it is now.
      setLoaded({ key, opened, was });
      setDrawing(was);
      setNotes([]);
      setTimes((n) => n + 1);
      lookAgain();
      listAgain();
      onSaved(subject, false);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  /** The one that has just been drawn is only seen on the maps if the first Pokémon goes behind the hero. */
  const goBehind = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.setFollow(root, true);
      setFollows(true);
      if (done) onSaved(done.subject, false);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const film = ready?.opened.film;
  const standing = subject?.kind === "film" || stands(kind, subject?.kind === "pokemon" ? subject.which : undefined);
  const { input, image, out, strip } = useBring({
    opened: ready?.opened ?? null,
    floor: (now, pose) => (standing && ready ? floorOf(now, pose, ready.opened) : null),
    squares: subject?.kind === "film" || subject?.kind === "backdrop" ? { root, id: subject.id } : undefined,
    name: make ? typed : about,
    onNotes: setNotes,
    onError: setError,
  });

  const title = done ? t("drawWizard.title") : make ? t("drawWizard.titleNew") : about && (step === "draw" || step === "colours") ? t("drawWizard.titleOf", { name: about }) : t("drawWizard.title");

  if (done && drawing && ready) {
    // What grows is seen at its best at the end, with its berries.
    const best = done.subject.kind === "berry" ? -1 : 0;
    const move = moveNames(ready.opened.moves, done.subject).at(best);
    const pose = drawing.poses.at(best)!;
    const scale = scaleFor(drawing, drawing.width > 128 ? [320, 200] : [128, 128]);
    const others = lookNames(drawing, ready.opened.film);
    const fights = done.subject.kind === "pokemon" && (done.subject.which === "battle" || done.subject.which === "female");
    const behind = done.subject.kind === "pokemon" && (done.subject.which === "follow" || done.subject.which === "follow_female");
    return (
      <Wizard
        guide={what === "world" ? "worldArt" : "draw"}
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            {(start.kind === "any" || start.kind === "films") && (
              <button id="draw-again" onClick={() => again("start")}>
                {t("drawWizard.again")}
              </button>
            )}
            {!make && (steps.includes("part") || done.subject.kind === "pokemon") && (
              <button id="draw-part" onClick={() => (steps.includes("part") ? again("part") : done.subject.kind === "pokemon" && onParts(done.subject.id))}>
                {t(done.subject.kind === "film" || done.subject.kind === "backdrop" ? "drawWizard.againFilm" : "drawWizard.againPart")}
              </button>
            )}
            {fights && (
              <button id="draw-motion" onClick={() => done.subject.kind === "pokemon" && onMotion(done.subject.id)}>
                {t("motion.open")}
              </button>
            )}
            <button className="primary" onClick={onClose}>
              {t("drawWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t(done.made ? "drawWizard.doneNew" : "drawWizard.done", { name: done.name })}</div>
        <div className="drawn-seen">
          {move ? <Playing drawing={drawing} move={move} scale={scale} /> : <PosePicture drawing={drawing} pose={pose} scale={scale} />}
          {others.slice(1).map((x, n) => (
            <PosePicture key={x} drawing={drawing} pose={pose} look={n + 1} scale={scale} />
          ))}
        </div>
        <p>{t(`drawWizard.doneNote.${!done.made ? "old" : start.kind === "make" ? "picked" : done.subject.kind}`)}</p>
        {behind && follows === false && (
          <div className="banner warn">
            <p>{t("drawWizard.follow.ask")}</p>
            <button className="primary" id="draw-follow" disabled={busy} onClick={() => void goBehind()}>
              {t("drawWizard.follow.yes")}
            </button>
          </div>
        )}
        {behind && follows && <p className="muted">{t("drawWizard.follow.on")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  // ---------------------------------------------------------------- what there is to choose from

  const found = finder(query);
  const cut = <T,>(all: T[], most = PICTURES) => ({ list: all.slice(0, most), total: all.length, more: all.length > most });
  const people = new Set(view.people);
  const walkers = new Set(view.walkers);
  const drawn = new Set(view.trainers.map((x) => x.id));
  const itemsShown = new Set(view.items);
  /** The trainers whose picture is only seen from behind have no name among the rest. */
  const onlyBehind: Choice[] = view.trainers.filter((x) => !names.trainers.some((c) => c.id === x.id)).map((x) => ({ id: x.id, name: nameOf("trainer", x.id, names) || t("drawings.nameless") }));

  /** What grows, by the name of its berry. What they all look like at first goes before. */
  const grown = view.berries.map((id) => {
    const item = names.items.find((c) => c.id === id);
    return { id, name: nameOf("berry", id, names) || t("drawings.nameless"), english: item?.english, image: seen[subjectKey({ kind: "berry", id })] };
  });

  const searchBox = (first: string | undefined, chosen: string, pick: (id: string) => void) => (
    <input id="draw-search" data-browse autoFocus placeholder={t("picker.search")} value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={enterPicks(query, first, chosen, pick)} />
  );
  const grid = (list: { id: string; name: string; image?: string | null }[], chosen: string | null, pick: (id: string) => void, className: string) => (
    <div className={`pick-grid ${className}`}>
      {list.map((x) => (
        <button key={x.id} className={x.id === chosen ? "active" : ""} data-pick={x.id} title={x.name} onClick={() => pick(x.id)}>
          {x.image ? <img className="pixel" src={x.image} alt="" /> : <span className="no-picture" aria-hidden />}
          <span>{x.name}</span>
        </button>
      ))}
    </div>
  );
  const foot = ({ total, more }: { total: number; more: boolean }) => (total === 0 ? <p className="muted small">{t("drawWizard.who.nobody")}</p> : more ? <p className="muted small">{t("drawWizard.who.more", { n: total })}</p> : null);

  const whoList = () => {
    if (what === "pokemon") {
      const shown = cut(data.species.filter((c) => found(c.name, c.english, c.id)), LIMIT);
      const here = parts?.who === who ? parts : null;
      return (
        <div className="mon-base">
          <div>
            {searchBox(shown.list[0]?.id, who ?? "", setWho)}
            <div className="pick-list">
              {shown.list.map((c) => (
                <button key={c.id} className={c.id === who ? "active" : ""} data-pick={c.id} onClick={() => setWho(c.id)}>
                  <span>{c.name}</span>
                  {c.english && <small className="muted">{c.english}</small>}
                </button>
              ))}
            </div>
            {foot(shown)}
          </div>
          <div className="mon-card">
            {here?.looks[0] ? <img className="pixel" src={here.looks[0]} width={192} height={192} alt="" /> : <span className="muted small">{t(who ? "drawWizard.reading" : "drawWizard.who.pick")}</span>}
            {who && <strong>{nameOf("pokemon", who, names)}</strong>}
          </div>
        </div>
      );
    }
    if (what === "hero") {
      return (
        <div className="choices">
          {(["boy", "girl"] as const).map((x) => (
            <button key={x} className={who === x ? "choice active" : "choice"} data-pick={x} onClick={() => setWho(x)}>
              <strong>{t(`drawings.${x}`)}</strong>
              <small className="muted">{t(`drawWizard.who.${x}Help`)}</small>
            </button>
          ))}
        </div>
      );
    }
    if (what === "film" || what === "world") {
      return (what === "film" ? (["intro", "credits"] as const) : (["world"] as const)).map((film) => (
        <section key={film} className="reel">
          {film !== "world" && <h4>{t(`drawings.films.${film}`)}</h4>}
          <div className="part-grid films">
            {view.films
              .filter((r) => r.film === film)
              .map((r) => (
                <button key={reelKey(r)} className={who === reelKey(r) ? "active" : ""} data-pick={reelKey(r)} onClick={() => setWho(reelKey(r))}>
                  {seen[subjectKey(faceOf(r))] ? <img className="pixel" src={seen[subjectKey(faceOf(r))]} alt="" /> : <span className="no-picture" aria-hidden />}
                  <strong>{reelName(r)}</strong>
                </button>
              ))}
          </div>
        </section>
      ));
    }
    if (what === "trainer" && !material) return <p className="muted">{t("drawWizard.reading")}</p>;
    if (what === "item" && !items) return <p className="muted">{t("drawWizard.reading")}</p>;
    const all: { id: string; name: string; english?: string | null; image?: string }[] =
      what === "person"
        ? data.sprites.filter((s) => people.has(s.id)).map((s) => ({ ...s, image: pictures[s.id] }))
        : what === "trainer"
          ? [...names.trainers.filter((p) => drawn.has(p.id)), ...onlyBehind].map((p) => ({ ...p, image: material?.pictures[p.id] }))
          : what === "berry"
            ? grown
            : data.items.filter((c) => itemsShown.has(c.id)).map((c) => ({ ...c, image: items?.[c.id] }));
    const shown = cut(all.filter((c) => found(c.name, c.english, c.id)));
    return (
      <>
        {searchBox(shown.list[0]?.id, who ?? "", setWho)}
        {grid(shown.list, who, setWho, what === "person" ? "look-grid" : what === "trainer" ? "fighter-grid" : "item-grid")}
        {foot(shown)}
      </>
    );
  };

  const fromList = () => {
    if (make === "trainer" && !material) return <p className="muted">{t("drawWizard.reading")}</p>;
    const all =
      make === "person"
        ? data.sprites.filter((s) => walkers.has(s.id)).map((s) => ({ ...s, image: pictures[s.id] }))
        : names.trainers.filter((p) => view.trainers.some((x) => x.id === p.id && !x.behind)).map((p) => ({ ...p, image: material?.pictures[p.id] }));
    const shown = cut(all.filter((c) => found(c.name, c.english, c.id)));
    return (
      <>
        {searchBox(shown.list[0]?.id, from ?? "", setFrom)}
        {grid([...(query.trim() ? [] : [{ id: BLANK, name: t("drawWizard.from.blank") }]), ...shown.list], from, setFrom, make === "person" ? "look-grid" : "fighter-grid")}
        {foot(shown)}
      </>
    );
  };

  const reelNameOf = (key: string) => {
    const reel = view.films.find((r) => reelKey(r) === key);
    return reel ? reelName(reel) : "";
  };

  const partList = () => {
    if (!parts || parts.who !== who) return <p className="muted">{t("drawWizard.reading")}</p>;
    const words = (s: Subject): [string, string] => {
      if (s.kind === "pokemon") return [t(`drawWizard.part.${s.which}`), t(`drawWizard.part.${s.which}Help`)];
      if (what === "hero") {
        const said = t(`drawings.hero.${view.heroes[who === "girl" ? 1 : 0].find((p) => subjectKey(p.subject) === subjectKey(s))?.key ?? "walk"}`);
        return [said.charAt(0).toUpperCase() + said.slice(1), ""];
      }
      if (s.kind === "film") return [nameOf("film", s.id, names), t(`drawings.filmWhen.${s.id}`)];
      if (s.kind === "backdrop") return [nameOf(s.kind, s.id, names), ""];
      const behind = s.kind === "trainer" && s.behind;
      return [t(behind ? "drawWizard.part.behind" : "drawWizard.part.front"), t(behind ? "drawWizard.part.behindHelp" : "drawWizard.part.frontHelp")];
    };
    return (
      <div className={what === "film" || what === "world" ? "part-grid films" : "part-grid"}>
        {parts.list.map((s, n) => {
          const [label, help] = words(s);
          return (
            <button key={subjectKey(s)} className={part && subjectKey(part) === subjectKey(s) ? "active" : ""} data-pick={subjectKey(s)} onClick={() => setPart(s)}>
              {parts.looks[n] ? <img className="pixel" src={parts.looks[n]!} alt="" /> : <span className="no-picture" aria-hidden />}
              <strong>{label}</strong>
              {help && <small className="muted">{help}</small>}
            </button>
          );
        })}
      </div>
    );
  };

  // ---------------------------------------------------------------- the sheet

  const small = {
    label: t("drawWizard.fromBattle"),
    help: t("drawWizard.fromBattleHelp"),
    get: async () => {
      setError(null);
      try {
        return subject?.kind === "pokemon" ? fromSheet(await api.smallDrawing(root, subject.id, subject.which)) : null;
      } catch (e) {
        setError(e);
        return null;
      }
    },
  };
  const bring = [image, ...(subject?.kind === "pokemon" && (subject.which === "icon" || subject.which === "icon_female") ? [small] : []), ...out];

  const lists = (now: Drawing, to: (d: Drawing) => void) => {
    if (ready && film?.squares && (subject?.kind === "film" || subject?.kind === "backdrop")) return <SquareMeter key={subject.id} root={root} id={subject.id} now={now} was={ready.was} first={film.squares} onChange={to} onFits={(fits) => setCrowded(!fits)} />;
    if (!ready || ready.opened.lists.length < 2) return null;
    const mine = listOf(now, ready.opened.lists);
    const choose = (n: number) => {
      const before = unlisted.current && unlisted.current.now === now ? unlisted.current.before : now;
      const made = inList(before, ready.opened.lists[n]);
      unlisted.current = { before, now: made };
      to(made);
    };
    return (
      <div className="colour-lists" role="group" aria-label={t("drawWizard.lists")}>
        {ready.opened.lists.map((l, n) => (
          <button key={n} className={n === mine ? "active" : ""} aria-pressed={n === mine} aria-label={t("drawWizard.listOf", { n: n + 1 })} title={t("drawWizard.listOf", { n: n + 1 })} data-list={n} onClick={() => choose(n)}>
            {l.slice(1).map((c, i) => (
              <i key={i} style={{ background: toHex(c) }} />
            ))}
          </button>
        ))}
      </div>
    );
  };

  /** What there is to know before touching this one. */
  const warnings = (): string[] => {
    if (!ready || !drawing || !subject) return [];
    const out: string[] = [];
    const same = others(ready.opened.same);
    if (same.length > 0) out.push(t(same.length === 1 ? "drawWizard.draw.sameOne" : "drawWizard.draw.same", { list: some(same) }));
    const tinted = asks(subject) ? [] : others(alsoDyed(ready.was, drawing, ready.opened));
    if (tinted.length > 0) out.push(coloursOf(isOne(subject, tinted) ? "drawWizard.draw.tintedOne" : "drawWizard.draw.tinted", tinted));
    if (crowded) out.push(t("drawWizard.draw.crowded"));
    if (ready.opened.reduced) out.push(t("drawWizard.draw.reduced"));
    if (ready.opened.floors.length > 0) out.push(t("drawWizard.draw.floor"));
    if (noIntro && subject.kind === "film" && !view.films.some((r) => r.film !== "intro" && r.pictures.some((p) => subjectKey(p) === key))) out.push(t("drawWizard.draw.noIntro"));
    if (subject.kind === "film" && has(`drawWizard.draw.about.${subject.id}`)) out.push(t(`drawWizard.draw.about.${subject.id}`));
    if (film && film.twins.length > 0) out.push(t("drawWizard.draw.twins"));
    if (subject.kind === "berry" && isShared(subject.id)) out.push(t("drawWizard.draw.allBerries"));
    if (subject.kind === "pokemon" && subject.which === "icon" && ready.opened.colours === "free") out.push(t("drawWizard.draw.ownIcon"));
    if (subject.kind === "pokemon" && subject.id === "SPECIES_SPINDA" && subject.which === "battle") out.push(t("drawWizard.draw.spots"));
    return out;
  };

  const tinted = shared ? others(ready!.opened.tinted) : [];
  const listed = some(tinted);

  return (
    <Wizard
      guide={what === "world" ? "worldArt" : "draw"}
      title={title}
      step={at}
      total={steps.length}
      wide={step === "draw" ? "sheet" : true}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={at < steps.length - 1 || (step === "fresh" && what === "pokemon") || what === "thing" ? undefined : t(make ? "drawWizard.create" : "drawWizard.save")}
      nextDisabled={!goOn[step]}
      busy={busy}
      unsaved={pending}
    >
      {step === "what" && (
        <>
          <h3>{t("drawWizard.what.ask")}</h3>
          <div className="choices">
            {whatsOf(view).map((k) => (
              <button
                key={k}
                className={what === k ? "choice active" : "choice"}
                data-what={k}
                onClick={() => {
                  if (k === what) return;
                  setWhat(k);
                  setWho(null);
                  setPart(null);
                  setParts(null);
                  setFrom(null);
                  if (!CAN_BE_NEW.has(k)) setFresh(false);
                }}
              >
                <strong>
                  {WHAT_ICONS[k]} {t(`drawWizard.what.${k}`)}
                </strong>
                <small className="muted">{t(`drawWizard.what.${k}Help`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "fresh" && what && (
        <>
          <h3>{t(`drawWizard.fresh.ask.${what}`)}</h3>
          <div className="choices">
            {([false, true] as const).map((b) => (
              <button key={String(b)} className={fresh === b ? "choice active" : "choice"} data-fresh={String(b)} disabled={b && what !== "pokemon" && (!view.available || full(what))} onClick={() => setFresh(b)}>
                <strong>{t(b ? "drawWizard.fresh.new" : "drawWizard.fresh.old")}</strong>
                <small className="muted">{t(`drawWizard.fresh.${b ? "newHelp" : "oldHelp"}.${what}`)}</small>
              </button>
            ))}
          </div>
          {what !== "pokemon" && !view.available && <div className="banner warn">{t("drawWizard.fresh.missing")}</div>}
          {what !== "pokemon" && view.available && full(what) && <div className="banner warn">{t("drawWizard.fresh.fullNow")}</div>}
        </>
      )}

      {step === "who" && what && (
        <>
          <h3>{t(`drawWizard.who.ask.${what}`)}</h3>
          {whoList()}
        </>
      )}

      {step === "part" && (
        <>
          <h3>{t(`drawWizard.part.ask.${start.kind === "mon" ? "pokemon" : (what ?? "pokemon")}`, { name: !who ? "" : what === "film" || what === "world" ? reelNameOf(who) : nameOf(start.kind === "mon" || what === "pokemon" ? "pokemon" : "trainer", who, names) })}</h3>
          {partList()}
        </>
      )}

      {step === "from" && (
        <>
          <h3>{t("drawWizard.from.ask")}</h3>
          <p className="muted small">{t("drawWizard.from.help")}</p>
          {fromList()}
        </>
      )}

      {step === "size" && (
        <>
          <h3>{t("drawWizard.size.ask")}</h3>
          <div className="choices">
            {SIZES.map((s) => (
              <button key={s.key} className={size[0] === s.size[0] && size[1] === s.size[1] ? "choice active" : "choice"} data-size={s.key} onClick={() => setSize(s.size)}>
                <strong>{t(`drawWizard.size.${s.key}`)}</strong>
                <small className="muted">{t(`drawWizard.size.${s.key}Help`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "draw" && (
        <>
          <div className="draw-head">
            <h3>{t("drawWizard.draw.ask")}</h3>
            {subject && ready?.opened.changed && (
              <button className="small ghost" id="draw-back" title={t("drawWizard.backHelp")} disabled={busy} onClick={() => void leaveAsItCame()}>
                {t("drawWizard.back")}
              </button>
            )}
          </div>
          {[...warnings(), ...notes].map((x) => (
            <p key={x} className="draw-note small">
              {x}
            </p>
          ))}
          <ErrorBox error={error} />
          {ready && drawing ? (
            <PixelEditor
              key={`${key}:${times}`}
              drawing={drawing}
              onChange={(d) => {
                setDrawing(d);
                // What was wrong was wrong with the one before.
                setError(null);
              }}
              poses={poseNames(ready.opened.poses, subject ?? undefined)}
              moves={moveNames(ready.opened.moves, subject ?? undefined)}
              fixed={fixedColours(ready.opened, names)}
              looks={lookNames(ready.was, film)}
              set={film?.fixed}
              after={film?.after}
              twins={film?.twins}
              most={ready.opened.colours === "print" ? 2 : undefined}
              bring={bring}
              groups={poseGroups(ready.opened.poses)}
              strip={film?.squares || film?.whole ? undefined : strip}
            >
              {lists}
            </PixelEditor>
          ) : (
            !error && <p className="muted">{t("drawWizard.loading")}</p>
          )}
          {input}
        </>
      )}

      {step === "colours" && (
        <>
          <h3>{t("drawWizard.colours.ask")}</h3>
          {tinted.length > 0 && <p className="muted small">{t(tinted.length === 1 ? "drawWizard.colours.helpOne" : "drawWizard.colours.help", { list: listed.charAt(0).toUpperCase() + listed.slice(1) })}</p>}
          <div className="choices">
            {([true, false] as const).map((b) => (
              <button key={String(b)} className={apart === b ? "choice active" : "choice"} data-apart={String(b)} onClick={() => setApart(b)}>
                <strong>{t(b ? "drawWizard.colours.apart" : "drawWizard.colours.all")}</strong>
                <small className="muted">{t(b ? "drawWizard.colours.apartHelp" : "drawWizard.colours.allHelp")}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "name" && (
        <>
          <h3>{t("drawWizard.name.ask")}</h3>
          <p className="muted small">{t("drawWizard.name.help")}</p>
          <div className="person-name">
            {drawing && <PosePicture drawing={drawing} pose={drawing.poses[0]} scale={drawing.width >= 64 ? 1 : 2} />}
            <input id="draw-name" autoFocus maxLength={NAME_MAX} placeholder={t("drawWizard.name.placeholder")} value={name} onChange={(e) => setName(e.target.value)} />
          </div>
        </>
      )}

      {step !== "draw" && <ErrorBox error={error} />}
    </Wizard>
  );
}

/** The Pokémon of the person's own come by the name Forge gives them. */
function ownOr(id: string): string {
  return id.startsWith("SPECIES_") ? id : ownMon(id);
}
