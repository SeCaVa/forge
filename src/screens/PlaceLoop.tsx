import { useEffect, useMemo, useState } from "react";
import { api, type MapEntry, type MapView, type MineDrawn } from "../lib/api";
import { placeName } from "../lib/places";
import { ground } from "../lib/tiles";
import { personId, personName, type Issue, type Npc } from "../scene/model";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import { Playing, scaleFor } from "../components/PixelEditor";
import TalkField from "../components/TalkField";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import type { Told } from "../components/useChecked";
import type { Look } from "../components/useLoops";
import { t } from "../i18n";
import { tGame } from "../lib/tongue";

type Step = "map" | "which" | "spot" | "says" | "words";
/** What happens when somebody looks at it. `more`: any of the things a person can do, asked in their own window. */
type Says = "nothing" | "text" | "more";

interface Props {
  root: string;
  /** The things of the person's own that move. */
  mine: MineDrawn[];
  /** How they move, by sprite. */
  looks: Record<string, Look>;
  /** Pictures of what stands on the maps, by sprite. */
  pictures: Record<string, string>;
  maps: MapEntry[];
  /** Where it goes. Without it, it is asked. */
  map?: string;
  /** One that is already there. */
  editing?: Npc;
  /** The one that is put, when it is already known. */
  sprite?: string;
  /** A tile chosen beforehand, by clicking on the map. */
  at?: Cell;
  /** There is something to say of that tile: it is shown, with the reason. */
  doubt?: boolean;
  onClose: () => void;
  /** Told when it is there, with what the check of the scenes found; the window stays open on its last screen. */
  onSaved: (map: string, npc: Npc, issues: Issue[]) => void;
  /** To say what else happens with it, as with anybody. */
  onMore: (map: string, npc: Npc) => void;
  /** To make one without leaving: `made` is told which. Nothing if there is no room for more. */
  onDraw?: (made: (id: string) => void) => void;
}

/** Whether somebody of a map is one of these and does nothing that is not asked here. */
export const isLoop = (npc: Npc, mine: MineDrawn[]): boolean =>
  mine.some((m) => m.kind === "thing" && m.id === npc.sprite) && (npc.does ? npc.does.kind === "say" && npc.does.texts.length < 2 : npc.scene.length === 0);

