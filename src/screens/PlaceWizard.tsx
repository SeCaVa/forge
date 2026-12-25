import { useEffect, useState } from "react";
import { api, isForgeError, type GameData, type MapEntry, type PlaceView } from "../lib/api";
import { apart, asksWho, draftOf, frameShown, framesFor, placeChange, placeSteps, reachesOthers, renamed, tidyName, type PlaceDraft, type PlacePart } from "../lib/place";
import { placeName } from "../lib/places";
import { songItems } from "../lib/sound";
import ErrorBox, { errorText } from "../components/ErrorBox";
import Listen from "../components/Listen";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { useChecked } from "../components/useChecked";
import { has, t } from "../i18n";

interface Props {
  root: string;
  map: string;
  maps: MapEntry[];
  data: GameData;
  onClose: () => void;
  onSaved: () => void;
}

const PARTS = ["name", "music", "weather", "can"] as const;
const SIGNS: Record<PlacePart, string> = { name: "🪧", music: "🎵", weather: "🌦", can: "🚲", reset: "↩" };
const CAN = ["bike", "escape", "dark"] as const;
/** Weathers a fight there starts with. */
const IN_BATTLE = new Set(["WEATHER_RAIN", "WEATHER_RAIN_THUNDERSTORM", "WEATHER_DOWNPOUR", "WEATHER_SNOW", "WEATHER_SANDSTORM", "WEATHER_DROUGHT"]);
/** Other maps of the same place said by their name. */
const FEW = 5;

const weatherName = (w: string) => t(has(`place.weather.${w}`) ? `place.weather.${w}` : "place.weather.special");

/** The sign with a name on it, as the game draws it. */
function Sign({ root, text, frame }: { root: string; text: string; frame: string }) {
  const { found } = useChecked(JSON.stringify([text, frame]), () => api.placeSign(root, text, frame), 0);
  return found ? <img className="pixel place-sign" src={found} width={192} height={80} alt={text} /> : <span className="place-sign" />;
}

/** What is going to be, and what there was. */
function Line({ label, is, was }: { label: string; is: string; was?: string }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>
        {is} {was !== undefined && <small className="muted">{t("place.was", { was })}</small>}
      </dd>
    </>
  );
}

