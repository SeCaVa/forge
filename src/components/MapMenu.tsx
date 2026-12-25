import { useEffect, useLayoutEffect, useRef, useState, type FocusEvent, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../i18n";

/** The width of the panel, in pixels: as in `.map-menu > div`. */
const WIDTH = 380;

interface Props {
  open: boolean;
  onOpen: (open: boolean) => void;
  /** What there is to choose from: a `MapChoice` for each. */
  children: ReactNode;
}

/** «Este mapa»: what is done with the whole map, in a panel under its button. */
export default function MapMenu({ open, onOpen, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  /** How far to the left of the button it goes, if there is no room for it to the right. */
  const [shift, setShift] = useState(0);

  useLayoutEffect(() => {
    if (!open || !box.current) return;
    const room = box.current.closest(".viewer")?.getBoundingClientRect().right ?? Infinity;
    setShift(Math.min(0, room - 12 - WIDTH - box.current.getBoundingClientRect().left));
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (e: Event) => {
      if (!box.current?.contains(e.target as Node)) onOpen(false);
    };
    const escape = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      onOpen(false);
      button.current?.focus();
    };
    document.addEventListener("pointerdown", outside);
    window.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      window.removeEventListener("keydown", escape);
    };
  }, [open, onOpen]);

  /** The arrows go from one to the next, and from the button to the first. */
  const move = (e: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!open || !step) return;
    e.preventDefault();
    const all = [...box.current!.querySelectorAll<HTMLButtonElement>(":scope > div button:not(:disabled)")];
    const now = all.indexOf(document.activeElement as HTMLButtonElement);
    all[now < 0 ? (step > 0 ? 0 : all.length - 1) : (now + step + all.length) % all.length]?.focus();
  };

  /** With Tab one leaves it, and it would cover what comes after. */
  const gone = (e: FocusEvent) => {
    if (open && e.relatedTarget && !box.current?.contains(e.relatedTarget)) onOpen(false);
  };

  return (
    <div className="map-menu" ref={box} onKeyDown={move} onBlur={gone}>
      <button id="map-menu" ref={button} className={open ? "active" : ""} aria-expanded={open} aria-controls="map-menu-panel" title={t("mapMenu.help")} onClick={() => onOpen(!open)}>
        ⚙️ {t("mapMenu.open")} <span aria-hidden>▾</span>
      </button>
      {open && (
        <div
          id="map-menu-panel"
          style={{ left: shift }}
          role="group"
          aria-label={t("mapMenu.open")}
          onClick={(e) => {
            if (!(e.target as HTMLElement).closest("button")) return;
            // The window it opens gives the keyboard back to who had it, and the one that was pressed goes away.
            button.current?.focus();
            onOpen(false);
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}

interface ChoiceProps {
  id: string;
  icon: string;
  name: string;
  /** What it is for, in a line. */
  help: string;
  /** Why it cannot be chosen, if it cannot: it is told in the place of `help`. */
  not?: string | null;
  onChoose: () => void;
}

export function MapChoice({ id, icon, name, help, not, onChoose }: ChoiceProps) {
  return (
    <button id={id} disabled={!!not} onClick={onChoose}>
      <span aria-hidden>{icon}</span>
      <span>
        <strong>{name}</strong>
        <small className="muted">{not ?? help}</small>
      </span>
    </button>
  );
}
