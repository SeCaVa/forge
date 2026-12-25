import { useRef, useState } from "react";
import { DrawButton } from "../components/DrawImage";
import ErrorBox from "../components/ErrorBox";
import { EdgedSample, MovingPicture } from "../components/OwnPicture";
import type { OwnHappens, OwnParts, OwnPreview } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import { asPng } from "../lib/image";
import { joinPoses, paceOf, PACES, type Pace } from "../lib/ownPiece";
import { t } from "../i18n";

/** How a piece moves: it does not, its image has the poses in a row, or each pose is an image of its own. */
export type Moves = "still" | "strip" | "more";

export interface Motion {
  moves: Moves;
  /** Poses in a row in the image. */
  row: number;
  /** The images of the poses after the first one. */
  more: { name: string; data: string }[];
  /** All of them side by side. */
  joined: string | null;
  /** Frames each pose is seen. */
  every: number;
}

export const STILL: Motion = { moves: "still", row: 2, more: [], joined: null, every: PACES.normal };
/** The most poses the game has time to change. */
const POSES = 4;

/** The image that goes to the core and how many poses it has. */
export function posed(image: string, m: Motion): { image: string; poses: number } {
  if (m.moves === "strip") return { image, poses: m.row };
  return m.moves === "more" && m.joined ? { image: m.joined, poses: m.more.length + 1 } : { image, poses: 1 };
}

const PICTURES = "image/png,image/jpeg,image/webp,image/gif,image/bmp";

/** «¿Se mueve?»: how many poses it has, where they are and how fast they go. `onDraw`: the person draws them here. */
export function MovesStep({ image, motion, onMotion, onDraw, shown, error }: { image: string; motion: Motion; onMotion: (m: Motion) => void; onDraw: () => void; shown: OwnPreview | null; error: unknown }) {
  const input = useRef<HTMLInputElement>(null);
  const [failed, setFailed] = useState<unknown>(null);
  const { moves, row, more, every } = motion;

  const set = async (images: Motion["more"]) => {
    setFailed(null);
    try {
      onMotion({ ...motion, more: images, joined: images.length ? await joinPoses([image, ...images.map((m) => m.data)]) : null });
    } catch (e) {
      setFailed(e);
    }
  };
  const pick = async (files: FileList | null) => {
    if (!files?.length) return;
    setFailed(null);
    try {
      const read = await Promise.all([...files].slice(0, POSES - 1 - more.length).map(async (f) => ({ name: f.name, data: await asPng(f, { big: "tiles_image_big", bad: "tiles_image_bad" }) })));
      await set([...more, ...read]);
    } catch (e) {
      setFailed(e);
    } finally {
      if (input.current) input.current.value = "";
    }
  };

  const drop = async (k: number) => {
    if (await confirmAsk(t("drawImage.dropAsk", { name: `${k + 2}. ${more[k].name}` }))) await set(more.filter((_, i) => i !== k));
  };

  const { poses } = posed(image, motion);
  const size = shown && Math.max(1, Math.min(4, Math.floor(192 / (16 * Math.max(shown.width, shown.height))))) * 16;
  return (
    <>
      <h3>{t("ownMaps.moves.ask")}</h3>
      <div className="choices">
        {(["still", "strip", "more"] as const).map((m) => (
          <button key={m} className={moves === m ? "choice active" : "choice"} onClick={() => onMotion({ ...motion, moves: m })}>
            <strong>{t(`ownMaps.moves.${m}`)}</strong>
            <small className="muted">{t(`ownMaps.moves.${m}Help`)}</small>
          </button>
        ))}
      </div>
      {moves === "strip" && (
        <div className="row seg" id="own-poses">
          <span>{t("ownMaps.moves.howMany")}</span>
          {Array.from({ length: POSES - 1 }, (_, k) => k + 2).map((n) => (
            <button key={n} className={row === n ? "active" : ""} onClick={() => onMotion({ ...motion, row: n })}>
              {n}
            </button>
          ))}
        </div>
      )}
      {moves === "more" && (
        <div className="row" id="own-more">
          <button className={more.length ? "" : "primary"} onClick={() => input.current?.click()} disabled={more.length >= POSES - 1}>
            {t(more.length ? "ownMaps.moves.addOther" : "ownMaps.moves.add")}
          </button>
          <input ref={input} className="file-hidden" type="file" multiple accept={PICTURES} onChange={(e) => void pick(e.target.files)} />
          <DrawButton touch={more.length > 0} label={t(more.length ? "drawImage.touchPoses" : "drawImage.openPoses")} onClick={onDraw} />
          {more.map((m, k) => (
            <button key={k} className="small" title={t("ownMaps.moves.drop")} onClick={() => void drop(k)}>
              {k + 2}. {m.name} ✕
            </button>
          ))}
        </div>
      )}
      {poses > 1 && (
        <div className="row seg" id="own-pace">
          <span>{t("ownMaps.moves.pace")}</span>
          {(Object.keys(PACES) as Pace[]).map((p) => (
            <button key={p} className={paceOf(every) === p ? "active" : ""} onClick={() => onMotion({ ...motion, every: PACES[p] })}>
              {t(`ownMaps.moves.${p}`)}
            </button>
          ))}
        </div>
      )}
      <ErrorBox error={failed ?? error} />
      {!error && poses > 1 && shown?.tira && size && (
        <div className="own-picture">
          <MovingPicture strip={shown.tira} poses={poses} every={every} width={shown.width * size} height={shown.height * size} />
        </div>
      )}
      {poses > 1 && !error && <p className="muted small">{t("ownMaps.moves.note")}</p>}
    </>
  );
}

