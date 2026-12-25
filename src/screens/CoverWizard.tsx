import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, isForgeError, type Cover, type CoverPreview, type CoverView, type GameData, type Project } from "../lib/api";
import { coverChanged, coverOf, draftOf, GAME_COVER, lacks, stepsOf, type CoverDraft } from "../lib/cover";
import { asPng } from "../lib/image";
import { songItems } from "../lib/sound";
import { SCREEN } from "../lib/movie";
import { INTRO } from "../lib/movieDraft";
import DrawImage, { DrawButton, type Touch } from "../components/DrawImage";
import ErrorBox, { errorText } from "../components/ErrorBox";
import Listen from "../components/Listen";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { useChecked } from "../components/useChecked";
import MovieWizard from "./MovieWizard";
import { t } from "../i18n";
import { quoted } from "../lib/format";

interface Props {
  project: Project;
  cover: CoverView;
  /** `null` while it is being read. */
  data: GameData | null;
  /** The people of the project, by their constant. */
  people: Record<string, string>;
  onClose: () => void;
  onSaved: () => void;
}

/** The person's two images. */
type Which = "logo" | "picture";

/** An image that has just been picked. The number tells it from any other. */
interface Picked {
  name: string;
  data: string;
  n: number;
}

/** Longest line anyone would write: the core tells what really fits. */
const MOST_WORDS = 40;

/** What is wrong with what is written to start with, and with nothing else. */
const WORDS_WRONG = ["cover_letter", "cover_words_long"];

