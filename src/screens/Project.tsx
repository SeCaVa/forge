import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import { ask, save } from "@tauri-apps/plugin-dialog";
import {
  api,
  inTauri,
  isForgeError,
  LOOK_AGAIN,
  SAVING_ASK,
  saysStuck,
  type BuildResult,
  type Connection,
  type ExportResult,
  type ForgeError,
  type GameData,
  type MapEntry,
  type MapEvent,
  type MapIssue,
  type MonIssue,
  type Monster,
  type MonsView,
  type CoverView,
  type DrawingsView,
  type GameMonsView,
  type ItemsView,
  type MenusView,
  type MovesView,
  type RulesView,
  type MapView,
  type MineDrawn,
  type Moment,
  type NewGameView,
  type OwnPiece,
  type OwnTiles,
  type Piece,
  type PlayResult,
  type Project,
  type Resolve,
  type Story,
  type SoundView,
  type StoryView,
  type TestResult,
  type WildIssue,
  type WildKind,
} from "../lib/api";
import { personName, type Auto, type Issue, type MapScenes, type Npc, type Thing } from "../scene/model";
import AutoWizard, { stepOfAutoIssue } from "./AutoWizard";
import BaseTrainers from "./BaseTrainers";
import BaseWizard from "./BaseWizard";
import ConnectWizard from "./ConnectWizard";
import Copies from "./Copies";
import CoverWizard from "./CoverWizard";
import DoorWizard from "./DoorWizard";
import Drawings from "./Drawings";
import Journey from "./Journey";
import LoopWizard from "./LoopWizard";
import Mons, { monIssueText } from "./Mons";
import PokemonWizard from "./PokemonWizard";
import DexOrder from "./DexOrder";
import GameMons from "./GameMons";
import MenusWizard from "./MenusWizard";
import MotionWizard from "./MotionWizard";
import MapPainter, { dropCarried, paintNext, type Mark } from "./MapPainter";
import MapTools from "./MapTools";
import NewMapWizard from "./NewMapWizard";
import OwnTilesWizard from "./OwnTilesWizard";
import PackWizard from "./PackWizard";
import FirstSteps from "./FirstSteps";
import PersonWizard, { doesLine } from "./PersonWizard";
import PlaceLoop, { isLoop } from "./PlaceLoop";
import PlaceWizard from "./PlaceWizard";
import RemoveMapWizard from "./RemoveMapWizard";
import ResizeWizard from "./ResizeWizard";
import type { SceneOwner } from "./SceneEditor";
import RulesWizard from "./RulesWizard";
import Sounds from "./Sounds";
import World from "./World";
import SpeechWizard from "./SpeechWizard";
import SpriteWizard from "./SpriteWizard";
import StartWizard from "./StartWizard";
import StoryScreen from "./Story";
import ThingWizard, { stepOfThingIssue, type Step as ThingStep } from "./ThingWizard";
import Things from "./Things";
import TestWizard from "./TestWizard";
import WildWizard from "./WildWizard";
import AddAsk, { type Addable } from "../components/AddAsk";
import AutoList from "../components/AutoList";
import HelpMark from "../components/HelpMark";
import IssueList from "../components/IssueList";
import GoodNews from "../components/GoodNews";
import MapMenu, { MapChoice } from "../components/MapMenu";
import { Playing } from "../components/PixelEditor";
import { useLoops, type Look } from "../components/useLoops";
import { watchWindows } from "../components/useModal";
import Picker from "../components/Picker";
import ThingList, { spriteOf } from "../components/ThingList";
import WayList from "../components/WayList";
import { clearNote, readNote } from "../lib/copies";
import { AS_IT_IS } from "../lib/moments";
import { ownMon, type Start } from "../lib/drawings";
import { cardOf, closeCard, noteTried } from "../lib/firstSteps";
import { PLACES, pointAt, type Going, type PartId, type Place } from "../lib/guide";
import { issueText } from "../lib/issues";
import { groupName, insideOf, learnPlaces, looksFor, placeName, placeOfId } from "../lib/places";
import { isNeeded } from "../lib/pokemon";
import { SECTION_ICON, sectionName, type Section } from "../lib/sections";
import { counted, countsText, madeText, marksOf, roomText, stands, thingAt, thingKind, thingLine, thingName, THING_ICON, type ThingKind } from "../lib/things";
import { ground } from "../lib/tiles";
import { useLog } from "../lib/useLog";
import { confirmAsk } from "../lib/ask";
import { has, t } from "../i18n";
import ErrorBox from "../components/ErrorBox";
import LogPanel from "../components/LogPanel";
import { useProgress } from "../lib/useProgress";
import ProgressBar from "../components/ProgressBar";
import { typedNumber } from "../lib/format";

/** The blocks weigh more than the rest of Forge together: they are read once the project is on screen. */
const readEditor = () => import("./SceneEditor");
const SceneEditor = lazy(readEditor);

type Task = "build" | "test" | "testHere" | "export" | null;
type Mode = "view" | "place" | "move" | "test" | "paint";
/** How to take the person somewhere in the open project, for whoever is out of it. */
export interface Visiting {
  /** To where something is done, that is pointed at. */
  place: (place: Place) => void;
  section: (section: Section) => void;
}
/** The part of the guide that tells about each screen. The one of the maps depends on what is being done there. */
const SECTION_GUIDE: Record<Section, PartId> = { route: "around", story: "story", mons: "mon", things: "item", drawings: "draw", sounds: "song", maps: "map" };
/** Letters of the name of a person. */
const NAME_MAX = 30;

/** The person has to mend something of theirs before the game can be made: the log has nothing to say about it. */
const theirs = (r: BuildResult) => ["scenes_invalid", "maps_invalid", "pokemon_invalid", "wild_invalid", "first_mon_gone", "base_invalid"].includes(r.diagnosis?.code ?? "");

const wildIssueText = (i: WildIssue) => t("wild.issueAt", { place: placeName(i.map), way: t(`wild.way.${i.kind}`).toLowerCase(), what: t(`wild.issue.${i.code}`) });
/** The same without what was wrong with the wild Pokémon of a place, and nothing if there was nothing else. */
function withoutWild(b: BuildResult, map: string): BuildResult | null {
  const wild = b.wild.filter((i) => i.map !== map);
  return wild.length > 0 ? { ...b, wild } : null;
}

/** How big the map can be drawn, and the room there is around it (`.canvas`). */
const ZOOMS = [1, 2, 3, 4];
const AROUND = 32;

const THING_COLOR = "#0d9488";
const EVENT_COLORS: Record<string, string> = { npc: "#f27d26", warp: "#3b82f6", trigger: "#a855f7", sign: "#16a34a" };