/** «¿Es un suelo con orillas?»: whether its squares are the middle and the edges of a ground. */
export function EdgesStep({ edged, onEdged, shown, parts }: { edged: boolean; onEdged: (is: boolean) => void; shown: OwnPreview; parts: OwnParts }) {
  return (
    <>
      <h3>{t("ownMaps.edges.ask")}</h3>
      <div className="choices">
        {[false, true].map((is) => (
          <button key={String(is)} className={edged === is ? "choice active" : "choice"} onClick={() => onEdged(is)}>
            <strong>{t(is ? "ownMaps.edges.yes" : "ownMaps.edges.no")}</strong>
            <small className="muted">{t(is ? "ownMaps.edges.yesHelp" : "ownMaps.edges.noHelp")}</small>
          </button>
        ))}
      </div>
      {edged ? (
        <>
          <p className="small">{t(shown.width === 5 ? "ownMaps.edges.checkAll" : "ownMaps.edges.check")}</p>
          <EdgedSample shown={shown} parts={parts} />
        </>
      ) : (
        <div className="own-picture">
          <img className="pixel" src={shown.imagen} width={shown.width * 48} height={shown.height * 48} alt="" />
        </div>
      )}
    </>
  );
}

/** A drawing for each thing that can happen, to see at a glance which squares have it. */
const MARKS: Record<string, string> = {
  hierba_alta: "🌿",
  hierba_muy_alta: "🌾",
  cueva: "🦇",
  arena: "👣",
  arena_honda: "🏜",
  charco: "💧",
  hielo: "🧊",
  agua: "🐟",
  mar: "🌊",
  agua_baja: "🫧",
  cascada: "⛲",
  aguas_termales: "♨",
  salta_abajo: "⬇",
  salta_izquierda: "⬅",
  salta_derecha: "➡",
  escalera: "🪜",
  salida_abajo: "🔽",
  salida_arriba: "🔼",
  salida_izquierda: "◀",
  salida_derecha: "▶",
  mostrador: "🛎",
  pc: "🖥",
  tele: "📺",
  estanteria: "📚",
  mapa: "🗺",
  papelera: "🗑",
  jarron: "🏺",
  estante_tienda: "🛒",
  cocina: "🍳",
  comoda: "🗄",
  cuadro: "🖼",
};
export const markOf = (id: string) => MARKS[id] ?? "•";

