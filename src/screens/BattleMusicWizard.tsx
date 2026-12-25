import { Fragment, useState } from "react";
import { api, type BattleMusic, type GameData, type SoundView } from "../lib/api";
import { BATTLES, battleOf, songItems, type BattleKind } from "../lib/sound";
import { placeName } from "../lib/places";
import ErrorBox from "../components/ErrorBox";
import Listen from "../components/Listen";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  view: SoundView;
  /** What the game has in each of them, to hear it: the songs of the region the project is of. */
  kanto: boolean;
  onClose: () => void;
  onSaved: () => void;
}

type Step = BattleKind | "people" | "summary";

/** The songs of the game. On winning, the two regions share them. */
const GAMES: Record<BattleKind, [string, string]> = {
  wild: ["MUS_VS_WILD", "MUS_RG_VS_WILD"],
  wild_win: ["MUS_VICTORY_WILD", "MUS_VICTORY_WILD"],
  trainer: ["MUS_VS_TRAINER", "MUS_RG_VS_TRAINER"],
  trainer_win: ["MUS_VICTORY_TRAINER", "MUS_VICTORY_TRAINER"],
  leader: ["MUS_VS_GYM_LEADER", "MUS_RG_VS_GYM_LEADER"],
  leader_win: ["MUS_VICTORY_GYM_LEADER", "MUS_VICTORY_TRAINER"],
};

/** What sounds in each battle, a question for each. */
export default function BattleMusicWizard({ root, data, view, kanto, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [draft, setDraft] = useState<BattleMusic>(view.battle);
  /** The battle, or the trainer, whose song is being picked. */
  const [picking, setPicking] = useState<{ kind: BattleKind } | { who: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const steps: Step[] = [...BATTLES, ...(view.trainers.length > 0 ? (["people"] as const) : []), "summary"];
  const step = steps[at];
  const song = (id: string) => data.music.find((m) => m.id === id)?.name ?? "…";
  const people = draft.people ?? {};
  const put = (who: string, id: string | null) => {
    const rest = Object.fromEntries(Object.entries(people).filter(([key]) => key !== who));
    setDraft({ ...draft, people: id ? { ...rest, [who]: id } : rest });
  };
  const listen = (id: string) => <Listen id={id} name={song(id)} get={() => api.hear(root, id)} />;

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      await api.saveBattleMusic(root, battleOf(draft));
      onSaved();
      onClose();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const chosen = !picking ? null : "kind" in picking ? draft[picking.kind] : people[picking.who];
  const lines: [string, string][] = [
    ...BATTLES.map((k): [string, string] => [t(`sonido.battle.${k}.name`), draft[k] ? song(draft[k]) : t("sonido.battle.game")]),
    ...view.trainers.flatMap((p): [string, string][] => (people[p.key] ? [[t("sonido.battle.against", { name: p.name }), song(people[p.key])]] : [])),
  ];

  return (
    <>
      <Wizard
        guide="plays"
        title={t("sonido.battle.title")}
        step={at}
        total={steps.length}
        onClose={onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={() => void next()}
        nextLabel={step === "summary" ? t("sonido.keep") : undefined}
        busy={busy}
      >
        {step !== "people" && step !== "summary" && (
          <>
            <h3>{t(`sonido.battle.${step}.ask`)}</h3>
            <p className="muted small">{t(`sonido.battle.${step}.help`)}</p>
            <div className="choices one">
              <div className="heard">
                <button className={!draft[step] ? "choice active" : "choice"} data-battle="game" aria-pressed={!draft[step]} onClick={() => setDraft({ ...draft, [step]: null })}>
                  <strong>{t("sonido.battle.game")}</strong>
                  <small className="muted">{song(GAMES[step][kanto ? 1 : 0])}</small>
                </button>
                {listen(GAMES[step][kanto ? 1 : 0])}
              </div>
              <div className="heard">
                <button className={draft[step] ? "choice active" : "choice"} data-battle="other" aria-pressed={!!draft[step]} aria-haspopup="dialog" onClick={() => setPicking({ kind: step })}>
                  <strong>{t("sonido.battle.other")}</strong>
                  <small className="muted">{draft[step] ? song(draft[step] ?? "") : t("sonido.battle.otherHelp")}</small>
                </button>
                {draft[step] && listen(draft[step] ?? "")}
              </div>
            </div>
          </>
        )}
        {step === "people" && (
          <>
            <h3>{t("sonido.battle.askPeople")}</h3>
            <p className="muted small">{t("sonido.battle.peopleHelp")}</p>
            <ul className="rivals">
              {view.trainers.map((p) => (
                <li key={p.key} data-rival={p.key}>
                  <span>
                    <strong>{p.name}</strong> <small className="muted">{placeName(p.map)}</small>
                  </span>
                  {people[p.key] && listen(people[p.key])}
                  <button aria-haspopup="dialog" onClick={() => setPicking({ who: p.key })}>
                    {people[p.key] ? song(people[p.key]) : t("sonido.battle.likeOthers")}
                  </button>
                  {people[p.key] && (
                    <button className="ghost small" onClick={() => put(p.key, null)}>
                      {t("sonido.battle.back")}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          </>
        )}
        {step === "summary" && (
          <>
            <h3>{t("sonido.battle.summary")}</h3>
            <dl className="summary">
              {lines.map(([k, v], i) => (
                <Fragment key={i}>
                  <dt>{k}</dt>
                  <dd>{v}</dd>
                </Fragment>
              ))}
            </dl>
            <p className="muted small">{t("sonido.battle.note")}</p>
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && (
        <Picker
          title={t("picker.music")}
          items={songItems(data.music)}
          value={chosen ?? ""}
          listen={(id) => api.hear(root, id)}
          onPick={(id) => {
            if ("kind" in picking) setDraft({ ...draft, [picking.kind]: id });
            else put(picking.who, id);
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
