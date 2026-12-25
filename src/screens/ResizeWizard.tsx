import { Fragment, useEffect, useState, type PointerEvent } from "react";
import { api, type Cut, type MapEntry, type MapView, type Resize, type ResizePlan, type Side } from "../lib/api";
import { fitsGame } from "../lib/mapNames";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { placeName } from "../lib/places";
import { t } from "../i18n";
import { quoted } from "../lib/format";

interface Props {
  root: string;
  /** The map whose size changes. */
  view: MapView;
  maps: MapEntry[];
  onClose: () => void;
  /** The map has another size now: what is on screen has to be read again. */
  onResized: () => void;
  /** Closes the wizard and opens the brush, to paint what was added. */
  onPaint: () => void;
}

const SIDES: Side[] = ["up", "left", "right", "down"];
const NONE: Resize = { up: 0, down: 0, left: 0, right: 0 };
const same = (a: Resize, b: Resize) => SIDES.every((s) => a[s] === b[s]);
const upright = (s: Side) => s === "up" || s === "down";

/** The part of the picture that is shown, in tiles from the map's corner, and the size of a tile on screen. */
interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
  px: number;
}

/** Room for the map as it is and as it will be, with some air around to pull the edges out. */
function boxOf(view: MapView, c: Resize, still: boolean): Box {
  const air = still ? 1 : Math.max(3, Math.min(5, Math.round(Math.max(view.width, view.height) / 5)));
  const [x, y] = [Math.min(0, -c.left) - air, Math.min(0, -c.up) - air];
  const [w, h] = [Math.max(0, c.right) + view.width + air - x, Math.max(0, c.down) + view.height + air - y];
  // Low enough for the two buttons under it to be in sight.
  const tall = Math.max(150, Math.min(340, window.innerHeight - 490));
  return { x, y, w, h, px: still ? Math.min(16, 500 / w, 170 / h) : Math.min(32, 500 / w, tall / h) };
}

/**
 * `c` with the change of one side kept within what can be done: the map keeps
 * at least one tile, the game can hold it and, while an edge is being pulled,
 * it stays inside the picture.
 */
function limited(view: MapView, c: Resize, side: Side, box?: Box): Resize {
  const [length, across, other] = upright(side)
    ? [view.height, view.width + c.left + c.right, side === "up" ? c.down : c.up]
    : [view.width, view.height + c.up + c.down, side === "left" ? c.right : c.left];
  const least = 1 - length - other;
  let n = Math.max(c[side], least);
  if (box) n = Math.min(n, { up: -box.y, left: -box.x, down: box.y + box.h - view.height, right: box.x + box.w - view.width }[side]);
  const fits = (n: number) => (upright(side) ? fitsGame(across, length + other + n) : fitsGame(length + other + n, across));
  while (n > least && n > 0 && !fits(n)) n--;
  return { ...c, [side]: n };
}

/** «2 filas más», «1 columna menos»… */
function amount(side: Side, n: number): string {
  const what = upright(side) ? "row" : "col";
  const many = Math.abs(n) === 1 ? "" : "s";
  return t(`resizeWizard.${what}${many}${n > 0 ? "More" : "Less"}`, { n: Math.abs(n) });
}