/** «Portada e intro»: what the player sees when the game is switched on, as the original game has it or the person's way. */
export default function CoverWizard({ project, cover, data, people, onClose, onSaved }: Props) {
  const root = project.root;
  const [at, setAt] = useState(0);
  const [draft, setDraft] = useState<CoverDraft>(() => draftOf(cover.settings));
  const [picked, setPicked] = useState<Partial<Record<Which, Picked>>>({});
  const [pickError, setPickError] = useState<Partial<Record<Which, unknown>>>({});
  const [reading, setReading] = useState(false);
  /** The one that is being drawn. */
  const [drawing, setDrawing] = useState<{ which: Which; touch: Touch | null } | null>(null);
  const [listening, setListening] = useState(false);
  /** Their own opening: whether there is one, and whether it is being made. */
  const [filmed, setFilmed] = useState(!!cover.has_intro);
  const [filming, setFilming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  const images = useRef(0);

  const change = (what: Partial<CoverDraft>) => setDraft({ ...draft, ...what });
  const have = { logo: !!picked.logo || cover.has_logo, picture: !!picked.picture || cover.has_picture, intro: filmed };
  const custom = draft.how === "custom";
  const steps = stepsOf(draft);
  const step = steps[Math.min(at, steps.length - 1)];
  const chosen = coverOf(draft, have);
  const newLogo = chosen.own_logo ? (picked.logo ?? null) : null;
  const newPicture = chosen.back === "mine" ? (picked.picture ?? null) : null;

  // The title screen with the choices so far. The song is not seen, nor are words that cannot be drawn in the
  // questions that are not about them: with those there would be nothing to see.
  const [undrawn, setUndrawn] = useState<string | null>(null);
  const looked: Cover = step !== "words" && step !== "summary" && chosen.start !== null && chosen.start === undrawn ? { ...chosen, start: null } : chosen;
  const seen = JSON.stringify([{ ...looked, music: null }, newLogo?.n, newPicture?.n]);
  const look = useChecked(seen, () => api.coverPreview(root, looked, newLogo?.data ?? null, newPicture?.data ?? null), 120);
  // While a letter has no drawing, the last one that could be drawn stays.
  const last = useRef<CoverPreview | null>(null);
  if (look.found) last.current = look.found;
  const shown = last.current;
  const odd = look.settled && isForgeError(look.error) && WORDS_WRONG.includes(look.error.code);
  useEffect(() => {
    if (odd) setUndrawn(looked.start);
  }, [odd, looked.start]);

  // The same in the other colours, only while they are being looked at.
  const tinting = step === "back" && draft.back === "tint";
  const bare: Cover = { ...looked, back: "game", tint: 0, music: null };
  const tints = useChecked(tinting ? JSON.stringify([bare, newLogo?.n]) : "", () => (tinting ? api.coverTints(root, bare, newLogo?.data ?? null) : Promise.resolve(null)), 0);

  /** An image the game cannot take is not picked: there stays what there was, with the reason. */
  const take = async (which: Which, name: string, data: string) => {
    if (which === "logo") await api.coverPreview(root, { ...GAME_COVER, own_logo: true }, data, null);
    else await api.coverPreview(root, { ...GAME_COVER, back: "mine" }, null, data);
    images.current += 1;
    setPicked({ ...picked, [which]: { name, data, n: images.current } });
  };

  const pick = async (which: Which, file: File) => {
    setPickError({ ...pickError, [which]: null });
    setReading(true);
    try {
      await take(which, file.name, await asPng(file, { big: "logo_big", bad: "logo_bad" }));
    } catch (e) {
      setPickError({ ...pickError, [which]: e });
    } finally {
      setReading(false);
    }
  };

  /** The sheet for one of them: with the one there is, whenever it was picked, or empty. */
  const draw = async (which: Which) => {
    setPickError({ ...pickError, [which]: null });
    setReading(true);
    try {
      setDrawing({ which, touch: have[which] ? { image: await api.coverAlone(root, which === "logo", picked[which]?.data ?? null) } : null });
    } catch (e) {
      setPickError({ ...pickError, [which]: e });
    } finally {
      setReading(false);
    }
  };

  const next = async () => {
    setError(null);
    if (step !== "summary") {
      setAt(at + 1);
      return;
    }
    setBusy(true);
    try {
      await api.saveCover(root, { ...chosen, format: cover.settings.format }, newLogo?.data ?? null, newPicture?.data ?? null);
      onSaved();
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (done) {
    return (
      <Wizard
        guide="cover"
        title={t("coverWizard.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("coverWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("coverWizard.done")}</div>
      </Wizard>
    );
  }

  const fit = chosen.own_logo ? (shown?.fit ?? null) : null;
  const filled = chosen.back === "mine" ? (shown?.filled ?? null) : null;
  const song = data?.music.find((m) => m.id === draft.song)?.name ?? "…";
  const note = chosen.back === "mine" ? "coverWizard.previewNoteMine" : "coverWizard.previewNote";
  const screen = shown && (
    <figure className="title-preview">
      <img src={shown.imagen} width={480} height={320} alt={t("coverWizard.previewAlt")} />
      <figcaption className="muted small">{t(`${note}.${project.manifest.game}`)}</figcaption>
    </figure>
  );

  /** The song that would be heard, to hear it now. */
  const heard = draft.music === "game" ? { id: "MUS_TITLE", name: t("coverWizard.music.game") } : draft.music === "other" && draft.song ? { id: draft.song, name: song } : null;

  /** One of the answers of a question. The one that opens a list waits for what goes in it. */
  const answer = (on: boolean, id: string, name: string, help: string, press: () => void, list?: { ready: boolean }) => (
    <button key={id} className={on ? "choice active" : "choice"} data-answer={id} aria-pressed={on} aria-haspopup={list && "dialog"} disabled={list && !list.ready} onClick={press}>
      <strong>{name}</strong>
      <small className="muted">{help}</small>
    </button>
  );

  const picker = (which: Which) => {
    const kept = which === "logo" ? cover.has_logo : cover.has_picture;
    return (
      <>
        <PickImage first={!have[which]} busy={reading} onFile={(file) => void pick(which, file)} onDraw={() => void draw(which)}>
          {picked[which]?.name ?? t(kept ? "coverWizard.pick.saved" : "coverWizard.pick.none")}
        </PickImage>
        <p className="muted small">{which === "logo" ? t("coverWizard.logo.hint", { w: cover.logo_width, h: cover.logo_height }) : t("coverWizard.back.hint")}</p>
        <ErrorBox error={pickError[which]} />
      </>
    );
  };

  return (
    <>
      <Wizard
        guide="cover"
        title={t("coverWizard.title")}
        step={at}
        total={steps.length}
        wide
        // Escape closes the list on top first, not the whole wizard.
        onClose={listening ? () => setListening(false) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t("coverWizard.save") : undefined}
        nextDisabled={reading || lacks(step, draft, have) || ((step === "words" || step === "summary") && odd)}
        checking={step === "words" && draft.words === "mine" && !look.settled}
        busy={busy}
      >
        {step === "how" && (
          <>
            <h3>{t("coverWizard.askHow")}</h3>
            <p className="muted small">{t("coverWizard.howHelp")}</p>
            <div className="choices">
              {answer(!custom, "original", t("coverWizard.how.original"), t("coverWizard.how.originalHelp"), () => change({ how: "original" }))}
              {answer(custom, "custom", `✍ ${t("coverWizard.how.custom")}`, t("coverWizard.how.customHelp"), () => change({ how: "custom" }))}
            </div>
          </>
        )}

        {step === "intro" && (
          <>
            <h3>{t("coverWizard.askIntro")}</h3>
            <div className="choices">
              {answer(draft.intro === "game", "keep", `🎬 ${t("coverWizard.intro.keep")}`, t("coverWizard.intro.keepHelp"), () => change({ intro: "game" }))}
              {answer(draft.intro === "mine", "mine", `🎞 ${t("coverWizard.intro.mine")}`, t("coverWizard.intro.mineHelp"), () => change({ intro: "mine" }))}
              {answer(draft.intro === "none", "skip", `⏭ ${t("coverWizard.intro.skip")}`, t("coverWizard.intro.skipHelp"), () => change({ intro: "none" }))}
            </div>
            {draft.intro === "mine" && (
              <div className="row">
                <button className={filmed ? "" : "primary"} data-answer="film" onClick={() => setFilming(true)}>
                  {t(filmed ? "coverWizard.intro.mineChange" : "coverWizard.intro.mineMake")}
                </button>
                <span className="muted small">{t(filmed ? "coverWizard.intro.mineSaved" : "coverWizard.intro.mineNone")}</span>
              </div>
            )}
            <p className="muted small">{t("coverWizard.intro.always")}</p>
          </>
        )}

        {step === "logo" && (
          <>
            <h3>{t("coverWizard.askLogo")}</h3>
            <div className="choices">
              {answer(!draft.ownLogo, "game", t("coverWizard.logo.game"), t("coverWizard.logo.gameHelp"), () => change({ ownLogo: false }))}
              {answer(draft.ownLogo, "mine", `🖼 ${t("coverWizard.logo.mine")}`, t("coverWizard.logo.mineHelp"), () => change({ ownLogo: true }))}
            </div>
            {draft.ownLogo && picker("logo")}
            {fit && (
              <ul className="fit-notes small">
                <li>
                  {fit.width === fit.from_width && fit.height === fit.from_height
                    ? t("coverWizard.logo.fitSame", { w: fit.width, h: fit.height })
                    : t("coverWizard.logo.fitSmaller", { fw: fit.from_width, fh: fit.from_height, w: fit.width, h: fit.height })}
                </li>
                {fit.fewer_colours && <li>{t("coverWizard.pick.fewerColours")}</li>}
                {fit.solid && <li className="warn-text">{t("coverWizard.logo.solid")}</li>}
              </ul>
            )}
            {screen}
          </>
        )}

        {step === "version" && (
          <>
            <h3>{t("coverWizard.askVersion")}</h3>
            <p className="muted small">{t("coverWizard.versionHelp")}</p>
            <div className="choices">
              {answer(!draft.hideVersion, "keep", t("coverWizard.version.keep"), t("coverWizard.version.keepHelp"), () => change({ hideVersion: false }))}
              {answer(draft.hideVersion, "hide", `🚫 ${t("coverWizard.version.hide")}`, t("coverWizard.version.hideHelp"), () => change({ hideVersion: true }))}
            </div>
            {fit?.under_version && !draft.hideVersion && <p className="muted small">{t("coverWizard.version.overlap")}</p>}
            {screen}
          </>
        )}

        {step === "back" && (
          <>
            <h3>{t("coverWizard.askBack")}</h3>
            <div className="choices">
              {answer(draft.back === "game", "game", t("coverWizard.back.game"), t("coverWizard.back.gameHelp"), () => change({ back: "game" }))}
              {answer(draft.back === "tint", "tint", `🎨 ${t("coverWizard.back.tint")}`, t("coverWizard.back.tintHelp"), () => change({ back: "tint" }))}
              {answer(draft.back === "mine", "mine", `🖼 ${t("coverWizard.back.mine")}`, t("coverWizard.back.mineHelp"), () => change({ back: "mine" }))}
            </div>
            {tinting && (
              <>
                <h3>{t("coverWizard.back.askTint")}</h3>
                {!tints.found && !tints.error && <p className="muted small">{t("coverWizard.back.loading")}</p>}
                <ErrorBox error={tints.settled ? tints.error : null} />
                <div className="cover-tints">
                  {tints.found?.map((c, i) => (
                    <button key={c.tint} className={c.tint === draft.tint ? "active" : ""} data-tint={c.tint} aria-label={t("coverWizard.back.tintOne", { n: i + 1 })} aria-pressed={c.tint === draft.tint} onClick={() => change({ tint: c.tint })}>
                      <img className="pixel" src={c.imagen} width={180} height={120} alt="" />
                    </button>
                  ))}
                </div>
              </>
            )}
            {draft.back === "mine" && picker("picture")}
            {filled && (
              <ul className="fit-notes small">
                <li>{t("coverWizard.back.still")}</li>
                {filled.cut && <li>{t("coverWizard.back.cut")}</li>}
                {filled.bigger && <li>{t("coverWizard.back.bigger")}</li>}
                {filled.fewer_colours && <li>{t("coverWizard.pick.fewerColours")}</li>}
              </ul>
            )}
            {!tinting && screen}
          </>
        )}

        {step === "words" && (
          <>
            <h3>{t("coverWizard.askWords")}</h3>
            <p className="muted small">{t("coverWizard.wordsHelp")}</p>
            <div className="choices">
              {answer(draft.words === "game", "game", t("coverWizard.words.game"), t("coverWizard.words.gameHelp"), () => change({ words: "game" }))}
              {answer(draft.words === "mine", "mine", `✍ ${t("coverWizard.words.mine")}`, t("coverWizard.words.mineHelp"), () => change({ words: "mine" }))}
              {answer(draft.words === "none", "none", `🚫 ${t("coverWizard.words.none")}`, t("coverWizard.words.noneHelp"), () => change({ words: "none" }))}
            </div>
            {draft.words === "mine" && (
              <>
                <input
                  autoFocus
                  id="cover-words"
                  aria-label={t("coverWizard.words.write")}
                  value={draft.text}
                  maxLength={MOST_WORDS}
                  placeholder={t("coverWizard.words.placeholder")}
                  onChange={(e) => change({ text: e.target.value })}
                />
                {odd && <p className="error-text small">{errorText(look.error)}</p>}
              </>
            )}
            {screen}
          </>
        )}

        {step === "music" && (
          <>
            <h3>{t("coverWizard.askMusic")}</h3>
            <div className="choices">
              {answer(draft.music === "game", "game", `🎵 ${t("coverWizard.music.game")}`, t("coverWizard.music.gameHelp"), () => change({ music: "game" }))}
              {answer(draft.music === "other", "other", `🎶 ${t("coverWizard.music.other")}`, !data ? t("coverWizard.music.reading") : draft.music === "other" && draft.song ? song : t("coverWizard.music.otherHelp"), () => {
                change({ music: "other" });
                setListening(true);
              }, { ready: !!data })}
              {answer(draft.music === "none", "none", `🔇 ${t("coverWizard.music.none")}`, t("coverWizard.music.noneHelp"), () => change({ music: "none" }))}
            </div>
            {heard && (
              <p>
                <Listen id={heard.id} name={heard.name} label={t("sonido.listen", { name: heard.name })} get={() => api.hear(root, heard.id)} />
              </p>
            )}
            <p className="muted small">{t("coverWizard.music.hint")}</p>
          </>
        )}

        {step === "summary" && (
          <>
            <h3>{t("coverWizard.summary")}</h3>
            {!custom || (!coverChanged(chosen) && coverChanged(cover.settings)) ? (
              <p>
                {t("coverWizard.sumOriginal")} {coverChanged(cover.settings) && t("coverWizard.sumBack")} {(cover.has_logo || cover.has_picture) && t("coverWizard.sumKept")}
              </p>
            ) : !coverChanged(chosen) ? (
              <p>{t("coverWizard.sumNone")}</p>
            ) : (
              <dl className="summary">
                <dt>{t("coverWizard.sumIntro")}</dt>
                <dd>{t(chosen.own_intro ? "coverWizard.sumIntroMine" : chosen.skip_intro ? "coverWizard.sumIntroSkip" : "coverWizard.sumIntroKeep")}</dd>
                <dt>{t("coverWizard.sumLogo")}</dt>
                <dd>{chosen.own_logo ? (fit ? t("coverWizard.sumLogoMineSize", { w: fit.width, h: fit.height }) : t("coverWizard.sumLogoMine")) : t("coverWizard.sumLogoGame")}</dd>
                <dt>{t("coverWizard.sumVersion")}</dt>
                <dd>{t(chosen.hide_version ? "coverWizard.sumVersionHide" : "coverWizard.sumVersionKeep")}</dd>
                <dt>{t("coverWizard.sumBackdrop")}</dt>
                <dd>{t(chosen.back === "mine" ? "coverWizard.sumBackdropMine" : chosen.back === "tint" ? "coverWizard.sumBackdropTint" : "coverWizard.sumBackdropGame")}</dd>
                <dt>{t("coverWizard.sumWords")}</dt>
                <dd>{draft.words === "mine" ? quoted(draft.text.trim().toUpperCase()) : t(draft.words === "none" ? "coverWizard.sumWordsNone" : "coverWizard.sumWordsGame")}</dd>
                <dt>{t("coverWizard.sumMusic")}</dt>
                <dd>{draft.music === "other" ? song : t(draft.music === "none" ? "coverWizard.sumMusicNone" : "coverWizard.sumMusicGame")}</dd>
              </dl>
            )}
            {screen}
            {custom && coverChanged(chosen) && <p className="muted small">{t("coverWizard.sign")}</p>}
          </>
        )}
        <ErrorBox error={error ?? (look.settled && !odd ? look.error : null)} />
      </Wizard>
      {drawing && (
        <DrawImage
          what={drawing.which === "logo" ? "logo" : "back"}
          size={drawing.which === "logo" ? [cover.logo_width, cover.logo_height] : [...SCREEN]}
          touch={drawing.touch}
          onClose={() => setDrawing(null)}
          onDone={async ({ image }) => {
            await take(drawing.which, t("drawImage.mine"), image);
            setDrawing(null);
          }}
        />
      )}
      {filming && <MovieWizard root={root} id={INTRO} data={data} people={people} onClose={() => setFilming(false)} onSaved={() => setFilmed(true)} />}
      {listening && data && (
        <Picker
          title={t("picker.music")}
          items={songItems(data.music)}
          listen={(id) => api.hear(root, id)}
          value={draft.song ?? ""}
          onPick={(id) => {
            change({ music: "other", song: id });
            setListening(false);
          }}
          onClose={() => setListening(false)}
        />
      )}
    </>
  );
}

/** A button that asks for an image file, another to draw it, and what there is now beside them. */
function PickImage({ first, busy, onFile, onDraw, children }: { first: boolean; busy: boolean; onFile: (file: File) => void; onDraw: () => void; children: ReactNode }) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <div className="row">
      <button className={first ? "primary" : ""} onClick={() => input.current?.click()} disabled={busy}>
        {t(first ? "coverWizard.pick.first" : "coverWizard.pick.other")}
      </button>
      <input
        ref={input}
        className="file-hidden"
        type="file"
        accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) onFile(file);
          // The same file can be picked again.
          e.target.value = "";
        }}
      />
      <DrawButton touch={!first} disabled={busy} onClick={onDraw} />
      <span className="muted small" data-picked>
        {children}
      </span>
    </div>
  );
}
