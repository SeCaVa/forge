import { useState, type ReactNode } from "react";
import type { CoverView, DrawingsView, GameData, GameMonsView, ItemsView, MenusView, MovesView, RulesView, MonsView, NewGameView, Project, SoundView, StoryView } from "../lib/api";
import { drawingsLine } from "./Drawings";
import { monsLine } from "./Mons";
import { soundsLine } from "./Sounds";
import { storyLine } from "./Story";
import { gameMonsLine } from "../lib/gameMon";
import { rulesLine, ruleWords } from "../lib/rules";
import { thingsLine } from "../lib/said";
import { coverChanged, SILENCE } from "../lib/cover";
import { placeName } from "../lib/places";
import { pointAt, type PartId } from "../lib/guide";
import { soundChanged } from "../lib/sound";
import HelpMark from "../components/HelpMark";
import { t } from "../i18n";

interface Props {
  /** What goes before the stages: «Empieza por aquí», while it is there. */
  first?: ReactNode;
  project: Project;
  /** `null` while it is being read. */
  game: NewGameView | null;
  /** `null` while it is being read. */
  cover: CoverView | null;
  /** `null` while it is being read. */
  menus: MenusView | null;
  data: GameData | null;
  /** `null` while it is being read. */
  story: StoryView | null;
  /** `null` while it is being read. */
  mons: MonsView | null;
  /** `null` while it is being read. */
  drawings: DrawingsView | null;
  /** What of the game itself is not as it came. `null` while it is being read. */
  rules: RulesView | null;
  moves: MovesView | null;
  items: ItemsView | null;
  gameMons: GameMonsView | null;
  onRules: () => void;
  onThings: () => void;
  /** `null` while it is being read. */
  sound: SoundView | null;
  /** The stage «Tu mundo», that looks after itself. */
  world: (is: StageIs) => ReactNode;
  /** A build, a test or an export is running. */
  busy: boolean;
  onCover: () => void;
  /** To draw the opening movie and the credits. */
  onFilms: () => void;
  onMenus: () => void;
  onSpeech: () => void;
  onStart: () => void;
  onStory: () => void;
  onMons: () => void;
  onDrawings: () => void;
  /** The trainers the game has. */
  onTrainers: () => void;
  onSounds: () => void;
  onOpenMaps: () => void;
  onBuild: () => void;
  onTest: () => void;
  onExport: () => void;
}

/** What the project does now in «Portada e intro», in words. */
export function coverLine(cover: CoverView): string {
  if (!cover.available) return t("journey.coverMissing");
  const s = cover.settings;
  const parts = [
    s.own_intro ? t("journey.coverIntro") : s.skip_intro && t("journey.coverNoIntro"),
    s.own_logo && t("journey.coverLogo"),
    s.hide_version && t("journey.coverNoVersion"),
    s.back === "mine" && t("journey.coverPicture"),
    s.back === "tint" && t("journey.coverTint"),
    s.start !== null && (s.start === "" ? t("journey.coverNoWords") : t("journey.coverWords", { text: s.start })),
    s.music !== null && t(s.music === SILENCE ? "journey.coverNoMusic" : "journey.coverMusic"),
  ].filter((p): p is string => !!p);
  if (parts.length === 0) return t("journey.original");
  const list = parts.length === 1 ? parts[0] : t("journey.coverAnd", { list: parts.slice(0, -1).join(", "), last: parts[parts.length - 1] });
  return t("journey.coverMine", { list });
}

/** What is not as in the original game in «Menús», in a few words each. */
function menusSaid(menus: MenusView): string[] {
  const s = menus.settings;
  const n = Object.keys(s.words).length;
  return [
    n > 0 && t(n === 1 ? "journey.menusWordsOne" : "journey.menusWords", { n }),
    s.backdrop !== null && t("journey.menusColour"),
    s.pokedex === "start" && t("journey.menusPokedexStart"),
    s.pokedex === "never" && t("journey.menusPokedexNever"),
    menus.pokenav && s.pokenav === "start" && t("journey.menusPokenavStart"),
    menus.pokenav && s.pokenav === "never" && t("journey.menusPokenavNever"),
    (s.frame !== null || s.text_speed !== null || s.stereo || s.battle_set || s.no_battle_scene) && t("journey.menusOptions"),
    Object.keys(s.tints).length > 0 && t("journey.menusTones"),
  ].filter((p): p is string => !!p);
}

