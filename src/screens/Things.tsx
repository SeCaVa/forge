import { useEffect, useState } from "react";
import { api, type ItemsView, type MovesView, type OwnItem, type OwnMove, type Subject } from "../lib/api";
import { ITEM_PARTS, itemId, itemNow, likeness, listed, MOVE_PARTS, moveHint, moveNow, saidOf } from "../lib/said";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import ItemWizard, { type ItemJob } from "./ItemWizard";
import MoveWizard, { type MoveJob } from "./MoveWizard";
import { t } from "../i18n";

interface Props {
  root: string;
  /** `null` while they are being read. */
  moves: MovesView | null;
  items: ItemsView | null;
  /** Something has changed: they have to be read again, and so do the names to choose from everywhere. */
  onChanged: () => void;
  onDraw: (what: Subject) => void;
}

/** «Movimientos y objetos»: the new ones, the ones of the game that are not as they came, and the way to make more. */
export default function Things({ root, moves, items, onChanged, onDraw }: Props) {
  const [move, setMove] = useState<MoveJob | null>(null);
  const [item, setItem] = useState<ItemJob | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  // How each one looks by now: a new one may have just been made, or drawn.
  useEffect(() => {
    if (!items) return;
    let live = true;
    api
      .drawingItems(root)
      .then((all) => live && setIcons(all))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, items]);

  if (!moves || !items) return <p className="muted mons">{t("journey.loading")}</p>;

  const act = async (ask: string, what: () => Promise<unknown>) => {
    if (!(await confirmAsk(ask))) return;
    setBusy(true);
    setError(null);
    try {
      await what();
      onChanged();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const moveOf = (id: string) => moves.moves.find((m) => m.id === id);
  const itemOf = (id: string) => items.items.find((i) => i.id === id);
  const face = (id: string) => <span className="drawn-look datos-look">{icons[id] && <img className="pixel" src={icons[id]} alt="" />}</span>;

  const ownMove = (m: OwnMove) => {
    const like = moveOf(m.base);
    return (
      <li key={m.id} data-own-move={m.id}>
        <div />
        <div>
          <h3>{m.name}</h3>
          <p className="muted small">{like ? `${t("datos.things.like", { name: like.name })} ${moveHint(moveNow(like, m), moves.types)}.` : t("datos.things.gone")}</p>
        </div>
        <div className="actions">
          <button disabled={busy} onClick={() => setMove({ kind: "own", own: m })}>
            {t("journey.change")}
          </button>
          <button className="ghost danger" disabled={busy} onClick={() => void act(t("datos.moves.removeAsk", { name: m.name ?? "" }), () => api.removeMove(root, m.id))}>
            {t("mons.remove")}
          </button>
        </div>
      </li>
    );
  };
  const ownItem = (i: OwnItem) => {
    const like = i.base ? itemOf(i.base) : undefined;
    return (
      <li key={i.id} data-own-item={i.id}>
        {face(itemId(i.id))}
        <div>
          <h3>{i.name}</h3>
          <p className="muted small">{!i.base ? t("datos.things.story") : like ? t(`datos.things.like${likeness(like)}`, { name: like.name }) : t("datos.things.gone")}</p>
        </div>
        <div className="actions">
          <button disabled={busy} onClick={() => setItem({ kind: "own", own: i })}>
            {t("journey.change")}
          </button>
          <button disabled={busy} onClick={() => onDraw({ kind: "item", id: itemId(i.id) })}>
            {t("mons.draw")}
          </button>
          <button className="ghost danger" disabled={busy} onClick={() => void act(t("datos.items.removeAsk", { name: i.name ?? "" }), () => api.removeItem(root, i.id))}>
            {t("mons.remove")}
          </button>
        </div>
      </li>
    );
  };
  /** One of the game's: what it was called, and what of it is another now. */
  const changed = (id: string, name: string, was: string | undefined, parts: string[], look: boolean, edit: () => void, back: () => Promise<unknown>) => (
    <li key={id} data-changed={id}>
      {look ? face(id) : <div />}
      <div>
        <h3>{name}</h3>
        <p className="muted small">
          {was && was !== name && `${t("datos.things.was", { name: was })} `}
          {t("datos.things.other", { list: listed(parts) })}
        </p>
      </div>
      <div className="actions">
        <button disabled={busy} onClick={edit}>
          {t("journey.change")}
        </button>
        <button className="ghost" disabled={busy} onClick={() => void act(t("datos.things.backAsk", { name }), back)}>
          {t("datos.back")}
        </button>
      </div>
    </li>
  );

  return (
    <section className="mons things">
      <header>
        <div>
          <p className="lead">{t("datos.things.intro")}</p>
        </div>
      </header>
      <ErrorBox error={error} />

      <div className="draw-head">
        <h3>{t("datos.things.moves")}</h3>
        <div className="row">
          <button id="move-change" disabled={!moves.available} onClick={() => setMove({ kind: "game" })}>
            {t("datos.moves.changeOne")}
          </button>
          <button className="primary" id="move-new" disabled={!moves.available || moves.own.length >= moves.room} onClick={() => setMove({ kind: "own" })}>
            + {t("datos.moves.add")}
          </button>
        </div>
      </div>
      {!moves.available && <p className="warn-text">{t("datos.things.missing")}</p>}
      {moves.available && moves.own.length === 0 && Object.keys(moves.changed).length === 0 && <p className="muted">{t("datos.things.movesNone")}</p>}
      <ul className="mon-list">
        {moves.own.map(ownMove)}
        {Object.entries(moves.changed).map(([id, said]) => {
          const m = moveOf(id);
          const parts = [...saidOf(said, MOVE_PARTS)].map((p) => t(`datos.moves.the.${p}`));
          return changed(id, m ? moveNow(m, said).name : id, m?.name, parts, false, () => setMove({ kind: "game", id }), () => api.changeMove(root, id, {}));
        })}
      </ul>

      <div className="draw-head">
        <h3>{t("datos.things.items")}</h3>
        <div className="row">
          <button id="item-change" disabled={!items.available} onClick={() => setItem({ kind: "game" })}>
            {t("datos.items.changeOne")}
          </button>
          <button className="primary" id="item-new" disabled={!items.available || items.own.length >= items.room} onClick={() => setItem({ kind: "own" })}>
            + {t("datos.items.add")}
          </button>
        </div>
      </div>
      {!items.available && <p className="warn-text">{t("datos.things.missing")}</p>}
      {items.available && items.own.length === 0 && Object.keys(items.changed).length === 0 && <p className="muted">{t("datos.things.itemsNone")}</p>}
      <ul className="mon-list">
        {items.own.map(ownItem)}
        {Object.entries(items.changed).map(([id, said]) => {
          const i = itemOf(id);
          const parts = [...saidOf(said, ITEM_PARTS)].map((p) => t(`datos.items.the.${p}`));
          return changed(id, i ? itemNow(i, said).name : id, i?.name, parts, true, () => setItem({ kind: "game", id }), () => api.changeItem(root, id, {}));
        })}
      </ul>

      {move && <MoveWizard key={JSON.stringify(move)} root={root} view={moves} job={move} onClose={() => setMove(null)} onSaved={onChanged} />}
      {item && <ItemWizard key={JSON.stringify(item)} root={root} view={items} icons={icons} job={item} onClose={() => setItem(null)} onSaved={onChanged} />}
    </section>
  );
}
