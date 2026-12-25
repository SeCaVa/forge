import { Fragment, useEffect, useRef, useState } from "react";
import { api, type Song, type SongAgain, type SoundView } from "../lib/api";
import { clock, draftOf, left, marked, moment, momentsProblem, newSong, room, songFile, songSteps, SONG_NAME_MAX, takes, tuneOf, VOLUMES, type Repeat, type SongDraft } from "../lib/sound";
import ErrorBox from "../components/ErrorBox";
import Listen from "../components/Listen";
import Wizard from "../components/Wizard";
import { t } from "../i18n";
import { typedNumber } from "../lib/format";

interface Props {
  root: string;
  view: SoundView;
  /** The one being changed, or `null` for a new one. */
  editing: Song | null;
  onClose: () => void;
  onSaved: () => void;
}

/** What is known of a file once the core has read it: how long it is and what does not fit. */
interface Read {
  seconds: number;
  parts: number;
  left_out: number;
  marks?: SongAgain;
}

const REPEATS: Repeat[] = ["whole", "part", "once"];

/** «Traer una canción»: the file, how it repeats, how loud it is and its name. It can be heard at every step. */
export default function SongWizard({ root, view, editing, onClose, onSaved }: Props) {
  const [at, setAt] = useState(0);
  const [draft, setDraft] = useState<SongDraft>(() => (editing ? draftOf(editing) : newSong));
  const [read, setRead] = useState<Read | null>(null);
  const [reading, setReading] = useState(false);
  const [fileError, setFileError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [saved, setSaved] = useState<Song | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const kind = draft.file?.kind ?? editing?.kind ?? null;
  const steps = songSteps(kind, draft.repeat);
  const step = steps[Math.min(at, steps.length - 1)];
  const change = (more: Partial<SongDraft>) => setDraft((d) => ({ ...d, ...more }));
  const seconds = read?.seconds ?? 0;

  /** How long it is whole, and what of it does not fit. */
  const look = async (d: SongDraft): Promise<Read> => {
    const { song, marks } = await api.trySong(root, tuneOf({ ...d, repeat: "once" }, editing), d.file?.data ?? null, true);
    return { ...song.made, marks };
  };
  // The one that is there is read again to know it whole.
  useEffect(() => {
    if (!editing) return;
    let live = true;
    look(draft)
      .then((r) => live && setRead(r))
      .catch((e) => live && setFileError(e));
    return () => {
      live = false;
    };
  }, []);

  const bring = async (file: File | undefined) => {
    if (!file) return;
    setFileError(null);
    setReading(true);
    try {
      const brought = await songFile(file);
      const now = { ...draft, file: brought, small: brought.kind === "audio" && draft.small, name: draft.name || brought.name };
      const found = await look(now);
      setDraft({ ...now, ...(found.marks ? marked(found.marks) : { repeat: "whole" as const, from: "", to: "" }) });
      setRead(found);
    } catch (e) {
      setFileError(e);
    } finally {
      setReading(false);
      if (input.current) input.current.value = "";
    }
  };

  const name = draft.name.trim();
  const taken = view.songs.some((s) => s.id !== editing?.id && s.name.toLowerCase() === name.toLowerCase());
  const problem = draft.repeat === "part" ? momentsProblem(draft, seconds) : null;
  const ready = { file: !!read && !reading, repeat: true, from: !problem && (draft.from.trim() !== "" || draft.to.trim() !== ""), volume: true, size: true, name: name !== "" && !taken, summary: true }[step];

  const hear = async (d: SongDraft, seam = false) => (await api.trySong(root, tuneOf(d, editing), d.file?.data ?? null, seam)).sound;
  /** Two that would sound the same are the same button. */
  const listen = (d: SongDraft, label?: string, seam = false) => (
    <Listen id={`song ${JSON.stringify([editing?.id, d.file?.name, d.file?.data.length, d.repeat, d.repeat === "part" && [d.from, d.to], d.volume, d.small, seam])}`} name={name || t("sonido.song.this")} label={label} get={() => hear(d, seam)} disabled={!read} />
  );
  const free = left(view.space);
  const weight = kind === "audio" ? takes(seconds, draft.small) : null;
  const tight = weight !== null && free !== null && weight > free;

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      setSaved(await api.saveSong(root, tuneOf(draft, editing), draft.file?.data ?? null));
      onSaved();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = editing ? t("sonido.song.titleEdit", { name: editing.name }) : t("sonido.song.title");
  if (saved) {
    return (
      <Wizard
        guide="song"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("sonido.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(editing ? "sonido.song.changed" : "sonido.song.done", { name: saved.name })}</div>
        <p>{t("sonido.song.where")}</p>
        <p>
          <Listen id={saved.id} name={saved.name} label={t("sonido.song.hear")} get={() => api.hear(root, saved.id)} />
        </p>
      </Wizard>
    );
  }

  const choice = (on: boolean, id: string, words: string, help: string, press: () => void, beside?: SongDraft) => (
    <div key={id} className="heard">
      <button className={on ? "choice active" : "choice"} data-answer={id} aria-pressed={on} onClick={press}>
        <strong>{words}</strong>
        <small className="muted">{help}</small>
      </button>
      {beside && listen(beside)}
    </div>
  );
  const repeats = (r: Repeat) => (r === "part" && draft.repeat === "part" && !problem ? t("sonido.song.partFrom", { from: clock(moment(draft.from) ?? 0) }) : t(`sonido.song.repeats.${r}Help`));
  const place = (which: "from" | "to") => {
    const now = draft[which].trim() === "" ? (which === "from" ? 0 : seconds) : (moment(draft[which]) ?? 0);
    return (
      <div className="moment">
        <label htmlFor={`song-${which}`}>{t(`sonido.song.${which}`)}</label>
        <input type="range" id={`song-${which}`} min={0} max={Math.round(seconds * 10) / 10} step={0.1} value={Math.min(now, seconds)} onChange={(e) => change({ [which]: typedNumber(e.target.value) })} />
        <input className="amount" data-moment={which} aria-label={t(`sonido.song.${which}`)} value={draft[which]} placeholder={which === "from" ? "0:00" : clock(seconds)} onChange={(e) => change({ [which]: e.target.value })} />
      </div>
    );
  };

  return (
    <Wizard
      guide="song"
      title={title}
      step={at}
      total={steps.length}
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={() => void next()}
      nextLabel={step === "summary" ? t(editing ? "sonido.keep" : "sonido.song.save") : undefined}
      nextDisabled={!ready}
      busy={busy}
      unsaved={!!draft.file}
    >
      {step === "file" && (
        <>
          <h3>{t(editing ? "sonido.song.askFileEdit" : "sonido.song.askFile")}</h3>
          <p>{t("sonido.song.fileHelp")}</p>
          <div className="row">
            <button className={draft.file || editing ? "" : "primary"} onClick={() => input.current?.click()} disabled={reading}>
              {t(draft.file || editing ? "sonido.otherFile" : "sonido.pickFile")}
            </button>
            <input ref={input} className="file-hidden" data-file="song" type="file" accept=".mid,.midi,audio/*,.mp3,.wav,.ogg,.m4a,.flac" onChange={(e) => void bring(e.target.files?.[0])} />
            <span className="muted small" data-picked>
              {reading ? t("sonido.reading") : draft.file ? draft.file.name : editing ? t("sonido.keptFile") : t("sonido.noFile")}
            </span>
          </div>
          {read && kind && !reading && (
            <>
              <p data-read>{t(`sonido.song.read.${kind}`, { time: clock(seconds), n: read.parts })}</p>
              {read.left_out > 0 && <p className="warn-text small">{t(read.left_out === 1 ? "sonido.song.leftOutOne" : "sonido.song.leftOut", { n: read.left_out })}</p>}
              <p>{listen(draft, t("sonido.song.hear"))}</p>
            </>
          )}
          <details>
            <summary>{t("sonido.song.which")}</summary>
            <p className="small">{t("sonido.song.whichMidi")}</p>
            <p className="small">{t("sonido.song.whichAudio")}</p>
          </details>
          <ErrorBox error={fileError} />
        </>
      )}

      {step === "repeat" && (
        <>
          <h3>{t("sonido.song.askRepeat")}</h3>
          {read?.marks && <p className="muted small">{t("sonido.song.marks", { from: clock(read.marks.from) })}</p>}
          <div className="choices one">{REPEATS.map((r) => choice(draft.repeat === r, r, t(`sonido.song.repeats.${r}`), repeats(r), () => change({ repeat: r })))}</div>
        </>
      )}

      {step === "from" && (
        <>
          <h3>{t("sonido.song.askFrom")}</h3>
          <p className="muted small">{t(kind === "midi" ? "sonido.song.fromHelpMidi" : "sonido.song.fromHelp", { time: clock(seconds) })}</p>
          {place("from")}
          {place("to")}
          {problem ? <p className="warn-text small">{t(`sonido.song.${problem}`)}</p> : <p>{listen(draft, t("sonido.song.seam"), true)}</p>}
        </>
      )}

      {step === "volume" && (
        <>
          <h3>{t("sonido.song.askVolume")}</h3>
          <div className="choices one">
            {VOLUMES.map((v) => choice(draft.volume === v, `${v}`, t(`sonido.song.volumes.${v}`), t(`sonido.song.volumes.${v}Help`), () => change({ volume: v }), { ...draft, volume: v }))}
          </div>
          <p className="muted small">{t("sonido.song.volumeHelp")}</p>
        </>
      )}

      {step === "size" && (
        <>
          <h3>{t("sonido.song.askSize")}</h3>
          <div className="choices one">
            {[false, true].map((small) =>
              choice(draft.small === small, small ? "half" : "whole", t(small ? "sonido.song.half" : "sonido.song.full"), t(small ? "sonido.song.halfHelp" : "sonido.song.fullHelp", { room: room(takes(seconds, small)) }), () => change({ small }), { ...draft, small }),
            )}
          </div>
          <p className={tight ? "warn-text small" : "muted small"}>{t(free === null ? "sonido.roomUnknown" : tight ? "sonido.song.tight" : "sonido.song.left", { room: free === null ? "" : room(free) })}</p>
        </>
      )}

      {step === "name" && (
        <>
          <h3>{t("sonido.song.askName")}</h3>
          <input id="song-name" autoFocus maxLength={SONG_NAME_MAX} value={draft.name} onChange={(e) => change({ name: e.target.value })} />
          {taken ? <p className="warn-text small">{t("errors.sound_name_taken")}</p> : <p className="muted small">{t("sonido.song.nameHelp")}</p>}
        </>
      )}

      {step === "summary" && (
        <>
          <h3>{t("sonido.song.summary", { name })}</h3>
          <dl className="summary">
            {(
              [
                [t("sonido.song.sumTime"), clock(seconds)],
                [t("sonido.song.sumRepeat"), draft.repeat === "part" ? t("sonido.song.partFrom", { from: clock(moment(draft.from) ?? 0) }) : t(`sonido.song.repeats.${draft.repeat}`)],
                [t("sonido.song.sumVolume"), t(`sonido.song.volumes.${VOLUMES.find((v) => v === draft.volume) ?? 100}`)],
                ...(weight === null ? [] : [[t("sonido.song.sumRoom"), room(weight)]]),
              ] as [string, string][]
            ).map(([k, v]) => (
              <Fragment key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </Fragment>
            ))}
          </dl>
          <p>{listen(draft, t("sonido.song.hear"))}</p>
          <ErrorBox error={error} />
        </>
      )}
    </Wizard>
  );
}