/** What the project does now in «Menús», in words. */
export function menusLine(menus: MenusView): string {
  if (!menus.available) return t("journey.menusMissing");
  const parts = menusSaid(menus);
  if (parts.length === 0) return t("journey.original");
  const list = parts.length === 1 ? parts[0] : t("journey.coverAnd", { list: parts.slice(0, -1).join(", "), last: parts[parts.length - 1] });
  return t("journey.coverMine", { list });
}

/** What the project does now in «Partida nueva», in words. */
export function speechLine(game: NewGameView): string {
  if (game.speech.length === 0) return t("journey.original");
  const hero = game.settings.hero;
  if (hero) {
    const who = t(hero.girl ? "journey.girl" : "journey.boy");
    const line = hero.name === null ? t("journey.noSpeechTyped", { who }) : t("journey.noSpeechNamed", { who, name: hero.name });
    if (!game.rival) return line;
    return `${line} ${hero.rival ? t("journey.rivalNamed", { name: hero.rival }) : t("journey.rivalTyped")}`;
  }
  const n = Object.keys(game.settings.speech).length;
  if (n === 0) return t("journey.original");
  if (n >= game.speech.length) return t("journey.speechAll");
  return t(n === 1 ? "journey.speechOne" : "journey.speechSome", { n });
}

/** What the project does now in «Dónde empiezas», in words. */
export function startLine(project: Project, game: NewGameView, data: GameData | null): string {
  const s = game.settings;
  const where = s.start ? t("journey.startCustom", { map: placeName(s.start.map) }) : t(`journey.startOriginal.${project.manifest.game}`);
  const extras: string[] = [];
  if (s.money !== null) extras.push(s.money === 0 ? t("journey.noMoney") : t("journey.money", { n: s.money }));
  if (s.running_shoes) extras.push(t("journey.shoes"));
  if (s.first_mon) {
    const name = data?.species.find((c) => c.id === s.first_mon?.species)?.name;
    // One of the person's own that was taken away after choosing it.
    extras.push(name || !data ? t("journey.firstMon", { name: name ?? "…", level: s.first_mon.level }) : t("journey.firstMonGone"));
  }
  return extras.length > 0 ? `${where} ${t("journey.carries", { list: extras.join(", ") })}` : where;
}

/** The part of the guide that tells about each stage. */
export const STAGE_GUIDE: Record<string, PartId> = {
  title: "cover",
  menus: "menus",
  rules: "rules",
  speech: "speech",
  start: "begin",
  story: "story",
  mons: "mon",
  things: "item",
  drawings: "draw",
  sounds: "song",
  world: "words",
  share: "patch",
};

/** The stages where something can be of the person's own, in their order. After them it only remains to share it. */
const STAGES = ["title", "menus", "rules", "speech", "start", "story", "mons", "things", "drawings", "sounds", "world"] as const;
type StageId = (typeof STAGES)[number];
/** What is known of each: that there is something of the person's in it, or that this project cannot have it. */
export type Mine = Record<StageId, boolean | "cannot">;

type Views = Pick<Props, "game" | "cover" | "menus" | "story" | "mons" | "drawings" | "rules" | "moves" | "items" | "gameMons" | "sound">;
/** In which stages there is something that is not as in the original game. `null` until everything has been read. */
export function mineOf({ game, cover, menus, story, mons, drawings, rules, moves, items, gameMons, sound }: Views, world: boolean | null): Mine | null {
  if (!game || !cover || !menus || !story || !mons || !drawings || !rules || !moves || !items || !gameMons || !sound || world === null) return null;
  const any = (by: Record<string, unknown[]>) => Object.values(by).some((list) => list.length > 0);
  const { speech, hero, start, money, running_shoes, first_mon } = game.settings;
  return {
    title: coverChanged(cover.settings) || (cover.available ? false : "cannot"),
    menus: menus.available ? menusSaid(menus).length > 0 : "cannot",
    rules: rules.available.length > 0 ? ruleWords(rules.rules).length > 0 : "cannot",
    speech: game.speech.length > 0 ? !!hero || Object.keys(speech).length > 0 : "cannot",
    start: !!start || money !== null || running_shoes || !!first_mon,
    story: story.story.chapters.length > 0 || any(story.people) || any(story.autos) || any(story.things),
    mons: mons.available ? mons.pokemon.length > 0 || Object.keys(gameMons.changed).length > 0 : "cannot",
    things: moves.available || items.available ? moves.own.length + items.own.length + Object.keys(moves.changed).length + Object.keys(items.changed).length > 0 : "cannot",
    drawings: drawings.available ? drawings.mine.length + drawings.changed.length > 0 : "cannot",
    sounds: sound.available ? soundChanged(sound) : "cannot",
    world,
  };
}

