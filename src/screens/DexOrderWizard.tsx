import { useEffect, useRef, useState } from "react";
import { api, type DexKind, type DexOrder, type DexOrderView, type GameData } from "../lib/api";
import { after, byAdventure, forgotten, isOwn, moved, numbered, orderLine, outOfReach, placeOf } from "../lib/dexOrder";
import { listed } from "../lib/said";
import ErrorBox from "../components/ErrorBox";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  view: DexOrderView;
  /** How many Pokémon of their own the person has. */
  own: number;
  onClose: () => void;
  onSaved: (view: DexOrderView) => void;
}

const KINDS: DexKind[] = ["game", "mine_first", "only"];
/** The pictures are asked for in handfuls: the first ones are seen while the rest come. */
const HANDFUL = 40;
/** How close to the edge of the list the finger makes it move, and how much each time. */
const EDGE = 40;
const PUSH = 12;

/** The small pictures of all of those, as they come. One without a picture is not asked for again. */
function useIcons(root: string, wanted: string[]): Record<string, string> {
  const [icons, setIcons] = useState<Record<string, string>>({});
  const next = wanted.filter((id) => !(id in icons)).slice(0, HANDFUL).join(" ");
  useEffect(() => {
    if (!next) return;
    let live = true;
    const ids = next.split(" ");
    const none = Object.fromEntries(ids.map((id) => [id, ""]));
    api
      .monIcons(root, ids)
      .then((got) => live && setIcons((had) => ({ ...had, ...none, ...got })))
      .catch(() => live && setIcons((had) => ({ ...had, ...none })));
    return () => {
      live = false;
    };
  }, [root, next]);
  return icons;
}

