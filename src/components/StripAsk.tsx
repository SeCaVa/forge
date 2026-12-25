import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { pointsOf, withoutBackground, type Points } from "../lib/drawnImage";
import { GIF_BYTES, isGif, readGif } from "../lib/gif";
import { asPng, MAX_BYTES, MAX_SIDE } from "../lib/image";
import { withCount } from "../lib/loops";
import type { Drawing, Rect } from "../lib/pixels";
import { canCut, grain, guessCuts, hasSomething, inPoses, partsOf, smaller, timesOf, words, type Cuts } from "../lib/strip";
import { t } from "../i18n";
import ErrorBox from "./ErrorBox";
import { Between, doing, type Moving, type Strip } from "./MoveTools";
import { Playing, scaleFor } from "./PixelEditor";
import { useModal } from "./useModal";

interface Props extends Moving {
  file: File;
  strip: Strip;
  /** The drawing takes as many poses as there are in what is brought, up to these. */
  grow?: number;
  /** How long each pose is seen, when what was brought says it. */
  onTimes?: (ms: number[], these: number[]) => void;
  onUse: (d: Drawing) => void;
  onClose: () => void;
}

/** What has been picked: an image to be cut, or a GIF, that has its pictures apart. */
interface Opened {
  w: number;
  h: number;
  image: { url: string; from: HTMLCanvasElement; points: Points } | null;
  gif: { pictures: ImageData[]; ms: number[] } | null;
}

/** Room for the image and for how it ends up, in screen pixels. */
const ROOM: [number, number] = [520, 300];
const SEEN: [number, number] = [212, 136];

function canvasOf(w: number, h: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [w, h];
  const g = canvas.getContext("2d");
  if (!g) throw { code: "drawing_image_bad", detail: "canvas" };
  return [canvas, g];
}

async function open(file: File): Promise<Opened> {
  if (isGif(new Uint8Array(await file.slice(0, 6).arrayBuffer()))) {
    // No more of it than what says that it is too big.
    const { w, h, pictures } = readGif(new Uint8Array(await file.slice(0, GIF_BYTES + 1).arrayBuffer()));
    if (pictures.length > 1) {
      const k = grain(pictures.map((p) => ({ w, h, px: words(p.rgba) })));
      return { w: w / k, h: h / k, image: null, gif: { pictures: pictures.map((p) => new ImageData(smaller(p.rgba, w, h, k), w / k, h / k)), ms: pictures.map((p) => p.ms) } };
    }
  }
  const bad = { code: "drawing_image_bad", detail: file.name };
  const url = await asPng(file, { big: "drawing_image_big", bad: "drawing_image_bad" });
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(bad);
    img.src = url;
  });
  const [w, h] = [img.naturalWidth, img.naturalHeight];
  if (w > MAX_SIDE || h > MAX_SIDE) throw { code: "drawing_image_big", detail: `${w}×${h}` };
  const [from, g] = canvasOf(w, h);
  g.drawImage(img, 0, 0);
  const all = g.getImageData(0, 0, w, h).data;
  const k = grain([{ w, h, px: words(all) }]);
  if (k === 1) return { w, h, image: { url, from, points: withoutBackground(pointsOf(all, w, h), 1) }, gif: null };
  const [less, on] = canvasOf(w / k, h / k);
  const drawn = smaller(all, w, h, k);
  on.putImageData(new ImageData(drawn, w / k, h / k), 0, 0);
  return { w: w / k, h: h / k, image: { url: less.toDataURL("image/png"), from: less, points: withoutBackground(pointsOf(drawn, w / k, h / k), 1) }, gif: null };
}

/** The ones that go in the poses, one under another in an image that the core can take. */
function column({ w, h, image, gif }: Opened, parts: Rect[], these: number[]): string {
  const [pw, ph] = image ? [parts[0].w, parts[0].h] : [w, h];
  for (let scale = Math.min(1, MAX_SIDE / pw, MAX_SIDE / (ph * these.length)); ; scale /= 1.5) {
    const [cw, ch] = [pw, ph].map((n) => Math.max(1, Math.floor(n * scale)));
    const [canvas, g] = canvasOf(cw, ch * these.length);
    g.imageSmoothingEnabled = scale < 1;
    g.imageSmoothingQuality = "high";
    these.forEach((part, n) => {
      if (image) return g.drawImage(image.from, parts[part].x, parts[part].y, pw, ph, 0, n * ch, cw, ch);
      const [one, on] = canvasOf(w, h);
      on.putImageData(gif!.pictures[part], 0, 0);
      g.drawImage(one, 0, n * ch, cw, ch);
    });
    const png = canvas.toDataURL("image/png");
    // Four letters for every three bytes.
    if ((png.length * 3) / 4 <= MAX_BYTES) return png;
  }
}

