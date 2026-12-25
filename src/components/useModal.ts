import { useEffect, useRef, useState, type RefObject } from "react";

/** The windows that are open, the last one on top, with what Escape does in each. */
const open: { back: HTMLElement; escape: () => void }[] = [];

const opening = new Set<() => void>();

/** Calls `then` each time a window opens. Gives back how to stop it. */
export function watchWindows(then: () => void): () => void {
  opening.add(then);
  return () => void opening.delete(then);
}

/** Whether there is any window open: something is being done in it. */
export const windowOpen = () => open.length > 0;

/** Only the window on top can be reached, by mouse or by keyboard: everything else waits behind it. */
function settle() {
  const top = open[open.length - 1]?.back;
  for (const e of document.querySelectorAll<HTMLElement>("#root, .modal-back")) e.inert = top !== undefined && e !== top;
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") open[open.length - 1]?.escape();
}

/** What every window over the screen does: it takes the keyboard, keeps it, closes with Escape and gives it back. */
export function useModal(onEscape: () => void): RefObject<HTMLDivElement> {
  const back = useRef<HTMLDivElement>(null);
  // Asked while it is drawn for the first time: a box with `autoFocus` takes the keyboard right after.
  const [before] = useState(() => document.activeElement);
  const escape = useRef(onEscape);
  escape.current = onEscape;

  useEffect(() => {
    const el = back.current;
    if (!el) return;
    const me = { back: el, escape: () => escape.current() };
    if (open.length === 0) window.addEventListener("keydown", onKey);
    open.push(me);
    settle();
    focusIn(el);
    opening.forEach((then) => then());
    return () => {
      open.splice(open.indexOf(me), 1);
      if (open.length === 0) window.removeEventListener("keydown", onKey);
      settle();
      // Not if another window has taken it already.
      if (document.activeElement === document.body && (before instanceof HTMLElement || before instanceof SVGElement) && before.isConnected) before.focus({ preventScroll: true });
    };
  }, [before]);

  return back;
}

/** Leaves the keyboard inside a window, unless it is there already. */
export function focusIn(back: HTMLElement | null) {
  if (!back || back.contains(document.activeElement)) return;
  back.querySelector<HTMLElement>(".modal")?.focus({ preventScroll: true });
}
