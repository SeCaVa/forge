import { useEffect, useMemo, useRef, useState } from "react";
import { api, type GameData, type Movie, type MovieScene, type MoviesView } from "../lib/api";
import { BLANK, INTRO, kilobytes, move, newMovie, newPictures, reel, seconds, tidy, withSign, type Signed } from "../lib/movieDraft";
import ErrorBox from "../components/ErrorBox";
import MoviePlayer, { SceneThumb } from "../components/MoviePlayer";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { newScreening, useShown, type Screening } from "../components/useShown";
import { songItems } from "../lib/sound";
import MovieSceneWizard from "./MovieSceneWizard";
import { t } from "../i18n";
import { quoted } from "../lib/format";
import { tGame } from "../lib/tongue";

interface Props {
  root: string;
  /** `intro`, the id of one there is, or `null` for a new one. */
  id: string | null;
  /** `null` while it is being read. */
  data: GameData | null;
  /** The people of the project, by their constant. */
  people: Record<string, string>;
  onClose: () => void;
  /** It has been kept, and this is how. */
  onSaved: (movie: Movie) => void;
}

/** A movie of the person's, read before it is asked about. */
export default function MovieWizard(props: Props) {
  const [view, setView] = useState<MoviesView | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    api.readMovies(props.root).then(setView, setError);
  }, [props.root]);
  if (view) return <Questions {...props} view={view} />;
  return (
    <Wizard guide={props.id === INTRO ? "intro" : "ending"} title={t(props.id === INTRO ? "movie.title.intro" : "movie.title.new")} step={null} total={1} onClose={props.onClose} footer={<button onClick={props.onClose}>{t("common.cancel")}</button>}>
      {error ? <ErrorBox error={error} /> : <p className="muted">{t("movie.loading")}</p>}
    </Wizard>
  );
}

type Step = "name" | "sign" | "scenes" | "music" | "after" | "skip" | "see";

/** A scene while it is being ordered: two that are the same are two. */
interface Item {
  key: number;
  scene: MovieScene;
}

let pictures = 0;

