// What a map is like (its name, its music, its weather and what can be done in it): what is being changed, the
// questions that takes and what goes to the core.
import type { PlaceChange, PlaceView } from "./api";

export type PlacePart = "name" | "music" | "weather" | "can" | "reset";
export type PlaceStep = "what" | "name" | "who" | "sign" | "near" | "music" | "weather" | "can" | "summary";

export interface PlaceDraft {
  part: PlacePart;
  /** The name as it is typed. */
  text: string;
  /** Or the place whose name it takes. */
  of: string | null;
  /** The name is for every map of the same place, not only for this one. */
  everywhere: boolean;
  sign: boolean;
  /** `null` in these two: as it is, or as a new name starts. */
  frame: string | null;
  near: string | null;
  music: string;
  weather: string;
  bike: boolean;
  escape: boolean;
  dark: boolean;
}

/** What is on screen starts from what there is. `own`: the map was made in Forge, so its place is somebody else's. */
export const draftOf = (v: PlaceView, own: boolean): PlaceDraft => ({
  part: "name",
  text: v.name,
  of: null,
  everywhere: !own,
  sign: v.sign,
  frame: null,
  near: null,
  music: v.music,
  weather: v.weather,
  bike: v.bike,
  escape: v.escape,
  dark: v.dark,
});

/** A name without the spaces nobody sees. */
export const tidyName = (typed: string) => typed.trim().split(/\s+/).join(" ");

/** Another name has been typed. */
export const renamed = (v: PlaceView, d: PlaceDraft) => d.of === null && tidyName(d.text) !== v.name;

/** The name may be for all the maps of the place or only for this one: somebody has to say. */
export const asksWho = (v: PlaceView, d: PlaceDraft) => renamed(v, d) && v.name !== "" && v.same.length > 0;

/** The map becomes a place of its own, with a name nobody else has. */
export const apart = (v: PlaceView, d: PlaceDraft) => renamed(v, d) && (v.name === "" || (v.same.length > 0 && !d.everywhere));

/** The place is one of the person's, so it can stand anywhere in the map of the region. */
const standsAnywhere = (v: PlaceView, d: PlaceDraft) => d.of === null && (apart(v, d) || v.places.some((p) => p.id === v.place && p.own));

/** The picture behind the name if nothing is said. `null`: the game always uses the same one there. */
function firstFrame(v: PlaceView, d: PlaceDraft): string | null {
  if (d.of !== null) return v.places.find((p) => p.id === d.of)?.frame ?? null;
  return apart(v, d) ? v.new_frame : v.frame;
}

/** The pictures to choose from: none in the places where it cannot be chosen, or where it is somebody else's. */
export const framesFor = (v: PlaceView, d: PlaceDraft): string[] => (d.of === null && firstFrame(v, d) !== null ? v.frames : []);

/** The picture the sign is going to have. Without any to choose the game uses the first one. */
export const frameShown = (v: PlaceView, d: PlaceDraft): string | undefined => (framesFor(v, d).length > 0 ? d.frame : null) ?? firstFrame(v, d) ?? v.frames[0];

/** The questions there are to answer, one at a time. */
export function placeSteps(v: PlaceView, d: PlaceDraft): PlaceStep[] {
  if (d.part === "reset") return ["what", "summary"];
  if (d.part !== "name") return ["what", d.part, "summary"];
  return ["what", "name", ...(asksWho(v, d) ? (["who"] as const) : []), "sign", ...(standsAnywhere(v, d) ? (["near"] as const) : []), "summary"];
}

/** Only what is not as it was. */
export function placeChange(v: PlaceView, d: PlaceDraft): PlaceChange {
  const c: PlaceChange = {};
  if (d.part === "name") {
    if (d.of !== null) {
      if (d.of !== v.place) c.name = { kind: "of", place: d.of };
    } else if (renamed(v, d)) c.name = { kind: "written", text: tidyName(d.text), everywhere: !apart(v, d) };
    if (d.sign !== v.sign) c.sign = d.sign;
    if (d.sign && d.frame !== null && framesFor(v, d).length > 0 && d.frame !== firstFrame(v, d)) c.frame = d.frame;
    if (d.near !== null && standsAnywhere(v, d) && (apart(v, d) || d.near !== v.near)) c.near = d.near;
  }
  if (d.part === "music" && d.music !== v.music) c.music = d.music;
  if (d.part === "weather" && d.weather !== v.weather) c.weather = d.weather;
  if (d.part === "can") {
    if (d.bike !== v.bike) c.bike = d.bike;
    if (d.escape !== v.escape) c.escape = d.escape;
    if (d.dark !== v.dark) c.dark = d.dark;
  }
  return c;
}

/** The change also reaches the other maps of the same place. */
export const reachesOthers = (v: PlaceView, d: PlaceDraft, c: PlaceChange) => d.of === null && !apart(v, d) && v.same.length > 0 && (c.name !== undefined || c.frame !== undefined || c.near !== undefined);
