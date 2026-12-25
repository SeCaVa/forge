// The long tasks of the fake backend: they last a few seconds and say how they go, like the real ones.
import type { Going } from "./api";
import type { Progress, Stage, Task } from "./progress";

const listening = new Set<(p: Going) => void>();

export function onMockProgress(handler: (p: Going) => void): () => void {
  listening.add(handler);
  return () => void listening.delete(handler);
}

/** A stage, how many seconds it takes and, of the ones that download, how many bytes. */
type Act = [stage: Stage, seconds: number, how?: "blind" | number];

const TOOLS: Act[] = [["ask", 0.4, "blind"], ["ask", 0.8], ["fetch", 2.5, 854e6], ["install", 2]];
const ACTS = {
  ubuntu: ["setup", [["wsl", 3, "blind"]]],
  tools: ["setup", TOOLS],
  all: ["setup", [["wsl", 3, "blind"], ...TOOLS]],
  download: ["download", [["ask", 0.8, "blind"], ["fetch", 3, 68.7e6], ["place", 1]]],
  first: ["game", [["ready", 1, "blind"], ["pieces", 4], ["join", 0.6, "blind"]]],
  again: ["game", [["ready", 0.4, "blind"], ["pieces", 1, "blind"], ["join", 0.3, "blind"]]],
  final: ["export", [["ready", 0.6, "blind"], ["pieces", 2], ["join", 1.5, "blind"]]],
} satisfies Record<string, [Task, Act[]]>;

/**
 * Plays one of them. To look at one slowly: `window.__mockPace = 10`, ten times slower; with 0 there is nothing to wait
 * for.
 */
export async function play(which: keyof typeof ACTS, raiz?: string): Promise<void> {
  const pace = (globalThis as { __mockPace?: number }).__mockPace ?? 1;
  const [tarea, acts] = ACTS[which] as [Task, Act[]];
  const say = (va: Progress | null) => listening.forEach((tell) => tell({ tarea, raiz, va }));
  if (pace > 0) {
    for (const [stage, seconds, how] of acts) {
      const [from, lasts] = [Date.now(), seconds * pace * 1000];
      for (let part = 0; part < 1; ) {
        // What comes from the internet comes in fits and starts.
        const done = typeof how === "number" ? Math.min(1, part + Math.sin(part * 40) * 0.01 + 0.01) : part;
        const size = typeof how === "number" ? how : null;
        say({ stage, part: how === "blind" ? null : done, bytes: size && Math.round(size * done), size });
        await new Promise((r) => setTimeout(r, 250));
        part = (Date.now() - from) / lasts;
      }
    }
  }
  say(null);
}