/** What was marked, and with what, when it was answered that nothing happens. */
export interface Undone {
  does: (string | null)[];
  brush: string | null;
}

/** «¿Pasa algo en ella?»: what happens on its squares, a few headings with a few things each. `picture`: the piece, to press its squares. */
export function DoesStep({
  before,
  happens,
  does,
  cells,
  onDoes,
  picture,
}: {
  /** It outlives this step: the person can go on, come back and answer the other thing. */
  before: React.MutableRefObject<Undone | null>;
  happens: OwnHappens[] | null;
  does: (string | null)[];
  cells: number[];
  onDoes: (does: (string | null)[]) => void;
  picture: (press?: (i: number) => void) => React.ReactNode;
}) {
  const some = does.find((d) => d) ?? null;
  const [open, setOpen] = useState(some !== null);
  /** The thing being put on the squares that are pressed. */
  const [brush, setBrush] = useState<string | null>(some);
  const all = happens ?? [];
  const groups = [...new Set(all.map((h) => h.grupo))];
  const [heading, setHeading] = useState<string | null>(null);
  const group = heading ?? all.find((h) => h.id === brush)?.grupo ?? groups[0];
  const full = cells.flatMap((c, i) => (c === 1 ? [i] : []));
  const everywhere = brush !== null && full.every((i) => does[i] === brush);

  const none = () => {
    if (!open) return;
    before.current = { does, brush };
    setOpen(false);
    setBrush(null);
    onDoes(cells.map(() => null));
  };
  const something = () => {
    if (open) return;
    setOpen(true);
    if (!before.current) return;
    setBrush(before.current.brush);
    onDoes(before.current.does);
  };
  const take = (id: string) => {
    setBrush(id);
    // With one square there is nothing to press.
    if (full.length === 1) onDoes(cells.map((c) => (c === 1 ? id : null)));
  };
  const press = (i: number) => onDoes(cells.map((_, k) => (k === i ? (does[k] === brush ? null : brush) : (does[k] ?? null))));

  return (
    <>
      <h3>{t("ownMaps.does.ask")}</h3>
      <div className="choices">
        <button className={!open ? "choice active" : "choice"} onClick={none}>
          <strong>{t("ownMaps.does.no")}</strong>
          <small className="muted">{t("ownMaps.does.noHelp")}</small>
        </button>
        <button className={open ? "choice active" : "choice"} onClick={something}>
          <strong>{t("ownMaps.does.yes")}</strong>
          <small className="muted">{t("ownMaps.does.yesHelp")}</small>
        </button>
      </div>
      {open && (
        <>
          <div className="seg own-chips" id="own-headings">
            {groups.map((g) => (
              <button key={g} className={g === group ? "active" : ""} onClick={() => setHeading(g)}>
                {t(`ownMaps.does.group.${g}`)}
              </button>
            ))}
          </div>
          <div className="seg own-chips" id="own-things">
            {all
              .filter((h) => h.grupo === group)
              .map((h) => (
                <button key={h.id} className={h.id === brush ? "active" : ""} onClick={() => take(h.id)}>
                  {markOf(h.id)} {t(`ownMaps.does.name.${h.id}`)}
                </button>
              ))}
          </div>
          {brush && <p className="small">{t(`ownMaps.does.help.${brush}`)}</p>}
          {brush && full.length > 1 && (
            <div className="row">
              <span className="small">{t("ownMaps.does.press")}</span>
              <button className="small" disabled={everywhere} onClick={() => onDoes(cells.map((c) => (c === 1 ? brush : null)))}>
                {t("ownMaps.does.everywhere")}
              </button>
            </div>
          )}
        </>
      )}
      {picture(open && brush !== null ? press : undefined)}
    </>
  );
}
