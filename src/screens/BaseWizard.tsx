import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api, type GameData, type MapView } from "../lib/api";
import {
  anyChanged,
  anyLeft,
  changedTexts,
  isChanged,
  isThing,
  merged,
  short,
  usesText,
  whenText,
  type BaseChange,
  type BaseLine,
  type BasePerson,
  type BasePlace,
  type BaseScene,
  type BaseSign,
  type Fight,
  type From,
  type Way,
} from "../lib/base";
import type { Dir, Npc } from "../scene/model";
import { confirmAsk } from "../lib/ask";
import { enterPicks, finder } from "../lib/search";
import { ground } from "../lib/tiles";
import { placeName } from "../lib/places";
import BaseTalk, { sharedText, useBaseText } from "../components/BaseTalk";
import ErrorBox from "../components/ErrorBox";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import { t } from "../i18n";
import { quoted } from "../lib/format";

interface Props {
  root: string;
  map: string;
  data: GameData;
  /** Pictures of the people, by sprite. */
  pictures: Record<string, string>;
  /** The people of the project's own in this place. */
  own: Npc[];
  onClose: () => void;
  /** Something of the place is not as it was. */
  onChanged: () => void;
  /** Somebody of the game is one of the project's own from now on, or is one already: on with the usual steps. */
  onOwn: (npc: string) => void;
  /** To look at who somebody fights with. */
  onFight: (trainer: string) => void;
  /** To draw somebody new without leaving: `made` is told who. Nothing if this project takes nobody new. */
  onDraw?: (made: (id: string) => void) => void;
}

/** What is on screen: everything there is, one of them, or something of one of them to change. */
type At =
  | { on: "list" }
  | { on: "empty" }
  | { on: "restore" }
  | { on: "who"; who: Who }
  | { on: "text"; who: Who; line: string }
  | { on: "look" | "stance" | "spot" | "take" | "gone"; who: Who };
/** How what they say starts. */
const FROM: Record<Who["kind"], From> = { person: "talk", sign: "read", scene: "scene" };
type Who = { kind: "person"; n: number } | { kind: "sign" | "scene"; id: string };

const WAYS: Way[] = ["still", "look_around", "wander", "sides", "upright"];
const DIRS: Dir[] = ["up", "left", "right", "down"];
const ARROWS: Record<Dir, string> = { up: "↑", left: "←", right: "→", down: "↓" };
const THINGS: Record<string, string> = { item: "🎒", obstacle: "🪨", plant: "🌱" };
const NAME_MAX = 30;

