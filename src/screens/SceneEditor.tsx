import { useEffect, useMemo, useRef, useState } from "react";
import * as Blockly from "blockly/core";
import * as En from "blockly/msg/en";
import * as Es from "blockly/msg/es";
import { defineBlocks, namesIn, readScene, sceneState, tileOf, toolbox, type PathIndex } from "../scene/blocks";
import { setPickHandlers, type PickKind, type PickRequest } from "../scene/field";
import { goodsOf, goodsText } from "../scene/goods";
import { personName, type Auto, type Good, type Issue, type Npc, type Step, type Thing } from "../scene/model";
import { api, type Choice, type GameData, type MapEntry, type Movie } from "../lib/api";
import { INTRO } from "../lib/movieDraft";
import { issueText, stepText } from "../lib/issues";
import { goodsLine } from "../lib/things";
import { placeName } from "../lib/places";
import { songItems } from "../lib/sound";
import { language, t } from "../i18n";
import ErrorBox from "../components/ErrorBox";
import GoodsField, { goodsOk } from "../components/GoodsField";
import Picker, { type PickItem } from "../components/Picker";
import IssueList from "../components/IssueList";
import MoviePick from "../components/MoviePick";
import TextEditor from "../components/TextEditor";
import TileAsk from "../components/TileAsk";
import Wizard from "../components/Wizard";

/** Whose scene is being made: someone's, for when they are spoken to, or one that starts by itself. */
export interface SceneOwner {
  id: string;
  /** What the author calls them, or it. */
  name: string;
  scene: Step[];
  /** It starts by itself, or on looking at something: nobody is being spoken to. */
  auto: boolean;
  /** It is what happens on looking at something of the map. */
  thing?: boolean;
}

interface Props {
  root: string;
  owner: SceneOwner;
  /** The people of the place. */
  npcs: Npc[];
  /** What happens in the place by itself. */
  autos: Auto[];
  things: Thing[];
  data: GameData;
  /** The people of the game, by their constant. */
  people: Record<string, string>;
  maps: MapEntry[];
  /** The place the scene is in. */
  map: string;
  /** What the last check found wrong in the scenes of the project. */
  issues: Issue[];
  issueName: (i: Issue) => string;
  /** Goes to the scene with the problem. */
  onOpenIssue: (i: Issue) => void;
  onChange: (steps: Step[]) => void;
  /** Looks at every scene, and tells whether it could. */
  onCheck: () => Promise<boolean>;
  onBack: () => void;
}

type Open = PickRequest & { resolve: (v: string | null) => void };

