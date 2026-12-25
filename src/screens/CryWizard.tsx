import { useMemo, useState } from "react";
import { api, type Cry, type GameData, type Monster } from "../lib/api";
import { cryDraft, cryFrom, cryReady, crySteps, type CryDraft, type CryStep } from "../lib/sound";
import { enterPicks, finder } from "../lib/search";
import CryAsk from "../components/CryAsk";
import ErrorBox from "../components/ErrorBox";
import Listen from "../components/Listen";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  cries: Record<string, Cry>;
  /** The person's own Pokémon: each has the cry of the one it is like. */
  own: Monster[];
  /** The one whose cry is being changed again. Without it, it is asked. */
  species: string | null;
  onClose: () => void;
  onSaved: () => void;
}

const LIMIT = 200;

/** «Cambiar un grito»: whose, and then which one it gets. */
export default function CryWizard({ root, data, cries, own, species, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [who, setWho] = useState(species);
  const [draft, setDraft] = useState<CryDraft>(cryDraft(species ? cries[species] : undefined));
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const steps: ("who" | CryStep)[] = [...(species ? [] : (["who"] as const)), ...crySteps(draft.how)];
  const step = steps[Math.min(at, steps.length - 1)];
  const name = data.species.find((c) => c.id === who)?.name ?? "";
  const natural = own.find((m) => `SPECIES_FORGE_${m.id}` === who)?.base ?? who ?? "";
  const found = useMemo(() => {
    const is = finder(query);
    const all = data.species.filter((c) => is(c.name, c.english, c.id));
    return { list: all.slice(0, LIMIT), total: all.length };
  }, [data.species, query]);

  const choose = (id: string) => {
    setWho(id);
    setDraft(cryDraft(cries[id]));
  };
  const next = async () => {
    setError(null);
    if (at < steps.length - 1) return setAt(at + 1);
    if (!who) return;
    setBusy(true);
    try {
      const from = cryFrom(draft, natural);
      if (from) await api.saveCry(root, who, from, draft.how === "own" ? (draft.file?.data ?? null) : null);
      else if (cries[who]) await api.removeCry(root, who);
      onSaved();
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (done && who) {
    return (
      <Wizard
        guide="cry"
        title={t("sonido.cry.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("sonido.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(draft.how === "same" ? "sonido.cry.doneSame" : "sonido.cry.done", { name })}</div>
        <p>
          <Listen id={`done ${who}`} name={name} label={t("sonido.cry.hear")} get={() => api.hear(root, who)} />
        </p>
      </Wizard>
    );
  }

  return (
    <Wizard
      guide="cry"
      title={t("sonido.cry.title")}
      step={at}
      total={steps.length}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={() => void next()}
      nextLabel={at === steps.length - 1 && step !== "who" ? t("sonido.keep") : undefined}
      nextDisabled={step === "who" ? !who : !cryReady(draft)[step]}
      busy={busy}
    >
      {step === "who" ? (
        <>
          <h3>{t("sonido.cry.askWho")}</h3>
          <input id="cry-search" data-browse autoFocus value={query} placeholder={t("monWizard.base.search")} onChange={(e) => setQuery(e.target.value)} onKeyDown={enterPicks(query, found.list[0]?.id, who ?? "", choose)} />
          <div className="pick-list">
            {found.list.map((c) => (
              <div key={c.id} className="pick-heard">
                <Listen id={c.id} name={c.name} get={() => api.hear(root, c.id)} />
                <button className={c.id === who ? "active" : ""} data-species={c.id} onClick={() => choose(c.id)}>
                  <span>{c.name}</span>
                  <small className="muted">{cries[c.id] ? t("sonido.cry.changedAlready") : c.english}</small>
                </button>
              </div>
            ))}
          </div>
          {found.total > LIMIT && <p className="muted small">{t("monWizard.base.more", { n: found.total })}</p>}
        </>
      ) : (
        <CryAsk root={root} data={data} step={step} draft={draft} onChange={setDraft} name={name} me={who} natural={natural} />
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