/** The map with its new outline: green is added, red is cut. The edges can be pulled, unless it is only shown (no `onChange`). */
function Stage({ view, change, plan, onChange }: { view: MapView; change: Resize; plan: ResizePlan | null; onChange?: (c: Resize) => void }) {
  // While an edge is pulled the picture keeps still, so the edge stays under the pointer.
  const [held, setHeld] = useState<{ side: Side; from: Resize; at: number; box: Box } | null>(null);
  const box = held?.box ?? boxOf(view, change, !onChange);
  const px = box.px;
  const [width, height] = [view.width + change.left + change.right, view.height + change.up + change.down];
  const at = (x: number, y: number, w: number, h: number) => ({ left: (x - box.x) * px, top: (y - box.y) * px, width: w * px, height: h * px });
  // What is left of the map as it was, in its own tiles.
  const [keepX, keepY] = [Math.max(0, -change.left), Math.max(0, -change.up)];
  const [keepW, keepH] = [Math.min(view.width, view.width + change.right) - keepX, Math.min(view.height, view.height + change.down) - keepY];

  const pull = (e: PointerEvent) => {
    if (!held || !onChange) return;
    const moved = Math.round(((upright(held.side) ? e.clientY : e.clientX) - held.at) / px);
    const grow = held.side === "down" || held.side === "right" ? moved : -moved;
    const next = limited(view, { ...held.from, [held.side]: held.from[held.side] + grow }, held.side, held.box);
    if (!same(next, change)) onChange(next);
  };

  const what = (c: Cut) => {
    if (c.kind.startsWith("own_")) return t(`cosas.cut.${c.kind}`);
    return c.kind === "scene" ? t("project.autoHere", { name: c.name }) : c.name || t(`resizeWizard.mark.${c.kind}`);
  };
  const mark = (c: Cut, i: number, kind: string) => (
    <i
      key={`${kind}${i}`}
      className={`cut-mark ${kind}`}
      title={what(c)}
      style={{ left: (c.x - box.x + 0.5) * px, top: (c.y - box.y + 0.5) * px }}
    />
  );

  return (
    <div className="resize-stage" style={{ width: box.w * px, height: box.h * px }}>
      <div className="resize-new" style={at(-change.left, -change.up, width, height)} />
      <div className="resize-old" style={at(0, 0, view.width, view.height)}>
        <img className="pixel" src={view.imagen} alt={view.name} draggable={false} />
        <div className="resize-keep" style={{ left: keepX * px, top: keepY * px, width: Math.max(0, keepW) * px, height: Math.max(0, keepH) * px }} />
      </div>
      <div className="resize-frame" style={at(-change.left, -change.up, width, height)} />
      {plan?.removed.map((c, i) => mark(c, i, "thing"))}
      {plan?.people.map((c, i) => mark(c, i, "person"))}
      {(onChange ? SIDES : []).map((s) => {
        const [midX, midY] = [(-change.left + width / 2 - box.x) * px, (-change.up + height / 2 - box.y) * px];
        const style = {
          up: { left: midX, top: (-change.up - box.y) * px },
          down: { left: midX, top: (-change.up + height - box.y) * px },
          left: { left: (-change.left - box.x) * px, top: midY },
          right: { left: (-change.left + width - box.x) * px, top: midY },
        }[s];
        return (
          <button
            key={s}
            className={`edge ${s} ${held?.side === s ? "held" : ""}`}
            style={style}
            title={t(`resizeWizard.pull.${s}`)}
            aria-label={t(`resizeWizard.pull.${s}`)}
            onPointerDown={(e) => {
              e.currentTarget.setPointerCapture(e.pointerId);
              setHeld({ side: s, from: change, at: upright(s) ? e.clientY : e.clientX, box });
            }}
            onPointerMove={pull}
            onPointerUp={() => setHeld(null)}
            onPointerCancel={() => setHeld(null)}
          />
        );
      })}
    </div>
  );
}

