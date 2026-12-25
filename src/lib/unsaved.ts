// What is open that would be lost if the program were closed. Each window that asks things says so itself.

const open = new Set<() => boolean>();

/** From now on `has` is asked whether there is something to lose. Gives back how to stop asking it. */
export function watchUnsaved(has: () => boolean): () => void {
  open.add(has);
  return () => void open.delete(has);
}

export const somethingUnsaved = (): boolean => [...open].some((has) => has());
