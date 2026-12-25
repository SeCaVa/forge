import { useRef, useState, type ReactNode } from "react";
import { api, type GameData, type MovieFront, type MovieScene, type ShownScene, type Subject, type TrainerMaterial } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import { nameOf } from "../lib/drawings";
import { asPng } from "../lib/image";
import { COLOURS, CROSSINGS, HOWS, LENGTHS, LONGEST, MOTIONS, moved, nearestOf, placed, reel, sceneSteps, SHORTEST, sided, SWAY, TREMOR, TURNS } from "../lib/movieDraft";
import { SCREEN } from "../lib/movie";
import { fitPicture } from "../lib/moviePicture";
import DrawImage, { DrawButton, type Touch } from "../components/DrawImage";
import ErrorBox from "../components/ErrorBox";
import MoviePlayer from "../components/MoviePlayer";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { useShown, type Screening } from "../components/useShown";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The movie it is of, and its place in it. */
  movie: string;
  n: number;
  scene: MovieScene;
  picked: Record<string, string>;
  screening: Screening;
  mostPictures: number;
  /** `null` while it is being read. */
  data: GameData | null;
  /** The people of the project, by their constant. */
  people: Record<string, string>;
  /** Keeps a picture that has just been picked. Returns the name the scenes give it. */
  onPicture: (png: string) => string;
  onClose: () => void;
  onDone: (scene: MovieScene) => void;
}

const COME = { cut: "✂", black: "⬛", white: "⬜", slide: "➡", blinds: "🪟" } as const;
const MOVES = { still: "🖼", left: "⬅", right: "➡", up: "⬆", down: "⬇", shake: "💥" } as const;
const DOES = { stay: "🧍", appear: "✨", cross: "🚶", arrive: "🏁", leave: "👋" } as const;
/** Where they can be without pointing at it. */
const SPOTS = { left: 48, middle: 120, right: 192 } as const;
/** Letters read in a second, taking it easy. */
const READ = 14;

type Kind = "none" | "pokemon" | "follow" | "person" | "trainer";
const kindOf = (f: MovieFront | null | undefined): Kind => (!f ? "none" : f.who.kind === "pokemon" ? (f.who.which === "battle" ? "pokemon" : "follow") : f.who.kind === "trainer" ? "trainer" : "person");

