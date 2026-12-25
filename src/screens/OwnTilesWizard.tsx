import { useEffect, useRef, useState } from "react";
import { api, type OwnHappens, type OwnNew, type OwnPiece, type OwnPreview, type OwnTiles, type Piece } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import { asPng } from "../lib/image";
import { askSteps, changeSteps, partsOf, resized, walkOf, type Doing, type Walk } from "../lib/ownPiece";
import { placeName } from "../lib/places";
import DrawImage, { DrawButton, type Drawn, type Touch } from "../components/DrawImage";
import ErrorBox from "../components/ErrorBox";
import { MovingPicture } from "../components/OwnPicture";
import Wizard from "../components/Wizard";
import { useOwnGroup } from "./OwnGroupSteps";
import { DoesStep, EdgesStep, markOf, MovesStep, posed, STILL, type Motion, type Undone } from "./OwnPieceSteps";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The map being painted. */
  map: string;
  /** What the map has to do with the person's graphics when the wizard opens. */
  state: OwnTiles;
  /** The piece to change or take away. None to make a new one. */
  piece?: { id: string; is: OwnPiece };
  onClose: () => void;
  /** Something was written to the project: the map and its tiles have to be read again. */
  onChanged: () => void;
  /** Leaves the wizard to paint with the piece just made. */
  onPaint: (piece: Piece) => void;
}

/** The answers of a piece that go square by square. */
interface Squares {
  ways: number[];
  does: (string | null)[];
  edged: boolean;
  door: number | null;
}

/** A square of the piece: it stops the player, the player steps on it, or passes behind it. */
const STOPS = 0;
const WAYS = ["stops", "steps", "behind"] as const;
/** Longest name of a piece. */
const NAME = 40;

/** `mi_casa-azul.png` → `Mi casa azul`. */
function nameFrom(file: string): string {
  const plain = file
    .replace(/\.[^.]*$/, "")
    .replace(/[_-]+/g, " ")
    .trim();
  return (plain.charAt(0).toUpperCase() + plain.slice(1)).slice(0, NAME);
}

/** What is asked to see an image on the map: the answers about its squares come later. */
const seenAs = (imagen: string, posturas: number, sinFondo: boolean, entera: boolean): OwnNew => ({
  imagen, nombre: "", sinFondo, paso: [], puerta: null, hace: [], posturas, fotogramas: STILL.every, entera, terreno: null, comun: null,
});

/**
 * «Subir o dibujar una imagen mía»: an image of the person's becomes a piece to paint
 * with. One question at a time: the image, its background, how it moves, what
 * happens on it, where the player can walk, its door and its name. With
 * `piece`, the same questions change one that is already made, or it is taken
 * away.
 */
