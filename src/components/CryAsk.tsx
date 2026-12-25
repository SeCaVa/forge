import { useRef, useState } from "react";
import { api, type GameData } from "../lib/api";
import { cryFrom, PITCHES, songFile, SPEEDS, type CryDraft, type CryHow, type CryStep } from "../lib/sound";
import ErrorBox from "./ErrorBox";
import Listen from "./Listen";
import Picker from "./Picker";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  step: CryStep;
  draft: CryDraft;
  onChange: (draft: CryDraft) => void;
  /** Whose cry it is. */
  name: string;
  /** Itself, if it is already in the project. */
  me: string | null;
  /** The Pokémon of the game whose cry it has if nothing is changed: itself, or the one it is like. */
  natural: string;
}

const HOWS: CryHow[] = ["same", "other", "changed", "own"];
const SIGNS: Record<CryHow, string> = { same: "🐾", other: "🔁", changed: "🎚", own: "🎤" };

/** The questions about the cry of a Pokémon, one at a time: of whose it is, how it is changed and the file it comes from. */
export default function CryAsk({ root, data, step, draft, onChange, name, me, natural }: Props) {
  const [picking, setPicking] = useState(false);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const input = useRef<HTMLInputElement>(null);
  const called = (id: string) => data.species.find((c) => c.id === id)?.name ?? "…";
  const change = (more: Partial<CryDraft>) => onChange({ ...draft, ...more });

  const bring = async (file: File | undefined) => {
    if (!file) return;
    setError(null);
    setReading(true);
    try {
      const { data } = await songFile(file, "audio");
      // The core says whether there is something to be heard in it.
      await api.tryCry(root, { kind: "own" }, data);
      change({ file: { name: file.name, data } });
    } catch (e) {
      setError(e);
    } finally {
      setReading(false);
      if (input.current) input.current.value = "";
    }
  };
  const hear = async (d: CryDraft): Promise<string> => {
    // The one that is kept is in the project, and not here.
    if (d.how === "own" && !d.file && me) return api.hear(root, me);
    return (await api.tryCry(root, cryFrom(d, natural) ?? { kind: "other", species: natural }, d.file?.data ?? null)).sound;
  };
  const listen = (d: CryDraft, words: string, label?: string) => (
    <Listen id={`cry ${me ?? ""} ${JSON.stringify([d.how, d.species, d.pitch, d.speed, d.file?.name, d.file?.data.length])}`} name={words} label={label} get={() => hear(d)} />
  );
  const list = picking && (
    <Picker
      title={t("sonido.cry.pick")}
      items={data.species.filter((c) => !c.id.startsWith("SPECIES_FORGE_")).map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
      value={draft.species ?? ""}
      listen={async (id) => (await api.tryCry(root, { kind: "other", species: id }, null)).sound}
      onPick={(species) => {
        change({ species, ...(step === "cry" ? { how: "other" as const } : {}) });
        setPicking(false);
      }}
      onClose={() => setPicking(false)}
    />
  );

  /** The person's recording is only in the project, and with this answer it goes. */
  const lost = draft.kept && (draft.how !== "own" || !!draft.file) && <p className="warn-text small">{t("sonido.cry.lost")}</p>;

  if (step === "cry") {
    const help: Record<CryHow, string> = {
      same: t(natural === me ? "sonido.cry.sameHelp" : "sonido.cry.likeHelp"),
      other: draft.how === "other" && draft.species ? called(draft.species) : t("sonido.cry.otherHelp"),
      changed: t("sonido.cry.changedHelp"),
      own: t("sonido.cry.ownHelp"),
    };
    const press = (how: CryHow) => {
      if (how === "other") return setPicking(true);
      // Changed, it starts from its own.
      if (how !== draft.how) change({ how, species: null });
    };
    return (
      <>
        <h3>{t("sonido.cry.ask", { name })}</h3>
        <div className="choices one">
          {HOWS.map((how) => (
            <div key={how} className="heard">
              <button className={draft.how === how ? "choice active" : "choice"} data-cry={how} aria-pressed={draft.how === how} aria-haspopup={how === "other" ? "dialog" : undefined} onClick={() => press(how)}>
                <strong>
                  {SIGNS[how]} {how === "same" && natural !== me ? t("sonido.cry.like", { name: called(natural) }) : t(`sonido.cry.${how}`)}
                </strong>
                <small className="muted">{help[how]}</small>
              </button>
              {how === "same" && listen({ ...draft, how: "same" }, called(natural))}
              {how === "other" && draft.how === "other" && draft.species && listen(draft, called(draft.species))}
            </div>
          ))}
        </div>
        {lost}
        {list}
      </>
    );
  }

  if (step === "cryTune") {
    const scale = (what: "pitch" | "speed", all: readonly number[]) => (
      <div className="scale" role="group" aria-label={t(`sonido.cry.${what}`)}>
        <strong>{t(`sonido.cry.${what}`)}</strong>
        <div>
          {all.map((n, i) => (
            <button key={n} className={draft[what] === n ? "active" : ""} data-scale={`${what}-${n}`} aria-pressed={draft[what] === n} onClick={() => change({ [what]: n })}>
              {t(`sonido.cry.${what}s.${i}`)}
            </button>
          ))}
        </div>
      </div>
    );
    return (
      <>
        <h3>{t("sonido.cry.askTune")}</h3>
        <p className="muted small">
          {t("sonido.cry.from", { name: called(draft.species ?? natural) })}{" "}
          <button className="link" onClick={() => setPicking(true)}>
            {t("sonido.cry.fromOther")}
          </button>
        </p>
        {scale("pitch", PITCHES)}
        {scale("speed", SPEEDS)}
        <p>{listen(draft, name, t("sonido.cry.hear"))}</p>
        {list}
      </>
    );
  }

  return (
    <>
      <h3>{t("sonido.cry.askFile")}</h3>
      <p className="muted small">{t("sonido.cry.fileHelp")}</p>
      <div className="row">
        <button className={draft.file || draft.kept ? "" : "primary"} onClick={() => input.current?.click()} disabled={reading}>
          {t(draft.file || draft.kept ? "sonido.otherFile" : "sonido.pickFile")}
        </button>
        <input ref={input} className="file-hidden" data-file="cry" type="file" accept="audio/*,.wav,.mp3,.ogg,.m4a,.flac" onChange={(e) => void bring(e.target.files?.[0])} />
        <span className="muted small" data-picked>
          {reading ? t("sonido.reading") : draft.file ? draft.file.name : draft.kept ? t("sonido.keptFile") : t("sonido.noFile")}
        </span>
      </div>
      {(draft.file || draft.kept) && <p>{listen(draft, name, t("sonido.cry.hear"))}</p>}
      {lost}
      <ErrorBox error={error} />
    </>
  );
}
