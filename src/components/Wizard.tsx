import { useEffect, useLayoutEffect, useRef, type FormEvent, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { confirmAsk } from "../lib/ask";
import type { PartId } from "../lib/guide";
import { watchUnsaved } from "../lib/unsaved";
import HelpMark from "./HelpMark";
import { focusIn, useModal } from "./useModal";

/** What the second click of a double one takes, at most, in milliseconds. */
const DOUBLE = 350;

/** The boxes where Enter is «that is what I meant», as in any form. */
const ONE_LINE = new Set(["text", "number", "search"]);

interface Props {
  title: string;
  /** The part of the guide that tells about it, for its «?». */
  guide?: PartId;
  /** Current step, from 0. `null` once the wizard has finished. */
  step: number | null;
  /** Which of its pages it is on, in a window that goes from one to another without steps: each is a new question. */
  page?: string;
  total: number;
  onClose: () => void;
  onBack?: () => void;
  onNext?: () => void;
  nextLabel?: string;
  nextDisabled?: boolean;
  /** What was answered is still being looked at: «Siguiente» waits until it is known to be right. */
  checking?: boolean;
  busy?: boolean;
  /** Something would be lost by closing that is not an answer of the ones it sees by itself. */
  unsaved?: boolean;
  /** `extra`: room for a picture of the game's screen next to the question. `sheet`: the whole window, to draw in. */
  wide?: boolean | "extra" | "sheet";
  children: ReactNode;
  /** Buttons shown instead of Atrás/Siguiente (the last screen). */
  footer?: ReactNode;
}

/**
 * A window that asks one thing at a time: Atrás / Siguiente at the bottom. What is only for looking around in a
 * question (a box to search, the zoom of a map) goes inside of something with `data-browse`: it is no answer.
 */
export default function Wizard({ title, guide, step, page, total, onClose, onBack, onNext, nextLabel, nextDisabled, checking, busy, unsaved, wide, children, footer }: Props) {
  /** Something has been answered that would be lost by closing. */
  const touched = useRef(false);
  const asking = useRef(false);
  const since = useRef(0);
  /** «Siguiente» was pressed before the answer had been looked at. */
  const waiting = useRef(false);

  const losing = () => (touched.current || !!unsaved) && step !== null;
  const lost = useRef(losing);
  lost.current = losing;
  useEffect(() => watchUnsaved(() => lost.current()), []);

  const close = async () => {
    // What has been asked for is being done: the window stays to say how it went.
    if (busy || asking.current) return;
    if (losing()) {
      asking.current = true;
      const leave = await confirmAsk(t("wizard.leaveAsk"));
      asking.current = false;
      if (!leave) return;
    }
    onClose();
  };
  const back = useModal(() => void close());

  useLayoutEffect(() => {
    since.current = performance.now();
    waiting.current = false;
    // It ends with everything saved, and may start again from there.
    if (step === null) touched.current = false;
  }, [step, page]);
  // The button that was pressed may be gone, or may not be pressed any more.
  useEffect(() => focusIn(back.current), [back, step, page]);

  /** The second click of a double one, or a key held down, would answer a question that nobody has read yet. */
  const early = () => performance.now() - since.current < DOUBLE;

  const next = () => {
    if (checking) waiting.current = true;
    else onNext?.();
  };
  useEffect(() => {
    if (checking || !waiting.current) return;
    waiting.current = false;
    if (!nextDisabled && !busy) onNext?.();
  }, [checking, nextDisabled, busy, onNext]);

  const typed = (e: FormEvent<HTMLElement>) => {
    waiting.current = false;
    if (!(e.target as HTMLElement).closest("[data-browse]")) touched.current = true;
  };
  const pressed = (e: MouseEvent<HTMLElement>) => {
    const it = (e.target as HTMLElement).closest<HTMLElement>("button, .stage");
    if (!it || !e.currentTarget.contains(it) || it.closest("[data-browse]")) return;
    // Pressing the answer that was already chosen changes nothing, unless it is one that comes off or one that opens a
    // list: what is picked there never passes through here.
    if (!it.classList.contains("active") || it.hasAttribute("aria-haspopup")) touched.current = true;
    else setTimeout(() => (touched.current ||= !it.isConnected || !it.classList.contains("active")));
  };
  const entered = (e: KeyboardEvent<HTMLElement>) => {
    const box = e.target;
    if (e.key !== "Enter" || e.repeat || e.defaultPrevented || e.nativeEvent.isComposing) return;
    if (!(box instanceof HTMLInputElement) || !ONE_LINE.has(box.type) || !e.currentTarget.contains(box)) return;
    // The key ends here: the box of the next question would take it too.
    e.preventDefault();
    // Only where there is a «Siguiente» to press, whatever it is called there.
    if (!footer && onNext && !nextDisabled && !busy && !early()) next();
  };

  return createPortal(
    <div className="modal-back" ref={back}>
      <div className={`modal wizard ${wide ? "wide" : ""} ${typeof wide === "string" ? wide : ""}`} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1}>
        <header>
          <h2>{title}</h2>
          {guide && <HelpMark about={guide} />}
          <button className="ghost" onClick={close} disabled={busy} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        {step !== null && (
          <div className="steps" aria-label={t("wizard.step", { n: step + 1, total })}>
            {Array.from({ length: total }, (_, i) => (
              <i key={i} className={i < step ? "done" : i === step ? "now" : ""} />
            ))}
            <span className="muted small">{t("wizard.step", { n: step + 1, total })}</span>
          </div>
        )}
        <div className="wizard-body" onInputCapture={typed} onClickCapture={pressed} onKeyDown={entered}>
          {children}
        </div>
        <footer onClickCapture={(e) => early() && e.stopPropagation()} onKeyDown={(e) => e.repeat && e.preventDefault()}>
          {footer ?? (
            <>
              {onBack && (
                <button className="ghost" onClick={onBack} disabled={busy}>
                  {t("wizard.back")}
                </button>
              )}
              <button className="primary" onClick={next} disabled={nextDisabled || busy}>
                {nextLabel ?? t("wizard.next")}
              </button>
            </>
          )}
        </footer>
      </div>
    </div>,
    document.body,
  );
}