function Questions({ root, id, data, people, onClose, onSaved, view }: Props & { view: MoviesView }) {
  const was = view.movies.find((m) => m.id === id);
  const intro = id === INTRO;
  const [draft, setDraft] = useState<Omit<Movie, "scenes">>(() => was ?? newMovie(id ?? ""));
  const keys = useRef(0);
  const item = (scene: MovieScene): Item => ({ key: ++keys.current, scene });
  const [items, setItems] = useState<Item[]>(() => (was?.scenes ?? []).map((s) => item({ ...BLANK, ...s })));
  const [changed, setChanged] = useState(false);
  const [sign, setSign] = useState(true);
  const [signText, setSignText] = useState(() => tGame("movie.sign.usual"));
  const signed = useRef<Signed<number> | null>(null);
  const [picked, setPicked] = useState<Record<string, string>>({});
  /** The scene that is being made: its place in the list, or the end of it. */
  const [making, setMaking] = useState<number | null>(null);
  const [at, setAt] = useState(0);
  const [listening, setListening] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const steps: Step[] = [...(intro ? [] : (["name"] as const)), ...(was ? [] : (["sign"] as const)), "scenes", "music", ...(intro ? [] : (["after", "skip"] as const)), "see"];
  const step = steps[at];
  const change = (what: Partial<Movie>) => {
    setDraft({ ...draft, ...what });
    setChanged(true);
  };
  const order = (now: Item[]) => {
    setItems(now);
    setChanged(true);
  };

  const [screening] = useState<Screening>(newScreening);
  const scenes = items.map((i) => i.scene);
  const seen = useShown(root, intro ? INTRO : draft.id, scenes, picked, screening);
  const ready = seen.every((s) => s !== null);
  const wrong = seen.some((s) => s !== null && s.error !== null);
  /** A sign that is asked for with all the scenes there can be already made is one too many. */
  const over = items.length > view.most_scenes;
  const shown = seen.map((s) => s?.shown ?? null);
  const what = shown.map((s) => (s ? s.bytes : "-")).join() + items.map((i) => i.key).join();
  // The player starts again when the scenes are others, and not each time this is drawn.
  const whole = useMemo(() => reel(shown, intro || draft.skip, screening.white), [what, intro, draft.skip, ready]); // eslint-disable-line react-hooks/exhaustive-deps

  const next = async () => {
    setError(null);
    if (step === "sign") {
      const now = withSign(items, signed.current, sign ? signText.trim() : null, item);
      signed.current = now.signed;
      if (now.items !== items) order(now.items);
    }
    if (step !== "see") {
      setAt(at + 1);
      return;
    }
    setBusy(true);
    try {
      const movie: Movie = { ...draft, name: draft.name.trim(), scenes: scenes.map(tidy) };
      onSaved(await api.saveMovie(root, movie, newPictures(scenes, picked)));
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = intro ? t("movie.title.intro") : was ? t("movie.title.edit", { name: was.name }) : t("movie.title.new");
  if (done) {
    return (
      <Wizard
        guide={intro ? "intro" : "ending"}
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("movie.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("movie.done")}</div>
      </Wizard>
    );
  }

  const answer = (on: boolean, name: string, says: string, help: string, press: () => void, list?: { ready: boolean }) => (
    <button key={name} className={on ? "choice active" : "choice"} data-answer={name} aria-pressed={on} aria-haspopup={list && "dialog"} disabled={list && !list.ready} onClick={press}>
      <strong>{says}</strong>
      <small className="muted">{help}</small>
    </button>
  );
  const song = data?.music.find((m) => m.id === draft.music)?.name ?? "…";
  const waits = scenes.some((s) => s.wait);
  const about = (s: MovieScene) => (s.text.trim() ? quoted(s.text.trim().replace(/\s+/g, " ")) : s.pictures.length > 1 ? t("movie.scenes.images", { n: s.pictures.length }) : t(s.pictures.length === 1 ? "movie.scenes.image" : "movie.scenes.colour"));

  return (
    <>
      <Wizard
        guide={intro ? "intro" : "ending"}
        title={title}
        step={at}
        total={steps.length}
        wide
        onClose={onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "see" ? t("movie.see.save") : undefined}
        nextDisabled={(step === "name" && !draft.name.trim()) || (step === "sign" && sign && !signText.trim()) || ((step === "scenes" || step === "see") && (items.length === 0 || wrong || over))}
        checking={step === "see" && !ready}
        busy={busy}
        unsaved={changed}
      >
        {step === "name" && (
          <>
            <h3>{t("movie.name.ask")}</h3>
            <p className="muted small">{t("movie.name.help")}</p>
            <input autoFocus id="movie-name" aria-label={t("movie.name.ask")} maxLength={40} value={draft.name} placeholder={t("movie.name.placeholder")} onChange={(e) => change({ name: e.target.value })} />
          </>
        )}

        {step === "sign" && (
          <>
            <h3>{t("movie.sign.ask")}</h3>
            <p className="muted small">{t("movie.sign.help")}</p>
            <div className="choices">
              {answer(sign, "yes", `✨ ${t("movie.sign.yes")}`, t("movie.sign.yesHelp"), () => setSign(true))}
              {answer(!sign, "no", t("movie.sign.no"), t("movie.sign.noHelp"), () => setSign(false))}
            </div>
            {sign && <textarea id="movie-sign" rows={2} aria-label={t("movie.sign.text")} value={signText} onChange={(e) => setSignText(e.target.value)} />}
          </>
        )}

        {step === "scenes" && (
          <>
            <h3>{t(intro ? "movie.scenes.askIntro" : "movie.scenes.ask")}</h3>
            <p className="muted small">{t(items.length === 0 ? "movie.scenes.none" : "movie.scenes.help")}</p>
            <ol className="movie-scenes">
              {items.map(({ key, scene }, i) => {
                const it = seen[i];
                const long = it?.shown ? it.shown.enter + it.shown.stay + it.shown.leave : scene.seconds * 60;
                return (
                  <li key={key} data-scene={i}>
                    <button className="movie-scene-open" onClick={() => setMaking(i)} aria-label={t("movie.scenes.edit", { n: i + 1 })}>
                      <span className="stage-n">{i + 1}</span>
                      {it?.shown ? <SceneThumb scene={it.shown} /> : <span className="movie-thumb" />}
                      <span className="movie-scene-text">
                        <strong>{about(scene)}</strong>
                        <small className="muted">{scene.wait ? t("movie.scenes.waits") : t("movie.scenes.lasts", { s: seconds(long) })}</small>
                        {!!it?.error && <small className="error-text">{t("movie.scenes.wrong")}</small>}
                      </span>
                    </button>
                    <span className="movie-scene-tools">
                      <button className="ghost" disabled={i === 0} aria-label={t("movie.scenes.up", { n: i + 1 })} title={t("movie.scenes.up", { n: i + 1 })} onClick={() => order(move(items, i, i - 1))}>
                        ↑
                      </button>
                      <button className="ghost" disabled={i === items.length - 1} aria-label={t("movie.scenes.down", { n: i + 1 })} title={t("movie.scenes.down", { n: i + 1 })} onClick={() => order(move(items, i, i + 1))}>
                        ↓
                      </button>
                      <button
                        className="ghost"
                        disabled={items.length >= view.most_scenes}
                        aria-label={t("movie.scenes.copy", { n: i + 1 })}
                        title={t("movie.scenes.copy", { n: i + 1 })}
                        onClick={() => order([...items.slice(0, i + 1), item(scene), ...items.slice(i + 1)])}
                      >
                        ⧉
                      </button>
                      <button className="ghost danger" aria-label={t("movie.scenes.remove", { n: i + 1 })} title={t("movie.scenes.remove", { n: i + 1 })} onClick={() => order(items.filter((_, j) => j !== i))}>
                        ✕
                      </button>
                    </span>
                  </li>
                );
              })}
            </ol>
            <button className={items.length === 0 ? "primary" : ""} data-answer="add" disabled={items.length >= view.most_scenes} onClick={() => setMaking(items.length)}>
              ＋ {t("movie.scenes.add")}
            </button>
            {over ? <p className="error-text small">{t("errors.movie_scenes")}</p> : items.length === view.most_scenes && <p className="muted small">{t("movie.scenes.full", { n: view.most_scenes })}</p>}
            {items.length > 0 && ready && !wrong && <p className="muted small">{t(waits ? "movie.scenes.totalWaits" : "movie.scenes.total", { s: seconds(whole.frames), kb: kilobytes(whole.bytes) })}</p>}
          </>
        )}

        {step === "music" && (
          <>
            <h3>{t("movie.music.ask")}</h3>
            <div className="choices">
              {answer(draft.music !== null, "song", `🎶 ${t("movie.music.song")}`, !data ? t("movie.music.reading") : draft.music !== null ? song : t("movie.music.songHelp"), () => setListening(true), { ready: !!data })}
              {answer(draft.music === null, "none", `🔇 ${t("movie.music.none")}`, t(intro ? "movie.music.noneIntro" : "movie.music.noneHelp"), () => change({ music: null }))}
            </div>
            <p className="muted small">{t("movie.music.hint")}</p>
          </>
        )}

        {step === "after" && (
          <>
            <h3>{t("movie.after.ask")}</h3>
            <div className="choices">
              {(["title", "play", "credits"] as const).map((a) => answer(draft.after === a, a, `${{ title: "🔚", play: "🎮", credits: "📜" }[a]} ${t(`movie.after.${a}`)}`, t(`movie.after.${a}Help`), () => change({ after: a })))}
            </div>
          </>
        )}

        {step === "skip" && (
          <>
            <h3>{t("movie.skip.ask")}</h3>
            <div className="choices">
              {answer(!draft.skip, "no", t("movie.skip.no"), t("movie.skip.noHelp"), () => change({ skip: false }))}
              {answer(draft.skip, "yes", t("movie.skip.yes"), t("movie.skip.yesHelp"), () => change({ skip: true }))}
            </div>
          </>
        )}

        {step === "see" && (
          <>
            <h3>{t("movie.see.ask")}</h3>
            {wrong ? <p className="error-text">{t("movie.see.wrong")}</p> : ready ? <MoviePlayer movie={whole} label={title} /> : <p className="muted">{t("movie.see.waiting")}</p>}
            <p className="muted small">
              {t("movie.see.help")} {intro && t("movie.see.intro")}
            </p>
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>

      {making !== null && (
        <MovieSceneWizard
          root={root}
          movie={intro ? INTRO : draft.id}
          n={making}
          scene={items[making]?.scene ?? BLANK}
          picked={picked}
          screening={screening}
          mostPictures={view.most_pictures}
          data={data}
          people={people}
          onPicture={(png) => {
            const name = `nueva${++pictures}`;
            setPicked((all) => ({ ...all, [name]: png }));
            return name;
          }}
          onClose={() => setMaking(null)}
          onDone={(scene) => {
            // What the sign says is asked in two places: the other one says the same.
            const text = scene.text.trim();
            if (signed.current && items[making]?.key === signed.current.key && text) {
              signed.current = { ...signed.current, text };
              setSignText(text);
            }
            order(making < items.length ? items.map((i, n) => (n === making ? { ...i, scene: tidy(scene) } : i)) : [...items, item(tidy(scene))]);
            setMaking(null);
          }}
        />
      )}

      {listening && data && (
        <Picker
          title={t("picker.music")}
          items={songItems(data.music)}
          listen={(id) => api.hear(root, id)}
          value={draft.music ?? ""}
          onPick={(music) => {
            change({ music });
            setListening(false);
          }}
          onClose={() => setListening(false)}
        />
      )}
    </>
  );
}