/** The seconds as they are typed: the box can be empty meanwhile, and only what counts stays within what there can be. */
function SecondsBox({ value, chosen, onChange }: { value: number; chosen: boolean; onChange: (seconds: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <input
      id="movie-seconds"
      type="number"
      min={SHORTEST}
      max={LONGEST}
      step={0.5}
      className={chosen ? "active" : ""}
      value={typed ?? value}
      onChange={(e) => {
        const now = e.target.valueAsNumber;
        setTyped(e.target.value);
        if (Number.isFinite(now)) onChange(Math.max(SHORTEST, Math.min(LONGEST, now)));
      }}
      onBlur={() => setTyped(null)}
    />
  );
}

/** A scene of a movie, one question at a time, with how it looks always beside. */
export default function MovieSceneWizard({ root, movie, n, scene, picked, screening, mostPictures, data, people, onPicture, onClose, onDone }: Props) {
  const [draft, setDraft] = useState(scene);
  const [at, setAt] = useState(0);
  const [images, setImages] = useState(picked);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [picking, setPicking] = useState<Exclude<Kind, "none"> | null>(null);
  const [trainers, setTrainers] = useState<TrainerMaterial | null>(null);
  /** Which picture the file that is asked for is: one there is, or one more. */
  const place = useRef(0);
  const file = useRef<HTMLInputElement>(null);
  /** The pictures there were when a colour was chosen: they come back if it is not what was wanted. */
  const before = useRef<string[]>([]);
  /** The sheet to draw it on, when it is open. */
  const [sheet, setSheet] = useState<{ touch: Touch | null } | null>(null);

  const change = (what: Partial<MovieScene>) => setDraft((d) => ({ ...d, ...what }));
  const steps = sceneSteps(draft);
  const step = steps[Math.min(at, steps.length - 1)];
  const [seen] = useShown(root, movie, [draft], images, screening, 200);
  // While something is being made, what there was stays.
  const last = useRef<ShownScene | null>(null);
  if (seen?.shown) last.current = seen.shown;
  const shown = seen?.shown ?? null;
  const [playable, setPlayable] = useState<{ of: ShownScene; movie: ReturnType<typeof reel> } | null>(null);
  if (last.current && playable?.of !== last.current) setPlayable({ of: last.current, movie: reel([last.current], false, false) });

  const ask = (which: number) => {
    place.current = which;
    file.current?.click();
  };
  /** Draws that one. One more starts as the last there is: they take turns, and only what moves is not the same. */
  const draw = (which: number) => {
    setError(null);
    place.current = which;
    const like = Math.min(which, draft.pictures.length - 1);
    setSheet({ touch: shown?.pictures[like] ? { image: shown.pictures[like], from: [shown.left, shown.above], source: images[draft.pictures[like]] } : null });
  };
  const drop = async (which: number) => {
    if (await confirmAsk(t("drawImage.dropAsk", { name: t("movie.scene.behind.one", { n: which + 1 }) }))) setDraft((d) => ({ ...d, pictures: d.pictures.filter((_, j) => j !== which) }));
  };
  const turnPlain = () => {
    if (draft.pictures.length === 0) return;
    before.current = draft.pictures;
    change({ pictures: [], colour: "#000000" });
  };
  /** One the game cannot take is not picked: there stays what there was, with the reason. */
  const take = async (png: string) => {
    const name = onPicture(png);
    const pictures = [...draft.pictures];
    pictures[Math.min(place.current, pictures.length)] = name;
    await api.movieView(root, { id: movie, name: "", music: null, scenes: [{ ...draft, pictures, text: "", front: null }], skip: true, after: "title" }, { ...images, [name]: png });
    setImages((all) => ({ ...all, [name]: png }));
    change({ pictures, colour: null });
  };
  const bring = async (from: File) => {
    setError(null);
    setReading(true);
    try {
      await take(await fitPicture(await asPng(from, { big: "movie_picture_big", bad: "movie_picture_bad" })));
    } catch (e) {
      setError(e);
    } finally {
      setReading(false);
    }
  };

  const open = async (kind: Exclude<Kind, "none">) => {
    setError(null);
    if (kind === "trainer" && !trainers) {
      try {
        setTrainers(await api.trainerMaterial(root));
      } catch (e) {
        setError(e);
        return;
      }
    }
    setPicking(kind);
  };
  const choose = (who: Subject) => {
    change({ front: { how: "stay", from: "left", x: SPOTS.middle, y: last.current?.floor ?? 128, ...draft.front, who } });
    setPicking(null);
  };
  const turn = (what: Partial<MovieFront>) => draft.front && change({ front: { ...draft.front, ...what } });

  const answer = (on: boolean, id: string, name: string, help: string, press: () => void, list?: { ready: boolean }) => (
    <button key={id} className={on ? "choice active" : "choice"} data-answer={id} aria-pressed={on} aria-haspopup={list && "dialog"} disabled={list && !list.ready} onClick={press}>
      <strong>{name}</strong>
      {help && <small className="muted">{help}</small>}
    </button>
  );
  /** A few answers in a line, for the small questions that come with a big one. */
  const small = <T extends string | number>(ask: string, all: [T, string][], now: T, press: (v: T) => void) => (
    <>
      <h4>{ask}</h4>
      <div className="answers-line" role="group" aria-label={ask}>
        {all.map(([v, name]) => (
          <button key={v} className={v === now ? "active" : ""} aria-pressed={v === now} data-answer={v} onClick={() => press(v)}>
            {name}
          </button>
        ))}
      </div>
    </>
  );

  const kind = kindOf(draft.front);
  const names = { sprites: data?.sprites ?? [], species: data?.species ?? [], items: [], trainers: trainers?.kit.pics ?? [] };
  const who = draft.front && "id" in draft.front.who ? nameOf(draft.front.who.kind, draft.front.who.id, names) : "";
  const took = shown?.took ?? [];
  const letters = [...draft.text].filter((c) => /\S/.test(c)).length;
  const toRead = Math.ceil(letters / READ) + 1;
  const custom = !draft.wait && !LENGTHS.includes(draft.seconds);
  const lacks = (step === "behind" && draft.pictures.length === 0 && !draft.colour) || reading;
  const wrong = seen !== null && seen.error !== null;

  const next = () => {
    if (at >= steps.length - 1) onDone(draft);
    else setAt(at + 1);
  };

  const questions: Record<string, () => ReactNode> = {
    behind: () => (
      <>
        <h3>{t("movie.scene.behind.ask")}</h3>
        <div className="choices">
          {answer(draft.pictures.length > 0, "image", `🖼 ${t("movie.scene.behind.image")}`, t("movie.scene.behind.imageHelp"), () => draft.pictures.length === 0 && (before.current.length > 0 ? change({ pictures: before.current, colour: null }) : ask(0)), { ready: !reading })}
          {/* With some put aside it would take their place: they come back first, and there they can be touched up. */}
          {draft.pictures.length === 0 && before.current.length === 0 && answer(false, "draw", `✏ ${t("drawImage.open")}`, t("drawImage.openHelp"), () => draw(0), { ready: !reading })}
          {answer(draft.pictures.length === 0, "colour", `🎨 ${t("movie.scene.behind.colour")}`, t("movie.scene.behind.colourHelp"), turnPlain)}
        </div>
        {draft.pictures.length === 0 ? (
          <div className="swatches-row">
            {COLOURS.map((c) => (
              <button key={c} className={draft.colour === c ? "swatch active" : "swatch"} data-colour={c} aria-label={c} onClick={() => change({ colour: c })}>
                <i style={{ background: c }} />
              </button>
            ))}
            <label className="swatch other">
              <input type="color" value={draft.colour ?? "#000000"} onChange={(e) => change({ colour: e.target.value })} />
              {t("movie.scene.behind.other")}
            </label>
          </div>
        ) : (
          <>
            <ul className="movie-pictures">
              {draft.pictures.map((name, i) => (
                <li key={`${name}${i}`}>
                  <button onClick={() => ask(i)} aria-label={t("movie.scene.behind.change", { n: i + 1 })} title={t("movie.scene.behind.change", { n: i + 1 })}>
                    {last.current?.pictures[i] && <img className="pixel" src={last.current.pictures[i]} alt="" />}
                  </button>
                  <div>
                    <DrawButton touch disabled={reading || !shown} onClick={() => draw(i)} />
                    {draft.pictures.length > 1 && (
                      <button className="ghost" aria-label={t("movie.scene.behind.remove", { n: i + 1 })} title={t("movie.scene.behind.remove", { n: i + 1 })} onClick={() => void drop(i)}>
                        ✕
                      </button>
                    )}
                  </div>
                </li>
              ))}
            </ul>
            {draft.pictures.length < mostPictures && (
              <div>
                <div className="row">
                  <button onClick={() => ask(draft.pictures.length)} disabled={reading}>
                    ＋ {t("movie.scene.behind.more")}
                  </button>
                  <DrawButton touch={false} label={t("drawImage.another")} disabled={reading || !shown} onClick={() => draw(draft.pictures.length)} />
                </div>
                <p className="muted small">{t("movie.scene.behind.moreHelp")}</p>
              </div>
            )}
            {draft.pictures.length > 1 && small(t("movie.scene.behind.every"), TURNS.map((s, i) => [s, t(`movie.scene.behind.turns.${i}`)]), nearestOf(TURNS, draft.every), (every) => change({ every }))}
            <ul className="fit-notes small">
              {took.some((f) => f.cut) && <li>{t("movie.scene.behind.cut")}</li>}
              {took.some((f) => f.bigger) && <li>{t("movie.scene.behind.bigger")}</li>}
              {shown?.fewer_colours && <li>{t("movie.scene.behind.fewerColours")}</li>}
              {shown?.apart && <li>{t("movie.scene.behind.apart")}</li>}
            </ul>
          </>
        )}
        <p className="muted small">{t("movie.scene.behind.hint")}</p>
      </>
    ),
    text: () => (
      <>
        <h3>{t("movie.scene.text.ask")}</h3>
        <textarea autoFocus id="movie-text" rows={4} aria-label={t("movie.scene.text.write")} value={draft.text} placeholder={t("movie.scene.text.none")} onChange={(e) => change({ text: e.target.value })} />
        <p className="muted small">{t("movie.scene.text.someHelp")}</p>
      </>
    ),
    letters: () => (
      <>
        <h3>{t("movie.scene.letters.ask")}</h3>
        <div className="choices">
          {answer(!draft.box && !draft.dark, "light", t("movie.scene.letters.light"), t("movie.scene.letters.lightHelp"), () => change({ box: false, dark: false }))}
          {answer(!draft.box && draft.dark, "dark", t("movie.scene.letters.dark"), t("movie.scene.letters.darkHelp"), () => change({ box: false, dark: true }))}
          {answer(draft.box, "box", t("movie.scene.letters.box"), t("movie.scene.letters.boxHelp"), () => change({ box: true, dark: false }))}
        </div>
        {small(t("movie.scene.letters.where"), (["top", "middle", "bottom"] as const).map((p) => [p, t(`movie.scene.letters.${p}`)]), draft.place, (p) => change({ place: p }))}
        {shown?.hard_to_read && <p className="warn-text small">{t("movie.scene.letters.hard")}</p>}
      </>
    ),
    time: () => (
      <>
        <h3>{t("movie.scene.time.ask")}</h3>
        <div className="choices">
          {LENGTHS.map((s) => answer(!draft.wait && draft.seconds === s, String(s), t("movie.scene.time.some", { s }), "", () => change({ seconds: s, wait: false })))}
          {answer(draft.wait, "wait", `🔘 ${t("movie.scene.time.wait")}`, t("movie.scene.time.waitHelp"), () => change({ wait: true }))}
        </div>
        {!draft.wait && (
          <div className="row">
            <label className="label" htmlFor="movie-seconds">
              {t("movie.scene.time.other")}
            </label>
            <SecondsBox value={draft.seconds} chosen={custom} onChange={(seconds) => change({ seconds })} />
          </div>
        )}
        {letters > 0 && !draft.wait && draft.seconds < toRead && <p className="warn-text small">{t("movie.scene.time.text", { s: toRead })}</p>}
      </>
    ),
    ...Object.fromEntries(
      (["enter", "leave"] as const).map((when) => [
        when,
        () => (
          <>
            <h3>{t(`movie.scene.${when}.ask`)}</h3>
            <div className="choices">{CROSSINGS.map((c) => answer(draft[when] === c, c, `${COME[c]} ${t(`movie.scene.${when}.${c}`)}`, t(`movie.scene.${when}.${c}Help`), () => change({ [when]: c })))}</div>
          </>
        ),
      ]),
    ),
    motion: () => {
      const amounts = draft.motion === "shake" ? TREMOR : SWAY;
      return (
        <>
          <h3>{t("movie.scene.motion.ask")}</h3>
          <div className="choices">{MOTIONS.map((m) => answer(draft.motion === m, m, `${MOVES[m]} ${t(`movie.scene.motion.${m}`)}`, t(`movie.scene.motion.${m}Help`), () => setDraft(moved(draft, m))))}</div>
          {draft.motion !== "still" && small(t("movie.scene.motion.much"), amounts.map((a, i) => [a, t(`movie.scene.motion.amounts.${i}`)]), nearestOf(amounts, draft.points), (points) => change({ points }))}
          {draft.motion !== "still" && took.some((f) => f.edges) && <p className="muted small">{t("movie.scene.behind.edges")}</p>}
        </>
      );
    },
    front: () => {
      const one = (k: Exclude<Kind, "none">, icon: string) => answer(kind === k, k, `${icon} ${t(`movie.scene.front.${k}`)}`, kind === k && who ? who : t(`movie.scene.front.${k}Help`), () => void open(k), { ready: !!data });
      return (
        <>
          <h3>{t("movie.scene.front.ask")}</h3>
          <div className="choices">
            {answer(kind === "none", "none", t("movie.scene.front.none"), t("movie.scene.front.noneHelp"), () => change({ front: null }))}
            {one("pokemon", "🐾")}
            {one("follow", "🐾")}
            {one("person", "🧑")}
            {one("trainer", "🎒")}
          </div>
          {!data && <p className="muted small">{t("movie.scene.front.reading")}</p>}
        </>
      );
    },
    act: () => {
      const f = draft.front;
      if (!f) return null;
      const spot = (Object.keys(SPOTS) as (keyof typeof SPOTS)[]).find((k) => SPOTS[k] === f.x) ?? "";
      return (
        <>
          <h3>{who ? t("movie.scene.act.askWho", { who }) : t("movie.scene.act.ask")}</h3>
          <div className="choices">{HOWS.map((h) => answer(f.how === h, h, `${DOES[h]} ${t(`movie.scene.act.${h}`)}`, t(`movie.scene.act.${h}Help`), () => turn({ how: h })))}</div>
          {sided(f.how) && small(t(`movie.scene.act.side.${f.how}`), (["left", "right"] as const).map((s) => [s, t(`movie.scene.act.${s}`)]), f.from, (from) => turn({ from }))}
          {placed(f) && small<string>(t("movie.scene.act.where"), Object.keys(SPOTS).map((k) => [k, t(`movie.scene.act.at.${k}`)]), spot, (k) => turn({ x: SPOTS[k as keyof typeof SPOTS] }))}
          {shown?.covered && (
            <p className="warn-text small">
              {t("movie.scene.act.covered")}{" "}
              <button className="small" data-answer="raise" onClick={() => turn({ y: shown.floor })}>
                {t("movie.scene.act.raise")}
              </button>
            </p>
          )}
          <p className="muted small">{t("movie.scene.act.point")}</p>
        </>
      );
    },
  };

  const list = () => {
    if (!picking || !data) return null;
    const now = draft.front && kind === picking && "id" in draft.front.who ? draft.front.who.id : "";
    const close = () => setPicking(null);
    if (picking === "person") {
      return (
        <Picker title={t("movie.scene.front.pickPerson")} grid items={data.sprites.map((s) => ({ id: s.id, name: s.name, hint: s.english, image: people[s.id] }))} value={now} onPick={(id) => choose({ kind: "person", id })} onClose={close} />
      );
    }
    if (picking === "trainer") {
      const pics = trainers?.kit.pics ?? [];
      return (
        <Picker
          title={t("movie.scene.front.pickTrainer")}
          grid
          items={pics.map((p) => ({ id: p.id, name: p.name, hint: p.english ?? undefined, image: trainers?.pictures[p.id] }))}
          value={now}
          onPick={(id) => choose({ kind: "trainer", id })}
          onClose={close}
        />
      );
    }
    const which = picking === "follow" ? "follow" : "battle";
    return <Picker title={t("movie.scene.front.pickPokemon")} items={data.species.map((s) => ({ id: s.id, name: s.name, hint: s.english }))} value={now} onPick={(id) => choose({ kind: "pokemon", id, which })} onClose={close} />;
  };

  return (
    <>
      <Wizard
        guide="intro"
        title={t("movie.scene.title", { n: n + 1 })}
        step={Math.min(at, steps.length - 1)}
        total={steps.length}
        wide="extra"
        onClose={onClose}
        onBack={at > 0 ? () => setAt(Math.min(at, steps.length - 1) - 1) : undefined}
        onNext={next}
        nextLabel={at >= steps.length - 1 ? t("movie.scene.finish") : undefined}
        nextDisabled={lacks || wrong}
        checking={!seen}
        unsaved={JSON.stringify(draft) !== JSON.stringify(scene)}
      >
        <div className="with-preview movie-scene" data-step={step}>
          <div>
            {questions[step]()}
            <ErrorBox error={error ?? (wrong ? seen.error : null)} />
          </div>
          {playable ? (
            <MoviePlayer
              movie={playable.movie}
              loop
              label={t("movie.scene.preview")}
              onPoint={step === "act" && draft.front ? (x, y) => turn(draft.front && placed(draft.front) ? { x, y: Math.min(SCREEN[1], y + 1) } : { y: Math.min(SCREEN[1], y + 1) }) : undefined}
            />
          ) : (
            <p className="muted small movie-player">{t("movie.scene.waiting")}</p>
          )}
        </div>
        <input
          ref={file}
          className="file-hidden"
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif,image/bmp"
          onChange={(e) => {
            const one = e.target.files?.[0];
            if (one) void bring(one);
            // The same file can be picked again.
            e.target.value = "";
          }}
        />
      </Wizard>
      {list()}
      {sheet && (
        <DrawImage
          what="scene"
          size={[...SCREEN]}
          touch={sheet.touch}
          onClose={() => setSheet(null)}
          onDone={async ({ image }) => {
            await take(image);
            setSheet(null);
          }}
        />
      )}
    </>
  );
}
