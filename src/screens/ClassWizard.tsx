import { useState } from "react";
import { api, type OwnClass, type TrainerMaterial } from "../lib/api";
import { isOwnClass } from "../lib/classes";
import { oncePerName } from "../lib/search";
import { ListAsk, NameAsk, oddIn, OneAsk, Summary } from "../components/Asks";
import { useRead } from "../components/useRead";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The one to change, or `null` for a new one. */
  editing: OwnClass | null;
  /** Letters its name can have. */
  letters: number;
  onClose: () => void;
  onSaved: (kept: OwnClass) => void;
}

type Step = "name" | "money" | "music" | "look";
const STEPS: Step[] = ["name", "money", "music", "look"];
const MONEY = ["little", "normal", "much"] as const;
/** What each one gives for a Pokémon of level 10, as the game counts it. */
const AT_TEN = { little: 160, normal: 400, much: 1000 };
const ANY = "any";

/** «Una clase de entrenador»: what they are called in the battles, how much they give and the music they come with. */
export default function ClassWizard({ root, editing, letters, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [name, setName] = useState(editing?.name ?? "");
  const [money, setMoney] = useState<OwnClass["money"]>(editing?.money ?? "normal");
  const [how, setHow] = useState<"any" | "like">(editing?.like ? "like" : ANY);
  const [like, setLike] = useState(editing?.like ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<OwnClass | null>(null);
  const step = STEPS[at];
  const material: TrainerMaterial | null = useRead(() => api.trainerMaterial(root), setError, step === "music" || !!editing?.like);
  const known = oncePerName((material?.kit.classes ?? []).filter((c) => !isOwnClass(c.id)), like);
  const music = how === "any" ? t("mundo.classes.music.any") : (known.find((c) => c.id === like)?.name ?? "");
  const typed = name.trim();
  const odd = oddIn(name, null);

  const next = async () => {
    setError(null);
    if (step !== "look") return setAt(at + 1);
    setBusy(true);
    try {
      const kept = await api.saveClass(root, { id: editing?.id ?? "", name: typed, money, ...(how === "like" ? { like } : {}) });
      onSaved(kept);
      setDone(kept);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t(editing ? "mundo.classes.titleEdit" : "mundo.classes.titleNew");
  if (done) {
    return (
      <Wizard
        guide="trainerClass"
        title={title}
        step={null}
        total={STEPS.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("mundo.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("mundo.classes.done", { name: done.name })}</div>
        <p>{t("mundo.classes.doneHelp")}</p>
      </Wizard>
    );
  }

  const goOn: Record<Step, boolean> = { name: typed !== "" && [...typed].length <= letters && !odd, money: true, music: how === "any" || (!!like && known.some((c) => c.id === like)), look: true };
  return (
    <Wizard guide="trainerClass" title={title} step={at} total={STEPS.length} wide={step === "music"} onClose={onClose} onBack={at > 0 ? () => setAt(at - 1) : undefined} onNext={next} nextLabel={step === "look" ? t("mundo.save") : undefined} nextDisabled={!goOn[step]} busy={busy}>
      {step === "name" && (
        <>
          <h3>{t("mundo.classes.name.ask")}</h3>
          <NameAsk id="class-name" value={name} onChange={setName} most={letters} odd={odd} help={t("mundo.classes.name.help", { most: letters })} />
          {typed && (
            <p className="fighter-says">
              {t("personWizard.inBattle")} <strong>{typed} Marina</strong>
            </p>
          )}
        </>
      )}

      {step === "money" && (
        <>
          <h3>{t("mundo.classes.money.ask")}</h3>
          <OneAsk value={money} onPick={setMoney} list={MONEY.map((id) => ({ id, name: t(`mundo.classes.money.${id}`), help: t(`mundo.classes.money.${id}Help`, { n: AT_TEN[id] }) }))} />
        </>
      )}

      {step === "music" && (
        <>
          <h3>{t("mundo.classes.music.ask")}</h3>
          <OneAsk value={how} onPick={setHow} list={([ANY, "like"] as const).map((id) => ({ id, name: t(`mundo.classes.music.${id}`), help: t(`mundo.classes.music.${id}Help`) }))} />
          {how === "like" &&
            (material ? (
              <ListAsk id="class-like" items={known.map((c) => ({ id: c.id, name: c.name, english: c.english }))} value={like} onPick={setLike}>
                <p>{t("mundo.classes.music.said", { name: music })}</p>
              </ListAsk>
            ) : (
              <p className="muted">{t("journey.loading")}</p>
            ))}
        </>
      )}

      {step === "look" && (
        <>
          <h3>{t("mundo.classes.look.ask", { name: typed })}</h3>
          <Summary
            rows={[
              [t("mundo.classes.look.name"), typed],
              [t("mundo.classes.look.money"), t(`mundo.classes.money.${money}`)],
              [t("mundo.classes.look.music"), music],
            ]}
          />
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