/** «Cambiar tamaño»: pull the edges of the map, see what it does, confirm. */
export default function ResizeWizard({ root, view, maps, onClose, onResized, onPaint }: Props) {
  const [step, setStep] = useState(0);
  const [change, setChange] = useState<Resize>(NONE);
  const [planned, setPlanned] = useState<{ change: Resize; plan: ResizePlan } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ plan: ResizePlan; grew: boolean } | null>(null);
  // The map as it was when the wizard opened: behind it, the screen draws the new one.
  const [before] = useState(view);

  const touched = !same(change, NONE);

  // What the change does to what stands on the map, asked a moment after the last move.
  useEffect(() => {
    if (!touched || done) return;
    let alive = true;
    const timer = setTimeout(() => {
      api
        .resizePlan(root, before.name, change)
        .then((plan) => alive && setPlanned({ change, plan }))
        .catch((e) => alive && setError(e));
    }, 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [root, before.name, change, touched, done]);

  const shown = touched ? (planned?.plan ?? null) : null;
  const plan = planned && same(planned.change, change) ? planned.plan : null;
  const [width, height] = [before.width + change.left + change.right, before.height + change.up + change.down];
  const grows = SIDES.some((s) => change[s] > 0);
  const layout = maps.find((m) => m.name === before.name)?.layout;
  const shared = layout ? maps.filter((m) => m.layout === layout && m.name !== before.name).length : 0;

  const move = (side: Side, by: number) => limited(before, { ...change, [side]: change[side] + by }, side);
  const can = (side: Side, by: number) => !same(move(side, by), change);
  // The «+» of a side that could still grow in the picture but not in the game.
  const full = SIDES.some((s) => !can(s, 1));

  const apply = async () => {
    setBusy(true);
    setError(null);
    try {
      const result = await api.resize(root, before.name, change);
      setDone({ plan: result, grew: grows });
      onResized();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const count = (list: Cut[], kind: Cut["kind"]) => list.filter((c) => c.kind === kind).length;
  const several = (key: string, n: number) => (n === 0 ? [] : [t(`resizeWizard.${key}${n === 1 ? "" : "s"}`, { n })]);
  const listed = (parts: string[]) => (parts.length > 1 ? `${parts.slice(0, -1).join(", ")} ${t("resizeWizard.and")} ${parts[parts.length - 1]}` : (parts[0] ?? ""));

  if (done) {
    return (
      <Wizard
        guide="map"
        title={t("resizeWizard.title")}
        step={null}
        total={2}
        onClose={onClose}
        footer={
          <>
            <button className={done.grew ? "ghost" : "primary"} onClick={onClose}>
              {t("doorWizard.finish")}
            </button>
            {done.grew && (
              <button className="primary" onClick={onPaint}>
                🖌 {t("resizeWizard.paintIt")}
              </button>
            )}
          </>
        }
      >
        <div className="banner ok">{t("resizeWizard.done", { map: placeName(before.name), w: done.plan.width, h: done.plan.height })}</div>
        <p>{t(done.grew ? "resizeWizard.doneNew" : "resizeWizard.doneCut")}</p>
      </Wizard>
    );
  }

  const side = (s: Side) => (
    <div key={s} className={`resize-side ${s}`}>
      <span className="muted small">{t(`mapTools.${s}`)}</span>
      <div>
        <button className="small" onClick={() => setChange(move(s, -1))} disabled={!can(s, -1)} title={t(`resizeWizard.cut.${s}`)} aria-label={t(`resizeWizard.cut.${s}`)}>
          −
        </button>
        <strong className={change[s] > 0 ? "more" : change[s] < 0 ? "less" : "muted"}>{change[s] > 0 ? `+${change[s]}` : change[s]}</strong>
        <button className="small" onClick={() => setChange(move(s, 1))} disabled={!can(s, 1)} title={t(`resizeWizard.add.${s}`)} aria-label={t(`resizeWizard.add.${s}`)}>
          +
        </button>
      </div>
    </div>
  );

  const people = shown?.people ?? [];
  const mine = people.filter((c) => c.kind === "person").map((c) => quoted(c.name));
  const scenes = people.filter((c) => c.kind === "scene").map((c) => quoted(c.name));
  const own = people.filter((c) => c.kind.startsWith("own_")).map((c) => t("cosas.nameAt", { name: t(`cosas.cut.${c.kind}`), x: c.x, y: c.y }));
  const theirs = count(people, "game_person");
  const removed = plan?.removed ?? [];
  const what = listed([...several("door", count(removed, "door")), ...several("sign", count(removed, "sign")), ...several("trigger", count(removed, "trigger"))]);

  return (
    <Wizard
      guide="map"
      title={t("resizeWizard.title")}
      step={step}
      total={2}
      wide
      onClose={onClose}
      onBack={step > 0 ? () => setStep(0) : undefined}
      onNext={step === 0 ? () => setStep(1) : apply}
      nextLabel={step === 1 ? t("resizeWizard.apply") : undefined}
      nextDisabled={!plan || plan.blocked !== null}
      busy={busy}
    >
      {step === 0 && (
        <>
          <h3>{t("resizeWizard.ask", { map: placeName(before.name) })}</h3>
          <p className="muted small">{t("resizeWizard.help")}</p>
          <div className="row resize-size">
            <span>
              {t("resizeWizard.sizeNow", { w: before.width, h: before.height })} {touched && <strong>{t("resizeWizard.sizeNext", { w: width, h: height })}</strong>}
            </span>
            {touched && (
              <button className="small ghost" onClick={() => setChange(NONE)}>
                {t("resizeWizard.reset")}
              </button>
            )}
          </div>
          <div className="resize-grid">
            {SIDES.map(side)}
            <div className="resize-middle">
              <Stage view={before} change={change} plan={shown} onChange={setChange} />
            </div>
          </div>
          {full && <p className="muted small">{t("resizeWizard.limit")}</p>}
          {mine.length > 0 && <div className="banner error">{t(mine.length === 1 ? "resizeWizard.personBlock" : "resizeWizard.peopleBlock", { who: listed(mine) })}</div>}
          {scenes.length > 0 && <div className="banner error">{t(scenes.length === 1 ? "resizeWizard.sceneBlock" : "resizeWizard.scenesBlock", { who: listed(scenes) })}</div>}
          {own.length > 0 && <div className="banner error">{t(own.length === 1 ? "cosas.cut.one" : "cosas.cut.many", { what: listed(own) })}</div>}
          {theirs > 0 && <div className="banner error">{t(theirs === 1 ? "resizeWizard.gamePersonBlock" : "resizeWizard.gamePeopleBlock", { n: theirs })}</div>}
          {shown?.blocked === "too_big" && <div className="banner error">{t("resizeWizard.tooBig")}</div>}
          {shown?.blocked === "dive" && <div className="banner error">{t("resizeWizard.dive")}</div>}
          {shown?.blocked === "start" && <div className="banner error">{t("resizeWizard.startBlock")}</div>}
        </>
      )}

      {step === 1 && plan && (
        <>
          <h3>{t("resizeWizard.summary", { map: placeName(before.name) })}</h3>
          <dl className="summary">
            <dt>{t("resizeWizard.sumSize")}</dt>
            <dd>{t("resizeWizard.sumSizeValue", { w: before.width, h: before.height, nw: plan.width, nh: plan.height })}</dd>
            {SIDES.filter((s) => change[s] !== 0).map((s) => (
              <Fragment key={s}>
                <dt>{t(`mapTools.${s}`)}</dt>
                <dd>{amount(s, change[s])}</dd>
              </Fragment>
            ))}
          </dl>
          <div className="resize-middle still">
            <Stage view={before} change={change} plan={plan} />
          </div>
          <p className="muted small">
            {t("resizeWizard.stays")} {grows && t("resizeWizard.newGround")}
          </p>
          {what && <div className="banner warn">{t("resizeWizard.removes", { what })}</div>}
          {shared > 0 && <div className="banner info">{t(shared === 1 ? "resizeWizard.sharedOne" : "resizeWizard.shared", { n: shared })}</div>}
          {plan.moves_original && <div className="banner warn">{t("resizeWizard.movesOriginal")}</div>}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
