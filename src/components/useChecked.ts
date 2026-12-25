import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import type { Preview } from "../scene/model";

export interface Checked<T> {
  /** What came out the last time it was asked. */
  found: T | null;
  error: unknown;
  /** It is about what there is now, and not about what there was a moment ago. */
  settled: boolean;
}

/** Asks about something that is being typed, a moment after each change. `what` is all the answer depends on. */
export function useChecked<T>(what: string, ask: (what: string) => Promise<T>, wait = 200): Checked<T> {
  const [last, setLast] = useState<{ what: string; found: T | null; error: unknown } | null>(null);
  const asking = useRef(ask);
  asking.current = ask;

  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      asking.current(what).then(
        (found) => live && setLast({ what, found, error: null }),
        (error) => live && setLast({ what, found: null, error }),
      );
    }, wait);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [what, wait]);

  return { found: last?.found ?? null, error: last?.error ?? null, settled: last?.what === what };
}

/** What is known of something typed. While it is being looked at, it is neither right nor wrong. */
export type Told = "fine" | "wrong" | "checking";

export const told = (settled: boolean, wrong: boolean): Told => (!settled ? "checking" : wrong ? "wrong" : "fine");

/** How the game would show a text. If that cannot be known there is no preview, and saving will tell what is wrong. */
export const useTextCheck = (root: string, text: string): Checked<Preview> => useChecked(text, () => api.textPreview(root, text));