/**
 * The stage to go on with: the one after the last that has something. The ones left behind may be as the person
 * wants them, like the original game, and are not insisted on.
 */
export function nextStage(mine: Mine): StageId | "share" {
  const last = STAGES.reduce((last, s, i) => (mine[s] === true ? i : last), -1);
  return STAGES.find((s, i) => i > last && mine[s] === false) ?? "share";
}

/** What a stage has to be told, to one that looks after itself. */
export interface StageIs {
  n: number;
  /** There is something of the person's in it, or it is the one to go on with. */
  state?: "mine" | "next";
  /** Called with whether there is something of the person's in it, once it is known. */
  onMine: (mine: boolean) => void;
}

/** Where the name of each stage and what it is for are said, for the ones that do not say it here. */
const SAID_IN: Record<string, string> = { rules: "datos.stages", mons: "datos.stages", things: "datos.stages", world: "mundo.stages" };
const stageSays = (id: string, what: "name" | "help") => t(`${SAID_IN[id] ?? "journey.stages"}.${id}.${what}`);

/** `more`: what there is of it already, under it all. */
export function Stage({ n, id, now, state, children, more }: { n: number; id: string; now?: string; state?: StageIs["state"]; children?: ReactNode; more?: ReactNode }) {
  return (
    <li className={["stage-card", more && "with-more", state].filter(Boolean).join(" ")} data-stage={id}>
      {state === "mine" ? (
        <span className="stage-n" role="img" aria-label={t("journey.progress.mine")} title={t("journey.progress.mine")}>
          ✓
        </span>
      ) : (
        <span className="stage-n" aria-hidden>
          {n}
        </span>
      )}
      <div className="stage-text">
        <h3>
          {stageSays(id, "name")} {STAGE_GUIDE[id] && <HelpMark about={STAGE_GUIDE[id]} />}
        </h3>
        <p className="muted">{stageSays(id, "help")}</p>
        {now && (
          <p className="stage-now">
            <span className="muted">{t("journey.now")}</span> {now}
          </p>
        )}
      </div>
      <div className="stage-actions">{children}</div>
      {more && <div className="stage-more">{more}</div>}
    </li>
  );
}

/** How far the person has got, and where to go on. */
function Progress({ mine, next }: { mine: Mine; next: StageId | "share" }) {
  const can = STAGES.filter((s) => mine[s] !== "cannot").length;
  const n = STAGES.filter((s) => mine[s] === true).length;
  const card = `[data-stage="${next}"]`;
  return (
    <>
      <span>{t(`journey.progress.${n === 0 ? "none" : n === can ? "all" : n === 1 ? "one" : "some"}`, { n, total: can })}</span>
      <button id="journey-next" onClick={() => pointAt([`${card} .primary:not(:disabled)`, card])}>
        {t("journey.progress.next", { stage: stageSays(next, "name") })} →
      </button>
    </>
  );
}