export default function SceneEditor({ root, owner, npcs, autos, things, data, people, maps, map, issues, issueName, onOpenIssue, onChange, onCheck, onBack }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const ws = useRef<Blockly.WorkspaceSvg | null>(null);
  const index = useRef<PathIndex>(new Map());
  const [open, setOpen] = useState<Open | null>(null);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  /** The person's movies, for the block that plays one. */
  const [movies, setMovies] = useState<Movie[] | null>(null);
  const [moviesError, setMoviesError] = useState<unknown>(null);
  const readMovies = () => {
    setMoviesError(null);
    api.readMovies(root).then((v) => setMovies(v.movies.filter((m) => m.id !== INTRO)), setMoviesError);
  };
  useEffect(readMovies, [root]);

  const names = useMemo(() => {
    const byKind = (list: { id: string; name: string }[]) => new Map(list.map((c) => [c.id, c.name]));
    return {
      item: byKind(data.items),
      species: byKind(data.species),
      trainer: byKind(data.trainers),
      music: byKind(data.music),
      sound: byKind(data.sounds),
      // People are known by what the author calls them.
      npc: new Map(npcs.map((n) => [n.id, personName(n)])),
      movie: byKind(movies ?? []),
    } as Record<string, Map<string, string>>;
  }, [data, npcs, movies]);

  // Display names for the fields, and the editors they open.
  useEffect(() => {
    setPickHandlers(
      (req) => new Promise((resolve) => setOpen({ ...req, resolve })),
      (kind: PickKind, v: string) => {
        // In a scene that starts by itself there is no «este personaje»: a block left with it asks for somebody.
        if (kind === "actor") return v === "player" ? t("picker.player") : v === "self" || v === "" ? t(owner.auto ? "picker.selfAuto" : "picker.self") : (names.npc.get(v) ?? v);
        if (kind === "music" && v === "") return t("picker.mapMusic");
        if (v === "") return "…";
        if (kind === "map") return placeName(v);
        if (kind === "goods") return goodsLine(goodsOf(v), data);
        if (kind === "tile") return `(${v.replace(",", ", ")})`;
        // One that has been taken away has no name any more.
        if (kind === "movie") return names.movie.get(v) ?? "…";
        return names[kind]?.get(v) ?? v;
      },
    );
  }, [names, data, owner.auto]);

  // Create the workspace once per scene.
  useEffect(() => {
    if (!host.current) return;
    defineBlocks();
    Blockly.setLocale((language() === "en" ? En : Es) as unknown as { [key: string]: string });
    const w = Blockly.inject(host.current, {
      toolbox: toolbox(owner.auto),
      renderer: "zelos",
      media: "./blockly-media/",
      sounds: false,
      trashcan: true,
      move: { scrollbars: true, drag: true, wheel: true },
      zoom: { controls: true, wheel: false, startScale: 0.8, maxScale: 1.6, minScale: 0.4 },
      grid: { spacing: 24, length: 2, colour: "#ddd", snap: true },
    });
    ws.current = w;
    Blockly.Events.disable();
    try {
      Blockly.serialization.workspaces.load(sceneState(owner.scene, owner.auto, owner.thing), w);
    } finally {
      Blockly.Events.enable();
    }
    index.current = readScene(w).index;
    w.addChangeListener((e) => {
      if (e.isUiEvent || w.isDragging()) return;
      const r = readScene(w);
      index.current = r.index;
      onChangeRef.current(r.steps);
    });
    const resize = new ResizeObserver(() => Blockly.svgResize(w));
    resize.observe(host.current);
    return () => {
      resize.disconnect();
      w.dispose();
      ws.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [owner.auto, owner.thing, owner.id]);

  // The movies are read after the blocks are drawn, and their names change while the scene is open.
  useEffect(() => {
    for (const b of ws.current?.getBlocksByType("forge_movie") ?? []) b.getField("MOVIE")?.forceRerender();
  }, [names.movie]);

  const mine = issues.filter((i) => i.map === map && (owner.thing ? i.thing : owner.auto ? i.auto : i.npc) === owner.id);
  const elsewhere = issues.filter((i) => !mine.includes(i));

  const [checking, setChecking] = useState(false);
  /** The scene as it was when «Comprobar» was last pressed: once it changes, nothing is known of it. */
  const [checked, setChecked] = useState<string | null>(null);
  const scene = `${owner.id} ${JSON.stringify(owner.scene)}`;
  const sceneRef = useRef(scene);
  sceneRef.current = scene;
  const check = async () => {
    setChecking(true);
    const looked = await onCheck();
    setChecking(false);
    setChecked(looked ? sceneRef.current : null);
  };

  // Warnings on the blocks that have problems.
  useEffect(() => {
    const w = ws.current;
    if (!w) return;
    const byBlock = new Map<string, string[]>();
    for (const i of mine) {
      const id = i.step ? index.current.get(i.step) : undefined;
      if (id) byBlock.set(id, [...(byBlock.get(id) ?? []), issueText(i)]);
    }
    for (const b of w.getAllBlocks(false)) b.setWarningText(byBlock.get(b.id)?.join("\n") ?? null);
  }, [mine]);

  const focus = (i: Issue) => {
    const id = i.step ? index.current.get(i.step) : undefined;
    const b = id ? ws.current?.getBlockById(id) : null;
    if (b) {
      ws.current?.centerOnBlock(b.id);
      b.select();
    }
  };

  const items = (kind: PickKind): PickItem[] => {
    const others = npcs.filter((n) => owner.auto || n.id !== owner.id).map((n) => ({ id: n.id, name: personName(n) }));
    const list = (l: Choice[]) =>
      l.map((c) => ({ id: c.id, name: c.name, hint: c.english }));
    const used = (what: "flag" | "var") => {
      const all = new Set<string>();
      for (const n of [...npcs, ...autos, ...things]) namesIn(n.scene ?? [], what, all);
      return [...all].sort().map((n) => ({ id: n, name: n }));
    };
    switch (kind) {
      case "item":
        return list(data.items);
      case "species":
        return list(data.species);
      case "trainer":
        return list(data.trainers);
      case "music":
        return [{ id: "", name: t("picker.mapMusic") }, ...songItems(data.music)];
      case "sound":
        return list(data.sounds);
      case "map":
        // The author's own go first, as in the wizards.
        return [...maps.filter((m) => m.own), ...maps.filter((m) => !m.own)].map((m) => ({ id: m.name, name: placeName(m.name), hint: m.own ? t("mapPick.own") : undefined }));
      case "flag":
        return used("flag");
      case "var":
        return used("var");
      case "npc":
        return others;
      case "actor":
        return [...(owner.auto ? [] : [{ id: "self", name: t("picker.self") }]), { id: "player", name: t("picker.player") }, ...others];
      default:
        return [];
    }
  };

  const close = (v: string | null) => {
    const block = open?.kind === "map" && v !== null && v !== open.value ? open.block : null;
    open?.resolve(v);
    setOpen(null);
    if (!block?.getField("TILE")) return;
    // A tile of the map it had before is nowhere in particular of this one: it is asked for at once.
    block.setFieldValue("", "TILE");
    setOpen({ kind: "tile", value: "", block, resolve: (tile) => tile !== null && block.setFieldValue(tile, "TILE") });
  };
  /** Where the block «Viajar a…» goes. Its tile cannot be chosen before its map: that is asked first. */
  const goesTo = open?.kind === "tile" ? String(open.block?.getFieldValue("MAP") ?? "") : "";
  const kind = open?.kind === "tile" && !goesTo ? "map" : open?.kind;

  return (
    <div className="scene-editor">
      <div className="viewer-bar">
        <button onClick={onBack}>← {t("npc.back")}</button>
        <strong>{t(owner.auto ? "scene.titleAuto" : "scene.title", { name: owner.name })}</strong>
        <span className="muted small">{t(owner.thing ? "cosas.blocks.start.help" : owner.auto ? "scene.helpAuto" : "scene.help")}</span>
        <button className="push" onClick={check} disabled={checking}>
          {t(checking ? "scene.checking" : "scene.check")}
        </button>
      </div>
      {!checking && checked === scene && mine.length === 0 && (
        <div className={`banner issues ${elsewhere.length > 0 ? "warn" : "ok"}`} role="status">
          <strong>{t(elsewhere.length > 0 ? "scene.okHere" : "scene.allOk")}</strong>
          {elsewhere.length > 0 && <IssueList issues={elsewhere} name={issueName} onOpen={onOpenIssue} />}
        </div>
      )}
      {mine.length > 0 && (
        <div className={`banner issues ${mine.some((i) => i.stops) ? "error" : "warn"}`}>
          <strong>{t("scene.problems")}</strong>
          <ul>
            {mine.map((i, n) => (
              <li key={n}>
                <button className="link" onClick={() => focus(i)}>
                  {i.step ? `${stepText(i.step)}: ` : ""}
                  {issueText(i)}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className="blockly-host" ref={host} />
      {open?.kind === "text" && <TextEditor root={root} value={open.value} onDone={(v) => close(v)} onClose={() => close(null)} />}
      {open && kind === "tile" && <TileAsk root={root} map={goesTo} value={tileOf(open.value)} onPick={(c) => close(`${c.x},${c.y}`)} onClose={() => close(null)} />}
      {open?.kind === "goods" && <GoodsAsk root={root} data={data} value={goodsOf(open.value)} onDone={(goods) => close(goodsText(goods))} onClose={() => close(null)} />}
      {open?.kind === "movie" && (
        <MoviePick root={root} movies={movies} error={moviesError} value={open.value} data={data} people={people} onChanged={readMovies} onPick={close} onClose={() => close(null)} />
      )}
      {open && kind && kind !== "text" && kind !== "tile" && kind !== "goods" && kind !== "movie" && (
        <Picker
          title={t(`picker.titles.${kind}`)}
          items={items(kind)}
          value={open.value}
          onPick={(v) => {
            if (kind === open.kind) return close(v);
            open.block?.setFieldValue(v, "MAP");
            setOpen({ ...open });
          }}
          onClose={() => close(null)}
          listen={kind === "music" || kind === "sound" ? (id) => api.hear(root, id) : undefined}
          free={open.kind === "flag" || open.kind === "var" ? { help: t(`picker.${open.kind}Help`) } : undefined}
        />
      )}
    </div>
  );
}

/** The window where what a shop sells is chosen, from its block. */
function GoodsAsk({ root, data, value, onDone, onClose }: { root: string; data: GameData; value: Good[]; onDone: (goods: Good[]) => void; onClose: () => void }) {
  const [goods, setGoods] = useState(value);
  const [error, setError] = useState<unknown>(null);
  return (
    <Wizard guide="shop" title={t("cosas.blocks.shop.title")} step={0} total={1} onClose={onClose} onNext={() => onDone(goods)} nextLabel={t("cosas.blocks.shop.done")} nextDisabled={!goodsOk(goods)}>
      <p className="muted small">{t("cosas.goods.help")}</p>
      <GoodsField root={root} data={data} goods={goods} onChange={setGoods} onError={setError} />
      <ErrorBox error={error} />
    </Wizard>
  );
}