export default function OwnTilesWizard({ root, map, state: opened, piece, onClose, onChanged, onPaint }: Props) {
  const was = piece?.is ?? null;
  const [state, setState] = useState(opened);
  /** Choosing other images of theirs for a map that already has some. */
  const [switching, setSwitching] = useState(false);
  const using = state.using && !switching;
  const [turn, setTurn] = useState(0);
  const group = useOwnGroup(root, was ? null : map, state.using, turn);
  const [happens, setHappens] = useState<OwnHappens[] | null>(null);
  /** Giving the map back the graphics of its place: asking, or done. */
  const [undo, setUndo] = useState<"ask" | "done" | null>(null);
  const [doing, setDoing] = useState<Doing>("name");
  /** What was done to the piece, once it is. */
  const [did, setDid] = useState<Doing | null>(null);
  const [at, setAt] = useState(0);
  /** `drawn`: it was drawn here, and what it has behind is a part of it. */
  const [picked, setPicked] = useState<{ name: string; data: string; drawn?: boolean } | null>(null);
  /** The sheet to draw it on, when it is open. */
  const [sheet, setSheet] = useState<{ touch: Touch | null; moving: boolean } | null>(null);
  const [shown, setShown] = useState<OwnPreview | null>(null);
  const [reading, setReading] = useState(false);
  const [pickError, setPickError] = useState<unknown>(null);
  /** The poses said are not in the image. */
  const [posesError, setPosesError] = useState<unknown>(null);
  const [keepBack, setKeepBack] = useState(false);
  const [walk, setWalk] = useState<Walk>(was ? walkOf(was.walk) : "solid");
  const [ways, setWays] = useState<number[]>(was?.walk ?? []);
  const [motion, setMotion] = useState<Motion>(STILL);
  const [does, setDoes] = useState<(string | null)[]>([]);
  const [edged, setEdged] = useState(false);
  const [hasDoor, setHasDoor] = useState(was?.door != null);
  const [door, setDoor] = useState<number | null>(was?.door ?? null);
  const [name, setName] = useState(was?.name ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [made, setMade] = useState<Piece | null>(null);
  const input = useRef<HTMLInputElement>(null);
  /** The image was just picked: it has not been seen yet. */
  const fresh = useRef(false);
  /** The image was drawn as a ground with edges: nobody has to say so again. */
  const ground = useRef(false);
  /** Size of the piece the answers square by square are about. */
  const shape = useRef(was ? `${was.width}×${was.height}` : "");
  /** The answers square by square there were for each size of this image: with other poses it is of another one. */
  const answered = useRef(new Map<string, Squares>());
  const squares = useRef<Squares>({ ways, does, edged, door });
  squares.current = { ways, does, edged, door };
  /** The answers there are now are of the image there was before: they are not kept as this one's. */
  const other = useRef(false);
  /** What was marked when it was answered that nothing happens: it comes back with the other answer. */
  const undone = useRef<Undone | null>(null);
  /** Another image: what was answered of the one before goes, but for the answers of the piece as it is. */
  const forget = () => {
    const own = was ? `${was.width}×${was.height}` : "";
    const kept = shape.current === own ? squares.current : answered.current.get(own);
    answered.current.clear();
    if (own && kept) answered.current.set(own, kept);
    other.current = true;
    undone.current = null;
  };
  /** What was being done to the piece when the answers there are were given. */
  const begun = useRef<Doing | null>(null);

  // A background is only taken away from an image that has one.
  const background = !picked?.drawn && (shown?.background ?? false);
  const noBack = !keepBack && background;
  const { image, poses } = picked ? posed(picked.data, motion) : { image: null, poses: 1 };
  const entera = was?.entera ?? false;

  useEffect(() => {
    let live = true;
    api
      .ownHappens(root)
      .then((all) => live && setHappens(all))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root]);

  useEffect(() => {
    if (!picked || !image || !using) return;
    let live = true;
    setReading(true);
    api
      .ownPreview(root, map, seenAs(image, poses, noBack, entera), piece?.id ?? null)
      .then((p) => {
        if (!live) return;
        const size = `${p.width}×${p.height}`;
        // Another image for a piece that moves, of another size: the poses were of the one it had, and this is one alone.
        if (fresh.current && poses > 1 && shape.current !== size) return setMotion(STILL);
        setPosesError(null);
        setShown(p);
        // With other poses there may be no background to ask about: without that question, this one is a place before.
        if (step === "moves" && background && !p.background) setAt((n) => (n === at ? n - 1 : n));
        // One square high, or poses in a row, is nearly always a ground: its colour goes all over it.
        if (fresh.current && p.background && p.height === 1) setKeepBack(true);
        fresh.current = false;
        const mine = !other.current;
        other.current = false;
        if (shape.current === size) return;
        if (shape.current && mine) answered.current.set(shape.current, squares.current);
        undone.current = null;
        shape.current = size;
        const said = answered.current.get(size) ?? { ways: p.cells.map(() => STOPS), does: p.cells.map(() => null), edged: ground.current, door: null };
        setWays(said.ways);
        setDoes(said.does);
        setEdged(said.edged);
        setDoor(said.door);
      })
      .catch((e) => {
        if (!live) return;
        // The poses of the image there was are not in this one: it is looked at again as one alone, and what is wrong
        // with the image itself, if anything is, comes out then.
        if (poses > 1 && fresh.current) return setMotion(STILL);
        // What there was is still seen: it is the answer about the poses that is wrong, not the image.
        if (poses > 1) return setPosesError(e);
        setPickError(e);
        // What was drawn here is nowhere else.
        if (!picked.drawn) setPicked(null);
        setShown(null);
      })
      .finally(() => live && setReading(false));
    return () => {
      live = false;
    };
    // `picked` and not its picture: the same file picked again has to be read again.
  }, [root, map, picked, image, poses, noBack, entera, using, piece?.id]);

  /** Fails, with the reason, if the game cannot take that image: with the poses the piece has in a row, or as one alone. */
  const canTake = async (data: string) => {
    const see = (n: number) => api.ownPreview(root, map, seenAs(data, n, false, entera), piece?.id ?? null);
    const row = was && motion.moves === "strip" ? motion.row : 1;
    const strip = row > 1 ? await see(row).catch(() => null) : null;
    if (!strip || `${strip.width}×${strip.height}` !== shape.current) await see(1);
  };

  const pick = async (file: File | undefined) => {
    if (!file) return;
    setPickError(null);
    setReading(true);
    try {
      const data = await asPng(file, { big: "tiles_image_big", bad: "tiles_image_bad" });
      // One the game cannot take does not take the place of the one there is.
      if (picked) await canTake(data);
      setShown(null);
      setKeepBack(false);
      forget();
      // A new image for a piece keeps its answers, as long as it is of the same size, and its name.
      if (!was) {
        shape.current = "";
        setMotion(STILL);
        setWalk("solid");
        setHasDoor(false);
        setName(nameFrom(file.name));
      }
      // The poses in other images were of the one before.
      else setMotion((m) => (m.moves === "more" ? STILL : m));
      setPosesError(null);
      fresh.current = true;
      ground.current = false;
      setPicked({ name: file.name, data });
    } catch (e) {
      setPickError(e);
      setReading(false);
    } finally {
      if (input.current) input.current.value = "";
    }
  };

  /** What there is to go on drawing on: the image it has now, or the one it had. */
  const touch: Touch | null = image !== null ? { image, poses, noBack } : was?.imagen ? { image: was.imagen, poses: was.posturas, noBack: was.no_background } : null;
  const drew = ({ image, poses: each, edged: ends }: Drawn) => {
    const [first, ...more] = each;
    setSheet(null);
    setPickError(null);
    setPosesError(null);
    fresh.current = false;
    if (!was && (!sheet?.touch || ends !== edged)) setWalk(ends ? "floor" : "solid");
    ground.current = ends;
    forget();
    setEdged(ends);
    if (!sheet?.touch) {
      setShown(null);
      if (!was) {
        shape.current = "";
        setHasDoor(false);
        setName("");
      }
    }
    // One that has its poses in a row goes on having them there.
    const apart = more.length > 0 && motion.moves !== "strip";
    const name = t("drawImage.mine");
    if (apart) setMotion({ ...motion, moves: "more", more: more.map((data) => ({ name, data })), joined: image });
    // Any other poses there were are of the image it was before.
    else if (more.length === 0) setMotion(STILL);
    // There is no background to ask about in what is drawn: without that question, this one is a place before.
    if (sheet?.moving && background) setAt(at - 1);
    setPicked({ name, data: apart ? first : image, drawn: true });
  };

  const cells = shown?.cells ?? [];
  /** What happens on a square, if anything does: then nobody has to say how the player is on it. */
  const thing = (i: number) => (does[i] ? (happens?.find((h) => h.id === does[i]) ?? null) : null);
  /** How each square is painted, as the core wants it. */
  const wayOf = (i: number) => {
    const h = thing(i);
    // Tall grass behind a trunk stays as it was said, wherever it was said.
    if (h) return !h.fijo && was?.hace[i] === h.id ? was.walk[i] : h.paso;
    return walk === "solid" ? STOPS : walk === "floor" ? 1 : (ways[i] ?? STOPS);
  };
  // One another program made may have its parts somewhere else.
  const parts = shown && (was?.terreno && resized(was, shown) === null ? was.terreno : partsOf(shown.width, shown.height));
  const terrain = parts && edged ? parts : null;
  const free = (i: number) => cells[i] === 1 && !thing(i);
  const anySolid = !terrain && cells.some((_, i) => free(i) && wayOf(i) === STOPS);
  const doorCell = hasDoor && anySolid && door !== null && free(door) ? door : null;
  const answers = (): OwnNew | null =>
    image === null
      ? null
      : {
          imagen: image,
          nombre: name,
          sinFondo: noBack,
          paso: cells.map((_, i) => (i === doorCell ? STOPS : wayOf(i))),
          puerta: doorCell,
          hace: cells.map((_, i) => (i === doorCell ? null : (thing(i)?.id ?? null))),
          posturas: poses,
          fotogramas: motion.every,
          entera,
          terreno: terrain,
          comun: was ? was.comun : null,
        };

  const asks = { background, edges: parts !== null, walk: cells.some((_, i) => free(i)), solid: anySolid };
  const steps = was ? changeSteps(doing, asks) : [...(using ? [] : [...group.steps, "change"]), "pick", ...askSteps(asks), "name"];
  const step = steps[Math.min(at, steps.length - 1)];
  /** The groups are not there yet: there is nothing to ask. */
  const waiting = !was && !using && !group.read;

  /** The question before the first one of the answers: from here on they are those of the piece as it is. */
  const begin = () => {
    if (!was) return;
    begun.current = doing;
    answered.current.clear();
    undone.current = null;
    shape.current = `${was.width}×${was.height}`;
    setName(was.name);
    setKeepBack(!was.no_background);
    setWalk(walkOf(was.walk));
    setWays(was.walk);
    setHasDoor(was.door !== null);
    setDoor(was.door);
    setDoes(was.hace.length ? was.hace.map((h) => h || null) : was.walk.map(() => null));
    setEdged(was.terreno !== null);
    setMotion({ ...STILL, moves: was.posturas > 1 ? "strip" : "still", row: Math.max(2, was.posturas), every: was.fotogramas || STILL.every });
    setPosesError(null);
    setShown(null);
    setPickError(null);
    setPicked(doing === "look" && was.imagen !== null ? { name: was.name, data: was.imagen } : null);
    setAt(1);
  };

  const apply = async () => {
    if (!piece) return;
    setBusy(true);
    try {
      if (doing === "name") await api.renameOwnPiece(root, map, piece.id, name);
      else if (doing === "remove") await api.removeOwnPiece(root, map, piece.id);
      else {
        const nueva = answers();
        if (nueva) setMade(await api.changeOwnPiece(root, map, piece.id, nueva));
      }
      onChanged();
      setDid(doing);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const next = async () => {
    setError(null);
    if (step === "what") {
      // With the same answer as before, the others are still good: going back to look at it does not undo them.
      if (begun.current === doing && (picked || doing !== "look")) return setAt(1);
      if (picked?.drawn && !(await confirmAsk(t("ownTiles.edit.drawnLost")))) return;
      return begin();
    }
    if (was && at === steps.length - 1) return apply();
    if (step === "change") {
      setBusy(true);
      try {
        await api.useOwnTiles(root, map, await group.take());
        onChanged();
        setState(await api.ownTiles(root, map));
        setSwitching(false);
        setTurn(turn + 1);
        setAt(0);
      } catch (e) {
        setError(e);
      } finally {
        setBusy(false);
      }
      return;
    }
    if (step !== "name") return setAt(at + 1);
    const nueva = answers();
    if (!nueva) return;
    setBusy(true);
    try {
      const piece = await api.addOwnPiece(root, map, nueva);
      onChanged();
      setMade(piece);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const goBack = async () => {
    setError(null);
    setBusy(true);
    try {
      await api.dropOwnTiles(root, map);
      onChanged();
      setUndo("done");
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const again = () => {
    setMade(null);
    setPicked(null);
    setShown(null);
    setAt(0);
  };

  /** The image on the map's squares. `press`: what pressing a square does, where it does something. */
  const picture = (press?: (i: number) => void, marks: "walk" | "does" | "door" | "result" | "none" = "none") => {
    if (!shown) return null;
    const scale = Math.max(1, Math.min(4, Math.floor(288 / (16 * Math.max(shown.width, shown.height)))));
    const side = 16 * scale;
    return (
      <div className="own-picture">
        <div className="own-grid" style={{ width: shown.width * side, height: shown.height * side }}>
          {shown.tira && poses > 1 && !posesError ? (
            <MovingPicture strip={shown.tira} poses={poses} every={motion.every} width={shown.width * side} height={shown.height * side} />
          ) : (
            <img className="pixel" src={shown.imagen} width={shown.width * side} height={shown.height * side} alt={picked?.name ?? ""} />
          )}
          {shown.cells.map((has, i) => {
            // Asking for the door, only the squares that can be one are bright: a door stops the player until it opens.
            const isDoor = i === doorCell && (marks === "door" || marks === "result");
            const h = marks === "none" || isDoor ? null : thing(i);
            const kind =
              has !== 1 ? "empty" : isDoor ? "door" : marks === "door" ? (free(i) && wayOf(i) === STOPS ? "plain" : "off") : marks === "walk" && !h ? WAYS[wayOf(i)] : "plain";
            const style = { left: (i % shown.width) * side, top: Math.floor(i / shown.width) * side, width: side, height: side, fontSize: side * 0.55 };
            const says = h ? t(`ownMaps.does.name.${h.id}`) : t(`ownTiles.cell.${kind}`);
            // Asking how the player is on it, a square where something happens has its answer.
            return press && has === 1 && !(h && marks === "walk") ? (
              <button key={i} className={`own-cell is-${kind} is-press`} style={style} title={says} onClick={() => press(i)}>
                {h && <span className="own-mark">{markOf(h.id)}</span>}
              </button>
            ) : (
              <i key={i} className={`own-cell is-${kind}`} style={style} title={h ? says : undefined}>
                {h && <span className="own-mark">{markOf(h.id)}</span>}
              </i>
            );
          })}
        </div>
      </div>
    );
  };

  const legend = (kinds: readonly string[]) => (
    <div className="legend own-legend">
      {kinds.map((k) => (
        <span key={k}>
          <i className={`own-key is-${k}`} /> {t(`ownTiles.cell.${k}`)}
        </span>
      ))}
    </div>
  );

  /** The maps where the piece is painted, and how many times in each. */
  const where = was && (
    <ul className="own-where small">
      {was.maps.slice(0, 8).map((m) => (
        <li key={m.map}>
          {placeName(m.map)}
          {m.times > 1 && <span className="muted"> {t("ownTiles.edit.times", { n: m.times })}</span>}
        </li>
      ))}
      {was.maps.length > 8 && <li className="muted">{was.maps.length === 9 ? t("ownTiles.edit.andMoreOne") : t("ownTiles.edit.andMore", { n: was.maps.length - 8 })}</li>}
    </ul>
  );

  if (was && did) {
    return (
      <Wizard
        guide="piece"
        title={t("ownTiles.edit.title", { name: was.name })}
        step={null}
        total={steps.length}
        wide
        onClose={onClose}
        footer={
          <>
            <button className={made ? "ghost" : "primary"} onClick={onClose}>
              {t("ownTiles.undo.paint")}
            </button>
            {made && (
              <button className="primary" onClick={() => onPaint(made)}>
                {t("ownTiles.paintIt")}
              </button>
            )}
          </>
        }
      >
        <div className="banner ok">{t(`ownTiles.edit.done.${did}`, { name: did === "name" ? name.trim() : was.name })}</div>
        {made && picture()}
        {did === "remove" && <p>{t("ownTiles.edit.imageKept")}</p>}
      </Wizard>
    );
  }

  if (made) {
    return (
      <Wizard
        guide="piece"
        title={t("ownTiles.title")}
        step={null}
        total={steps.length}
        wide
        onClose={onClose}
        footer={
          <>
            <button className="ghost" onClick={again}>
              {t("ownTiles.another")}
            </button>
            <button className="primary" onClick={() => onPaint(made)}>
              {t("ownTiles.paintIt")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("ownTiles.added", { name: made.mine ?? name })}</div>
        {picture()}
        <p>{t(made.door ? "ownTiles.whatNextDoor" : "ownTiles.whatNext")}</p>
      </Wizard>
    );
  }

  if (undo === "done") {
    return (
      <Wizard
        guide="piece"
        title={t("ownTiles.undo.go")}
        step={null}
        page="done"
        total={1}
        wide
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("ownTiles.undo.paint")}
          </button>
        }
      >
        <div className="banner ok">{t("ownTiles.undo.done")}</div>
        <p>{t("ownTiles.undo.doneNext")}</p>
      </Wizard>
    );
  }

  if (undo === "ask") {
    const painted = state.back ?? 0;
    return (
      <Wizard
        guide="piece"
        title={t("ownTiles.undo.go")}
        step={null}
        page="ask"
        total={1}
        wide
        onClose={onClose}
        onBack={() => {
          setError(null);
          setUndo(null);
        }}
        onNext={goBack}
        nextLabel={t("ownTiles.undo.go")}
        busy={busy}
      >
        <h3>{t("ownTiles.undo.ask")}</h3>
        <p>{t("ownTiles.undo.what")}</p>
        {state.others > 0 && <p>{t(state.others === 1 ? "ownTiles.undo.othersOne" : "ownTiles.undo.others", { n: state.others })}</p>}
        {painted > 0 ? (
          <div className="banner warn">{t(painted === 1 ? "ownTiles.undo.paintedOne" : "ownTiles.undo.painted", { n: painted })}</div>
        ) : (
          <div className="banner ok">{t("ownTiles.undo.nothingPainted")}</div>
        )}
        <p className="muted small">{t("ownTiles.undo.kept")}</p>
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  /** Poses that do not come out, or do not fit, are put right in «¿Se mueve?»: the questions before it lead there. */
  const toMoves = poses > 1 && (step === "pick" || step === "background");
  const ready =
    (!was && !using && !waiting && (step === "change" || group.ready(step))) ||
    step === "remove" ||
    (step === "what" && (doing !== "look" || was?.imagen !== null)) ||
    (was && step === "name" && name.trim() !== "" && name.trim() !== was.name) ||
    (!!shown && !reading && (toMoves || (!posesError && shown.fits)) && (motion.moves !== "more" || poses > 1 || step !== "moves") && (step !== "door" || !hasDoor || doorCell !== null) && (step !== "name" || name.trim() !== ""));

  const noRoom = shown && !shown.fits && <div className="banner error">{t(shown.alone ? "ownTiles.pick.tooBig" : "ownTiles.pick.noRoom")}</div>;

  const wizard = (
    <Wizard
      guide="piece"
      title={was ? t("ownTiles.edit.title", { name: was.name }) : t("ownTiles.title")}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={
        at > 0
          ? () => {
              setError(null);
              setAt(at - 1);
            }
          : switching
            ? () => setSwitching(false)
            : undefined
      }
      onNext={next}
      nextLabel={
        step === "change"
          ? t("ownTiles.change.go")
          : step === "remove"
            ? t("ownTiles.edit.remove")
            : was && at === steps.length - 1 && step !== "what"
              ? t("ownTiles.edit.save")
              : step === "name"
                ? t("ownTiles.add")
                : undefined
      }
      nextDisabled={!ready}
      busy={busy}
    >
      {step === "what" && was && (
        <>
          <h3>{t("ownTiles.edit.ask")}</h3>
          <div className="choices">
            {(["name", "look", "image", "remove"] as const).map((d) => (
              <button key={d} className={doing === d ? "choice active" : "choice"} onClick={() => setDoing(d)} disabled={d === "look" && was.imagen === null}>
                <strong>{t(`ownTiles.edit.do.${d}`)}</strong>
                <small className="muted">{t(d === "look" && was.imagen === null ? "ownTiles.edit.noImage" : `ownTiles.edit.do.${d}Help`)}</small>
              </button>
            ))}
          </div>
          <p className="small">{t(was.maps.length ? "ownTiles.edit.where" : "ownTiles.edit.nowhere")}</p>
          {where}
        </>
      )}

      {step === "remove" && was && (
        <>
          <h3>{t("ownTiles.edit.removeAsk", { name: was.name })}</h3>
          <p>{t(was.maps.length ? "ownTiles.edit.removeWhere" : "ownTiles.edit.removeNowhere")}</p>
          {where}
          {was.doors > 0 && <div className="banner warn">{t(was.doors === 1 ? "ownTiles.edit.doorGoneOne" : "ownTiles.edit.doorGone", { n: was.doors })}</div>}
          <p className="muted small">{t("ownTiles.edit.imageKept")}</p>
          <ErrorBox error={error} />
        </>
      )}

      {step === "check" && was && (
        <>
          <h3>{t("ownTiles.edit.checkAsk")}</h3>
          {picture(undefined, "result")}
          <p>{t(was.maps.length ? "ownTiles.edit.changesWhere" : "ownTiles.edit.nowhere")}</p>
          {where}
          {was.maps.length > 0 && shown && resized(was, shown) && (
            <div className="banner warn">{t(`ownTiles.edit.size.${resized(was, shown)}`, { w: was.width, h: was.height, nw: shown.width, nh: shown.height })}</div>
          )}
          {was.doors > 0 && doorCell === null && (
            <div className="banner warn">{t(was.doors === 1 ? "ownTiles.edit.doorGoneOne" : "ownTiles.edit.doorGone", { n: was.doors })}</div>
          )}
          <ErrorBox error={error} />
        </>
      )}

      {!waiting && !was && !using && group.view(step)}

      {step === "change" && waiting && <p className="muted">{t("ownMaps.group.reading")}</p>}

      {step === "change" && !waiting && (
        <>
          <h3>{t(state.using ? "ownMaps.group.changeAsk" : "ownTiles.change.ask", { name: group.title })}</h3>
          {!state.using && <p>{t("ownTiles.change.why", { place: state.place })}</p>}
          <p>{t(group.loses ? "ownMaps.group.changeAll" : state.using ? "ownMaps.group.changeOther" : "ownTiles.change.what", { name: group.title })}</p>
          {group.loses || state.using ? (
            <div className="banner warn">{t(group.loses ? "ownMaps.group.lostAll" : "ownMaps.group.lostOther")}</div>
          ) : state.lost > 0 ? (
            <div className="banner warn">
              <span>{t(state.lost === 1 ? "ownTiles.change.lostOne" : "ownTiles.change.lost", { n: state.lost, place: state.place })}</span>
              {state.doors > 0 && <span>{t(state.doors === 1 ? "ownTiles.change.doorsOne" : "ownTiles.change.doors", { n: state.doors })}</span>}
            </div>
          ) : (
            <div className="banner ok">{t("ownTiles.change.nothingLost")}</div>
          )}
          {state.others > 0 && <p>{t(state.others === 1 ? "ownTiles.change.othersOne" : "ownTiles.change.others", { n: state.others })}</p>}
          <p>{state.using ? t("ownMaps.group.noUndo", { name: state.titulo ?? t("ownMaps.group.first") }) : t("ownTiles.change.undo")}</p>
          {!state.using && <p className="muted small">{t("ownTiles.change.note")}</p>}
          <ErrorBox error={error} />
        </>
      )}

      {step === "pick" && (
        <>
          <h3>{t("ownTiles.pick.ask")}</h3>
          <p className="muted small">{t("ownTiles.pick.help")}</p>
          {!was && <p className="muted small">{t("ownMaps.group.goesTo", { name: state.titulo ?? t("ownMaps.group.first") })}</p>}
          <div className="row">
            <button className={picked ? "" : "primary"} onClick={() => input.current?.click()} disabled={reading}>
              {t(picked ? "ownTiles.pick.other" : "ownTiles.pick.choose")}
            </button>
            <input ref={input} className="file-hidden" type="file" accept="image/png,image/jpeg,image/webp,image/gif,image/bmp" onChange={(e) => void pick(e.target.files?.[0])} />
            {touch && <DrawButton touch label={picked ? undefined : t("drawImage.touchOld")} disabled={reading} onClick={() => setSheet({ touch, moving: false })} />}
            {!picked && <DrawButton touch={false} disabled={reading} onClick={() => setSheet({ touch: null, moving: false })} />}
            <span className="muted small" data-picked>
              {picked ? picked.name : t("ownTiles.pick.none")}
            </span>
          </div>
          <ErrorBox error={pickError ?? posesError} />
          {picture()}
          {shown && (
            <ul className="fit-notes small">
              <li>{t(shown.width * shown.height === 1 ? "ownTiles.pick.sizeOne" : "ownTiles.pick.size", { w: shown.width, h: shown.height })}</li>
              <li>{t("ownTiles.pick.asGame")}</li>
              {shown.off && shown.fits && <li className="warn-text">{t("ownTiles.pick.off")}</li>}
              {shown.approx > 0 && !shown.off && <li className="warn-text">{t(shown.approx === 1 ? "ownTiles.pick.approxOne" : "ownTiles.pick.approx", { n: shown.approx })}</li>}
              {shown.fits && <li>{t("ownTiles.pick.full", { n: shown.full })}</li>}
            </ul>
          )}
          {noRoom}
          {!picked && !was && (
            <p>
              <button
                className="link muted small"
                onClick={() => {
                  setSwitching(true);
                  setAt(0);
                }}
              >
                {t("ownMaps.group.other")}
              </button>
            </p>
          )}
          {!picked && !was && state.back !== null && (
            <button className="link muted small" onClick={() => setUndo("ask")}>
              {t("ownTiles.undo.go")}
            </button>
          )}
        </>
      )}

      {step === "background" && (
        <>
          <h3>{t("ownTiles.back.ask")}</h3>
          <div className="choices">
            <button className={!keepBack ? "choice active" : "choice"} onClick={() => setKeepBack(false)}>
              <strong>{t("ownTiles.back.cut")}</strong>
              <small className="muted">{t("ownTiles.back.cutHelp")}</small>
            </button>
            <button className={keepBack ? "choice active" : "choice"} onClick={() => setKeepBack(true)}>
              <strong>{t("ownTiles.back.keep")}</strong>
              <small className="muted">{t("ownTiles.back.keepHelp")}</small>
            </button>
          </div>
          {picture()}
        </>
      )}

      {step === "moves" && picked && <MovesStep image={picked.data} motion={motion} onMotion={setMotion} onDraw={() => setSheet({ touch, moving: true })} shown={shown} error={posesError} />}
      {step === "moves" && noRoom}

      {step === "edges" && shown && parts && <EdgesStep edged={edged} onEdged={setEdged} shown={shown} parts={parts} />}

      {step === "does" && <DoesStep before={undone} happens={happens} does={does} cells={cells} onDoes={setDoes} picture={(press) => picture(press, "does")} />}

      {step === "walk" && (
        <>
          <h3>{t("ownTiles.walk.ask")}</h3>
          {cells.some((_, i) => thing(i)) && <p className="muted small">{t("ownMaps.does.walkRest")}</p>}
          <div className="choices">
            {(["solid", "floor", "mixed"] as const).map((w) => (
              <button key={w} className={walk === w ? "choice active" : "choice"} onClick={() => setWalk(w)}>
                <strong>{t(`ownTiles.walk.${w}`)}</strong>
                <small className="muted">{t(`ownTiles.walk.${w}Help`)}</small>
              </button>
            ))}
          </div>
          {walk === "mixed" && <p className="small">{t("ownTiles.walk.press")}</p>}
          {picture(walk === "mixed" ? (i) => setWays((old) => old.map((w, k) => (k === i ? (w + 1) % WAYS.length : w))) : undefined, "walk")}
          {legend(WAYS)}
        </>
      )}

      {step === "door" && (
        <>
          <h3>{t("ownTiles.door.ask")}</h3>
          <div className="choices">
            <button className={!hasDoor ? "choice active" : "choice"} onClick={() => setHasDoor(false)}>
              <strong>{t("ownTiles.door.no")}</strong>
              <small className="muted">{t("ownTiles.door.noHelp")}</small>
            </button>
            <button className={hasDoor ? "choice active" : "choice"} onClick={() => setHasDoor(true)}>
              <strong>{t("ownTiles.door.yes")}</strong>
              <small className="muted">{t("ownTiles.door.yesHelp")}</small>
            </button>
          </div>
          {hasDoor && <p className={doorCell === null ? "small warn-text" : "small"}>{t(doorCell === null ? "ownTiles.door.press" : "ownTiles.door.pressed")}</p>}
          {picture(hasDoor ? (i) => wayOf(i) === STOPS && setDoor(i) : undefined, hasDoor ? "door" : "none")}
        </>
      )}

      {step === "name" && (
        <>
          <h3>{t("ownTiles.name.ask")}</h3>
          <input value={name} maxLength={NAME} placeholder={t("ownTiles.name.placeholder")} onChange={(e) => setName(e.target.value)} />
          {picture(undefined, "result")}
          {!was && (
            <dl className="summary">
              <dt>{t("ownTiles.name.size")}</dt>
              <dd>{t("paint.piece", { w: shown?.width ?? 0, h: shown?.height ?? 0 })}</dd>
              {poses > 1 && (
                <>
                  <dt>{t("ownMaps.moves.title")}</dt>
                  <dd>{t("ownMaps.moves.poses", { n: poses })}</dd>
                </>
              )}
              {terrain && (
                <>
                  <dt>{t("ownMaps.edges.title")}</dt>
                  <dd>{t("ownMaps.edges.yes")}</dd>
                </>
              )}
              {asks.walk && (
                <>
                  <dt>{t("ownTiles.name.walk")}</dt>
                  <dd>{t(`ownTiles.walk.${walk}`)}</dd>
                </>
              )}
              {cells.some((_, i) => thing(i)) && (
                <>
                  <dt>{t("ownMaps.does.title")}</dt>
                  <dd>{[...new Set(cells.flatMap((_, i) => thing(i)?.id ?? []))].map((id) => `${markOf(id)} ${t(`ownMaps.does.name.${id}`)}`).join(", ")}</dd>
                </>
              )}
              {anySolid && (
                <>
                  <dt>{t("ownTiles.name.door")}</dt>
                  <dd>{t(doorCell !== null ? "ownTiles.door.yes" : "ownTiles.door.no")}</dd>
                </>
              )}
            </dl>
          )}
          {!was && <p className="muted small">{t("ownTiles.name.note")}</p>}
          <ErrorBox error={error} />
        </>
      )}
    </Wizard>
  );
  return (
    <>
      {wizard}
      {sheet && <DrawImage what="piece" touch={sheet.touch} moving={sheet.moving} every={motion.every} edged={edged} onClose={() => setSheet(null)} onDone={drew} />}
    </>
  );
}