/** «Lo que ya hay aquí»: the people the game has in a place, what they say, its signs and what starts by itself. */
export default function BaseWizard({ root, map, data, pictures, own, onClose, onChanged, onOwn, onFight, onDraw }: Props) {
  const [view, setView] = useState<MapView | null>(null);
  const [place, setPlace] = useState<BasePlace | null>(null);
  const [at, setAt] = useState<At>({ on: "list" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  /** What has just been done, to be said once. */
  const [told, setTold] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    Promise.all([api.basePlace(root, map), api.viewMap(root, map)])
      .then(([p, v]) => {
        if (!live) return;
        setPlace(p);
        setView(v);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map]);

  const item = (id: string) => data.items.find((i) => i.id === id)?.name ?? t("base.someItem");
  const looks = useMemo(() => new Map(data.sprites.map((s) => [s.id, s.name])), [data.sprites]);
  const called = (p: BasePerson) => {
    if (p.kind === "item" && p.gives.length > 0) return item(p.gives[0]);
    return p.uses.includes("look") ? t("base.someone") : (looks.get(p.sprite) ?? t("base.someone"));
  };

  const go = (next: At) => {
    // What was asked for is being done: it ends where it can be seen, and not in the middle of something else.
    if (busy) return;
    setError(null);
    setTold(null);
    setAt(next);
  };
  /** Does it, reads the place again and goes back to where it can be seen. */
  const run = async (job: () => Promise<unknown>, then: At, say: string) => {
    if (busy) return;
    setBusy(true);
    setTold(null);
    setError(null);
    try {
      await job();
      setPlace(await api.basePlace(root, map));
      onChanged();
      setAt(then);
      setTold(say);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t("base.title", { place: placeName(map) });

  if (!place || !view) {
    return (
      <Wizard guide="theirs" title={title} step={null} total={0} onClose={onClose} footer={<button onClick={onClose}>{t("wild.close")}</button>}>
        {!error && <p className="muted">{t("newMap.loading")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const who = "who" in at ? at.who : null;
  const person = who?.kind === "person" ? place.people.find((p) => p.n === who.n) : undefined;
  const sign = who?.kind === "sign" ? place.signs.find((s) => s.id === who.id) : undefined;
  const scene = who?.kind === "scene" ? place.scenes.find((s) => s.id === who.id) : undefined;
  const save = (p: BasePerson, more: Partial<BaseChange>, say: string) =>
    run(() => api.basePerson(root, map, p.n, merged(p, more)), { on: "who", who: { kind: "person", n: p.n } }, say);
  const shared = { root, map, title, busy, error, onClose };

  if (at.on === "text" && who) {
    const lines = (person ?? sign ?? scene)?.says ?? [];
    const line = lines.find((l) => l.id === at.line);
    // One that has nothing else to choose from goes back to the list.
    const back: At = { on: "who", who };
    if (line?.text) {
      return (
        <TextStep
          {...shared}
          key={line.id}
          line={line}
          item={item}
          from={FROM[who.kind]}
          onBack={() => go(back)}
          onSave={(text) => run(() => api.baseSay(root, line.id, text), back, t(text === null ? "base.text.back" : "base.saved"))}
        />
      );
    }
  }
  if (person && at.on === "look")
    return <LookStep {...shared} person={person} data={data} pictures={pictures} onDraw={onDraw} onBack={() => go({ on: "who", who: at.who })} onSave={(sprite) => save(person, { sprite }, t("base.saved"))} />;
  if (person && at.on === "stance")
    return <StanceStep {...shared} person={person} onBack={() => go({ on: "who", who: at.who })} onSave={(way, facing) => save(person, { way, facing }, t("base.saved"))} />;
  if (person && at.on === "spot") {
    const there = [
      ...place.people.filter((p) => p.n !== person.n && !p.change.gone).map((p) => ({ x: p.x, y: p.y, title: called(p), image: pictures[p.sprite] })),
      ...own.map((n) => ({ x: n.x, y: n.y, title: n.name?.trim() || n.id, image: pictures[n.sprite] })),
    ];
    return <SpotStep {...shared} person={person} view={view} there={there} figure={pictures[person.sprite]} onBack={() => go({ on: "who", who: at.who })} onSave={(cell) => save(person, { at: cell }, t("base.saved"))} />;
  }
  if (person && at.on === "take") {
    const take = async (name: string) => {
      setBusy(true);
      setError(null);
      try {
        const npc = await api.baseTake(root, map, person.n, name);
        onChanged();
        onOwn(npc.id);
      } catch (e) {
        setError(e);
        setBusy(false);
      }
    };
    return <TakeStep {...shared} person={person} looks={looks.has(person.sprite)} figure={pictures[person.sprite]} onBack={() => go({ on: "who", who: at.who })} onSave={take} />;
  }
  if (person && at.on === "gone") {
    return (
      <Wizard guide="theirs" {...shared} step={1} total={2} onBack={() => go({ on: "who", who: at.who })} onNext={() => save(person, { gone: true }, t("base.goneDone"))} nextLabel={t("base.gone.do")}>
        <h3>{t(isThing(person) ? "base.gone.askThing" : "base.gone.ask")}</h3>
        <p>{t("base.gone.help")}</p>
        <Uses uses={person.uses} />
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const back = (
    <button className="ghost" id="base-back" onClick={() => go({ on: "list" })} disabled={busy}>
      {t("wizard.back")}
    </button>
  );
  const close = (
    <button className="primary" onClick={onClose} disabled={busy}>
      {t("wild.close")}
    </button>
  );
  const said = (
    <>
      {told && <div className="banner ok">{told}</div>}
      <ErrorBox error={error} />
    </>
  );
  const texts = (who: Who, says: BaseLine[]) => <Texts says={says} item={item} from={FROM[who.kind]} onOpen={(line) => go({ on: "text", who, line })} />;

  if (person) {
    const instead = person.instead;
    const change = person.change;
    const same: At = { on: "who", who: { kind: "person", n: person.n } };
    return (
      <Wizard
        guide="theirs"
        title={title}
        step={null}
        page="who"
        total={0}
        wide
        onClose={onClose}
        busy={busy}
        footer={
          <>
            {back}
            {close}
          </>
        }
      >
        <div className="base-who">
          {pictures[person.sprite] && <img className="pixel" src={pictures[person.sprite]} alt="" />}
          <div>
            <h3>{called(person)}</h3>
            <p className="muted small">{t("base.where", { x: person.x, y: person.y })}</p>
          </div>
        </div>
        {said}
        {instead !== null ? (
          <>
            <p>{t("base.instead.is", { name: instead })}</p>
            <div className="choices one">
              <Card id="own" icon="✎" name={t("base.instead.open", { name: instead })} now={t("base.instead.openHelp")} onClick={() => change.instead && onOwn(change.instead)} />
              <Card
                id="give-back"
                icon="↩"
                name={t("base.instead.back")}
                now={t("base.instead.backHelp", { name: instead })}
                onClick={() => void insteadOf(instead, () => run(() => api.baseGiveBack(root, map, person.n), same, t("base.backDone")))}
              />
            </div>
          </>
        ) : change.gone ? (
          <>
            <p>{t(isThing(person) ? "base.gone.isThing" : "base.gone.is")}</p>
            <div className="choices one">
              <Card id="back" icon="↩" name={t("base.gone.back")} now={t("base.gone.backHelp")} onClick={() => save(person, { gone: false }, t("base.backDone"))} />
              {!isThing(person) && <Card id="take" icon="✨" name={t("base.part.take")} now={t("base.part.takeHelp")} onClick={() => go({ on: "take", who: same.who })} />}
            </div>
          </>
        ) : (
          <>
            <Uses uses={person.uses} />
            {person.says.length > 0 && (
              <>
                <h4>{t("base.part.says")}</h4>
                {texts(same.who, person.says)}
              </>
            )}
            <Fights fights={person.fights} item={item} onFight={onFight} />
            <h4>{t("base.askWhat")}</h4>
            <div className="choices">
              {!person.uses.includes("look") && <Card id="look" icon="🧍" name={t("base.part.look")} now={now(called(person), !!change.sprite)} onClick={() => go({ on: "look", who: same.who })} />}
              {person.movable && !isThing(person) && (
                <Card id="stance" icon="🧭" name={t("base.part.stance")} now={now(stanceText(person), !!(change.way || change.facing))} onClick={() => go({ on: "stance", who: same.who })} />
              )}
              {person.movable && <Card id="spot" icon="📍" name={t("base.part.spot")} now={now(t("base.spotNow", { x: person.x, y: person.y }), !!change.at)} onClick={() => go({ on: "spot", who: same.who })} />}
              {!isThing(person) && <Card id="take" icon="✨" name={t("base.part.take")} now={t("base.part.takeHelp")} onClick={() => go({ on: "take", who: same.who })} />}
              <Card id="gone" icon="✕" name={t("base.part.gone")} now={t("base.part.goneHelp")} onClick={() => go({ on: "gone", who: same.who })} />
              {isChanged({ change, says: [] }) && (
                <Card id="original" icon="↩" name={t("base.part.original")} now={t("base.part.originalHelp")} onClick={() => run(() => api.basePerson(root, map, person.n, null), same, t("base.backDone"))} />
              )}
            </div>
            {!person.movable && <p className="muted small">{t("base.notMovable")}</p>}
          </>
        )}
      </Wizard>
    );
  }

  if (sign || scene) {
    const it = (sign ?? scene) as BaseSign | BaseScene;
    const kind = sign ? (sign.hidden !== null ? "hidden" : "sign") : "scene";
    const same: At = { on: "who", who: { kind: sign ? "sign" : "scene", id: it.id } };
    const about = scene ? sceneText(scene, place, called) : sign?.hidden ? item(sign.hidden) : t("base.where", { x: it.tiles[0]?.x ?? 0, y: it.tiles[0]?.y ?? 0 });
    return (
      <Wizard
        guide="theirs"
        title={title}
        step={null}
        page="who"
        total={0}
        wide
        onClose={onClose}
        busy={busy}
        footer={
          <>
            {back}
            {close}
          </>
        }
      >
        <h3>{t(`base.${kind}.name`)}</h3>
        <p className="muted small">{about}</p>
        {said}
        {it.says.length > 0 && !it.gone && (
          <>
            <h4>{t(sign ? "base.sign.says" : "base.scene.says")}</h4>
            {texts(same.who, it.says)}
          </>
        )}
        {scene && !it.gone && <Fights fights={scene.fights} item={item} onFight={onFight} />}
        <p className="muted small">{t(it.gone ? `base.${kind}.is` : `base.${kind}.help`)}</p>
        <div className="choices one">
          <Card
            id={it.gone ? "back" : "gone"}
            icon={it.gone ? "↩" : "✕"}
            name={t(it.gone ? `base.${kind}.back` : `base.${kind}.gone`)}
            now={t(it.gone ? "base.gone.backHelp" : `base.${kind}.goneHelp`)}
            onClick={() => run(() => api.baseRemove(root, map, it.id, !it.gone), same, t(it.gone ? "base.backDone" : "base.goneDone"))}
          />
        </div>
      </Wizard>
    );
  }

  if (at.on === "empty") return <EmptyStep {...shared} place={place} own={own.length} onBack={() => go({ on: "list" })} onSave={(things) => run(() => api.baseEmpty(root, map, things), { on: "list" }, t("base.empty.done"))} />;

  if (at.on === "restore") {
    const restore = async (texts: boolean) => {
      await api.baseRestore(root, map);
      if (texts) for (const id of changedTexts(place)) await api.baseSay(root, id, null);
    };
    return (
      <RestoreStep {...shared} place={place} onBack={() => go({ on: "list" })} onSave={(texts) => run(() => restore(texts), { on: "list" }, t("base.restore.done"))} />
    );
  }

  const people = place.people.filter((p) => !isThing(p));
  const things = place.people.filter(isThing);
  const signs = place.signs.filter((s) => s.hidden === null);
  const hidden = place.signs.filter((s) => s.hidden !== null);
  const open = (who: Who) => go({ on: "who", who });
  const nothing = place.people.length + place.signs.length + place.scenes.length === 0;
  return (
    <Wizard
      guide="theirs"
      title={title}
      step={null}
      page="list"
      total={0}
      wide="extra"
      onClose={onClose}
      busy={busy}
      footer={
        <>
          {anyLeft(place, true) && (
            <button className="ghost" id="base-empty" onClick={() => go({ on: "empty" })} disabled={busy}>
              🧹 {t("base.empty.open")}
            </button>
          )}
          {(anyChanged(place) || changedTexts(place).length > 0) && (
            <button className="ghost" id="base-restore" onClick={() => go({ on: "restore" })} disabled={busy}>
              ↩ {t("base.restore.open")}
            </button>
          )}
          {close}
        </>
      }
    >
      <p className="muted">{t(nothing ? "base.nothing" : "base.intro")}</p>
      {place.same.length > 0 && <div className="banner warn">{t("base.same", { list: place.same.map(placeName).join("; ") })}</div>}
      {said}
      {!nothing && (
        <div className="base-place">
          <Plan view={view} place={place} pictures={pictures} called={called} onOpen={open} />
          <div className="base-lists">
            <List title={t("base.people")}>
              {people.map((p) => (
                <PersonRow key={p.n} person={p} name={called(p)} picture={pictures[p.sprite]} onOpen={() => open({ kind: "person", n: p.n })} />
              ))}
            </List>
            <List title={t("base.signs")}>
              {signs.map((s) => (
                <Row key={s.id} id={s.id} icon="🪧" name={t("base.sign.name")} line={firstLine(s.says)} gone={s.gone} changed={s.says.some((l) => l.text?.changed)} onOpen={() => open({ kind: "sign", id: s.id })} />
              ))}
            </List>
            <List title={t("base.scenes")}>
              {place.scenes.map((s) => (
                <Row
                  key={s.id}
                  id={s.id}
                  icon="⚡"
                  name={sceneText(s, place, called)}
                  line={firstLine(s.says)}
                  gone={s.gone}
                  changed={s.says.some((l) => l.text?.changed)}
                  onOpen={() => open({ kind: "scene", id: s.id })}
                />
              ))}
            </List>
            <List title={t("base.things")}>
              {things.map((p) => (
                <PersonRow key={p.n} person={p} name={called(p)} picture={pictures[p.sprite]} onOpen={() => open({ kind: "person", n: p.n })} />
              ))}
              {hidden.map((s) => (
                <Row key={s.id} id={s.id} icon="🔎" name={s.hidden ? item(s.hidden) : t("base.hidden.name")} line={t("base.hidden.name")} gone={s.gone} changed={false} onOpen={() => open({ kind: "sign", id: s.id })} />
              ))}
            </List>
          </div>
        </div>
      )}
    </Wizard>
  );
}

/** Somebody of the game comes back in the place of one of the project's own, who goes with everything they say and do: it is asked first, as wherever they can be deleted. */
export async function insteadOf(own: string, back: () => Promise<void>): Promise<void> {
  if (await confirmAsk(t("npc.deleteAsk", { name: own }))) await back();
}

const now = (is: string, changed: boolean) => t(changed ? "base.nowChanged" : "base.nowOriginal", { now: is });

/** How somebody spends the time, in words. */
export function stanceText({ way, facing }: Pick<BasePerson, "way" | "facing">): string {
  if (way === null) return t("base.way.own");
  return way === "still" ? t(`base.stillTo.${facing}`) : t(`base.way.${way}`);
}

/** Where a scene of the game starts and who is in it, in words. */
export function sceneText(scene: BaseScene, place: Pick<BasePlace, "people">, called: (p: BasePerson) => string): string {
  const starts = scene.tiles.length === 0 ? t("base.scene.arriving") : t("base.scene.stepping", { x: scene.tiles[0].x, y: scene.tiles[0].y });
  const who = [...new Set(scene.who.flatMap((n) => place.people.filter((p) => p.n === n)).map(called))];
  return who.length > 0 ? t("base.scene.with", { starts, who: who.join(", ") }) : starts;
}

const firstLine = (says: BaseLine[]) => {
  const first = says.find((l) => l.text && l.text.now !== "")?.text;
  return first ? quoted(short(first.now)) : "";
};

function Uses({ uses }: Pick<BasePerson, "uses">) {
  const said = usesText(uses);
  if (said.length === 0) return null;
  return (
    <div className="banner warn">
      <strong>{t("base.usedTitle")}</strong>
      <ul className="issues">
        {said.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ul>
    </div>
  );
}

function Card({ id, icon, name, now, onClick }: { id: string; icon: string; name: string; now: string; onClick: () => void }) {
  return (
    <button className="choice" data-part={id} onClick={onClick}>
      <strong>
        {icon} {name}
      </strong>
      <small className="muted">{now}</small>
    </button>
  );
}

function List({ title, children }: { title: string; children: ReactNode[] | ReactNode }) {
  const rows = Array.isArray(children) ? children.flat() : [children];
  if (rows.length === 0) return null;
  return (
    <>
      <h4>{title}</h4>
      <ul className="people">{rows}</ul>
    </>
  );
}

interface RowProps {
  id: string;
  icon?: string;
  picture?: string;
  name: string;
  line: string;
  gone: boolean;
  changed: boolean;
  /** Who of the project's own is in their place. */
  instead?: string | null;
  onOpen: () => void;
}

function Row({ id, icon, picture, name, line, gone, changed, instead, onOpen }: RowProps) {
  const mark = instead ? t("base.mark.instead", { name: instead }) : gone ? t("base.mark.gone") : changed ? t("base.mark.changed") : "";
  return (
    <li>
      <button className={gone ? "person base-row gone" : "person base-row"} data-thing={id} onClick={onOpen}>
        {picture ? (
          <span className="person-pic">
            <img className="pixel" src={picture} alt="" />
          </span>
        ) : (
          <span className="auto-pic" aria-hidden>
            {icon}
          </span>
        )}
        <span className="person-text">
          <strong>{name}</strong>
          {line && <span className="muted small">{line}</span>}
        </span>
        {mark && <em className="base-mark">{mark}</em>}
      </button>
    </li>
  );
}

function PersonRow({ person: p, name, picture, onOpen }: { person: BasePerson; name: string; picture?: string; onOpen: () => void }) {
  const line = firstLine(p.says) || (p.fights.length > 0 ? t("base.fights") : p.kind !== "person" ? t(`base.kind.${p.kind}`) : t("base.silent"));
  return <Row id={`p${p.n}`} icon={THINGS[p.kind] ?? "🧍"} picture={picture} name={name} line={line} gone={!!p.change.gone} changed={isChanged(p)} instead={p.instead} onOpen={onOpen} />;
}

/** The map with everybody in their place: a click opens what there is there. */
function Plan({ view, place, pictures, called, onOpen }: { view: MapView; place: BasePlace; pictures: Record<string, string>; called: (p: BasePerson) => string; onOpen: (who: Who) => void }) {
  const box = (x: number, y: number) => ({ left: `${(x / view.width) * 100}%`, top: `${(y / view.height) * 100}%`, width: `${100 / view.width}%`, height: `${100 / view.height}%` });
  const inside = (c: Cell) => c.x >= 0 && c.y >= 0 && c.x < view.width && c.y < view.height;
  return (
    <div className="base-plan">
      <div className="base-stage" style={{ aspectRatio: `${view.width} / ${view.height}`, maxWidth: `${view.width * 32}px` }}>
        <img className="pixel" src={view.imagen} alt={placeName(view.name)} draggable={false} />
        {place.scenes.filter((s) => !s.gone).flatMap((s) => s.tiles.filter(inside).map((c) => <button key={`${s.id}:${c.x},${c.y}`} className="base-spot scene" style={box(c.x, c.y)} title={t("base.scenes")} onClick={() => onOpen({ kind: "scene", id: s.id })} />))}
        {place.signs.filter((s) => !s.gone).flatMap((s) => s.tiles.filter(inside).map((c) => <button key={`${s.id}:${c.x},${c.y}`} className="base-spot sign" style={box(c.x, c.y)} title={t(s.hidden ? "base.hidden.name" : "base.sign.name")} onClick={() => onOpen({ kind: "sign", id: s.id })} />))}
        {place.people.filter((p) => !p.change.gone && inside(p)).map((p) => (
          <button key={p.n} className="base-spot who" style={box(p.x, p.y)} title={called(p)} onClick={() => onOpen({ kind: "person", n: p.n })}>
            {pictures[p.sprite] && <img className="pixel" src={pictures[p.sprite]} alt="" />}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Everything somebody can say, in the order in which it comes. */
function Texts({ says, item, from, onOpen }: { says: BaseLine[]; item: (id: string) => string; from: From; onOpen: (line: string) => void }) {
  return (
    <ol className="base-says">
      {says.map((l, i) => (
        <li key={`${l.id}:${i}`}>
          <button data-text={l.id} disabled={!l.text} onClick={() => onOpen(l.id)}>
            <small className="muted">
              {whenText(l.when, item, from)}
              {sharedText(l) && ` · ${t("base.mark.shared")}`}
              {l.text?.changed && ` · ${t("base.mark.changed")}`}
            </small>
            <span>{l.text ? (l.text.now === "" ? t("base.text.blank") : l.text.now) : t("base.text.pieces")}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}

function Fights({ fights, item, onFight }: { fights: Fight[]; item: (id: string) => string; onFight: (trainer: string) => void }) {
  if (fights.length === 0) return null;
  return (
    <>
      <h4>{t("base.part.fight")}</h4>
      <div className="choices">
        {fights.map((f, i) => (
          <Card
            key={`${f.trainer}:${i}`}
            id={`fight-${i}`}
            icon="⚔️"
            name={t(f.rematch > 0 ? "base.fight.rematch" : "base.fight.first", { n: f.rematch })}
            now={f.when.length > 0 ? whenText(f.when, item) : t("base.fight.help")}
            onClick={() => onFight(f.trainer)}
          />
        ))}
      </div>
    </>
  );
}

interface StepProps {
  title: string;
  busy: boolean;
  error: unknown;
  onClose: () => void;
  onBack: () => void;
}

function TextStep({ root, title, busy, error, onClose, onBack, line, item, from, onSave }: StepProps & { root: string; line: BaseLine; item: (id: string) => string; from: From; onSave: (text: string | null) => void }) {
  const [text, setText] = useState(line.text?.now ?? "");
  const { shown, state } = useBaseText(root, line.id, text);
  return (
    <Wizard
      guide="theirs"
      title={title}
      step={1}
      total={2}
      wide="extra"
      onClose={onClose}
      busy={busy}
      onBack={onBack}
      onNext={() => onSave(text)}
      nextLabel={t("base.save")}
      nextDisabled={state === "wrong" || text.trim() === line.text?.now}
      checking={state === "checking"}
    >
      <h3>{t("base.text.ask")}</h3>
      <BaseTalk line={line} value={text} shown={shown} onChange={setText} item={item} from={from} />
      {line.text?.changed && (
        <div>
          <button id="base-text-original" onClick={() => onSave(null)} disabled={busy}>
            ↩ {t("base.text.original")}
          </button>
        </div>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}

function LookStep({ title, busy, error, onClose, onBack, person, data, pictures, onDraw, onSave }: StepProps & { person: BasePerson; data: GameData; pictures: Record<string, string>; onDraw?: Props["onDraw"]; onSave: (sprite: string) => void }) {
  const [sprite, setSprite] = useState(person.sprite);
  const [filter, setFilter] = useState("");
  const found = finder(filter);
  const list = data.sprites.filter((s) => pictures[s.id] && found(s.name, s.english));
  const original = person.original.sprite;
  return (
    <Wizard guide="theirs" title={title} step={1} total={2} wide="extra" onClose={onClose} busy={busy} onBack={onBack} onNext={() => onSave(sprite)} nextLabel={t("base.save")} nextDisabled={sprite === person.sprite}>
      <h3>{t("personWizard.askLook")}</h3>
      <p className="muted small">{t("base.look.help")}</p>
      <input data-browse autoFocus placeholder={t("picker.search")} value={filter} onChange={(e) => setFilter(e.target.value)} onKeyDown={enterPicks(filter, list[0]?.id, sprite, setSprite)} />
      <div className="pick-grid look-grid">
        {filter.trim() === "" && pictures[original] && (
          <button className={sprite === original ? "active" : ""} data-sprite="original" onClick={() => setSprite(original)}>
            <img className="pixel" src={pictures[original]} alt="" />
            <span>↩ {t("base.look.original")}</span>
          </button>
        )}
        {onDraw && filter.trim() === "" && (
          <button className="draw-new" onClick={() => onDraw(setSprite)}>
            <span className="no-picture" aria-hidden>
              ✏
            </span>
            <span>{t("personWizard.drawNew")}</span>
          </button>
        )}
        {list.map((s) => (
          <button key={s.id} className={s.id === sprite ? "active" : ""} data-sprite={s.id} onClick={() => setSprite(s.id)} title={s.name}>
            <img className="pixel" src={pictures[s.id]} alt="" />
            <span>{s.name}</span>
          </button>
        ))}
      </div>
      <ErrorBox error={error} />
    </Wizard>
  );
}

function StanceStep({ title, busy, error, onClose, onBack, person, onSave }: StepProps & { person: BasePerson; onSave: (way: Way | undefined, facing: Dir | undefined) => void }) {
  const [way, setWay] = useState<Way | null>(person.way);
  const [facing, setFacing] = useState<Dir>(person.facing);
  const { original } = person;
  const same = way === person.way && (way !== "still" || facing === person.facing);
  return (
    <Wizard
      guide="theirs"
      title={title}
      step={1}
      total={2}
      wide
      onClose={onClose}
      busy={busy}
      onBack={onBack}
      onNext={() => (way === null ? onSave(undefined, undefined) : onSave(way, way === "still" ? facing : undefined))}
      nextLabel={t("base.save")}
      nextDisabled={same}
    >
      <h3>{t("base.stanceAsk")}</h3>
      <Uses uses={person.uses.filter((u) => u !== "look")} />
      <div className="choices">
        {original.way === null && (
          <button className={way === null ? "choice active" : "choice"} data-way="own" onClick={() => setWay(null)}>
            <strong>{t("base.way.own")}</strong>
            <small className="muted">{t("base.way.ownHelp")}</small>
          </button>
        )}
        {WAYS.map((w) => (
          <button key={w} className={way === w ? "choice active" : "choice"} data-way={w} onClick={() => setWay(w)}>
            <strong>{t(`base.way.${w}`)}</strong>
            <small className="muted">{w === original.way ? t("base.way.asGame") : t(`base.way.${w}Help`)}</small>
          </button>
        ))}
      </div>
      {way === "still" && (
        <div className="row facing">
          <span className="label">{t("personWizard.askFacing")}</span>
          <div className="seg">
            {DIRS.map((d) => (
              <button key={d} className={facing === d ? "active" : ""} data-facing={d} onClick={() => setFacing(d)} title={t(`blocks.dirs.${d}`)}>
                {ARROWS[d]} {t(`blocks.dirs.${d}`)}
              </button>
            ))}
          </div>
        </div>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}

type There = { x: number; y: number; title: string; image?: string };

function SpotStep({ title, busy, error, onClose, onBack, person, view, there, figure, onSave }: StepProps & { person: BasePerson; view: MapView; there: There[]; figure?: string; onSave: (at: Cell) => void }) {
  const [cell, setCell] = useState<Cell>({ x: person.x, y: person.y });
  const { original: o } = person;
  const taken = there.find((p) => p.x === cell.x && p.y === cell.y);
  const spot = ground(view, cell);
  const home = cell.x === o.x && cell.y === o.y;
  return (
    <Wizard guide="theirs" title={title} step={1} total={2} wide="extra" onClose={onClose} busy={busy} onBack={onBack} onNext={() => onSave(cell)} nextLabel={t("base.save")} nextDisabled={!!taken || (cell.x === person.x && cell.y === person.y)}>
      <h3>{t("base.spotAsk")}</h3>
      <Uses uses={person.uses.filter((u) => u !== "look")} />
      <TilePicker plain view={view} value={cell} onPick={setCell} figure={figure} people={there} />
      {taken ? (
        <div className="banner error">{t("personWizard.spotTaken", { name: taken.title })}</div>
      ) : home ? (
        <div className="banner ok">{t("base.spotHome")}</div>
      ) : spot === "wall" ? (
        <div className="banner warn">{t("personWizard.spotBlocked")}</div>
      ) : spot === "water" ? (
        <div className="banner warn">{t("personWizard.spotWater")}</div>
      ) : (
        <div className="banner ok">{t("personWizard.spotOk")}</div>
      )}
      {!home && (
        <div>
          <button className="small" id="base-home" onClick={() => setCell({ x: o.x, y: o.y })}>
            ↩ {t("base.spotBack")}
          </button>
        </div>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}

/** `looks`: whether the one of the game has a look of their own, which whoever takes their place begins with. */
function TakeStep({ title, busy, error, onClose, onBack, person, looks, figure, onSave }: StepProps & { person: BasePerson; looks: boolean; figure?: string; onSave: (name: string) => void }) {
  const [name, setName] = useState("");
  const typed = name.trim();
  return (
    <Wizard guide="theirs" title={title} step={1} total={2} wide onClose={onClose} busy={busy} onBack={onBack} onNext={() => onSave(typed)} nextLabel={t("base.take.do")} nextDisabled={typed === ""}>
      <h3>{t("base.take.ask")}</h3>
      <p className="muted small">{t(looks ? "base.take.help" : "base.take.helpLook")}</p>
      <div className="person-name">
        {figure && <img className="pixel" src={figure} alt="" />}
        <input id="base-name" autoFocus maxLength={NAME_MAX} placeholder={t("personWizard.namePlaceholder")} value={name} onChange={(e) => setName(e.target.value)} />
      </div>
      <Uses uses={person.uses} />
      <ErrorBox error={error} />
    </Wizard>
  );
}

function EmptyStep({ title, busy, error, onClose, onBack, place, own, onSave }: StepProps & { place: BasePlace; own: number; onSave: (things: boolean) => void }) {
  const canLess = anyLeft(place, false);
  const extra = place.people.some((p) => isThing(p) && !p.change.gone) || place.signs.some((s) => s.hidden !== null && !s.gone);
  const [things, setThings] = useState(!canLess);
  const used = place.people.some((p) => !p.change.gone && p.uses.some((u) => u === "moves" || u === "placed" || u === "comes"));
  return (
    <Wizard guide="theirs" title={title} step={1} total={2} wide onClose={onClose} busy={busy} onBack={onBack} onNext={() => onSave(things)} nextLabel={t("base.empty.do")}>
      <h3>{t("base.empty.ask")}</h3>
      <div className="choices one">
        {canLess && (
          <button className={!things ? "choice active" : "choice"} data-empty="people" onClick={() => setThings(false)}>
            <strong>{t("base.empty.people")}</strong>
            <small className="muted">{t("base.empty.peopleHelp")}</small>
          </button>
        )}
        {extra && (
          <button className={things ? "choice active" : "choice"} data-empty="all" onClick={() => setThings(true)}>
            <strong>{t(canLess ? "base.empty.all" : "base.empty.only")}</strong>
            <small className="muted">{t("base.empty.allHelp")}</small>
          </button>
        )}
      </div>
      <p className="muted small">{t(own > 0 ? "base.empty.keepsOwn" : "base.empty.keeps")}</p>
      {(used || place.scenes.some((s) => !s.gone)) && <div className="banner warn">{t("base.empty.story")}</div>}
      <ErrorBox error={error} />
    </Wizard>
  );
}

function RestoreStep({ title, busy, error, onClose, onBack, place, onSave }: StepProps & { place: BasePlace; onSave: (texts: boolean) => void }) {
  const texts = changedTexts(place).length;
  const moved = anyChanged(place);
  const [all, setAll] = useState(!moved);
  const instead = place.people.flatMap((p) => (p.instead ? [p.instead] : []));
  return (
    <Wizard guide="theirs" title={title} step={1} total={2} wide onClose={onClose} busy={busy} onBack={onBack} onNext={() => onSave(all)} nextLabel={t("base.restore.do")}>
      <h3>{t("base.restore.ask")}</h3>
      <div className="choices one">
        {moved && (
          <button className={!all ? "choice active" : "choice"} data-restore="people" onClick={() => setAll(false)}>
            <strong>{t("base.restore.people")}</strong>
            <small className="muted">{t("base.restore.peopleHelp")}</small>
          </button>
        )}
        {texts > 0 && (
          <button className={all ? "choice active" : "choice"} data-restore="all" onClick={() => setAll(true)}>
            <strong>{t(moved ? "base.restore.all" : "base.restore.texts")}</strong>
            <small className="muted">{t("base.restore.allHelp")}</small>
          </button>
        )}
      </div>
      {instead.length > 0 && <p className="muted small">{t("base.restore.instead", { list: instead.join(", ") })}</p>}
      <ErrorBox error={error} />
    </Wizard>
  );
}