/** «El orden de la Pokédex»: who is in it, and which number each one has. */
export default function DexOrderWizard({ root, data, view, own, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [kind, setKind] = useState<DexKind>(view.order.kind);
  // Each of the two has its own list: going back to look at the other one loses nothing.
  const [came] = useState({ ...view.proposed, ...(view.order.kind === "game" ? {} : { [view.order.kind]: view.order.list }) });
  const [lists, setLists] = useState(came);
  const [typed, setTyped] = useState<{ id: string; text: string } | null>(null);
  const [picking, setPicking] = useState(false);
  const [held, setHeld] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  const rows = useRef<HTMLOListElement>(null);
  /** What has to have the keyboard once the list is drawn again: the row moves with it. */
  const focus = useRef<{ id: string; what: string } | null>(null);
  const pick = useRef<HTMLButtonElement>(null);

  const list = kind === "game" ? [] : lists[kind];
  const order: DexOrder = { kind, list };
  const icons = useIcons(root, list);
  const step = at === 0 ? "kind" : at === 1 && kind !== "game" ? "list" : "summary";
  const name = (id: string) => data.species.find((c) => c.id === id)?.name ?? "";
  const left = forgotten(view, order);
  const far = outOfReach(view, order);
  const behind = after(view, order);

  // Once the window to choose from has let go of this one.
  useEffect(() => {
    const want = focus.current;
    focus.current = null;
    if (!want) return;
    const row = rows.current?.querySelector<HTMLElement>(`[data-dex="${want.id}"]`);
    // The arrow of the first one or the last one cannot be pressed any more, and the person's own have no «Quitar».
    const it = row?.querySelector<HTMLElement>(`[data-what="${want.what}"]:not(:disabled)`) ?? row?.querySelector<HTMLElement>("input") ?? pick.current;
    it?.focus({ preventScroll: true });
    // The box may have had the keyboard all the time: what is typed next is another number.
    if (it instanceof HTMLInputElement) it.select();
    row?.scrollIntoView?.({ block: "nearest" });
  });

  const setList = (next: string[]) => {
    if (kind !== "game") setLists((all) => ({ ...all, [kind]: next }));
  };
  const move = (from: number, to: number, what: string) => {
    focus.current = { id: list[from], what };
    setList(moved(list, from, to));
  };
  /** The next one takes its place, also under the keyboard; without anybody, there is only adding left. */
  const out = (i: number) => {
    focus.current = { id: list[i + 1] ?? list[i - 1] ?? "", what: "out" };
    setList(list.filter((_, n) => n !== i));
  };
  /** The number typed is the one it gets, and the others move aside. */
  const give = (i: number) => {
    const to = typed && placeOf(typed.text, list.length);
    setTyped(null);
    if (typeof to === "number" && to !== i) setList(moved(list, i, to));
  };

  // Dragging: the row goes where the finger is, and the list moves when it gets to an edge. It is the window that is
  // listened to: the row that is held is taken out of the page and put in again each time it moves.
  const drag = useRef((_: globalThis.PointerEvent) => {});
  drag.current = (e) => {
    const all = rows.current;
    const page = all?.closest(".wizard-body")?.getBoundingClientRect();
    if (!all || !page || !held) return;
    const from = list.indexOf(held);
    const over = [...all.children].findIndex((row) => {
      const box = row.getBoundingClientRect();
      return e.clientY >= box.top && e.clientY < box.bottom;
    });
    if (over >= 0 && over !== from) setList(moved(list, from, over));
    if (e.clientY < page.top + EDGE) all.closest(".wizard-body")!.scrollTop -= PUSH;
    else if (e.clientY > page.bottom - EDGE) all.closest(".wizard-body")!.scrollTop += PUSH;
  };
  useEffect(() => {
    if (!held) return;
    const go = (e: globalThis.PointerEvent) => drag.current(e);
    const end = () => setHeld(null);
    window.addEventListener("pointermove", go);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
    return () => {
      window.removeEventListener("pointermove", go);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
    };
  }, [held]);

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      await api.saveDexOrder(root, order);
      onSaved(await api.readDexOrder(root));
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t("dexOrder.title");
  const warnings = (
    <>
      {left.length > 0 && (
        <div className="banner warn" id="dex-order-left">
          <p>{t(left.length === 1 ? "dexOrder.forgotOne" : "dexOrder.forgot", { n: left.length, name: name(left[0]) })}</p>
          {left.length > 1 && <p className="small">{listed(left.slice(0, 8).map(name).concat(left.length > 8 ? [t("dexOrder.line.more", { n: left.length - 8 })] : []))}</p>}
          <button className="small" id="dex-order-left-add" onClick={() => setList([...list, ...left])}>
            {t(left.length === 1 ? "dexOrder.addThatOne" : "dexOrder.addThem")}
          </button>
        </div>
      )}
      {far.length > 0 && list.length > 0 && <p className="muted small">{t("dexOrder.asked", { list: listed(far.map(String)), n: list.length })}</p>}
    </>
  );

  if (done)
    return (
      <Wizard
        guide="dexOrder"
        title={title}
        step={null}
        total={0}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("startWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("dexOrder.done")}</div>
        <p>{orderLine(view, own, name)}</p>
      </Wizard>
    );

  return (
    <>
      <Wizard
        guide="dexOrder"
        title={title}
        step={at}
        total={kind === "game" ? 2 : 3}
        wide={step === "list"}
        // Escape closes the list of Pokémon first, not the whole wizard.
        onClose={picking ? () => setPicking(false) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t("startWizard.save") : undefined}
        nextDisabled={step === "list" && list.length === 0}
        busy={busy}
        // What is dragged is an answer too.
        unsaved={lists !== came}
      >
        {step === "kind" && (
          <>
            <h3>{t("dexOrder.ask")}</h3>
            <div className="choices one">
              {KINDS.map((k) => (
                <button key={k} className={k === kind ? "choice active" : "choice"} data-dex-kind={k} onClick={() => setKind(k)}>
                  <strong>{t(`dexOrder.kind.${k}`)}</strong>
                  <small className="muted">{t(`dexOrder.help.${k}${own === 0 ? "Alone" : ""}`, { n: view.game.length })}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "list" && (
          <>
            <h3>{t("dexOrder.askList")}</h3>
            <p className="muted small">{t("dexOrder.listHelp")}</p>
            <div className="actions">
              <button id="dex-order-again" disabled={list.length === 0 && view.proposed[kind as "only"].length === 0} onClick={() => setList(byAdventure(view.proposed, kind as "only", list))}>
                {t("dexOrder.again")}
              </button>
              <button ref={pick} id="dex-order-pick" className={list.length === 0 ? "primary" : ""} onClick={() => setPicking(true)}>
                + {t("dexOrder.add")}
              </button>
            </div>
            {warnings}
            {list.length === 0 && <p className="muted">{t(kind === "only" ? "dexOrder.emptyOnly" : "dexOrder.empty")}</p>}
            <ol className="dex-list" ref={rows}>
              {list.map((id, i) => {
                const said = { name: name(id), n: i + 1 };
                return (
                  <li key={id} data-dex={id} className={held === id ? "held" : ""}>
                    <span
                      className="grip"
                      title={t("dexOrder.drag")}
                      aria-hidden="true"
                      onPointerDown={(e) => {
                        if (e.button !== 0) return;
                        e.preventDefault();
                        setHeld(id);
                      }}
                    >
                      ⠿
                    </span>
                    <input
                      className="amount"
                      inputMode="numeric"
                      data-what="number"
                      aria-label={t("dexOrder.number", said)}
                      // Empty to be typed in, with the one it has behind.
                      placeholder={numbered(i + 1)}
                      value={typed?.id === id ? typed.text : numbered(i + 1)}
                      onFocus={() => setTyped({ id, text: "" })}
                      // It has the keyboard since the last number: this is another one.
                      onClick={() => typed?.id !== id && setTyped({ id, text: "" })}
                      onChange={(e) => setTyped({ id, text: e.target.value })}
                      onBlur={(e) => {
                        // The arrow it goes on to may be one that cannot be pressed in the new place.
                        const to = e.relatedTarget as HTMLElement | null;
                        if (typed && to?.closest<HTMLElement>("[data-dex]")?.dataset.dex === id) focus.current = { id, what: to.dataset.what! };
                        give(i);
                      }}
                      onKeyDown={(e) => {
                        if (e.key !== "Enter") return;
                        // It is the number that is finished, not the question.
                        e.preventDefault();
                        if (typed) focus.current = { id, what: "number" };
                        give(i);
                      }}
                    />
                    {icons[id] ? <img className="pixel" src={icons[id]} alt="" draggable={false} /> : <i />}
                    <strong>
                      {said.name} {isOwn(id) && <em className="badge">{t("dexOrder.yours")}</em>}
                    </strong>
                    <span className="moves">
                      <button className="small" data-what="up" disabled={i === 0} onClick={() => move(i, i - 1, "up")} title={t("story.up")} aria-label={t("dexOrder.up", said)}>
                        ↑
                      </button>
                      <button className="small" data-what="down" disabled={i === list.length - 1} onClick={() => move(i, i + 1, "down")} title={t("story.down")} aria-label={t("dexOrder.down", said)}>
                        ↓
                      </button>
                    </span>
                    {isOwn(id) ? (
                      <span />
                    ) : (
                      <button className="small ghost" data-what="out" aria-label={t("dexOrder.out", said)} onClick={() => out(i)}>
                        {t("mons.remove")}
                      </button>
                    )}
                  </li>
                );
              })}
            </ol>
            {behind > 0 && list.length > 0 && <p className="muted small">{t("dexOrder.behind", { n: behind })}</p>}
          </>
        )}

        {step === "summary" && (
          <>
            <h3>{t("dexOrder.summary")}</h3>
            {kind === "game" ? (
              <p>{t(own > 0 ? "dexOrder.help.game" : "dexOrder.help.gameAlone", { n: view.game.length })}</p>
            ) : (
              <>
                <p>{t(kind === "only" ? (list.length === 1 ? "dexOrder.sumOnlyOne" : "dexOrder.sumOnly") : "dexOrder.sumMine", { n: list.length, more: behind })}</p>
                <ol className="dex-seen">
                  {list.map((id, i) => (
                    <li key={id}>
                      <small className="muted">{numbered(i + 1)}</small>
                      {icons[id] ? <img className="pixel" src={icons[id]} alt="" /> : <i />}
                      {name(id)}
                    </li>
                  ))}
                </ol>
                <p className="muted small">{t("dexOrder.national")}</p>
                {warnings}
              </>
            )}
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && (
        <Picker
          title={t("dexOrder.pick")}
          items={data.species.filter((c) => view.choices.includes(c.id) && !list.includes(c.id)).map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value=""
          onPick={(id) => {
            // At the end, with its number ready to be typed over.
            focus.current = { id, what: "number" };
            setList([...list, id]);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}
