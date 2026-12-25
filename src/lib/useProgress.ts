import { useSyncExternalStore } from "react";
import { onProgress } from "./api";
import { advance, type Task, type Track } from "./progress";

/** What is being done now. It is not of any screen: the person goes from one to another while it goes on. */
const tracks = new Map<string, Track>();
const keyOf = (task: Task, root?: string | null) => `${task}\n${root ?? ""}`;
const following = new Set<() => void>();

// From the beginning: some stages say one thing and nothing more for minutes, and it could not be missed.
void onProgress(({ tarea, raiz, va }) => {
  const key = keyOf(tarea, raiz);
  if (va) tracks.set(key, advance(tracks.get(key) ?? null, tarea, va, Date.now()));
  else tracks.delete(key);
  for (const tell of following) tell();
});

function follow(tell: () => void) {
  following.add(tell);
  return () => void following.delete(tell);
}

/** How a long task goes, or `null` if it says nothing. With `root`, the one of that project: two can be made at once. */
export const useProgress = (task: Task, root?: string): Track | null => useSyncExternalStore(follow, () => tracks.get(keyOf(task, root)) ?? null);

/** Whether anything is being done, for what would cut it short. */
export const somethingGoing = (): boolean => tracks.size > 0;
export const useWorking = (): boolean => useSyncExternalStore(follow, somethingGoing);
