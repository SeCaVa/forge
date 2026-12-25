// How far something that takes long has got, for the bar that shows it. The core only says what it can measure
// (`crates/forge-core/src/progress.rs`): here that becomes one percentage that never goes back, and a few calm words.
import { t } from "../i18n";
import { number } from "./format";

export type Stage = "wsl" | "ask" | "fetch" | "place" | "install" | "ready" | "pieces" | "join";
export type Task = "setup" | "download" | "game" | "export";

/** What the core tells. */
export interface Progress {
  stage: Stage;
  /** From 0 to 1, how much of this stage is done, if it can be known. */
  part: number | null;
  /** What has been downloaded and what there is to download, in bytes. */
  bytes: number | null;
  size: number | null;
}

/**
 * The stages of each task, in order, with how much of the bar is theirs. The ones of the game go by how long they took
 * in games that were made whole; the final version spends a good part of its time putting the pieces together.
 */
export const STAGES: Record<Task, [Stage, number][]> = {
  setup: [["wsl", 0], ["ask", 5], ["fetch", 50], ["install", 45]],
  download: [["ask", 2], ["fetch", 88], ["place", 10]],
  game: [["ready", 5], ["pieces", 92], ["join", 3]],
  export: [["ready", 5], ["pieces", 62], ["join", 33]],
};

/** How a task goes, with what has to be remembered to tell it well. */
export interface Track {
  task: Task;
  stage: Stage;
  /** Ubuntu had to be put first. */
  wsl: boolean;
  /** The most there has been. Nothing until something can be measured. */
  percent: number | null;
  /** What is being done right now cannot be measured. */
  blind: boolean;
  bytes: number | null;
  size: number | null;
  /** When something last came of what is being downloaded. */
  grew: number;
  /** What had come at each moment of the last while: `[when, bytes]`. */
  came: [number, number][];
  /** What is being said, that only changes now and then: bytes a second, and minutes left (0, less than one). */
  speed: number | null;
  minutes: number | null;
  said: number;
}

/** The speed is the one of this last while: with less it would jump about. */
const WHILE = 20_000;
/** Nothing is said of the speed until it has been looked at for this long, and then not more often than this. */
const FIRST = 8_000;
const AGAIN = 2_000;
/** With nothing coming for this long the last speed is no longer true, and later on something is wrong. */
const QUIET = 6_000;
const STOPPED = 15_000;

export function advance(track: Track | null, task: Task, p: Progress, now: number): Track {
  const stages = STAGES[task];
  const at = stages.findIndex(([stage]) => stage === p.stage);
  const before = stages.slice(0, at).reduce((sum, [, share]) => sum + share, 0);
  const last = track?.percent ?? null;
  const measured = p.part !== null ? before + (stages[at]?.[1] ?? 0) * p.part : last !== null ? before : null;

  const same = track?.stage === p.stage;
  const grown = p.bytes !== null && (!same || p.bytes > (track.bytes ?? -1));
  const came = (same ? track.came : []).filter(([when]) => now - when <= WHILE);
  // Several come in a second: with one of each half there is enough.
  if (p.bytes !== null && (came.length === 0 || now - came[came.length - 1][0] >= 500)) came.push([now, p.bytes]);

  const next: Track = {
    task,
    stage: p.stage,
    wsl: (track?.wsl ?? false) || p.stage === "wsl",
    percent: measured === null ? null : Math.max(last ?? 0, measured),
    blind: p.part === null,
    bytes: p.bytes,
    size: p.size,
    grew: grown || !same ? now : track.grew,
    came,
    speed: same ? track.speed : null,
    minutes: same ? track.minutes : null,
    said: same ? track.said : now,
  };
  const [first, end] = [came[0], came[came.length - 1]];
  if (first && end[0] - first[0] >= FIRST && (next.speed === null || now - next.said >= AGAIN)) {
    next.speed = ((end[1] - first[1]) * 1000) / (end[0] - first[0]);
    next.minutes = p.size !== null && next.speed > 0 ? settled(next.minutes, Math.max(0, p.size - end[1]) / next.speed) : null;
    next.said = now;
  }
  return next;
}

/** The minutes to say with `seconds` left: the ones that were said, unless they are clearly not true any more. */
export function settled(said: number | null, seconds: number): number {
  const minutes = seconds / 60;
  if (said !== null && Math.abs(minutes - (said || 0.4)) <= (said === 1 ? 0.4 : 0.75)) return said;
  return minutes < 0.75 ? 0 : Math.round(minutes);
}

/** What to write in the bar: it is not 100 until it has ended, and then there is no bar. */
export const shown = (track: Track | null): number | null => (track?.percent == null ? null : Math.min(99, Math.floor(track.percent)));

export interface Step {
  stage: Stage;
  state: "done" | "now" | "next";
}

/** The stages there are to go through. The one of Ubuntu, only for whoever did not have it. */
export function steps(track: Track): Step[] {
  const stages = STAGES[track.task].map(([stage]) => stage).filter((stage) => stage !== "wsl" || track.wsl);
  const at = stages.indexOf(track.stage);
  return stages.map((stage, i) => ({ stage, state: i < at ? "done" : i === at ? "now" : "next" }));
}

/** The final version is made like any other game. */
const wordsOf = (task: Task) => (task === "export" ? "game" : task);

/** What a stage is called in the list. */
export const stepName = (task: Task, stage: Stage): string => t(`progress.${wordsOf(task)}.steps.${stage}`);

/** What is being done right now, in a sentence. */
export function doing(track: Track): string {
  // Only the first time it is known how much there is to make: afterwards it is what has changed.
  if (track.stage === "pieces" && track.percent === null) return t("progress.game.now.again");
  if (track.stage === "join" && track.task === "export") return t("progress.game.now.joinLong");
  return t(`progress.${wordsOf(track.task)}.now.${track.stage}`);
}

const megas = (bytes: number) => number(Math.round(bytes / 1e6));

/** What has been downloaded, how fast it comes and what is left; nothing if nothing is being downloaded. */
export function downloaded(track: Track, now: number): string {
  if (track.stage !== "fetch" || track.bytes === null) return "";
  const whole = track.size !== null && track.bytes >= track.size * 0.99;
  const quiet = now - track.grew;
  if (!whole && quiet > STOPPED) return t("progress.slow");
  const parts = [track.size === null ? t("progress.gone", { done: megas(track.bytes) }) : t("progress.goneOf", { done: megas(Math.min(track.bytes, track.size)), size: megas(track.size) })];
  if (!whole && track.speed && quiet <= QUIET) {
    parts.push(t("progress.speed", { n: number(track.speed / 1e6, track.speed < 10e6 ? 1 : 0) }));
    if (track.minutes !== null) parts.push(left(track.minutes));
  }
  return parts.join(" · ");
}

const left = (minutes: number): string =>
  minutes === 0 ? t("progress.left.less") : minutes === 1 ? t("progress.left.one") : minutes < 60 ? t("progress.left.some", { n: minutes }) : t("progress.left.lots");
