import { useEffect, useRef, useState } from "react";
import { api, type MovieScene, type ShownScene } from "../lib/api";
import { newMovie, newPictures } from "../lib/movieDraft";

/** What came of a scene: how the game shows it, or why it cannot. */
export interface Seen {
  shown: ShownScene | null;
  error: unknown;
}

/** What has been asked about in a movie: every scene is asked for alone, and only once. */
export interface Screening {
  seen: Map<string, Seen>;
  /** The game's screen of the title comes out of white: it ends that way too. */
  white: boolean;
}

export const newScreening = (): Screening => ({ seen: new Map(), white: false });

/** The pictures just picked have names that nothing else has: what a scene says tells it from any other. */
const keyOf = (s: MovieScene) => JSON.stringify(s);

/**
 * How the game shows some scenes. What is being asked for is `null` until it is known. `id`: the movie they are of.
 * `picked`: the pictures that are not in the project yet, by the name the scenes give them.
 */
export function useShown(root: string, id: string, scenes: MovieScene[], picked: Record<string, string>, screening: Screening, wait = 0): (Seen | null)[] {
  const [, setTurn] = useState(0);
  const images = useRef(picked);
  images.current = picked;
  const keys = scenes.map(keyOf);
  const what = keys.join("\n");

  useEffect(() => {
    let live = true;
    const ask = async () => {
      for (const key of what === "" ? [] : what.split("\n")) {
        if (!live || screening.seen.has(key)) continue;
        const scene = JSON.parse(key) as MovieScene;
        let seen: Seen;
        try {
          const movie = await api.movieView(root, { ...newMovie(id), scenes: [scene] }, newPictures([scene], images.current));
          if (movie.white) screening.white = true;
          seen = { shown: movie.scenes[0], error: null };
        } catch (error) {
          seen = { shown: null, error };
        }
        screening.seen.set(key, seen);
        if (live) setTurn((n) => n + 1);
      }
    };
    const timer = setTimeout(() => void ask(), wait);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [root, id, what, screening, wait]);

  return keys.map((k) => screening.seen.get(k) ?? null);
}