/** «Traer una animación»: how an image with several poses is cut, or a GIF, and how it ends up in the drawing. */
export default function StripAsk({ now: was, these: had, names, moves, look, behind, file, strip, grow, onTimes, onUse, onClose }: Props) {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [cuts, setCuts] = useState<Cuts>({ columns: 1, rows: 1 });
  /** The ones the person does not want. */
  const [out, setOut] = useState<number[]>([]);
  /** How it ends up with `of`: with others it is still being looked at. */
  const [made, setMade] = useState<{ drawing: Drawing; notes: string[]; of: number[] } | null>(null);
  const [error, setError] = useState<unknown>(null);
  const back = useModal(onClose);

  useEffect(() => {
    let live = true;
    open(file)
      .then((o) => {
        if (!live) return;
        if (o.image) setCuts(guessCuts(o.image.points, was, had.length));
        setOpened(o);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [file]);

  const parts = useMemo(() => (opened?.image ? partsOf(opened.w, opened.h, cuts) : []), [opened, cuts]);
  /** The ones where there is something to bring. */
  const there = useMemo(() => {
    if (!opened) return [];
    if (opened.gif) return opened.gif.pictures.map((_, n) => n);
    return parts.flatMap((r, n) => (hasSomething(opened.image!.points, r) ? [n] : []));
  }, [opened, parts]);
  const kept = useMemo(() => there.filter((n) => !out.includes(n)), [there, out]);
  const most = grow ? Math.min(grow, Math.max(1, kept.length)) : had.length;
  const now = useMemo(() => (grow ? withCount(was, most) : was), [was, grow, most]);
  const these = useMemo(() => (grow ? Array.from({ length: most }, (_, n) => n) : had), [had, grow, most]);

  // How it ends up is what the core makes of it, with its size and its colours.
  useEffect(() => {
    if (!opened || kept.length === 0) return setMade(null);
    let live = true;
    const get = async () => strip(now, these, column(opened, parts, inPoses(kept, most)));
    get()
      .then((got) => {
        if (!live) return;
        setMade({ ...got, of: kept });
        setError(null);
      })
      .catch((e) => {
        if (!live) return;
        setMade(null);
        setError(e);
      });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [opened, kept]);

  const ms = opened?.gif && kept.length > 0 ? timesOf(kept.map((n) => opened.gif!.ms[n]), most) : null;
  const move = useMemo(
    () => (ms && onTimes ? { name: "", steps: these.map((pose, n) => ({ pose, ms: ms[n] })) } : doing(grow ? [] : moves, these)),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [ms?.join(), moves, these],
  );
  const still = kept.length < 2;
  const cut = (next: Cuts) => {
    setOut([]);
    setCuts(next);
  };
  const counter = (side: keyof Cuts) => {
    const points = side === "columns" ? opened!.w : opened!.h;
    const step = (by: number, sign: string, name: string) => (
      <button aria-label={t(name)} title={t(name)} disabled={!canCut(points, cuts[side] + by)} onClick={() => cut({ ...cuts, [side]: cuts[side] + by })}>
        {sign}
      </button>
    );
    return (
      <div className="row seg" role="group" aria-label={t(`draw.strip.${side}`)} data-side={side}>
        <span>{t(`draw.strip.${side}`)}</span>
        {step(-1, "−", "draw.strip.less")}
        <strong aria-live="polite">{cuts[side]}</strong>
        {step(1, "＋", "draw.strip.more")}
      </div>
    );
  };
  const scale = opened ? scaleFor({ width: opened.w, height: opened.h }, ROOM) : 1;
  const said = !opened || error ? [] : [...(still ? [t("draw.strip.still")] : kept.length === most ? [] : [t(kept.length > most ? "draw.strip.tooMany" : "draw.strip.tooFew", { n: kept.length, most })]), ...(made?.notes ?? [])];

  return createPortal(
    <div className="modal-back" ref={back} data-browse onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={opened?.image ? "modal strip-ask" : "modal strip-ask gif"} role="dialog" aria-modal="true" aria-label={t("draw.strip.open")} tabIndex={-1}>
        <header>
          <h2>{t(!opened ? "draw.strip.open" : opened.gif ? "draw.strip.askGif" : "draw.strip.ask")}</h2>
          <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
            ✕
          </button>
        </header>
        {!opened && !error && <p className="muted">{t("draw.strip.loading")}</p>}
        {opened && (
          <div className="strip-both">
            {opened.image && (
              <div className="strip-cuts">
                <p className="muted small">{t("draw.strip.help")}</p>
                <div className="strip-sheet" style={{ width: opened.w * scale, height: opened.h * scale }}>
                  <img className={scale < 1 ? "" : "pixel"} src={opened.image.url} alt="" />
                  {parts.map((r, n) => {
                    const place = { left: r.x * scale, top: r.y * scale, width: r.w * scale, height: r.h * scale };
                    if (!there.includes(n)) return <i key={n} style={place} />;
                    const [on, name] = [kept.includes(n), there.indexOf(n) + 1];
                    return (
                      <button key={n} className={on ? "" : "out"} style={place} aria-pressed={on} aria-label={t(on ? "draw.strip.part" : "draw.strip.partOut", { n: name })} data-part={n} onClick={() => setOut(on ? [...out, n] : out.filter((x) => x !== n))}>
                        {on && <b>{kept.indexOf(n) + 1}</b>}
                      </button>
                    );
                  })}
                </div>
                <div className="strip-counters">
                  {counter("columns")}
                  {counter("rows")}
                </div>
              </div>
            )}
            <div className="strip-result">
              <h4>{t("draw.strip.result")}</h4>
              <div className="pixels-seen" style={{ background: behind }}>
                {made && <Playing drawing={made.drawing} move={move} look={look} scale={scaleFor(now, SEEN)} />}
              </div>
              {said.map((x) => (
                <p key={x} className="muted small">
                  {x}
                </p>
              ))}
              <Between move={move} these={these} names={names} />
            </div>
          </div>
        )}
        <ErrorBox error={error} />
        {opened && !still && had.some((n) => was.poses[n].some((c) => c !== 0)) && <p className="draw-note small">{t(grow ? "draw.strip.replacesAll" : "draw.strip.replaces", { n: most })}</p>}
        <footer>
          <button className="ghost" onClick={onClose}>
            {t("common.cancel")}
          </button>
          <button
            className="primary"
            id="strip-use"
            disabled={made?.of !== kept || still}
            onClick={() => {
              if (!made) return;
              if (ms) onTimes?.(ms, these);
              onUse(made.drawing);
            }}
          >
            {t("draw.strip.use")}
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