/** The project's first screen: the hackrom as a route of stages, each one a guided step. */
export default function Journey({ first, project, game, cover, menus, data, story, mons, rules, moves, items, gameMons, drawings, sound, world: theWorld, busy, onRules, onThings, onCover, onFilms, onMenus, onSpeech, onStart, onStory, onMons, onDrawings, onSounds, onTrainers, onOpenMaps, onBuild, onTest, onExport }: Props) {
  const [world, setWorld] = useState<boolean | null>(null);
  const mine = mineOf({ game, cover, menus, story, mons, rules, moves, items, gameMons, drawings, sound }, world);
  const next = mine && nextStage(mine);
  const state = (id: StageId | "share"): StageIs["state"] => (id !== "share" && mine?.[id] === true ? "mine" : next === id ? "next" : undefined);
  return (
    <section className="journey">
      {first}
      <p className="lead">{t("journey.intro")}</p>
      {/* «Empieza por aquí» says by itself what comes next. */}
      {!first && <div className="journey-progress">{mine && next && <Progress mine={mine} next={next} />}</div>}
      <ol className="stages">
        <Stage n={1} id="title" state={state("title")} now={cover ? coverLine(cover) : t("journey.loading")}>
          <button className="primary" onClick={onCover} disabled={!cover || (!cover.available && !coverChanged(cover.settings))}>
            {t("journey.change")}
          </button>
          {!!drawings?.films.length && (
            <button id="draw-films" onClick={onFilms}>
              🎬 {t("journey.drawFilms")}
            </button>
          )}
        </Stage>
        <Stage n={2} id="menus" state={state("menus")} now={menus ? menusLine(menus) : t("journey.loading")}>
          <button className="primary" onClick={onMenus} disabled={!menus || !menus.available}>
            {t("journey.change")}
          </button>
        </Stage>
        <Stage n={3} id="rules" state={state("rules")} now={rules ? rulesLine(rules) : t("journey.loading")}>
          <button className="primary" id="open-rules" onClick={onRules} disabled={!rules || rules.available.length === 0}>
            {t("journey.change")}
          </button>
        </Stage>
        <Stage n={4} id="speech" state={state("speech")} now={game ? speechLine(game) : t("journey.loading")}>
          <button className="primary" onClick={onSpeech} disabled={!game || game.speech.length === 0}>
            {t("journey.change")}
          </button>
        </Stage>
        <Stage n={5} id="start" state={state("start")} now={game ? startLine(project, game, data) : t("journey.loading")}>
          <button className="primary" onClick={onStart} disabled={!game}>
            {t("journey.change")}
          </button>
        </Stage>
        <Stage n={6} id="story" state={state("story")} now={story ? storyLine(story) : t("journey.loading")}>
          <button className="primary" id="open-story" onClick={onStory}>
            📖 {t("journey.openStory")}
          </button>
          <button onClick={onOpenMaps}>{t("journey.openMaps")}</button>
          <button id="open-trainers" onClick={onTrainers} disabled={!data} title={t("base.trainers.openHelp")}>
            ⚔️ {t("base.trainers.open")}
          </button>
        </Stage>
        <Stage n={7} id="mons" state={state("mons")} now={mons ? `${monsLine(mons)} ${gameMonsLine(gameMons)}`.trim() : t("journey.loading")}>
          <button className="primary" onClick={onMons} disabled={!mons || !mons.available}>
            {t("journey.openMons")}
          </button>
        </Stage>
        <Stage n={8} id="things" state={state("things")} now={moves && items ? thingsLine(moves, items) : t("journey.loading")}>
          <button className="primary" id="open-things" onClick={onThings} disabled={!moves || !items}>
            {t("datos.things.open")}
          </button>
        </Stage>
        <Stage n={9} id="drawings" state={state("drawings")} now={drawings ? drawingsLine(drawings) : t("journey.loading")}>
          <button className="primary" id="open-drawings" onClick={onDrawings} disabled={!drawings}>
            {t("journey.openDrawings")}
          </button>
        </Stage>
        <Stage n={10} id="sounds" state={state("sounds")} now={sound ? soundsLine(sound) : t("journey.loading")}>
          <button className="primary" id="open-sounds" onClick={onSounds} disabled={!sound}>
            {t("sonido.open")}
          </button>
        </Stage>
        {theWorld({ n: 11, state: state("world"), onMine: setWorld })}
        <Stage n={12} id="share" state={state("share")}>
          <button className="primary" onClick={onTest} disabled={busy} title={t("project.testHelp")}>
            ▶ {t("project.test")}
          </button>
          <button onClick={onBuild} disabled={busy} title={t("project.buildHelp")}>
            🔨 {t("project.build")}
          </button>
          <button onClick={onExport} disabled={busy} title={t("export.hint")}>
            📤 {t("project.export")}
          </button>
        </Stage>
      </ol>
    </section>
  );
}
