// What is chosen in «Portada e intro», one question at a time.

import type { Cover, CoverBack } from "./api";

/** The song that is no song: the game's own silence. */
export const SILENCE = "MUS_DUMMY";

export const COVER_STEPS = ["intro", "logo", "version", "back", "words", "music"] as const;
export type CoverStep = "how" | (typeof COVER_STEPS)[number] | "summary";

export interface CoverDraft {
  how: "original" | "custom";
  intro: "game" | "mine" | "none";
  ownLogo: boolean;
  hideVersion: boolean;
  back: CoverBack;
  /** Which of the other colours, once one is picked. */
  tint: number | null;
  words: "game" | "mine" | "none";
  /** What the person writes to start with, as it is typed. */
  text: string;
  music: "game" | "other" | "none";
  song: string | null;
}

/** The images there are for it: the ones just picked or the ones of another day. */
export interface CoverImages {
  logo: boolean;
  picture: boolean;
  /** Their own opening, already made. */
  intro: boolean;
}

/** The title screen of the original game. */
export const GAME_COVER: Cover = { format: 1, skip_intro: false, own_intro: false, own_logo: false, hide_version: false, back: "game", tint: 0, start: null, music: null };

/** Something is not as the original game has it. */
export const coverChanged = (c: Cover): boolean => c.skip_intro || !!c.own_intro || c.own_logo || c.hide_version || c.back !== "game" || c.start !== null || c.music !== null;

export function draftOf(c: Cover): CoverDraft {
  return {
    how: coverChanged(c) ? "custom" : "original",
    intro: c.own_intro ? "mine" : c.skip_intro ? "none" : "game",
    ownLogo: c.own_logo,
    hideVersion: c.hide_version,
    back: c.back,
    tint: c.back === "tint" ? c.tint : null,
    words: c.start === null ? "game" : c.start === "" ? "none" : "mine",
    text: c.start ?? "",
    music: c.music === null ? "game" : c.music === SILENCE ? "none" : "other",
    song: c.music === null || c.music === SILENCE ? null : c.music,
  };
}

export const stepsOf = (d: CoverDraft): CoverStep[] => (d.how === "custom" ? ["how", ...COVER_STEPS, "summary"] : ["how", "summary"]);

/** What is still to be picked or written in a question. */
export function lacks(step: CoverStep, d: CoverDraft, have: CoverImages): boolean {
  if (d.how === "original") return false;
  switch (step) {
    case "intro":
      return d.intro === "mine" && !have.intro;
    case "logo":
      return d.ownLogo && !have.logo;
    case "back":
      return (d.back === "mine" && !have.picture) || (d.back === "tint" && d.tint === null);
    case "words":
      return d.words === "mine" && d.text.trim() === "";
    case "music":
      return d.music === "other" && d.song === null;
    case "summary":
      return COVER_STEPS.some((s) => lacks(s, d, have));
    default:
      return false;
  }
}

/** What there would be with what is chosen so far. What is still to be picked stays as the game has it. */
export function coverOf(d: CoverDraft, have: CoverImages): Cover {
  if (d.how === "original") return GAME_COVER;
  const words = lacks("words", d, have) ? "game" : d.words;
  const music = lacks("music", d, have) ? "game" : d.music;
  const back = lacks("back", d, have) ? "game" : d.back;
  return {
    format: GAME_COVER.format,
    skip_intro: d.intro === "none",
    own_intro: d.intro === "mine" && have.intro,
    own_logo: d.ownLogo && have.logo,
    hide_version: d.hideVersion,
    back,
    tint: back === "tint" ? (d.tint ?? 0) : 0,
    start: words === "game" ? null : words === "none" ? "" : d.text,
    music: music === "game" ? null : music === "none" ? SILENCE : d.song,
  };
}
