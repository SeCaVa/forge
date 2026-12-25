import { useEffect, useRef, type ReactNode } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { api, inTauri, type BroughtSheet, type OpenedSheet } from "../lib/api";
import { withPosesAt } from "../lib/animate";
import { fromSheet, heldColours, toSheet } from "../lib/drawings";
import { asPng } from "../lib/image";
import type { Drawing } from "../lib/pixels";
import { t } from "../i18n";
import type { Strip } from "./MoveTools";

/** A button of the editor that gives back what the drawing is from then on. */
export interface Bring {
  label: string;
  help: string;
  get: (now: Drawing, pose: number) => Promise<Drawing | null>;
}

interface Asked {
  /** The drawing that is open. */
  opened: OpenedSheet | null;
  /** The rows below its feet in that pose, or `null` if it does not stand on the ground. */
  floor: (now: Drawing, pose: number) => number | null;
  /** One of a film, or a backdrop, is cut in squares: which one, and in which project. */
  squares?: { root: string; id: string };
  /** What the image it is saved in is called. */
  name: string;
  onNotes: (notes: string[]) => void;
  onError: (error: unknown) => void;
}

/** What can be brought to a drawing from outside: an image for a pose, or one that moves for all of them; and the way out, as an image. */
export function useBring({ opened, floor, squares, name, onNotes, onError }: Asked): { input: ReactNode; image: Bring; out: Bring[]; strip: Strip } {
  const image = useRef<HTMLInputElement>(null);
  /** Who waits for the image that is being picked. */
  const picked = useRef<((file: File | null) => void) | null>(null);
  const answer = (file: File | null) => {
    picked.current?.(file);
    picked.current = null;
  };
  // Pressing «cancelar» in the window of files says so in a way of its own.
  useEffect(() => {
    const box = image.current;
    const nothing = () => answer(null);
    box?.addEventListener("cancel", nothing);
    return () => box?.removeEventListener("cancel", nothing);
  });

  const told = (b: BroughtSheet) =>
    [
      b.notes.smaller && t("drawWizard.notes.smaller"),
      b.notes.fewer_colours && t("drawWizard.notes.fewer"),
      b.notes.fewer_squares && t("drawWizard.notes.squares"),
      b.notes.solid && !opened?.film?.whole && t("drawWizard.notes.solid"),
    ].filter((x): x is string => !!x);

  /** What goes wrong is said, and the drawing stays as it was. */
  const trying = async (what: () => Promise<Drawing | null>) => {
    onError(null);
    try {
      return await what();
    } catch (e) {
      onError(e);
      return null;
    }
  };

  return {
    input: (
      <input
        ref={image}
        className="file-hidden"
        id="draw-image"
        data-browse
        type="file"
        accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
        onChange={(e) => {
          answer(e.target.files?.[0] ?? null);
          e.target.value = "";
        }}
      />
    ),
    image: {
      label: t("drawWizard.bring"),
      help: t("drawWizard.bringHelp"),
      get: (now, pose) =>
        trying(async () => {
          // The one that was asked for before and never came.
          answer(null);
          const file = await new Promise<File | null>((resolve) => {
            picked.current = resolve;
            image.current?.click();
          });
          if (!file || !opened) return null;
          const png = await asPng(file, { big: "drawing_image_big", bad: "drawing_image_bad" });
          const { colours, lists } = opened;
          const sheet = toSheet(now, lists);
          const got = await (squares ? api.filmFromImage(squares.root, squares.id, sheet, pose, png) : api.drawingFromImage(sheet, pose, png, colours, lists, floor(now, pose)));
          onNotes([...(got.all ? [t("drawWizard.notes.all")] : []), ...told(got)]);
          return fromSheet(got.sheet);
        }),
    },
    out: !inTauri
      ? []
      : [
          {
            label: t("drawWizard.export"),
            help: t("drawWizard.exportHelp"),
            get: (now) =>
              trying(async () => {
                const path = await save({ defaultPath: `${name.replace(/[\\/:*?"<>|]+/g, " ").trim() || t("drawings.title")}.png`, filters: [{ name: t("drawWizard.exportName"), extensions: ["png"] }] });
                if (path) {
                  await api.exportDrawing(toSheet(now, opened?.lists), path);
                  onNotes([t("drawWizard.exported", { path })]);
                }
                return null;
              }),
          },
        ],
    strip: async (now, these, png) => {
      const { colours, lists, film } = opened!;
      const sheet = toSheet({ ...now, poses: these.map((n) => now.poses[n]) }, lists);
      const got = await api.drawingFromStrip(sheet, png, colours, lists, floor(now, these[0]), heldColours(now, these, film));
      const made = fromSheet(got.sheet);
      return { drawing: { ...withPosesAt(now, these, made.poses), colours: made.colours, shiny: made.shiny, looks: made.looks }, notes: told(got) };
    },
  };
}