/** «Poner una cosa que se mueve»: which one, where, and whether something is said when it is looked at. */
export default function PlaceLoop({ root, mine, looks, pictures, maps, map: given, editing: had, sprite: chosen, at: spotGiven, doubt, onClose, onSaved, onMore, onDraw }: Props) {
  const things = useMemo(() => mine.filter((m) => m.kind === "thing"), [mine]);
  const [map, setMap] = useState(given ?? "");
  const [sprite, setSprite] = useState(had?.sprite ?? chosen ?? (things.length === 1 ? things[0].id : ""));
  const [view, setView] = useState<MapView | null>(null);
  const [npcs, setNpcs] = useState<Npc[]>([]);
  const [cell, setCell] = useState<Cell | null>(had ? { x: had.x, y: had.y } : (spotGiven ?? null));
  const [says, setSays] = useState<Says>(had?.does ? "text" : "nothing");
  const [text, setText] = useState(had?.does?.kind === "say" ? (had.does.texts[0] ?? "") : tGame("loop.place.sample"));
  const [told, setTold] = useState<Told>("fine");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<Npc | null>(null);

  const steps: Step[] = [...(given ? [] : (["map"] as const)), ...(chosen ? [] : (["which"] as const)), ...(spotGiven && !doubt ? [] : (["spot"] as const)), "says", ...(says === "text" ? (["words"] as const) : [])];
  const [at, setAt] = useState(() => (had ? steps.indexOf("spot") : 0));
  const step = steps[Math.min(at, steps.length - 1)];

  useEffect(() => {
    if (!map) return;
    let live = true;
    setView(null);
    Promise.all([api.viewMap(root, map), api.readScenes(root, map)])
      .then(([v, scenes]) => {
        if (!live) return;
        setView(v);
        setNpcs(scenes.npcs);
        setCell((c) => (c && c.x < v.width && c.y < v.height ? c : null));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map]);

  const name = things.find((m) => m.id === sprite)?.name ?? "";
  const others = npcs.filter((n) => n.id !== had?.id);
  const taken = cell && others.find((n) => n.x === cell.x && n.y === cell.y);
  const floor = view && cell ? ground(view, cell) : null;
  /** Something of the game's in the same square: a door, a sign, somebody. */
  const beside = !!cell && !!view?.events.some((e) => e.x === cell.x && e.y === cell.y && !npcs.some((n) => n.x === e.x && n.y === e.y));

  const goOn: Record<Step, boolean> = {
    map: map !== "",
    which: things.some((m) => m.id === sprite),
    spot: !!view && !!cell && !taken,
    says: true,
    words: told !== "wrong",
  };

  const save = async () => {
    if (!cell) return;
    setBusy(true);
    setError(null);
    try {
      // The file may have changed since this was opened: it goes into what is there now.
      const scenes = await api.readScenes(root, map);
      const id = had?.id ?? personId(name, scenes.npcs.map((n) => n.id), "cosa");
      const npc: Npc = {
        id,
        name: had ? personName(had) : name,
        sprite,
        x: cell.x,
        y: cell.y,
        // What is not asked here stays as it was.
        movement: had?.movement ?? "still",
        facing: had?.facing ?? "down",
        face_player: had?.face_player ?? false,
        does: says === "text" ? { kind: "say", texts: [text.trim()] } : says === "more" ? (had?.does ?? null) : null,
        scene: [],
      };
      await api.saveScenes(root, map, { ...scenes, npcs: had ? scenes.npcs.map((n) => (n.id === had.id ? npc : n)) : [...scenes.npcs, npc] });
      // Saved already: a check that fails is told, but the thing is there.
      const found = await api.checkScenes(root).catch((e) => {
        setError(e);
        return [];
      });
      onSaved(map, npc, found);
      if (says === "more") onMore(map, npc);
      else setDone(npc);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t("loop.place.title");
  const playing = (id: string, room: [number, number]) => {
    const look = looks[id];
    return look ? <Playing drawing={look.drawing} move={look.move} scale={scaleFor(look.drawing, room)} /> : <span className="no-picture" aria-hidden />;
  };

  if (done)
    return (
      <Wizard
        guide="loop"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("drawWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(had ? "personWizard.doneEdit" : "loop.place.done", { name: personName(done), map: placeName(map) })}</div>
        <div className="drawn-seen">{playing(sprite, [160, 160])}</div>
        <p>{t("loop.place.doneNote")}</p>
        <ErrorBox error={error} />
      </Wizard>
    );

  return (
    <Wizard
      guide="loop"
      title={title}
      step={at}
      total={steps.length}
      wide={step === "spot" || step === "words" ? "extra" : true}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={() => {
        setError(null);
        if (at >= steps.length - 1) void save();
        else setAt(at + 1);
      }}
      nextLabel={at < steps.length - 1 || says === "more" ? undefined : t(had ? "personWizard.saveEdit" : "loop.place.save")}
      nextDisabled={!goOn[step]}
      checking={step === "words" && told === "checking"}
      busy={busy}
    >
      {step === "map" && (
        <>
          <h3>{t("loop.place.askMap")}</h3>
          <MapPick maps={maps} value={map} onPick={setMap} />
        </>
      )}

      {step === "which" && (
        <>
          <h3>{t("loop.place.which")}</h3>
          <p className="muted small">{t(things.length ? "loop.place.whichHelp" : "loop.place.none")}</p>
          <div className="choices motion-cards">
            {things.map((m) => (
              <button key={m.id} className={m.id === sprite ? "choice active" : "choice"} data-loop={m.id} onClick={() => setSprite(m.id)}>
                <span className="loop-look">{playing(m.id, [96, 96])}</span>
                <strong>{m.name}</strong>
              </button>
            ))}
            {onDraw && (
              <button className="choice" id="loop-draw" onClick={() => onDraw(setSprite)}>
                <span className="loop-look" aria-hidden>
                  ✏️
                </span>
                <strong>{t("loop.place.new")}</strong>
              </button>
            )}
          </div>
        </>
      )}

      {step === "spot" && (
        <>
          <h3>{t("loop.place.spot", { map: placeName(map) })}</h3>
          <p className="muted small">{t("loop.place.spotHelp")}</p>
          {view ? (
            <>
              <TilePicker key={view.name} plain view={view} value={cell} onPick={setCell} figure={pictures[sprite]} people={others.map((n) => ({ x: n.x, y: n.y, title: personName(n), image: pictures[n.sprite] }))} />
              {taken && <div className="banner error">{t("personWizard.spotTaken", { name: personName(taken) })}</div>}
              {floor === "wall" && !taken && <div className="banner warn">{t("loop.place.spotWall")}</div>}
              {floor === "water" && !taken && <div className="banner warn">{t("loop.place.spotWater")}</div>}
              {floor !== "wall" && !taken && beside && <div className="banner warn">{t("personWizard.spotBusy")}</div>}
              {floor === "land" && !taken && !beside && <div className="banner ok">{t("personWizard.spotOk")}</div>}
            </>
          ) : (
            !error && <p className="muted">{t("newMap.loading")}</p>
          )}
        </>
      )}

      {step === "says" && (
        <>
          <h3>{t("loop.place.says")}</h3>
          <div className="choices">
            {(["nothing", "text", "more"] as const).map((k) => (
              <button key={k} className={says === k ? "choice active" : "choice"} data-says={k} onClick={() => setSays(k)}>
                <strong>{t(`loop.place.${k}`)}</strong>
                <small className="muted">{t(`loop.place.${k}Help`)}</small>
              </button>
            ))}
          </div>
        </>
      )}

      {step === "words" && (
        <>
          <h3>{t("loop.place.askWords")}</h3>
          <TalkField root={root} id="loop-words" label={t("loop.place.words")} value={text} onChange={setText} onTold={(_, state) => setTold(state)} autoFocus />
        </>
      )}

      <ErrorBox error={error} />
    </Wizard>
  );
}