export default function ProjectScreen({
  project,
  behind,
  leaving,
  visiting,
  onSection,
}: {
  project: Project;
  behind?: boolean;
  /** What to do before leaving this screen, whoever takes the person away from it: it saves what is only on screen. */
  leaving: MutableRefObject<(() => Promise<void>) | null>;
  /** Takes the person to one of the sections, or to where something is done. */
  visiting: MutableRefObject<Visiting | null>;
  /** Called with the section that is open: they are chosen in the sidebar. */
  onSection: (section: Section) => void;
}) {
  const root = project.root;
  const [maps, setMaps] = useState<MapEntry[]>([]);
  const [filter, setFilter] = useState("");
  const [view, setView] = useState<MapView | null>(null);
  /** How big the map is drawn: what the person has chosen, or as big as it fits whole. */
  const [chosenZoom, setZoom] = useState<number | null>(null);
  const [fitZoom, setFitZoom] = useState(ZOOMS[1]);
  const zoom = chosenZoom ?? fitZoom;
  const canvas = useRef<HTMLDivElement>(null);
  const sized = view && `${view.name} ${view.width}×${view.height}`;
  useLayoutEffect(() => {
    const room = canvas.current;
    if (!view || !room?.clientWidth) return;
    const fits = (z: number) => view.width * 16 * z + AROUND <= room.clientWidth && view.height * 16 * z + AROUND <= room.clientHeight;
    // One that does not fit is seen by parts, as big as the small ones.
    setFitZoom(ZOOMS.slice(2).filter(fits).pop() ?? ZOOMS[1]);
  }, [sized]);
  const [task, setTask] = useState<Task>(null);
  const [game, final] = [useProgress("game", root), useProgress("export", root)];
  /** The game was being made since before this screen, that knows nothing of it but how it goes. */
  const [before, setBefore] = useState(game !== null || final !== null);
  const [ended, setEnded] = useState(false);
  useEffect(() => {
    if (!before || game || final) return;
    setBefore(false);
    setEnded(true);
  }, [before, game, final]);
  const working = task !== null || before;
  const [error, setError] = useState<unknown>(null);
  const [build, setBuild] = useState<BuildResult | null>(null);
  /** What the last time the game was made found wrong with the ways between maps, less what was mended since. */
  const [ways, setWays] = useState<MapIssue[]>([]);
  /** The map whose doors and connections were asked for from one of those, and how many times. */
  const [mending, setMending] = useState({ map: "", times: 0 });
  const [test, setTest] = useState<(TestResult & { aqui?: boolean }) | null>(null);
  const [exported, setExported] = useState<ExportResult | null>(null);
  const [showLog, setShowLog] = useState(false);
  const [data, setData] = useState<GameData | null>(null);
  const [pictures, setPictures] = useState<Record<string, string>>({});
  const [scenes, setScenes] = useState<MapScenes | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [mode, setMode] = useState<Mode>("view");
  const [pickSprite, setPickSprite] = useState(false);
  const [issues, setIssues] = useState<Issue[] | null>(null);
  const [nameDraft, setNameDraft] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [wizard, setWizard] = useState<"map" | "door" | "connect" | "resize" | "start" | "speech" | "cover" | "menus" | "rules" | "tiles" | null>(null);
  /** The map of theirs that is about to go, with what they have put in it. */
  const [removing, setRemoving] = useState<{ map: string; made: string } | null>(null);
  /** What the open map has to do with the person's own graphics, while «Subir o dibujar una imagen mía» is open. */
  const [ownTiles, setOwnTiles] = useState<OwnTiles | null>(null);
  const [ownPiece, setOwnPiece] = useState<{ id: string; is: OwnPiece } | undefined>();
  /** Grows when the map's tiles changed under the brush, so it starts again with the new ones. */
  const [paintRev, setPaintRev] = useState(0);
  const tilesChanged = useRef(false);
  const [section, setSection] = useState<Section>("route");
  useEffect(() => onSection(section), [section, onSection]);
  /** «Este mapa» is open, with what is done with the whole map. */
  const [mapMenu, setMapMenu] = useState(false);
  /** The list of what has been put in the open map, unfolded. */
  const [madeOpen, setMadeOpen] = useState(false);
  /** «Empieza por aquí», if it is for this project and it has not been closed. */
  const [card, setCard] = useState(() => cardOf(root));
  const [newGame, setNewGame] = useState<NewGameView | null>(null);
  const [cover, setCover] = useState<CoverView | null>(null);
  const [menus, setMenus] = useState<MenusView | null>(null);
  const [story, setStory] = useState<StoryView | null>(null);
  const [mons, setMons] = useState<MonsView | null>(null);
  const [drawings, setDrawings] = useState<DrawingsView | null>(null);
  const loops = useLoops(root, drawings?.mine, setError);
  const [sound, setSound] = useState<SoundView | null>(null);
  /** «Dibujar»: what for, and what waits for it (the one who is being added to a place). */
  const [draw, setDraw] = useState<{ start: Start; made?: (id: string) => void } | null>(null);
  /** Whose movement is being chosen; without one, it is asked. */
  const [motion, setMotion] = useState<{ species: string | null } | null>(null);
  /** «Una cosa que se mueve»: the one that is being changed, and what waits for a new one. */
  const [loop, setLoop] = useState<{ editing?: MineDrawn; at?: "draw" | "pace"; made?: (id: string) => void } | null>(null);
  /** The same, on its way to a map. */
  const [placing, setPlacing] = useState<{ map?: string; editing?: Npc; sprite?: string; at?: { x: number; y: number }; doubt?: boolean } | null>(null);
  /** «Pokémon nuevo» or its «Cambiar»: the one that is being changed, and what for. */
  /** The place whose wild Pokémon are being chosen and, if one of them has to be mended, how one comes across it. */
  const [wild, setWild] = useState<{ map: string; kind?: WildKind } | null>(null);
  /** The place whose people, signs and scenes of the game are being looked at. */
  const [based, setBased] = useState<string | null>(null);
  /** The trainers of the game: all of them, or one, that somebody of a place fights with or that has to be mended. */
  const [fighting, setFighting] = useState<{ trainer?: string } | null>(null);
  /** The place whose name, music and weather are being chosen. */
  const [placed, setPlaced] = useState<string | null>(null);
  /** What of the game itself is not as it came: its rules, its moves, its items and its Pokémon. */
  const [rules, setRules] = useState<RulesView | null>(null);
  const [moves, setMoves] = useState<MovesView | null>(null);
  const [items, setItems] = useState<ItemsView | null>(null);
  const [gameMons, setGameMons] = useState<GameMonsView | null>(null);
  useEffect(() => {
    api.readRules(root).then(setRules).catch(setError);
    api.readMoves(root).then(setMoves).catch(setError);
    api.readItems(root).then(setItems).catch(setError);
    api.readGameMons(root).then(setGameMons).catch(setError);
  }, [root]);
  const [monWizard, setMonWizard] = useState<{ editing: Monster | null; fix?: string; draw?: boolean } | null>(null);
  /**
   * A change that had been cut short has just been finished, on opening the project or behind what was on
   * screen (`behind`, and then what was being asked was not done): said until it is clicked away.
   */
  const [recovered, setRecovered] = useState(((project.finished ?? 0) > 0 && !project.unfinished) || !!behind);
  /** What keeps a change that was cut short from being finished, if anything does: nothing else can be saved meanwhile. */
  const [stuck, setStuck] = useState<ForgeError | null>(project.unfinished ?? null);
  /** «Copias», or «Guardar el proyecto en un archivo». */
  const [keeping, setKeeping] = useState<"copies" | "pack" | null>(null);
  /** The tile a test will start on, while it is asked from which moment of the game. */
  const [testAt, setTestAt] = useState<{ x: number; y: number } | null>(null);
  /** The project has just gone back to a copy: said until it is clicked away. */
  const [cameBack, setCameBack] = useState(readNote);
  useEffect(clearNote, []);
  /** «Añadir a alguien» or «Cambiar»: the place, and who is being changed or the tile clicked on the map. */
  const [person, setPerson] = useState<{ map: string; editing?: Npc; at?: { x: number; y: number }; fix?: Issue } | null>(null);
  /** «Algo que pasa solo» or its «Cambiar»: the place, and the scene that is being changed. */
  const [autoWizard, setAutoWizard] = useState<{ map: string; editing?: Auto; fix?: Issue } | null>(null);
  /** The scene that starts by itself whose blocks are open, among those of the open map. */
  const [autoOpen, setAutoOpen] = useState<string | null>(null);
  /** «¿Qué quieres poner aquí?»: the place, and the tile clicked on the map. */
  const [adding, setAdding] = useState<{ map: string; at?: { x: number; y: number } } | null>(null);
  /** The sign, the object… being put or changed. */
  const [thingWizard, setThingWizard] = useState<{ map: string; kind: ThingKind; editing?: Thing; at?: { x: number; y: number }; start?: ThingStep; fix?: Issue } | null>(null);
  /** The thing of the open map that is chosen, and the one whose blocks are open. */
  const [thingSelected, setThingSelected] = useState<string | null>(null);
  const [thingOpen, setThingOpen] = useState<string | null>(null);
  /** The place whose drawing changed last with something that was put on it, and how many times one did. */
  const [redrawn, setRedrawn] = useState({ map: "", times: 0 });
  /** The chapter that waits for the place being made in «Mapa nuevo». */
  const placeFor = useRef<string | null>(null);
  const [links, setLinks] = useState<Connection[]>([]);
  /** Grows when doors change, so the panel under the map reads them again. */
  const [doorsRev, setDoorsRev] = useState(0);
  /** How many changes the open map's scenes have had on screen, and how many of them are in the files. */
  const edits = useRef({ made: 0, saved: 0 });
  /** The open map and its scenes as they are on screen, for whoever saves them later, with the changes they have. */
  const shown = useRef({ map: "", scenes: null as MapScenes | null, made: 0 });
  shown.current = { map: view?.name ?? "", scenes, made: edits.current.made };
  /** The last time the scenes were saved: one starts when the one before has ended, or an older one could win. */
  const saving = useRef<Promise<void>>(Promise.resolve());
  /** While the brush is open: saves the strokes that are not in the files yet. */
  const paintFlush = useRef<(() => Promise<void>) | null>(null);
  const log = useLog();

  useEffect(() => {
    void reloadMaps();
    api
      .gameData(root)
      .then((d) => {
        setData(d);
        readEditor().catch(() => {});
        return api.sprites(
          root,
          d.sprites.map((s) => s.id),
        );
      })
      .then(setPictures)
      .catch(setError);
    api.readNewGame(root).then(setNewGame).catch(setError);
    api.readCover(root).then(setCover).catch(setError);
    api.readMenus(root).then(setMenus).catch(setError);
    api.readStory(root).then(setStory).catch(setError);
    api.readMons(root).then(setMons).catch(setError);
    api.readDrawings(root).then(setDrawings).catch(setError);
    api.readSound(root).then(setSound).catch(setError);
  }, [root]);

  // The project is going to be opened again because Forge has written behind this screen: from here on it
  // shows the project as it was, and nothing more is saved from it.
  const stale = useRef(false);
  /** Grows when something that was asked is refused because an earlier change is unfinished. */
  const [refused, setRefused] = useState(0);
  useEffect(() => {
    const leave = () => {
      stale.current = true;
    };
    const ask = () => setRefused((n) => n + 1);
    window.addEventListener(LOOK_AGAIN, leave);
    window.addEventListener(SAVING_ASK, ask);
    return () => {
      window.removeEventListener(LOOK_AGAIN, leave);
      window.removeEventListener(SAVING_ASK, ask);
    };
  }, []);

  // A change can be cut short inside a wizard, or refused anywhere because an earlier one is unfinished. Once
  // no wizard is open, see how the saving stands.
  useEffect(() => {
    if (wizard) return;
    let alive = true;
    api
      .savingState(root)
      .then((now) => {
        if (!alive) return;
        // Forge has finished it behind this screen: the project is opened again, with everything read anew.
        if (now.finished > 0) window.dispatchEvent(new CustomEvent(LOOK_AGAIN, { detail: "finished" }));
        else setStuck(now.stuck);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [root, wizard, refused]);

  /** Tries again to finish the change that was cut short, or does what the person says about it. */
  const unstick = async (how: Resolve | null) => {
    setError(null);
    try {
      if (how) {
        if (!(await confirmAsk(t(how === "finish" ? "project.stuck.confirmFinish" : "project.stuck.confirmLeave")))) return;
        await api.resolveSaving(root, how);
      }
      const now = await api.savingState(root);
      // Whatever was on screen was read with the change half saved: start again from the project as it is now.
      if (how || now.finished > 0) window.dispatchEvent(new CustomEvent(LOOK_AGAIN, { detail: "finished" }));
      else setStuck(now.stuck);
    } catch (e) {
      setError(e);
    }
  };

  /** Writes the scenes of the open map if the files do not have them yet. What could not be saved is still to be saved. */
  const saveScenes = useCallback(() => {
    saving.current = saving.current
      .catch(() => {})
      .then(async () => {
        const { map, scenes, made } = shown.current;
        if (stale.current || !scenes || made === edits.current.saved) return;
        await api.saveScenes(root, map, scenes);
        edits.current.saved = made;
      });
    return saving.current;
  }, [root]);

  // Save the map's scenes shortly after each change.
  useEffect(() => {
    if (!scenes || !view || edits.current.made === edits.current.saved) return;
    const timer = setTimeout(() => saveScenes().catch(setError), 400);
    return () => clearTimeout(timer);
  }, [saveScenes, view, scenes]);

  /** Writes what is still only on screen: scene edits and brush strokes. */
  const saveAll = useCallback(async () => {
    if (stale.current) return;
    await saveScenes();
    await paintFlush.current?.();
  }, [saveScenes]);

  // Leaving saves first what a moment later would have saved itself.
  useEffect(() => {
    leaving.current = saveAll;
    return () => {
      leaving.current = null;
    };
  }, [leaving, saveAll]);

  const updateScenes = useCallback((f: (s: MapScenes) => MapScenes) => {
    edits.current.made++;
    setScenes((s) => (s ? f(s) : s));
  }, []);

  const npc = scenes?.npcs.find((n) => n.id === selected) ?? null;
  const npcName = npc ? personName(npc) : "";
  const auto = scenes?.autos?.find((a) => a.id === autoOpen) ?? null;
  const things = scenes?.things ?? [];
  const thing = things.find((it) => it.id === thingSelected) ?? null;
  const looked = things.find((it) => it.id === thingOpen) ?? null;
  /** Whose blocks are open, if any are. */
  const owner: SceneOwner | null = !editing
    ? null
    : looked
      ? { id: looked.id, name: thingAt(looked), scene: looked.scene ?? [], auto: true, thing: true }
    : auto
      ? { id: auto.id, name: personName(auto), scene: auto.scene, auto: true }
      : npc
        ? { id: npc.id, name: npcName, scene: npc.scene, auto: false }
        : null;
  useEffect(() => setNameDraft(npcName), [npc?.id, npcName]);

  const updateNpc = (id: string, f: (n: Npc) => Npc) =>
    updateScenes((s) => ({ ...s, npcs: s.npcs.map((n) => (n.id === id ? f(n) : n)) }));

  /** What the person is called on screen; the game knows them by what they were called first. */
  const renameNpc = (id: string, raw: string) => {
    const name = raw.split(/\s+/).filter(Boolean).join(" ").slice(0, NAME_MAX);
    if (!name || name === npcName) {
      setNameDraft(npcName);
      return;
    }
    updateNpc(id, (n) => ({ ...n, name }));
  };

  const removeNpc = async (n: Npc) => {
    if (!(await confirmAsk(t("npc.deleteAsk", { name: personName(n) })))) return;
    updateScenes((s) => ({ ...s, npcs: s.npcs.filter((x) => x.id !== n.id) }));
    setSelected(null);
    setEditing(false);
  };

  /** Reads again what changed outside the editor: the story with its people and, if it is the open map, its scenes. */
  const peopleChanged = async (map: string) => {
    try {
      const [st, sc] = await Promise.all([api.readStory(root), view?.name === map ? api.readScenes(root, map) : null]);
      setStory(st);
      if (sc) setScenes(sc);
    } catch (e) {
      setError(e);
    }
  };

  /** «Añadir a alguien» or «Cambiar», with nothing left unsaved: the wizard reads the people from the files. */
  const openPerson = async (map: string, who?: { editing?: Npc; at?: { x: number; y: number }; fix?: Issue }) => {
    setError(null);
    try {
      await saveAll();
      // What only moves by itself has fewer questions.
      if (who?.editing && !who.fix && isLoop(who.editing, drawings?.mine ?? [])) setPlacing({ map, editing: who.editing });
      else setPerson({ map, ...who });
    } catch (e) {
      setError(e);
    }
  };

  /** «Lo que ya hay aquí», with nothing left unsaved: somebody of the game can be changed for one of the person's. */
  const openBase = async (map: string) => {
    setError(null);
    try {
      await saveAll();
      setBased(map);
    } catch (e) {
      setError(e);
    }
  };

  /** What the game has in a place is not as it was: the open map shows it, and so does the story. */
  const baseChanged = (map: string) => {
    void peopleChanged(map);
    if (view?.name === map) void drawAgain();
  };

  /** On with somebody of the person's own who is in the place of one of the game's. */
  const openInstead = async (map: string, id: string) => {
    setBased(null);
    try {
      const editing = (await api.readScenes(root, map)).npcs.find((n) => n.id === id);
      if (editing) await openPerson(map, { editing });
    } catch (e) {
      setError(e);
    }
  };

  /** «Algo que pasa solo» or its «Cambiar», with nothing left unsaved: the wizard reads the scenes from the files. */
  const openAuto = async (map: string, which?: { editing?: Auto; fix?: Issue }) => {
    setError(null);
    try {
      await saveAll();
      setAutoWizard({ map, ...which });
    } catch (e) {
      setError(e);
    }
  };

  /** «Un cartel», «Un objeto»… or its «Cambiar», with nothing left unsaved: the wizard writes on the files. */
  const openThing = async (map: string, which: Omit<NonNullable<typeof thingWizard>, "map">) => {
    setError(null);
    try {
      await saveAll();
      setThingWizard({ map, ...which });
    } catch (e) {
      setError(e);
    }
  };
  const editThing = (map: string, it: Thing, fix?: Issue, start?: ThingStep) => openThing(map, { kind: thingKind(it), editing: it, fix, start });

  /** What was put on a map, or taken away: its scenes, and its drawing if it changed. */
  const thingsChanged = async (map: string) => {
    await peopleChanged(map);
    setRedrawn((r) => ({ map, times: r.times + 1 }));
    if (view?.name === map) await drawAgain();
  };

  const removeThing = async (map: string, gone: Thing) => {
    if (!(await confirmAsk(t("cosas.removeAsk", { name: thingAt(gone) })))) return;
    setError(null);
    try {
      await saveAll();
      await api.removeThing(root, map, gone.id);
      setThingSelected(null);
      setIssues((list) => list?.filter((i) => !(i.map === map && i.thing === gone.id)) ?? null);
      await thingsChanged(map);
    } catch (e) {
      setError(e);
    }
  };

  /** To put on a map something that moves by itself, with nothing left unsaved. */
  const openPlacing = async (what: NonNullable<typeof placing>) => {
    setError(null);
    try {
      await saveAll();
      setPlacing(what);
    } catch (e) {
      setError(e);
    }
  };

  /** What was chosen in «¿Qué quieres poner aquí?». */
  const addHere = async (what: Addable) => {
    const { map, at } = adding!;
    setAdding(null);
    if (what === "thing") {
      const free = !at || (view?.name === map && ground(view, at) === "land" && !view.events.some((e) => e.x === at.x && e.y === at.y));
      return openPlacing({ map, at, doubt: !free });
    }
    if (what !== "person") return openThing(map, { kind: what, at });
    const spot = at && view?.name === map ? ground(view, at) : null;
    if (spot === "wall" && !(await confirmAsk(t("project.blocked")))) return;
    if (spot === "water" && !(await confirmAsk(t("project.onWater")))) return;
    void openPerson(map, at && { at });
  };

  /** The person's Pokémon, with where each one is in the project by now. */
  const openMons = async () => {
    setSection("mons");
    try {
      await saveAll();
      setMons(await api.readMons(root));
    } catch (e) {
      setError(e);
    }
  };

  /** Reads again what changes with a Pokémon of the person's: the list, and the names to choose from everywhere. */
  const monsChanged = async () => {
    try {
      const [m, d] = await Promise.all([api.readMons(root), api.gameData(root)]);
      setMons(m);
      setData(d);
    } catch (e) {
      setError(e);
    }
  };

  /** Reads again what changes with a move, an item or a Pokémon of the game: they are chosen from everywhere. */
  const dataChanged = async () => {
    try {
      const [mv, it, gm, m, d] = await Promise.all([api.readMoves(root), api.readItems(root), api.readGameMons(root), api.readMons(root), api.gameData(root)]);
      setMoves(mv);
      setItems(it);
      setGameMons(gm);
      setMons(m);
      setData(d);
      // What was wrong with one of them may have just been put right.
      setBuild((b) => (b?.diagnosis?.code === "pokemon_invalid" && gm.issues.length === 0 ? null : b));
      // The one that has gone took its cry with it, and a new one may have brought its own.
      setSound(await api.readSound(root));
    } catch (e) {
      setError(e);
    }
  };

  /** The person's songs and cries, with where each song is in the project by now. */
  const openSounds = async () => {
    setSection("sounds");
    try {
      await saveAll();
      setSound(await api.readSound(root));
    } catch (e) {
      setError(e);
    }
  };

  /** Reads again what changes with a song: the lists to choose from, and the title when the one that goes was there. */
  const soundsChanged = async () => {
    try {
      const [s, d, c] = await Promise.all([api.readSound(root), api.gameData(root), api.readCover(root)]);
      setSound(s);
      setData(d);
      setCover(c);
    } catch (e) {
      setError(e);
    }
  };

  /** What the person has drawn, with where each one is in the project by now. */
  const openDrawings = async () => {
    setSection("drawings");
    try {
      await saveAll();
      setDrawings(await api.readDrawings(root));
    } catch (e) {
      setError(e);
    }
  };

  /** Reads again what changes with a drawing: who there is to choose from and how everybody looks. */
  const drawingsChanged = async () => {
    try {
      const [v, d, m] = await Promise.all([api.readDrawings(root), api.gameData(root), api.readMons(root)]);
      const seen = await api.sprites(
        root,
        d.sprites.map((s) => s.id),
      );
      setDrawings(v);
      setData(d);
      setMons(m);
      setPictures(seen);
    } catch (e) {
      setError(e);
    }
  };

  /** Whose movement has been chosen is on the lists of the Pokémon. */
  const motionChanged = async () => {
    try {
      const [m, g] = await Promise.all([api.readMons(root), api.readGameMons(root)]);
      setMons(m);
      setGameMons(g);
    } catch (e) {
      setError(e);
    }
  };

  /** Takes one of the person's Pokémon away. */
  const removeMon = async (gone: Monster) => {
    const uses = mons?.uses[gone.id];
    const text = isNeeded(uses) ? "mons.removeUsedAsk" : uses && uses.wild > 0 ? "mons.removeWildAsk" : "mons.removeAsk";
    if (!(await confirmAsk(t(text, { name: gone.name })))) return;
    setError(null);
    try {
      await api.removeMon(root, gone.id);
      await monsChanged();
      if (uses && uses.scenes > 0) setIssues(await api.checkScenes(root));
    } catch (e) {
      setError(e);
    }
  };

  /** One of the person's Pokémon is mended in its wizard. */
  const openMonIssue = (i: MonIssue) => {
    const which = mons?.pokemon.find((m) => m.id === i.id);
    if (which) setMonWizard({ editing: which, fix: i.code });
    // One of the game's is mended from its list.
    else void openMons();
  };

  /** What was wrong with the wild Pokémon of a place is not any more, as far as Forge knows. */
  const wildSaved = () => {
    if (wild) setBuild((b) => (b?.diagnosis?.code === "wild_invalid" ? withoutWild(b, wild.map) : b));
  };

  /** Takes a scene that starts by itself out of a place. */
  const removeAuto = async (map: string, gone: Auto) => {
    if (!(await confirmAsk(t("story.removeAutoAsk", { name: personName(gone) })))) return;
    setError(null);
    try {
      await saveAll();
      const now = await api.readScenes(root, map);
      await api.saveScenes(root, map, { ...now, autos: (now.autos ?? []).filter((a) => a.id !== gone.id) });
      if (view?.name === map && autoOpen === gone.id) {
        setAutoOpen(null);
        setEditing(false);
      }
      setIssues((list) => list?.filter((i) => !(i.map === map && i.auto === gone.id)) ?? null);
      await peopleChanged(map);
    } catch (e) {
      setError(e);
    }
  };

  /** Takes someone out of a place, from the story. */
  const removePerson = async (map: string, gone: Npc) => {
    if (!(await confirmAsk(t("npc.deleteAsk", { name: personName(gone) })))) return;
    setError(null);
    try {
      await saveAll();
      const now = await api.readScenes(root, map);
      await api.saveScenes(root, map, { ...now, npcs: now.npcs.filter((n) => n.id !== gone.id) });
      if (view?.name === map && selected === gone.id) setSelected(null);
      setIssues((list) => list?.filter((i) => !(i.map === map && i.npc === gone.id)) ?? null);
      await peopleChanged(map);
    } catch (e) {
      setError(e);
    }
  };

  /** Whether they could be looked at: what is wrong in them is in `issues` then. */
  const checkAll = async () => {
    try {
      // Pending edits first, so the check sees them.
      await saveAll();
      setIssues(await api.checkScenes(root));
      return true;
    } catch (e) {
      setError(e);
      return false;
    }
  };

  const clickTile = async (x: number, y: number) => {
    if (!view || !scenes) return;
    const here = scenes.npcs.find((n) => n.x === x && n.y === y);
    const what = things.find((it) => it.x === x && it.y === y);
    if (mode === "view") {
      setSelected(here?.id ?? null);
      setThingSelected(here ? null : (what?.id ?? null));
      return;
    }
    const spot = ground(view, { x, y });
    if (mode === "test") {
      if (spot === "wall" && !(await confirmAsk(t("project.testBlocked")))) return;
      setMode("view");
      // From which moment of the game is asked before, and what the story leaves behind is read from what is saved.
      setError(null);
      try {
        await saveAll();
        // Without the names of the game there is nothing to ask with.
        if (data) setTestAt({ x, y });
        else void doTestHere(x, y, AS_IT_IS);
      } catch (e) {
        setError(e);
      }
      return;
    }
    if (here || what) {
      setNotice(here ? t("project.occupied") : t("cosas.occupied", { name: thingName(what!) }));
      return;
    }
    if (mode === "place") {
      // What goes there is asked first, and then the rest, step by step.
      setMode("view");
      setAdding({ map: view.name, at: { x, y } });
      return;
    }
    if (spot === "wall" && !(await confirmAsk(t("project.blocked")))) return;
    if (spot === "water" && !(await confirmAsk(t("project.onWater")))) return;
    if (selected) {
      updateNpc(selected, (n) => ({ ...n, x, y }));
    }
    setMode("view");
  };

  /** The maps of the list, those made here first and then the game's in its own groups. */
  const groups = useMemo(() => {
    const wanted = looksFor(filter);
    const own = maps.filter((m) => m.own);
    const all = new Map<string, MapEntry[]>();
    for (const m of maps) if (!m.own) all.set(m.group, [...(all.get(m.group) ?? []), m]);
    const named = [...all].map(([id, list]) => ({ id, title: groupName(id, list), list, open: id.startsWith("TownsAndRoutes") }));
    return [{ id: "", title: t("project.ownMaps"), list: own, open: true }, ...named]
      .map((g) => ({ ...g, list: g.list.filter(wanted) }))
      .filter((g) => g.list.length > 0);
  }, [maps, filter]);

  // The map that is open is in sight in the list, whichever its group.
  const mapList = useRef<HTMLDivElement>(null);
  const searching = filter !== "";
  useEffect(() => {
    const it = mapList.current?.querySelector(".map.active");
    const group = it?.closest("details");
    if (!it || !group) return;
    group.open = true;
    it.scrollIntoView({ block: "nearest" });
  }, [view?.name, maps, searching, section]);

  /** The map that has been asked for and is not here yet: of several clicked in a row, the last one. */
  const [opening, setOpening] = useState<string | null>(null);
  const turns = useRef(0);
  /** If it is the one on screen in the end: another may have been asked for while this one was read. */
  const openMap = async (name: string): Promise<boolean> => {
    const turn = ++turns.current;
    setError(null);
    setOpening(name);
    try {
      await saveAll();
      const [v, s] = await Promise.all([api.viewMap(root, name), api.readScenes(root, name)]);
      // What was changed in the other map while this one was read.
      await saveScenes();
      if (turn !== turns.current) return false;
      setView(v);
      setScenes(s);
      setSelected(null);
      setAutoOpen(null);
      setThingSelected(null);
      setThingOpen(null);
      setEditing(false);
      // The brush stays in hand: a house copied in one map is painted in the next.
      setMode((m) => (m === "paint" ? "paint" : "view"));
      return true;
    } catch (e) {
      if (turn === turns.current) setError(e);
      return false;
    } finally {
      if (turn === turns.current) setOpening(null);
    }
  };

  /** Draws the open map again. */
  const drawAgain = async () => {
    if (!view) return;
    try {
      setView(await api.viewMap(root, view.name));
    } catch (e) {
      setError(e);
    }
  };

  /** The same after its doors or connections changed outside their list, that is read again. */
  const refreshView = () => {
    setDoorsRev((n) => n + 1);
    return drawAgain();
  };

  /**
   * Changes what a click on the map does. Leaving the brush saves it and draws
   * the map again; if it cannot be saved, the brush stays open and this is false.
   */
  const changeMode = async (next: Mode): Promise<boolean> => {
    if (mode === "paint" && next !== "paint") {
      try {
        await paintFlush.current?.();
      } catch (e) {
        setError(e);
        return false;
      }
      await refreshView();
    }
    if (next === "paint") {
      setSelected(null);
      setNotice(null);
    }
    setMode(next);
    return true;
  };

  const openDoors = async () => {
    if (await changeMode("view")) setWizard("door");
  };

  const openConnect = async () => {
    if (!view || !(await changeMode("view"))) return;
    try {
      setLinks(await api.readConnections(root, view.name));
      setWizard("connect");
    } catch (e) {
      setError(e);
    }
  };

  const openResize = async () => {
    if (!(await changeMode("view"))) return;
    try {
      // The wizard counts the people on the map from the files.
      await saveAll();
      setWizard("resize");
    } catch (e) {
      setError(e);
    }
  };

  /** «Quitar este mapa», with everything on screen already in the files. */
  const openRemove = async () => {
    if (!view || !(await changeMode("view"))) return;
    try {
      await saveAll();
      setRemoving({ map: view.name, made: scenes ? madeText({ npcs: scenes.npcs, autos: scenes.autos ?? [], things: scenes.things ?? [] }) : "" });
    } catch (e) {
      setError(e);
    }
  };

  /** `gone` is no longer in the project: neither is it on screen, nor in what is told of the rest. */
  const mapRemoved = async (gone: string) => {
    if (view?.name === gone) {
      setView(null);
      setScenes(null);
      setSelected(null);
      setThingSelected(null);
    }
    setIssues((all) => all?.filter((i) => i.map !== gone) ?? null);
    setWays((all) => all.filter((w) => w.map !== gone && w.to !== gone));
    setBuild((b) => (b && theirs(b) ? null : b));
    try {
      await readMaps();
      setStory(await api.readStory(root));
    } catch (e) {
      setError(e);
    }
  };

  /** Reads the open map again after its size changed: its picture and where its people stand. */
  const mapResized = async () => {
    if (!view) return;
    try {
      const [v, s] = await Promise.all([api.viewMap(root, view.name), api.readScenes(root, view.name)]);
      setView(v);
      setScenes(s);
      setDoorsRev((n) => n + 1);
      await readMaps();
      // The tile a new game starts on moves with its map.
      setNewGame(await api.readNewGame(root));
    } catch (e) {
      setError(e);
    }
  };

  /** «Subir o dibujar una imagen mía», or the changes to `piece`, with everything painted so far already in the files. */
  const openOwnTiles = async (piece?: Piece) => {
    if (!view) return;
    setError(null);
    try {
      await paintFlush.current?.();
      const id = piece?.id;
      const [state, is] = await Promise.all([api.ownTiles(root, view.name), id ? api.readOwnPiece(root, view.name, id) : null]);
      setOwnTiles(state);
      setOwnPiece(id && is ? { id, is } : undefined);
      tilesChanged.current = false;
      setWizard("tiles");
    } catch (e) {
      setError(e);
    }
  };

  /** Leaves «Subir o dibujar una imagen mía»: if it wrote anything, the map and the brush start again with the new tiles. */
  const closeOwnTiles = async () => {
    setWizard(null);
    if (!tilesChanged.current || !view) return;
    try {
      setView(await api.viewMap(root, view.name));
      setPaintRev((n) => n + 1);
      setDoorsRev((n) => n + 1);
    } catch (e) {
      setError(e);
    }
  };

  const readMaps = async () => {
    const all = await api.listMaps(root);
    // Their names on screen, before anything that says them is drawn again.
    learnPlaces(all);
    setMaps(all);
  };

  const reloadMaps = async () => {
    try {
      await readMaps();
    } catch (e) {
      setError(e);
    }
  };

  /** Back to the route, with nothing left unsaved in the editor. */
  const openRoute = async () => {
    if (!(await changeMode("view"))) return;
    try {
      await saveAll();
      setSection("route");
    } catch (e) {
      setError(e);
    }
  };

  /** The story in chapters, with nothing left unsaved in the editor. */
  const openStory = async () => {
    if (!(await changeMode("view"))) return;
    try {
      await saveAll();
      setStory(await api.readStory(root));
      setSection("story");
    } catch (e) {
      setError(e);
    }
  };

  /** To a section, with what it shows read again if something else may have changed it. */
  const openSection = (to: Section): unknown => {
    setMapMenu(false);
    const opened: Record<Section, () => unknown> = {
      route: openRoute,
      story: openStory,
      mons: openMons,
      things: () => setSection("things"),
      drawings: openDrawings,
      sounds: openSounds,
      maps: () => setSection("maps"),
    };
    return opened[to]();
  };

  /** «Llévame allí»: the screen where something is done, with the button to press pointed at. Nothing is pressed. */
  const visit = async (place: Place) => {
    const to: Going = PLACES[place];
    if ("screen" in to) return;
    await openSection(to.section);
    if (to.section === "maps") {
      setEditing(false);
      const mine = maps.find((m) => m.own);
      const there = !!view || (!!to.map && !!mine && (await openMap(mine.name)));
      setMapMenu(there && to.map === "menu");
    }
    pointAt(to.point);
  };
  useEffect(() => {
    visiting.current = { place: (place) => void visit(place), section: (to) => void openSection(to) };
    return () => {
      visiting.current = null;
    };
  });

  const openMapFromStory = async (name: string) => {
    setSection("maps");
    setFilter("");
    return (view?.name === name && !opening) || (await openMap(name));
  };

  /** From the last screen of «Añadir a alguien»: on with that person block by block. */
  const openBlocks = async (map: string, id: string) => {
    setPerson(null);
    if (!(await openMapFromStory(map))) return;
    setAutoOpen(null);
    setThingOpen(null);
    setSelected(id);
    setEditing(true);
  };

  /** On with what happens on looking at something, block by block. */
  const openThingBlocks = async (map: string, id: string) => {
    setThingWizard(null);
    setError(null);
    try {
      await saveAll();
      if (!(await openMapFromStory(map))) return;
      setSelected(null);
      setAutoOpen(null);
      setThingOpen(id);
      setEditing(true);
    } catch (e) {
      setError(e);
    }
  };

  /** On with a scene that starts by itself, block by block. */
  const openAutoBlocks = async (map: string, id: string) => {
    setAutoWizard(null);
    setError(null);
    try {
      await saveAll();
      if (!(await openMapFromStory(map))) return;
      setSelected(null);
      setThingOpen(null);
      setAutoOpen(id);
      setEditing(true);
    } catch (e) {
      setError(e);
    }
  };

  const mapCreated = async (name: string, next: "open" | "door" | "paint" | "place") => {
    setWizard(null);
    // A place made for a chapter goes into it.
    const chapter = placeFor.current;
    placeFor.current = null;
    if (chapter && story) {
      try {
        const chapters = story.story.chapters.map((c) => (c.id === chapter && !c.places.includes(name) ? { ...c, places: [...c.places, name] } : c));
        const kept = await api.saveStory(root, { ...story.story, chapters });
        setStory({ ...story, story: kept });
      } catch (e) {
        setError(e);
      }
    }
    setSection("maps");
    setFilter("");
    await reloadMaps();
    if (!(await openMap(name))) return;
    if (next === "door") setWizard("door");
    if (next === "paint") setMode("paint");
    if (next === "place") setPlaced(name);
  };

  const openIssue = async (i: Issue) => {
    if (i.thing) {
      const it = story?.things[i.map]?.find((x) => x.id === i.thing);
      if (it && (it.does || stepOfThingIssue(i))) void editThing(i.map, it, i);
      else void openThingBlocks(i.map, i.thing);
      return;
    }
    if (i.auto) {
      const its = story?.autos[i.map]?.find((a) => a.id === i.auto);
      // What was made step by step is mended step by step, and so are the tiles of any of them.
      if (its && (its.does || stepOfAutoIssue(i))) void openAuto(i.map, { editing: its, fix: i });
      else void openAutoBlocks(i.map, i.auto);
      return;
    }
    // Someone made step by step is mended step by step.
    const guided = i.npc ? story?.people[i.map]?.find((n) => n.id === i.npc && n.does) : undefined;
    if (guided) {
      void openPerson(i.map, { editing: guided, fix: i });
      return;
    }
    setSection("maps");
    if ((view?.name !== i.map || opening) && !(await openMap(i.map))) return;
    if (i.npc) {
      setAutoOpen(null);
      setThingOpen(null);
      setSelected(i.npc);
      setEditing(true);
    }
  };

  /** A door or a connection is mended in its map, with the tools of its ways open. */
  const openWay = async (i: MapIssue) => {
    if (!(await changeMode("view"))) return;
    setEditing(false);
    if (!(await openMapFromStory(i.map))) return;
    setMending((m) => ({ map: i.map, times: m.times + 1 }));
  };

  /** What the person, or the scene that starts by itself, of a problem is called on screen. */
  const issueName = (i: Issue) => {
    if (i.thing) {
      const it = story?.things[i.map]?.find((x) => x.id === i.thing);
      return it ? thingAt(it) : i.thing;
    }
    if (i.auto) {
      const its = story?.autos[i.map]?.find((a) => a.id === i.auto);
      return its ? personName(its) : i.auto;
    }
    const who = story?.people[i.map]?.find((n) => n.id === i.npc);
    return who ? personName(who) : (i.npc ?? "");
  };

  const run = async (which: Exclude<Task, null>, job: () => Promise<void>) => {
    setTask(which);
    setEnded(false);
    setError(null);
    setBuild(null);
    setWays([]);
    setTest(null);
    setExported(null);
    try {
      await job();
    } catch (e) {
      setError(e);
    } finally {
      setTask(null);
    }
  };

  /** What went well is told until the person goes on with something else: from then on the game may be another. */
  const goneOn = () => {
    setBuild((b) => (b?.ok ? null : b));
    setTest((is) => (is?.ok ? null : is));
  };
  useEffect(() => watchWindows(goneOn), []);
  useEffect(goneOn, [section, view?.name, mode, editing]);

  /** Why what is asked with the names of the game cannot be opened yet, if it cannot. */
  const reading = data ? null : t("mapMenu.reading");

  /** What a build says of the person's own scenes and maps, and the log when it is about anything else. */
  const told = (r: BuildResult) => {
    setIssues(r.issues ?? []);
    setWays(r.maps ?? []);
    if (!r.ok && !theirs(r)) setShowLog(true);
  };

  const doBuild = () =>
    run("build", async () => {
      log.clear();
      await saveAll();
      const r = await api.build(root);
      setBuild(r);
      told(r);
    });

  const played = (r: PlayResult, aqui: boolean) => {
    told(r.compilacion);
    if (!r.compilacion.ok) setBuild(r.compilacion);
    if (r.prueba) setTest({ ...r.prueba, aqui });
    if (r.prueba?.ok) {
      noteTried(root);
      setCard(cardOf(root));
    }
  };

  const doTestHere = (x: number, y: number, moment: Moment) =>
    run("testHere", async () => {
      if (!view) return;
      log.clear();
      await saveAll();
      played(await api.testHere(root, view.id, x, y, moment), true);
    });

  const doTest = () =>
    run("test", async () => {
      log.clear();
      await saveAll();
      played(await api.test(root), false);
    });

  /** The tile a new game starts on, when it is on the open map. */
  const start = newGame?.settings.start && view && newGame.settings.start.map === view.name ? newGame.settings.start : null;

  /** What the person has put in the open map, counted. */
  const madeHere = scenes
    ? [countsText(counted(scenes.things ?? [], scenes.npcs)), scenes.autos?.length ? t(scenes.autos.length === 1 ? "story.autosOne" : "story.autosCount", { n: scenes.autos.length }) : ""].filter(Boolean).join(" · ")
    : "";
  /** Something of it is wrong: its list is where it says what. */
  const madeWrong = !!view && !!issues?.some((i) => i.map === view.name && (i.thing || i.auto));
  useEffect(() => {
    if (madeWrong) setMadeOpen(true);
  }, [madeWrong]);

  /** The tiles of the open map where a scene starts by itself (one left outside the map is told in its row, not drawn). */
  const autoSpots = (scenes?.autos ?? []).flatMap((a) =>
    a.when.kind === "tiles"
      ? a.when.tiles
          .filter((c) => view && c.x >= 0 && c.y >= 0 && c.x < view.width && c.y < view.height)
          .map((c) => ({ x: c.x, y: c.y, id: a.id, title: t("project.autoHere", { name: personName(a) }) }))
      : [],
  );

  // What stands on the map, for the brush to show under the pointer.
  const marks: Mark[] = [
    ...(view?.events ?? []).map((e) => ({ x: e.x, y: e.y, colour: EVENT_COLORS[e.kind], title: eventTitle(e) })),
    ...(scenes?.npcs ?? []).map((n) => ({ x: n.x, y: n.y, colour: "#f27d26", title: personName(n) })),
    ...autoSpots.map((c) => ({ x: c.x, y: c.y, colour: "#a855f7", title: c.title })),
    ...things.map((it) => ({ x: it.x, y: it.y, colour: THING_COLOR, title: thingName(it) })),
  ];

  /** Everything the author has put, for the marks their scenes use. */
  const allMarks = () => {
    const flat = <T,>(by: Record<string, T[]> | undefined) => Object.values(by ?? {}).flat();
    return marksOf({ npcs: [...flat(story?.people), ...(scenes?.npcs ?? [])], autos: [...flat(story?.autos), ...(scenes?.autos ?? [])], things: [...flat(story?.things), ...things] });
  };

  /** Where the patch goes is asked first: nothing is being made meanwhile. */
  const choosing = useRef(false);
  const doExport = async () => {
    if (choosing.current) return;
    choosing.current = true;
    let dest: string | null = "/tmp/prueba.bps";
    try {
      if (inTauri) dest = await save({ defaultPath: `${project.manifest.name}.bps`, filters: [{ name: t("export.file"), extensions: ["bps"] }] });
    } catch (e) {
      return setError(e);
    } finally {
      choosing.current = false;
    }
    if (dest) await exportTo(dest);
  };
  const exportTo = (dest: string) =>
    run("export", async () => {
      log.clear();
      await saveAll();
      const finish = (r: Awaited<ReturnType<typeof api.exportBps>>) => {
        told(r.compilacion);
        if (r.parche) setExported(r.parche);
        else setBuild(r.compilacion);
      };
      try {
        finish(await api.exportBps(root, dest, false));
      } catch (e) {
        if (isForgeError(e) && e.code === "base_rom_unexpected" && (await ask(t("export.unknownBase"), { kind: "warning" }))) {
          finish(await api.exportBps(root, dest, true));
        } else throw e;
      }
    });

  return (
    <div className="project">
      <header className="toolbar">
        <div className="title">
          <h1>
            <span aria-hidden>{SECTION_ICON[section]}</span> {sectionName(section)}
          </h1>
          <HelpMark about={section !== "maps" ? SECTION_GUIDE[section] : owner ? "scenes" : view && mode === "paint" ? "paint" : view && mode === "test" ? "here" : "map"} />
        </div>
        <div className="actions">
          <button className="primary" id="play" disabled={working} onClick={doTest} title={t("project.testHelp")}>
            ▶ {t("project.test")}
          </button>
          <button id="build" disabled={working} onClick={doBuild} title={t("project.buildHelp")}>
            🔨 {t("project.build")}
          </button>
          <button id="export" disabled={working} onClick={doExport} title={t("export.hint")}>
            📤 {t("project.export")}
          </button>
          <button id="open-copies" onClick={() => setKeeping("copies")} title={t("copias.abrirAyuda")}>
            🕘 {t("copias.abrir")}
          </button>
        </div>
      </header>

      <div className="status">
        {before && !task && <ProgressBar task={final ? "export" : "game"} root={root} title={t(final ? "project.exporting" : "project.building")} />}
        {ended && (
          <div className="banner info" onClick={() => setEnded(false)}>
            {t("project.ended")}
          </div>
        )}
        {task && (
          <ProgressBar
            task={task === "export" ? "export" : "game"}
            root={root}
            title={t(`project.${{ build: "building", test: "testing", testHere: "testingHere", export: "exporting" }[task]}`)}
            note={t(task === "export" ? "project.takesFinal" : "project.takes")}
          />
        )}
        {cameBack && (
          <div className="banner ok" onClick={() => setCameBack(null)}>
            {cameBack}
          </div>
        )}
        {recovered && (
          <div className="banner info" onClick={() => setRecovered(false)}>
            {t(behind ? "project.finishedBehind" : "project.finishedSaving")}
          </div>
        )}
        {stuck && (
          <div className="banner error" role="alert">
            <strong>{t(has(`project.stuck.${stuck.code}`) ? `project.stuck.${stuck.code}` : "project.stuck.save_pending")}</strong>
            {stuck.detail && (
              <details>
                <summary>{t("common.details")}</summary>
                <code>{stuck.detail}</code>
              </details>
            )}
            <div className="actions">
              <button onClick={() => unstick(null)}>{t("project.stuck.retry")}</button>
              {stuck.code === "save_changed" && <button onClick={() => unstick("finish")}>{t("project.stuck.finish")}</button>}
              {stuck.code !== "save_newer" && <button onClick={() => unstick("leave")}>{t("project.stuck.leave")}</button>}
            </div>
          </div>
        )}
        {/* What only repeats that an earlier change is unfinished is already said above, with what to do. */}
        <ErrorBox error={stuck && saysStuck(error) ? null : error} />
        {!build &&
          !editing &&
          ([true, false] as const).map((stops) => {
            const these = (issues ?? []).filter((i) => i.stops === stops);
            return (
              these.length > 0 && (
                <div key={String(stops)} className={`banner ${stops ? "error" : "warn"}`} role={stops ? "alert" : undefined}>
                  <strong>{t(stops ? "build.diagnosis.scenes_invalid" : "build.scenesOdd")}</strong>
                  <IssueList issues={these} name={issueName} onOpen={openIssue} />
                </div>
              )
            );
          })}
        {([true, false] as const).map((stops) => {
          const these = ways.filter((w) => w.stops === stops);
          return (
            these.length > 0 && (
              <div key={String(stops)} className={`banner ${stops ? "error" : "warn"}`} role={stops ? "alert" : undefined}>
                <strong>{t(stops ? "build.diagnosis.maps_invalid" : "build.mapsOdd")}</strong>
                <WayList ways={these} onOpen={openWay} />
              </div>
            )
          );
        })}
        {build && !build.ok && build.diagnosis && build.diagnosis.code !== "maps_invalid" && (
          <div className="banner error" role="alert">
            <strong>{t(`build.diagnosis.${build.diagnosis.code}`)}</strong>
            {build.diagnosis.file && <span>{t("build.where", { file: build.diagnosis.file, line: build.diagnosis.line ?? "?" })}</span>}
            {build.diagnosis.message && <code>{build.diagnosis.message}</code>}
            {build.issues?.length > 0 && <IssueList issues={build.issues} name={issueName} onOpen={openIssue} />}
            {build.pokemon?.length > 0 && (
              <ul className="issues">
                {build.pokemon.map((i, n) => (
                  <li key={n}>
                    <button className="link" onClick={() => openMonIssue(i)}>
                      {i.name}: {monIssueText(i)}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {build.wild?.length > 0 && (
              <ul className="issues">
                {build.wild.map((i, n) => (
                  <li key={n}>
                    <button className="link" onClick={() => setWild({ map: i.map, kind: i.kind })}>
                      {wildIssueText(i)}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {build.base?.length > 0 && (
              <ul className="issues">
                {build.base.map((i, n) => (
                  <li key={n}>
                    <button className="link" onClick={() => setFighting({ trainer: i.trainer })}>
                      {t("base.issueAt", { name: i.name, what: t(`base.issue.${i.code}`, { detail: i.detail }) })}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {build.diagnosis.code === "first_mon_gone" && (
              <button className="link" onClick={() => setWizard("start")}>
                {t("build.firstMonFix")}
              </button>
            )}
          </div>
        )}
        {test && !test.ok && (
          <div className="banner error" role="alert">
            <strong>{t(`boot.${test.problema}`)}</strong>
            {test.captura && (
              <figure>
                <figcaption>{t("boot.lastFrame")}</figcaption>
                <img className="pixel" src={test.captura} width={240} height={160} alt="" />
              </figure>
            )}
          </div>
        )}
      </div>

      {build?.ok && <GoodNews onClose={() => setBuild(null)}>{t("project.buildOk")}</GoodNews>}
      {test?.ok && (
        <GoodNews onClose={() => setTest(null)}>
          {test.captura && <img className="pixel" src={test.captura} width={240} height={160} alt="" />}
          <strong>{t("boot.ok")}</strong>
          {test.emulador_abierto && <span>{t("boot.openedEmulator")}</span>}
          {test.falta_emulador && <span>{t("boot.noEmulator")}</span>}
          <span className="muted">{t(test.aqui ? "boot.testHereTip" : "boot.debugTip")}</span>
        </GoodNews>
      )}
      {exported && (
        <GoodNews onClose={() => setExported(null)}>
          <strong>{t("export.done")}</strong> <code>{exported.patch_path}</code>
          <span className="legal">{t("export.shareOnly")}</span>
          <dl>
            <dt>{t("export.crcBase")}</dt>
            <dd>{exported.base_crc32}</dd>
            <dt>{t("export.crcRom")}</dt>
            <dd>{exported.rom_crc32}</dd>
            <dt>{t("export.sha")}</dt>
            <dd className="mono">{exported.patch_sha256}</dd>
            <dt>{t("export.size")}</dt>
            <dd>{typedNumber((exported.patch_size / 1024 / 1024).toFixed(2))} MB</dd>
          </dl>
        </GoodNews>
      )}

      {keeping === "copies" && (
        <Copies root={root} building={working} flush={saveAll} onClose={() => setKeeping(null)} onTake={() => setKeeping("pack")} />
      )}
      {testAt && data && (
        <TestWizard
          root={root}
          data={data}
          onClose={() => setTestAt(null)}
          onTest={(moment) => {
            setTestAt(null);
            void doTestHere(testAt.x, testAt.y, moment);
          }}
          onContinue={() => {
            setTestAt(null);
            void doTest();
          }}
        />
      )}
      {keeping === "pack" && <PackWizard root={root} name={project.manifest.name} flush={saveAll} onClose={() => setKeeping(null)} />}

      {section === "route" && (
        <Journey
          first={
            card && (
              <FirstSteps
                maps={maps}
                story={story}
                tried={card.tried}
                onVisit={visit}
                onClose={() => {
                  closeCard();
                  setCard(null);
                }}
              />
            )
          }
          project={project}
          game={newGame}
          cover={cover}
          menus={menus}
          data={data}
          story={story}
          mons={mons}
          rules={rules}
          moves={moves}
          items={items}
          gameMons={gameMons}
          drawings={drawings}
          sound={sound}
          world={(is) => <World root={root} {...is} maps={maps} drawn={drawings} onDraw={(start) => setDraw({ start })} onChanged={() => void api.readDrawings(root).then(setDrawings).catch(setError)} onError={setError} />}
          busy={working}
          onCover={() => setWizard("cover")}
          onFilms={() => setDraw({ start: { kind: "films" } })}
          onMenus={() => setWizard("menus")}
          onRules={() => {
            // Whether the first Pokémon follows is asked with the drawings too.
            api
              .readRules(root)
              .then(setRules)
              .then(() => setWizard("rules"))
              .catch(setError);
          }}
          onThings={() => setSection("things")}
          onSpeech={() => setWizard("speech")}
          onStart={() => setWizard("start")}
          onStory={openStory}
          onMons={openMons}
          onDrawings={openDrawings}
          onTrainers={() => setFighting({})}
          onSounds={openSounds}
          onOpenMaps={() => setSection("maps")}
          onBuild={doBuild}
          onTest={doTest}
          onExport={doExport}
        />
      )}

      {section === "story" && (
        <StoryScreen
          root={root}
          story={story}
          maps={maps}
          data={data}
          pictures={pictures}
          issues={issues ?? []}
          confirm={confirmAsk}
          onStory={(kept: Story) => setStory((s) => (s ? { ...s, story: kept } : s))}
          onNewPlace={(chapter) => {
            placeFor.current = chapter;
            setWizard("map");
          }}
          onAddPerson={(map) => openPerson(map)}
          onEditPerson={(map, who, fix) => openPerson(map, { editing: who, fix })}
          onRemovePerson={removePerson}
          redrawn={redrawn}
          onAddThing={(map) => setAdding({ map })}
          onEditThing={editThing}
          onThingBlocks={(map, it) => openThingBlocks(map, it.id)}
          onRemoveThing={removeThing}
          onAddAuto={(map) => openAuto(map)}
          onWild={(map) => setWild({ map })}
          onPlace={setPlaced}
          onBase={openBase}
          onEditAuto={(map, which, fix) => openAuto(map, { editing: which, fix })}
          onAutoBlocks={(map, which) => openAutoBlocks(map, which.id)}
          onRemoveAuto={removeAuto}
          onOpenMap={openMapFromStory}
        />
      )}

      {section === "mons" && (
        <Mons
          mons={mons}
          data={data}
          onNew={() => setMonWizard({ editing: null })}
          onEdit={(editing, fix) => setMonWizard({ editing, fix })}
          onRemove={removeMon}
          onDraw={(m) => setDraw({ start: { kind: "mon", id: ownMon(m.id) } })}
          onMotion={(m) => setMotion({ species: ownMon(m.id) })}
        >
          <DexOrder root={root} data={data} mons={mons} />
          <GameMons root={root} data={data} mons={mons} view={gameMons} onChanged={() => void dataChanged()} onMotion={(species) => setMotion({ species })} />
        </Mons>
      )}

      {section === "things" && <Things root={root} moves={moves} items={items} onChanged={() => void dataChanged()} onDraw={(subject) => setDraw({ start: { kind: "subject", subject } })} />}

      {section === "drawings" && (
        <Drawings
          root={root}
          view={drawings}
          loops={loops}
          data={data}
          onDraw={() => setDraw({ start: { kind: "any" } })}
          onOpen={(subject) => setDraw({ start: { kind: "subject", subject } })}
          onMotion={(species) => setMotion({ species })}
          onLoop={(editing, at) => setLoop({ editing, at })}
          onPut={(sprite) => void openPlacing({ sprite })}
          onChanged={drawingsChanged}
        />
      )}

      {section === "sounds" && (
        <Sounds root={root} view={sound} data={data} own={mons?.pokemon ?? []} kanto={project.manifest.game === "firered"} onChanged={soundsChanged} />
      )}

      <div className="workspace" hidden={section !== "maps"}>
        <aside className="maplist">
          <button className="primary" id="map-new" onClick={() => setWizard("map")}>
            + {t("newMap.open")}
          </button>
          <input id="map-find" placeholder={t("project.filter")} value={filter} onChange={(e) => setFilter(e.target.value)} />
          <div className="scroll" ref={mapList}>
            {groups.map((g) => (
              <details key={g.id} open={searching || g.open}>
                <summary>{g.title}</summary>
                {g.list.map((m) => (
                  <button key={m.name} className={(opening ?? view?.name) === m.name ? "map active" : "map"} data-map={m.name} title={placeName(m.name)} onClick={() => openMap(m.name)}>
                    {insideOf(g.title, m)}
                  </button>
                ))}
              </details>
            ))}
            {maps.length > 0 && groups.length === 0 && <p className="muted small">{t("mapPick.none", { typed: filter.trim() })}</p>}
          </div>
        </aside>

        {view && scenes && owner && data ? (
          <section className="viewer">
            <Suspense fallback={<p className="empty muted">{t("newMap.loading")}</p>}>
              <SceneEditor
                root={root}
                owner={owner}
                npcs={scenes.npcs}
                autos={scenes.autos ?? []}
                things={things}
                data={data}
                people={pictures}
                maps={maps}
                map={view.name}
                issues={issues ?? []}
                issueName={issueName}
                onOpenIssue={openIssue}
                onChange={(steps) =>
                  owner.thing
                    ? updateScenes((s) => ({ ...s, things: (s.things ?? []).map((it) => (it.id === owner.id ? { ...it, scene: steps } : it)) }))
                    : owner.auto
                    ? updateScenes((s) => ({ ...s, autos: (s.autos ?? []).map((a) => (a.id === owner.id ? { ...a, scene: steps } : a)) }))
                    : updateNpc(owner.id, (n) => ({ ...n, scene: steps }))
                }
                onCheck={checkAll}
                onBack={() => {
                  setEditing(false);
                  setAutoOpen(null);
                  setThingOpen(null);
                  void checkAll();
                }}
              />
            </Suspense>
          </section>
        ) : (
          <section className={opening ? "viewer of-map waiting" : "viewer of-map"} aria-busy={opening !== null}>
            {view && scenes ? (
              <>
                <div className="viewer-bar">
                  <div className="map-name">
                    <strong data-map={view.name} title={placeName(view.name)}>
                      {placeName(view.name)}
                    </strong>
                    <span className="muted">
                      {view.width}×{view.height}
                    </span>
                    <MapMenu open={mapMenu} onOpen={setMapMenu}>
                      <MapChoice id="door-open" icon="🚪" name={t("doorWizard.open")} help={t("mapMenu.doors")} onChoose={openDoors} />
                      <MapChoice id="connect-open" icon="🧩" name={t("connectWizard.open")} help={t("mapMenu.connect")} onChoose={openConnect} />
                      <MapChoice id="resize-open" icon="📐" name={t("resizeWizard.open")} help={t("mapMenu.resize")} onChoose={openResize} />
                      <MapChoice id="wild-open" icon="🌿" name={t("wild.open")} help={t("mapMenu.wild")} not={reading} onChoose={() => setWild({ map: view.name })} />
                      <MapChoice id="place-open" icon="🪧" name={t("place.open")} help={t("mapMenu.place")} not={reading} onChoose={() => setPlaced(view.name)} />
                      <MapChoice id="base-open" icon="🎭" name={t("base.open")} help={t("mapMenu.base")} not={reading} onChoose={() => openBase(view.name)} />
                      <MapChoice id="auto-add" icon="⚡" name={t("autoWizard.title")} help={t("mapMenu.auto")} not={reading} onChoose={() => openAuto(view.name)} />
                      {maps.some((m) => m.own && m.name === view.name) && <MapChoice id="remove-open" icon="🗑️" name={t("removeMap.open")} help={t("mapMenu.remove")} onChoose={openRemove} />}
                    </MapMenu>
                  </div>
                  <div className="segmented" role="group" aria-label={t("project.modes")}>
                    <button className={mode === "view" ? "active" : ""} aria-pressed={mode === "view"} onClick={() => changeMode("view")} title={t("project.modeViewHelp")}>
                      👆 {t("project.modeView")}
                    </button>
                    <button id="paint-open" className={mode === "paint" ? "active" : ""} aria-pressed={mode === "paint"} onClick={() => changeMode("paint")} title={t("paint.openHelp")}>
                      🖌️ {t("paint.open")}
                    </button>
                    <button id="place-here" className={mode === "place" ? "active" : ""} aria-pressed={mode === "place"} onClick={() => changeMode("place")} disabled={!data} title={reading ?? t("cosas.add.hint")}>
                      ➕ {t("cosas.add.open")}
                    </button>
                    <button id="test-here" className={mode === "test" ? "active" : ""} aria-pressed={mode === "test"} onClick={() => changeMode("test")} disabled={working} title={t(working ? "project.testHereWait" : "project.testHereHelp")}>
                      ▶ {t("project.testHere")}
                    </button>
                  </div>
                  <div className="zoom" role="group" aria-label={t("project.zoom")}>
                    {ZOOMS.map((z) => (
                      <button key={z} className={z === zoom ? "active" : ""} aria-pressed={z === zoom} onClick={() => setZoom(z)}>
                        {z}×
                      </button>
                    ))}
                  </div>
                </div>
                {mode === "paint" && (
                  <MapPainter
                    key={`${view.name}:${paintRev}`}
                    root={root}
                    view={view}
                    maps={maps}
                    zoom={zoom}
                    marks={marks}
                    flushRef={paintFlush}
                    onError={setError}
                    onLinkDoors={openDoors}
                    onDone={() => changeMode("view")}
                    onLayoutChanged={reloadMaps}
                    onOwnTiles={openOwnTiles}
                  />
                )}
                {mode !== "view" && mode !== "paint" && (
                  <div className="banner info">{t(mode === "place" ? "cosas.add.hint" : mode === "test" ? "project.testHereHint" : "npc.moveHint")}</div>
                )}
                {notice && mode !== "paint" && (
                  <div className="banner warn" onClick={() => setNotice(null)}>
                    {notice}
                  </div>
                )}
                {mode !== "paint" && (
                  <>
                    <div className="map-and-panel">
                      <div className="canvas" ref={canvas}>
                        <div
                          className={`stage ${mode !== "view" ? "placing" : ""}`}
                          style={{ width: view.width * 16 * zoom, height: view.height * 16 * zoom }}
                          onClick={(e) => {
                            const r = e.currentTarget.getBoundingClientRect();
                            const x = Math.floor((e.clientX - r.left) / (16 * zoom));
                            const y = Math.floor((e.clientY - r.top) / (16 * zoom));
                            setNotice(null);
                            void clickTile(x, y);
                          }}
                        >
                          <img className="pixel" src={view.imagen} width={view.width * 16 * zoom} height={view.height * 16 * zoom} alt={placeName(view.name)} />
                          {view.events.map((e, i) =>
                            e.kind === "npc" && pictures[e.label] ? (
                              <span key={`p${i}`} className="npc theirs" style={{ left: e.x * 16 * zoom, top: e.y * 16 * zoom, width: 16 * zoom, height: 16 * zoom }}>
                                <img className="pixel" src={pictures[e.label]} alt="" style={{ scale: `${zoom}` }} />
                              </span>
                            ) : null,
                          )}
                          {view.events.map((e, i) => (
                            <span
                              key={i}
                              className="marker"
                              title={eventTitle(e)}
                              style={{ left: e.x * 16 * zoom, top: e.y * 16 * zoom, width: 16 * zoom, height: 16 * zoom, borderColor: EVENT_COLORS[e.kind] }}
                            />
                          ))}
                          {autoSpots.map((c) => (
                            <span
                              key={`${c.id}:${c.x},${c.y}`}
                              className="marker other"
                              title={c.title}
                              style={{ left: c.x * 16 * zoom, top: c.y * 16 * zoom, width: 16 * zoom, height: 16 * zoom }}
                            />
                          ))}
                          {things.map((it) => (
                            <ThingMark key={it.id} it={it} zoom={zoom} image={stands(it) ? pictures[spriteOf(it)] : undefined} active={it.id === thingSelected} />
                          ))}
                          {scenes.npcs.map((n) => (
                            <NpcSprite key={n.id} npc={n} zoom={zoom} image={pictures[n.sprite]} loop={loops[n.sprite]} active={n.id === selected} />
                          ))}
                          {start && (
                            <span
                              className="marker start"
                              title={t("journey.startHere")}
                              style={{ left: start.x * 16 * zoom, top: start.y * 16 * zoom, width: 16 * zoom, height: 16 * zoom }}
                            >
                              ⚑
                            </span>
                          )}
                        </div>
                      </div>
                      {npc && data && (
                        <NpcPanel
                          npc={npc}
                          data={data}
                          image={pictures[npc.sprite]}
                          nameDraft={nameDraft}
                          setNameDraft={setNameDraft}
                          onRename={(v) => renameNpc(npc.id, v)}
                          onChange={(f) => updateNpc(npc.id, f)}
                          onPickSprite={() => setPickSprite(true)}
                          onMove={() => setMode("move")}
                          onEdit={() => setEditing(true)}
                          onGuide={() => openPerson(view.name, { editing: npc })}
                          onDelete={() => removeNpc(npc)}
                          issues={(issues ?? []).filter((i) => i.map === view.name && i.npc === npc.id)}
                        />
                      )}
                    </div>
                    {thing && (
                      <div className="thing-bar" data-thing-bar={thing.id}>
                        <strong>
                          {THING_ICON[thingKind(thing)]} {thingAt(thing)}
                        </strong>
                        <span className="muted">{thingLine(thing, data)}</span>
                        {!thing.does && (
                          <button className="small primary" onClick={() => openThingBlocks(view.name, thing.id)}>
                            🧩 {t("npc.edit")}
                          </button>
                        )}
                        <button className="small" onClick={() => editThing(view.name, thing)} disabled={!data}>
                          {t("journey.change")}
                        </button>
                        <button className="small" onClick={() => editThing(view.name, thing, undefined, "spot")} disabled={!data}>
                          {t("npc.move")}
                        </button>
                        <button className="small ghost danger" onClick={() => removeThing(view.name, thing)}>
                          {t("story.remove")}
                        </button>
                      </div>
                    )}
                    <div className="legend">
                      {Object.entries(EVENT_COLORS).map(([k, c]) => (
                        <span key={k}>
                          <i style={{ borderColor: c }} /> {t(`project.events.${k}`)}
                        </span>
                      ))}
                      <span>
                        <i className="forge" /> {t("project.forgeNpc")}
                      </span>
                      {autoSpots.length > 0 && (
                        <span>
                          <i className="auto" /> {t("project.forgeAuto")}
                        </span>
                      )}
                      {things.length > 0 && (
                        <span>
                          <i className="thing" /> {t("cosas.legend")}
                        </span>
                      )}
                      {start && (
                        <span>
                          <i className="start" /> {t("journey.startHere")}
                        </span>
                      )}
                    </div>
                    {(madeHere || roomText(story?.room)) && (
                      <details className="map-tools" id="map-made" open={madeOpen} onToggle={(e) => setMadeOpen(e.currentTarget.open)}>
                        <summary>
                          {t("project.made")} <span className="muted">{madeHere}</span>
                        </summary>
                        <div className="map-autos">
                          <ThingList
                            place={view.name}
                            untitled
                            things={things}
                            people={scenes.npcs}
                            data={data}
                            pictures={pictures}
                            issues={issues ?? []}
                            issueText={issueText}
                            onEdit={(it, fix) => editThing(view.name, it, fix)}
                            onBlocks={(it) => openThingBlocks(view.name, it.id)}
                            onRemove={(it) => removeThing(view.name, it)}
                          />
                          <AutoList
                            place={view.name}
                            autos={scenes.autos ?? []}
                            data={data}
                            issues={issues ?? []}
                            issueText={issueText}
                            onEdit={(which, fix) => openAuto(view.name, { editing: which, fix })}
                            onBlocks={(which) => openAutoBlocks(view.name, which.id)}
                            onRemove={(which) => removeAuto(view.name, which)}
                          />
                          {roomText(story?.room) && <p className="muted small">{roomText(story?.room)}</p>}
                        </div>
                      </details>
                    )}
                    <MapTools
                      key={`${view.name}:${doorsRev}`}
                      root={root}
                      map={view.name}
                      onLinkDoors={openDoors}
                      onConnect={(current) => {
                        setLinks(current);
                        setWizard("connect");
                      }}
                      onChanged={drawAgain}
                      onChecked={(now) => setWays((all) => (all.some((w) => w.map === view.name) ? [...now, ...all.filter((w) => w.map !== view.name)] : all))}
                      show={mending.map === view.name ? mending.times : 0}
                    />
                  </>
                )}
              </>
            ) : (
              <p className="empty muted">{t("project.pickMap")}</p>
            )}
          </section>
        )}
      </div>

      {pickSprite && npc && data && (
        <Picker
          title={t("picker.titles.sprite")}
          grid
          items={data.sprites.map((s) => ({ id: s.id, name: s.name, hint: s.english, image: pictures[s.id] }))}
          value={npc.sprite}
          onPick={(id) => {
            updateNpc(npc.id, (n) => ({ ...n, sprite: id }));
            setPickSprite(false);
          }}
          onClose={() => setPickSprite(false)}
        />
      )}

      {wizard === "map" && (
        <NewMapWizard
          root={root}
          game={project.manifest.game}
          maps={maps}
          current={view?.name ?? null}
          onClose={() => {
            placeFor.current = null;
            setWizard(null);
          }}
          onCreated={mapCreated}
        />
      )}
      {wizard === "tiles" && view && ownTiles && (
        <OwnTilesWizard
          key={view.name}
          root={root}
          map={view.name}
          state={ownTiles}
          piece={ownPiece}
          onClose={closeOwnTiles}
          onChanged={() => {
            tilesChanged.current = true;
            if (ownPiece) dropCarried();
          }}
          onPaint={(piece) => {
            paintNext(root, view.name, piece);
            void closeOwnTiles();
          }}
        />
      )}
      {wizard === "door" && view && (
        <DoorWizard key={view.name} root={root} view={view} maps={maps} onClose={() => setWizard(null)} onLinked={refreshView} />
      )}

      {wizard === "connect" && view && (
        <ConnectWizard
          key={view.name}
          root={root}
          view={view}
          maps={maps}
          current={links}
          onClose={() => setWizard(null)}
          onConnected={refreshView}
        />
      )}

      {wizard === "resize" && view && (
        <ResizeWizard
          key={view.name}
          root={root}
          view={view}
          maps={maps}
          onClose={() => setWizard(null)}
          onResized={mapResized}
          onPaint={() => {
            setWizard(null);
            void changeMode("paint");
          }}
        />
      )}

      {removing && <RemoveMapWizard root={root} map={removing.map} made={removing.made} onClose={() => setRemoving(null)} onRemoved={() => void mapRemoved(removing.map)} />}

      {wizard === "start" && newGame && (
        <StartWizard
          project={project}
          game={newGame}
          maps={maps}
          data={data}
          current={view?.name ?? null}
          onClose={() => setWizard(null)}
          onSaved={(settings) => setNewGame({ ...newGame, settings })}
        />
      )}

      {wizard === "cover" && cover && (
        <CoverWizard
          project={project}
          cover={cover}
          data={data}
          people={pictures}
          onClose={() => setWizard(null)}
          onSaved={() => {
            api.readCover(root).then(setCover).catch(setError);
          }}
        />
      )}

      {wizard === "menus" && menus && <MenusWizard project={project} menus={menus} onClose={() => setWizard(null)} onSaved={(settings) => setMenus({ ...menus, settings })} />}

      {wizard === "rules" && rules && (
        <RulesWizard
          root={root}
          view={rules}
          onClose={() => setWizard(null)}
          onSaved={(kept) => {
            setRules(kept);
            api.readDrawings(root).then(setDrawings).catch(setError);
          }}
        />
      )}

      {wizard === "speech" && newGame && (
        <SpeechWizard project={project} game={newGame} onClose={() => setWizard(null)} onSaved={(settings) => setNewGame({ ...newGame, settings })} />
      )}

      {wild && data && (
        <WildWizard key={`${wild.map}:${wild.kind ?? ""}`} root={root} map={wild.map} maps={maps} data={data} kind={wild.kind} onClose={() => setWild(null)} onSaved={wildSaved} />
      )}
      {placed && data && <PlaceWizard key={placed} root={root} map={placed} maps={maps} data={data} onClose={() => setPlaced(null)} onSaved={() => void reloadMaps()} />}
      {based && data && (
        <BaseWizard
          key={based}
          root={root}
          map={based}
          data={data}
          pictures={pictures}
          own={story?.people[based] ?? []}
          onClose={() => setBased(null)}
          onChanged={() => baseChanged(based)}
          onOwn={(id) => void openInstead(based, id)}
          onFight={(trainer) => setFighting({ trainer })}
          onDraw={drawings?.available && drawings.room_people !== 0 ? (made) => setDraw({ start: { kind: "make", make: "person" }, made }) : undefined}
        />
      )}
      {fighting && data && (
        <BaseTrainers
          root={root}
          data={data}
          trainer={fighting.trainer}
          onClose={() => setFighting(null)}
          // What was wrong with one has just been put right: the core does not keep one with anything wrong.
          onSaved={(id) => setBuild((b) => (b?.base?.some((i) => i.trainer === id) ? null : b))}
          onDraw={drawings?.available && drawings.room_trainers !== 0 ? (made) => setDraw({ start: { kind: "make", make: "trainer" }, made }) : undefined}
        />
      )}
      {monWizard && data && mons && (
        <PokemonWizard
          key={monWizard.editing?.id ?? ""}
          root={root}
          data={data}
          mons={mons}
          cry={(monWizard.editing && sound?.cries[ownMon(monWizard.editing.id)]) || null}
          cries={!!sound?.available}
          editing={monWizard.editing}
          fix={monWizard.fix}
          draw={monWizard.draw}
          onClose={() => setMonWizard(null)}
          onSaved={(kept) => {
            // What was wrong with it has just been put right: the core does not keep one with anything wrong.
            setBuild((b) => (b?.pokemon?.some((i) => i.id === kept.id) ? null : b));
            void monsChanged();
          }}
          onDraw={(kept) => {
            setMonWizard(null);
            setDraw({ start: { kind: "subject", subject: { kind: "pokemon", id: ownMon(kept.id), which: "battle" } } });
          }}
        />
      )}

      {person && data && story && (
        <PersonWizard
          key={`${person.map}:${person.editing?.id ?? ""}`}
          project={project}
          data={data}
          pictures={pictures}
          map={person.map}
          people={story.people}
          trainerRoom={story.trainer_room}
          room={story.room}
          marks={allMarks()}
          editing={person.editing}
          at={person.at}
          fix={person.fix}
          onClose={() => setPerson(null)}
          onSaved={(map, _who, found) => {
            setIssues(found);
            void peopleChanged(map);
          }}
          onBlocks={openBlocks}
          onDraw={drawings?.available ? (make, made) => setDraw({ start: { kind: "make", make }, made }) : undefined}
          full={drawings ? { person: drawings.room_people === 0, trainer: drawings.room_trainers === 0 } : undefined}
        />
      )}

      {autoWizard && story && (
        <AutoWizard
          key={`${autoWizard.map}:${autoWizard.editing?.id ?? ""}`}
          project={project}
          map={autoWizard.map}
          // The open map is read from what is on screen, which is newer than the story's copy.
          autos={(view?.name === autoWizard.map ? scenes?.autos : undefined) ?? story.autos[autoWizard.map] ?? []}
          people={(view?.name === autoWizard.map ? scenes?.npcs : undefined) ?? story.people[autoWizard.map] ?? []}
          pictures={pictures}
          data={data}
          marks={allMarks()}
          editing={autoWizard.editing}
          fix={autoWizard.fix}
          onClose={() => setAutoWizard(null)}
          onSaved={(map, _which, found) => {
            setIssues(found);
            void peopleChanged(map);
          }}
          onBlocks={openAutoBlocks}
        />
      )}

      {adding && <AddAsk map={adding.map} person={!!data} moving={!!drawings?.available} onPick={addHere} onClose={() => setAdding(null)} />}

      {thingWizard && data && story && (
        <ThingWizard
          key={`${thingWizard.map}:${thingWizard.editing?.id ?? ""}`}
          project={project}
          data={data}
          pictures={pictures}
          map={thingWizard.map}
          kind={thingWizard.kind}
          people={(view?.name === thingWizard.map ? scenes?.npcs : undefined) ?? story.people[thingWizard.map] ?? []}
          things={(view?.name === thingWizard.map ? scenes?.things : undefined) ?? story.things[thingWizard.map] ?? []}
          room={story.room}
          editing={thingWizard.editing}
          at={thingWizard.at}
          start={thingWizard.start}
          fix={thingWizard.fix}
          onClose={() => setThingWizard(null)}
          onSaved={(map, _it, found) => {
            setIssues(found);
            void thingsChanged(map);
          }}
          onBlocks={openThingBlocks}
          onDraw={drawings?.available && drawings.room_people > 0 ? (make, made) => setDraw({ start: { kind: "make", make }, made }) : undefined}
        />
      )}

      {draw && data && drawings && (
        <SpriteWizard
          key={JSON.stringify(draw.start)}
          root={root}
          data={data}
          view={drawings}
          pictures={pictures}
          start={draw.start}
          noIntro={!!cover?.settings.skip_intro || !!cover?.settings.own_intro}
          onClose={() => setDraw(null)}
          onSaved={(subject, made) => {
            void drawingsChanged().then(() => made && "id" in subject && draw.made?.(subject.id));
            // The icon of an item is on its list too.
            if (subject.kind === "item") setItems((all) => all && { ...all });
          }}
          onNewMon={() => {
            setDraw(null);
            setMonWizard({ editing: null, draw: true });
          }}
          onNewThing={() => {
            setDraw(null);
            setLoop({});
          }}
          onParts={(id) => setDraw({ start: { kind: "mon", id } })}
          onMotion={(species) => {
            setDraw(null);
            setMotion({ species });
          }}
        />
      )}

      {placing && drawings && (
        <PlaceLoop
          key={`${placing.map}:${placing.editing?.id ?? ""}`}
          root={root}
          mine={drawings.mine}
          looks={loops}
          pictures={pictures}
          maps={maps}
          {...placing}
          onClose={() => setPlacing(null)}
          onSaved={(map, _npc, found) => {
            setIssues(found);
            void peopleChanged(map);
            // Where each one comes out is on its list.
            void api.readDrawings(root).then(setDrawings).catch(setError);
          }}
          onMore={(map, editing) => {
            setPlacing(null);
            setPerson({ map, editing });
          }}
          onDraw={drawings.available && drawings.room_people > 0 ? (made) => setLoop({ made }) : undefined}
        />
      )}

      {loop && data && drawings && (
        <LoopWizard
          key={`${loop.editing?.id ?? ""}:${loop.at ?? ""}`}
          root={root}
          data={data}
          view={drawings}
          pictures={pictures}
          editing={loop.editing}
          at={loop.at}
          onClose={() => setLoop(null)}
          onSaved={(id, made) => void drawingsChanged().then(() => made && loop.made?.(id))}
          onPut={
            loop.made
              ? undefined
              : (sprite) => {
                  setLoop(null);
                  void openPlacing({ sprite });
                }
          }
        />
      )}

      {motion && data && (
        <MotionWizard
          key={motion.species ?? ""}
          root={root}
          data={data}
          species={motion.species}
          onClose={() => setMotion(null)}
          onSaved={() => void motionChanged()}
          onDraw={(id) => {
            setMotion(null);
            setDraw({ start: { kind: "subject", subject: { kind: "pokemon", id, which: "battle" } } });
          }}
        />
      )}

      <footer className="logbar">
        <button className="ghost" onClick={() => setShowLog(!showLog)}>
          {showLog ? t("project.hideLog") : t("project.showLog")} ({log.lines.length})
        </button>
        {showLog && <LogPanel lines={log.lines} />}
      </footer>
    </div>
  );
}

/** What the game has on a tile, and where a door leads: the rest of what it knows about them is for programmers. */
const eventTitle = (e: MapEvent) => t(`project.events.${e.kind}`) + (e.kind === "warp" && placeOfId(e.label) ? `: ${placeOfId(e.label)}` : "");

function NpcSprite({ npc, zoom, image, loop, active }: { npc: Npc; zoom: number; image?: string; loop?: Look; active: boolean }) {
  const size = 16 * zoom;
  return (
    <span className={`npc ${active ? "active" : ""}`} title={personName(npc)} style={{ left: npc.x * size, top: npc.y * size, width: size, height: size }}>
      {loop ? <Playing drawing={loop.drawing} move={loop.move} scale={zoom} /> : image ? <img className="pixel" src={image} alt="" style={{ scale: `${zoom}` }} /> : null}
      <small>{personName(npc)}</small>
    </span>
  );
}

/** Something to look at or to pick up, where it is: an object with its drawing, the rest with what it is. */
function ThingMark({ it, zoom, image, active }: { it: Thing; zoom: number; image?: string; active: boolean }) {
  const size = 16 * zoom;
  return (
    <span className={`npc thing ${active ? "active" : ""}`} data-thing-at={`${it.x},${it.y}`} title={thingName(it)} style={{ left: it.x * size, top: it.y * size, width: size, height: size }}>
      {image ? <img className="pixel" src={image} alt="" style={{ scale: `${zoom}` }} /> : null}
    </span>
  );
}

interface PanelProps {
  npc: Npc;
  data: GameData;
  image?: string;
  nameDraft: string;
  setNameDraft: (v: string) => void;
  onRename: (v: string) => void;
  onChange: (f: (n: Npc) => Npc) => void;
  onPickSprite: () => void;
  onMove: () => void;
  onEdit: () => void;
  /** Change what they do step by step. */
  onGuide: () => void;
  onDelete: () => void;
  issues: Issue[];
}

function NpcPanel({ npc, data, image, nameDraft, setNameDraft, onRename, onChange, onPickSprite, onMove, onEdit, onGuide, onDelete, issues }: PanelProps) {
  const spriteName = data.sprites.find((s) => s.id === npc.sprite)?.name ?? npc.sprite;
  return (
    <aside className="npc-panel">
      <h2>{t("npc.title")}</h2>
      <label>
        {t("npc.name")}
        <input
          value={nameDraft}
          maxLength={NAME_MAX}
          onChange={(e) => setNameDraft(e.target.value)}
          onBlur={() => onRename(nameDraft)}
          onKeyDown={(e) => e.key === "Enter" && onRename(nameDraft)}
        />
      </label>
      <small className="muted">{t("npc.nameHelp")}</small>
      <div className="field">
        <span className="label">{t("npc.sprite")}</span>
        <button className="sprite-button" onClick={onPickSprite}>
          {image && <img className="pixel" src={image} alt="" />}
          <span>{spriteName}</span>
        </button>
      </div>
      <label>
        {t("npc.movement")}
        <select value={npc.movement} onChange={(e) => onChange((n) => ({ ...n, movement: e.target.value as Npc["movement"] }))}>
          {(["still", "look_around", "wander"] as const).map((m) => (
            <option key={m} value={m}>
              {t(`npc.movements.${m}`)}
            </option>
          ))}
        </select>
      </label>
      {npc.movement === "still" && (
        <label>
          {t("npc.facing")}
          <select value={npc.facing} onChange={(e) => onChange((n) => ({ ...n, facing: e.target.value as Npc["facing"] }))}>
            {(["down", "up", "left", "right"] as const).map((d) => (
              <option key={d} value={d}>
                {t(`blocks.dirs.${d}`)}
              </option>
            ))}
          </select>
        </label>
      )}
      <label className="radio">
        <input type="checkbox" checked={npc.face_player} onChange={(e) => onChange((n) => ({ ...n, face_player: e.target.checked }))} />
        {t("npc.facePlayer")}
      </label>
      <div className="field">
        <span className="label">{t("npc.position")}</span>
        <span>
          {npc.x}, {npc.y}
        </span>{" "}
        <button className="small" onClick={onMove}>
          {t("npc.move")}
        </button>
      </div>
      <p className="muted">{doesLine(npc, data)}</p>
      {issues.length > 0 && (
        <ul className="issues error-text">
          {issues.map((i, n) => (
            <li key={n}>{issueText(i)}</li>
          ))}
        </ul>
      )}
      {!npc.does && (
        <button className="primary" onClick={onEdit}>
          🧩 {t("npc.edit")}
        </button>
      )}
      <button className={npc.does ? "primary" : ""} onClick={onGuide}>
        {t("npc.guide")}
      </button>
      <button className="ghost danger" onClick={onDelete}>
        {t("npc.delete")}
      </button>
    </aside>
  );
}
