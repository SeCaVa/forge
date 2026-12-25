import { useEffect, useMemo, useState } from "react";
import { api, type MineDrawn } from "../lib/api";
import { fromSheet } from "../lib/drawings";
import { stepsOf } from "../lib/loops";
import type { Drawing } from "../lib/pixels";
import type { Move } from "./PixelEditor";

/** A thing that moves by itself, ready to be seen moving. */
export interface Look {
  drawing: Drawing;
  move: Move;
}

/** The things of the person's own that move by themselves, by sprite, as each one is read. */
export function useLoops(root: string, mine: MineDrawn[] | undefined, onError: (e: unknown) => void): Record<string, Look> {
  const [looks, setLooks] = useState<Record<string, Look>>({});
  const things = useMemo(() => (mine ?? []).filter((m) => m.kind === "thing"), [mine]);
  useEffect(() => {
    let live = true;
    for (const m of things)
      api
        .openDrawing(root, { kind: "person", id: m.id })
        .then((o) => live && setLooks((all) => ({ ...all, [m.id]: { drawing: fromSheet(o.sheet), move: { name: "", steps: stepsOf(m.moving?.beats ?? [{ pose: 0, ticks: 60 }]) } } })))
        .catch((e) => live && onError(e));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root, things]);
  return looks;
}