/** What a map is like: its name and the sign that says it on arriving, its music, its weather and what can be done there. */
export default function PlaceWizard({ root, map, maps, data, onClose, onSaved }: Props) {
  const [view, setView] = useState<PlaceView | null>(null);
  const [draft, setDraft] = useState<PlaceDraft | null>(null);
  const [at, setAt] = useState(0);
  const [picking, setPicking] = useState<"of" | "near" | "music" | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  const own = maps.some((m) => m.name === map && m.own);

  const read = async () => {
    const v = await api.readPlace(root, map);
    setView(v);
    setDraft(draftOf(v, own));
  };
  useEffect(() => {
    let live = true;
    api
      .readPlace(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        setDraft(draftOf(v, own));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, own]);

  // The sign with what is typed, that also tells whether the game can write it.
  const typed = tidyName(draft?.text ?? "");
  const frame = view && draft ? (frameShown(view, draft) ?? "") : "";
  const drawn = useChecked(JSON.stringify([typed, frame]), () => (typed === "" || frame === "" ? Promise.resolve("") : api.placeSign(root, typed, frame)));

  const title = t("place.title", { place: placeName(map) });

  if (!view || !draft) {
    return (
      <Wizard
        guide="name"
        title={title}
        step={null}
        total={0}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("wild.close")}
          </button>
        }
      >
        {!error && <p className="muted">{t("newMap.loading")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const change = (what: Partial<PlaceDraft>) => setDraft({ ...draft, ...what });
  const known = (id: string) => data.music.some((m) => m.id === id);
  const music = (id: string) => data.music.find((m) => m.id === id)?.name ?? t("place.noMusic");
  const nameOf = (id: string | null) => view.places.find((p) => p.id === id)?.name ?? "";
  /** The place it belongs to, as the rest of Forge calls it. */
  const placeCalled = nameOf(view.place) || view.name;
  const called = draft.of !== null ? nameOf(draft.of) : typed;
  const steps = placeSteps(view, draft);
  const step = steps[Math.min(at, steps.length - 1)];
  const changes = placeChange(view, draft);
  const nothing = draft.part !== "reset" && Object.keys(changes).length === 0;
  // The game cannot write it. A failure of another kind is not the name's fault: saving will tell.
  const odd = draft.of === null && renamed(view, draft) && drawn.settled && isForgeError(drawn.error) && drawn.error.code === "place_name";
  const others = (list: string[]) => {
    const said = list.slice(0, FEW).map(placeName).join("; ");
    return list.length > FEW ? t("place.andMore", { list: said, n: list.length - FEW }) : said;
  };
  const cans = (d: { bike: boolean; escape: boolean; dark: boolean }) => CAN.map((c) => t(`place.can.${c}.${d[c] ? "yes" : "no"}`)).join(", ");
  const now: Record<(typeof PARTS)[number], string> = {
    name: view.name === "" ? t("place.nameless") : t(view.sign ? "place.nowName" : "place.nowNameNoSign", { name: placeCalled }),
    music: music(view.music),
    weather: weatherName(view.weather),
    can: cans(view),
  };

  const ready = {
    what: true,
    name: draft.of !== null || (typed !== "" && !odd),
    who: true,
    sign: true,
    near: true,
    music: true,
    weather: true,
    can: true,
    summary: !nothing,
  }[step];

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      if (draft.part === "reset") await api.resetPlace(root, map);
      else await api.savePlace(root, map, changes);
      setDone(true);
      onSaved();
      await read();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (done) {
    return (
      <Wizard
        guide="name"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            <button
              className="ghost"
              id="place-more"
              disabled={busy}
              onClick={() => {
                setDone(false);
                setAt(0);
              }}
            >
              {t("wild.more")}
            </button>
            <button className="primary" onClick={onClose} disabled={busy}>
              {t("startWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("wild.done")}</div>
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const yes = (v: boolean) => t(v ? "place.yes" : "place.no");
  const signs = framesFor(view, draft);

  return (
    <>
      <Wizard
        guide="name"
        title={title}
        step={at}
        total={steps.length}
        // Escape closes the list on top first, not the whole wizard.
        onClose={picking ? () => setPicking(null) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t("startWizard.save") : undefined}
        nextDisabled={!ready}
        checking={step === "name" && draft.of === null && renamed(view, draft) && !drawn.settled}
        busy={busy}
      >
        {step === "what" && (
          <>
            <h3>{t("place.askWhat")}</h3>
            <div className="choices one">
              {PARTS.map((p) => (
                <button key={p} className={draft.part === p ? "choice active" : "choice"} data-part={p} onClick={() => change({ part: p })}>
                  <strong>
                    {SIGNS[p]} {t(`place.part.${p}`)}
                  </strong>
                  <small className="muted">{t("place.now", { now: now[p] })}</small>
                </button>
              ))}
              {view.changed && (
                <button className={draft.part === "reset" ? "choice active" : "choice"} data-part="reset" onClick={() => change({ part: "reset" })}>
                  <strong>
                    {SIGNS.reset} {t("place.part.reset")}
                  </strong>
                  <small className="muted">{t("place.resetHelp")}</small>
                </button>
              )}
            </div>
          </>
        )}

        {step === "name" && (
          <>
            <h3>{t("place.askName")}</h3>
            <p className="muted small">{t("place.nameHelp", { n: view.name_length })}</p>
            {draft.of === null ? (
              <>
                <input autoFocus id="place-name" aria-label={t("place.askName")} value={draft.text} maxLength={view.name_length} placeholder={t("place.namePlaceholder")} onChange={(e) => change({ text: e.target.value })} />
                {typed !== "" && !odd && frame !== "" && (drawn.found ? <img className="pixel place-sign" src={drawn.found} width={192} height={80} alt={typed} /> : <span className="place-sign" />)}
                {odd && <p className="error-text small">{errorText(drawn.error)}</p>}
              </>
            ) : (
              <>
                <p>{t("place.takesName", { name: called })}</p>
                {frame !== "" && <Sign root={root} text={called} frame={frame} />}
              </>
            )}
            <div className="actions">
              <button id="place-of" onClick={() => setPicking("of")}>
                {t(draft.of === null ? "place.useOther" : "place.useAnother")}
              </button>
              {draft.of !== null && (
                <button className="ghost" id="place-write" onClick={() => change({ of: null })}>
                  {t("place.write")}
                </button>
              )}
            </div>
          </>
        )}

        {step === "who" && (
          <>
            <h3>{t("place.askWho", { name: typed })}</h3>
            <div className="choices one">
              <button className={draft.everywhere ? "choice active" : "choice"} data-who="all" onClick={() => change({ everywhere: true })}>
                <strong>{t("place.who.all", { place: placeCalled })}</strong>
                <small className="muted">{t("place.who.allHelp", { list: others(view.same) })}</small>
              </button>
              <button className={!draft.everywhere ? "choice active" : "choice"} data-who="one" onClick={() => change({ everywhere: false })}>
                <strong>{t("place.who.one")}</strong>
                <small className="muted">{t(view.free === 1 ? "place.who.oneHelpLast" : "place.who.oneHelp", { place: placeCalled, n: view.free })}</small>
              </button>
            </div>
          </>
        )}

        {step === "sign" && (
          <>
            <h3>{t("place.askSign")}</h3>
            <div className="choices">
              {[true, false].map((v) => (
                <button key={String(v)} className={draft.sign === v ? "choice active" : "choice"} data-sign={String(v)} onClick={() => change({ sign: v })}>
                  <strong>{t(v ? "place.signYes" : "place.signNo")}</strong>
                  <small className="muted">{t(v ? "place.signYesHelp" : "place.signNoHelp")}</small>
                </button>
              ))}
            </div>
            {draft.sign && signs.length > 0 && (
              <>
                <h3>{t("place.askFrame")}</h3>
                <div className="place-frames">
                  {signs.map((f) => (
                    <button key={f} className={f === frame ? "active" : ""} data-frame={f} title={has(`place.frame.${f}`) ? t(`place.frame.${f}`) : f} onClick={() => change({ frame: f })}>
                      <Sign root={root} text={called} frame={f} />
                    </button>
                  ))}
                </div>
              </>
            )}
            {draft.sign && signs.length === 0 && frame !== "" && (
              <>
                <Sign root={root} text={called} frame={frame} />
                <p className="muted small">{t(draft.of !== null ? "place.frameOther" : "place.frameFixed")}</p>
              </>
            )}
          </>
        )}

        {step === "near" && (
          <>
            <h3>{t("place.askNear")}</h3>
            <p className="muted small">{t("place.nearHelp")}</p>
            <div className="choices one">
              <button className={draft.near === null ? "choice active" : "choice"} data-near="same" onClick={() => change({ near: null })}>
                <strong>{t("place.near.same")}</strong>
                <small className="muted">{(apart(view, draft) ? nameOf(view.place) : nameOf(view.near)) || t("place.near.nowhere")}</small>
              </button>
              <button className={draft.near !== null ? "choice active" : "choice"} data-near="other" onClick={() => setPicking("near")}>
                <strong>{t("place.near.other")}</strong>
                {draft.near !== null && <small className="muted">{nameOf(draft.near)}</small>}
              </button>
            </div>
          </>
        )}

        {step === "music" && (
          <>
            <h3>{t("place.askMusic")}</h3>
            <div className="choices one">
              <div className="heard">
                <button className={draft.music === view.music ? "choice active" : "choice"} data-music="same" onClick={() => change({ music: view.music })}>
                  <strong>{t("place.musicSame")}</strong>
                  <small className="muted">{music(view.music)}</small>
                </button>
                {known(view.music) && <Listen id={view.music} name={music(view.music)} get={() => api.hear(root, view.music)} />}
              </div>
              <div className="heard">
                <button className={draft.music !== view.music ? "choice active" : "choice"} data-music="other" onClick={() => setPicking("music")}>
                  <strong>{t("place.musicOther")}</strong>
                  {draft.music !== view.music && <small className="muted">{music(draft.music)}</small>}
                </button>
                {draft.music !== view.music && <Listen id={draft.music} name={music(draft.music)} get={() => api.hear(root, draft.music)} />}
              </div>
            </div>
          </>
        )}

        {step === "weather" && (
          <>
            <h3>{t("place.askWeather")}</h3>
            <div className="choices">
              {(view.weathers.includes(view.weather) ? view.weathers : [view.weather, ...view.weathers]).map((w) => (
                <button key={w} className={draft.weather === w ? "choice active" : "choice"} data-weather={w} onClick={() => change({ weather: w })}>
                  <strong>{weatherName(w)}</strong>
                  <small className="muted">{t(IN_BATTLE.has(w) ? "place.inBattle" : `place.weatherHelp.${has(`place.weather.${w}`) ? w : "special"}`)}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "can" && (
          <>
            <h3>{t("place.askCan")}</h3>
            <p className="muted small">{t("place.canHelp")}</p>
            <div className="choices one">
              {CAN.map((c) => (
                <button key={c} className={draft[c] ? "choice active" : "choice"} data-can={c} aria-pressed={draft[c]} onClick={() => change({ [c]: !draft[c] })}>
                  <strong>
                    {draft[c] ? "☑" : "☐"} {t(`place.can.${c}.ask`)}
                  </strong>
                  <small className="muted">{t(`place.can.${c}.help`)}</small>
                </button>
              ))}
            </div>
          </>
        )}

        {step === "summary" && (
          <>
            <h3>{t("place.summary")}</h3>
            {nothing && <p className="muted">{t("place.nothing")}</p>}
            {draft.part === "reset" && <p>{t("place.resetSays", { place: placeName(map) })}</p>}
            {draft.part === "reset" && view.place_changed && view.same.length > 0 && <p className="muted small">{t("place.resetShared", { list: others(view.same) })}</p>}
            <dl className="summary">
              {changes.name && <Line label={t("place.sum.name")} is={called} was={view.name === "" ? t("place.nameless") : placeCalled} />}
              {changes.name && asksWho(view, draft) && <Line label={t("place.sum.who")} is={t(draft.everywhere ? "place.who.all" : "place.who.one", { place: placeCalled })} />}
              {changes.sign !== undefined && <Line label={t("place.sum.sign")} is={yes(changes.sign)} was={yes(view.sign)} />}
              {changes.near !== undefined && <Line label={t("place.sum.near")} is={nameOf(changes.near)} />}
              {changes.music !== undefined && <Line label={t("place.sum.music")} is={music(changes.music)} was={music(view.music)} />}
              {changes.weather !== undefined && <Line label={t("place.sum.weather")} is={weatherName(changes.weather)} was={weatherName(view.weather)} />}
              {CAN.map((c) => changes[c] !== undefined && <Line key={c} label={t(`place.can.${c}.ask`)} is={yes(changes[c])} was={yes(view[c])} />)}
            </dl>
            {(changes.name || changes.frame) && draft.sign && frame !== "" && <Sign root={root} text={called} frame={frame} />}
            {reachesOthers(view, draft, changes) && <p className="muted small">{t("place.alsoIn", { list: others(view.same) })}</p>}
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking === "music" && (
        <Picker
          title={t("picker.music")}
          items={songItems(data.music)}
          listen={(id) => api.hear(root, id)}
          value={draft.music}
          onPick={(id) => {
            change({ music: id });
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
      {(picking === "of" || picking === "near") && (
        <Picker
          title={t(picking === "of" ? "place.pickName" : "place.pickNear")}
          items={view.places.filter((p) => (picking === "of" ? p.id !== view.place : !p.own)).map((p) => ({ id: p.id, name: p.name, hint: p.own ? t("place.yours") : undefined }))}
          value={(picking === "of" ? draft.of : draft.near) ?? ""}
          onPick={(id) => {
            change(picking === "of" ? { of: id } : { near: id });
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
