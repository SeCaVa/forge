import { useEffect, useState } from "react";
import { api, type DexOrderView, type GameData, type MonsView } from "../lib/api";
import { forgotten, orderLine } from "../lib/dexOrder";
import ErrorBox from "../components/ErrorBox";
import DexOrderWizard from "./DexOrderWizard";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData | null;
  /** The person's own: with another one, or one less, the order is another. */
  mons: MonsView | null;
}

/** «El orden de la Pokédex»: how it is now, in a line, and the way to change it. */
export default function DexOrder({ root, data, mons }: Props) {
  const [view, setView] = useState<DexOrderView | null>(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    if (!mons) return;
    let live = true;
    api
      .readDexOrder(root)
      .then((v) => live && setView(v))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, mons]);

  if (!data || !mons || (!view && !error)) return null;
  const name = (id: string) => data.species.find((c) => c.id === id)?.name ?? "";
  const left = view?.available ? forgotten(view, view.order) : [];

  const add = async () => {
    if (!view) return;
    setBusy(true);
    setError(null);
    try {
      await api.saveDexOrder(root, { ...view.order, list: [...view.order.list, ...left] });
      setView(await api.readDexOrder(root));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="game-mons dex-order">
      <header className="draw-head">
        <div>
          <h2>{t("dexOrder.title")}</h2>
          {view && <p className="lead">{view.available ? orderLine(view, mons.pokemon.length, name) : t("dexOrder.missing")}</p>}
          {left.length > 0 && (
            <p className="small warn-text">
              {t(left.length === 1 ? "dexOrder.forgotOne" : "dexOrder.forgot", { n: left.length, name: name(left[0]) })}{" "}
              <button className="link" id="dex-order-add" disabled={busy} onClick={() => void add()}>
                {t(left.length === 1 ? "dexOrder.addThatOne" : "dexOrder.addThem")}
              </button>
            </p>
          )}
        </div>
        <button id="dex-order" disabled={!view?.available || busy} onClick={() => setOpen(true)}>
          {t("journey.change")}
        </button>
      </header>
      <ErrorBox error={error} />
      {open && view && <DexOrderWizard root={root} data={data} view={view} own={mons.pokemon.length} onClose={() => setOpen(false)} onSaved={setView} />}
    </section>
  );
}
