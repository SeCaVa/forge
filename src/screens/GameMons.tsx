import { useEffect, useState } from "react";
import { api, type GameData, type GameMonsView, type MonsView } from "../lib/api";
import { gamePartsOf, type GameJob } from "../lib/gameMon";
import { listed } from "../lib/said";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import Picker from "../components/Picker";
import PokemonWizard from "./PokemonWizard";
import { monIssueText } from "./Mons";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData | null;
  mons: MonsView | null;
  /** `null` while it is being read. */
  view: GameMonsView | null;
  /** One has been changed or given back: the names to choose from everywhere may be others. */
  onChanged: () => void;
  /** To say how one moves. */
  onMotion: (species: string) => void;
}

/** «Los Pokémon del juego»: the ones that are not as they came, and the way to change another. */
export default function GameMons({ root, data, mons, view, onChanged, onMotion }: Props) {
  const [bases, setBases] = useState<Set<string> | null>(null);
  const [picking, setPicking] = useState(false);
  const [job, setJob] = useState<{ game: GameJob; fix?: string } | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const ids = Object.keys(view?.changed ?? {}).join(" ");
  useEffect(() => {
    if (!ids) return;
    let live = true;
    api
      .monIcons(root, ids.split(" "))
      .then((all) => live && setIcons(all))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, ids]);

  if (!view || !data || !mons) return null;
  const name = (id: string) => data.species.find((c) => c.id === id)?.name ?? "";

  const work = async (what: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await what();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  // Who can be changed: the ones the engine writes with a macro of its own cannot.
  const pick = () =>
    work(async () => {
      if (!bases) setBases(new Set((await api.monKit(root)).bases));
      setPicking(true);
    });
  const open = (id: string, fix?: string) =>
    work(async () => {
      const was = await api.gameMon(root, id);
      setJob({ game: { id, was, now: view.changed[id] ?? {} }, fix });
    });
  const giveBack = async (id: string) => {
    if (!(await confirmAsk(t("datos.mons.backAsk", { name: name(id) })))) return;
    await work(async () => {
      await api.changeGameMon(root, id, {});
      onChanged();
    });
  };

  return (
    <section className="game-mons">
      <header className="draw-head">
        <div>
          <h2>{t("datos.mons.title")}</h2>
          <p className="lead">{t("datos.mons.intro")}</p>
        </div>
        <button className="primary" id="game-mon-change" onClick={() => void pick()} disabled={!view.available || busy}>
          {t("datos.mons.changeOne")}
        </button>
      </header>
      <ErrorBox error={error} />
      <ul className="mon-list">
        {Object.entries(view.changed).map(([id, change]) => (
          <li key={id} data-game-mon={id}>
            <span className="drawn-look datos-look">{icons[id] && <img className="pixel" src={icons[id]} alt="" />}</span>
            <div>
              <h3>{name(id)}</h3>
              <p className="muted small">
                {t("datos.things.other", {
                  list: listed([...[...gamePartsOf(change)].map((p) => t(`datos.mons.the.${p}`)), ...(change.motion ? [t("motion.part")] : [])]),
                })}
              </p>
              {view.issues
                .filter((i) => i.id === id)
                .map((i, n) => (
                  <button key={n} className="link warn-text small" onClick={() => void open(id, i.code)}>
                    {monIssueText(i)}
                  </button>
                ))}
            </div>
            <div className="actions">
              <button disabled={busy} onClick={() => void open(id)}>
                {t("journey.change")}
              </button>
              <button disabled={busy} data-motion={id} onClick={() => onMotion(id)}>
                {t("motion.open")}
              </button>
              <button className="ghost" disabled={busy} onClick={() => void giveBack(id)}>
                {t("datos.back")}
              </button>
            </div>
          </li>
        ))}
      </ul>
      {picking && (
        <Picker
          title={t("datos.mons.pick")}
          items={data.species.filter((c) => bases?.has(c.id)).map((c) => ({ id: c.id, name: c.name, hint: view.changed[c.id] ? t("datos.changedMark") : c.english }))}
          value=""
          onPick={(id) => {
            setPicking(false);
            void open(id);
          }}
          onClose={() => setPicking(false)}
        />
      )}
      {job && <PokemonWizard key={job.game.id} root={root} data={data} mons={mons} editing={null} cry={null} cries={false} game={job.game} fix={job.fix} onClose={() => setJob(null)} onSaved={onChanged} onDraw={() => setJob(null)} />}
    </section>
  );
}
