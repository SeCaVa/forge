import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type MapEntry, type WildKind, type WildSeen, type WildView, type WildZone } from "../lib/api";
import { another, COMMON, faces, nobody, now, ratesFor, rocksFor, stepsFor, toDrafts, toRows, usualRate, wrongLevels, type Draft } from "../lib/wild";
import { placeName } from "../lib/places";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { t } from "../i18n";
import { percent } from "../lib/format";

interface Props {
  root: string;
  map: string;
  maps: MapEntry[];
  data: GameData;
  /** The way to change, when it is known beforehand: something in it has to be mended. */
  kind?: WildKind;
  onClose: () => void;
  onSaved: () => void;
}

type Mode = "game" | "custom" | "none";
type Step = "where" | "who" | "list" | "often" | "summary";

const SIGNS: Record<string, string> = { land: "🌿", floor: "👣", water: "🌊", fishing: "🎣", rocks: "🪨" };
const RODS = ["old", "good", "super"] as const;

/** `land` is told as grass or as floor. */
const wayOf = (s: WildSeen) => (s.kind === "land" && s.floor ? "floor" : s.kind);

/** Who comes out, with how many times out of every hundred. */
function Faces({ zone, shares, icons, named }: { zone: WildZone; shares: number[][]; icons: Record<string, string>; named: (species: string) => string }) {
  if (nobody(zone)) return <small className="muted">{t("wild.nobody")}</small>;
  // Each rod has its own.
  if (zone.lists.length > 1)
    return (
      <span className="wild-rods">
        {zone.lists.map((list, i) => (
          <span key={i}>
            <small className="muted">{t(`wild.rod.${RODS[i]}`)}</small>
            {list.length > 0 ? <Faces zone={{ ...zone, lists: [list] }} shares={[shares[i] ?? []]} icons={icons} named={named} /> : <small>{t("wild.rodSame")}</small>}
          </span>
        ))}
      </span>
    );
  return (
    <span className="wild-faces">
      {faces(zone.lists[0], shares[0]).map((f) => (
        <span key={f.species} title={t("wild.outOf", { name: named(f.species), n: f.share })}>
          {icons[f.species] ? <img className="pixel" src={icons[f.species]} alt={named(f.species)} /> : icons[f.species] === "" ? <b>{named(f.species)}</b> : <i />}
          <small>{percent(f.share)}</small>
        </span>
      ))}
    </span>
  );
}

/** «Pokémon salvajes»: who comes out in a place, way by way. */
export default function WildWizard({ root, map, maps, data, kind: asked, onClose, onSaved }: Props) {
  const [view, setView] = useState<WildView | null>(null);
  const [kind, setKind] = useState<WildKind | null>(asked ?? null);
  const [at, setAt] = useState(asked ? 1 : 0);
  const [mode, setMode] = useState<Mode>("game");
  const [lists, setLists] = useState<Draft[][]>([]);
  const [rate, setRate] = useState(20);
  const [shares, setShares] = useState<number[][]>([]);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [picking, setPicking] = useState(false);
  const [copying, setCopying] = useState(false);
  const [from, setFrom] = useState("");
  const [copyNote, setCopyNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  /** What is on screen starts from what there is now in that way. */
  const start = (seen: WildSeen) => {
    const { zone } = now(seen);
    setKind(seen.kind);
    setMode(!seen.own ? "game" : nobody(seen.own) ? "none" : "custom");
    setLists(toDrafts(nobody(zone) ? seen.game.lists : zone.lists));
    setRate(zone.rate || seen.game.rate || usualRate(seen.kind));
    setCopyNote(null);
  };

  const read = async () => {
    const v = await api.readWild(root, map);
    setView(v);
    return v;
  };

  useEffect(() => {
    let live = true;
    api
      .readWild(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        // The way that was asked for or, if not, the first there is any use for.
        const first = v.kinds.find((k) => (asked ? k.kind === asked : k.spots > 0)) ?? v.kinds[0];
        if (first) start(first);
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, asked]);

  const seen = view?.kinds.find((k) => k.kind === kind) ?? null;
  const way = seen ? wayOf(seen) : "land";
  const fishing = kind === "fishing";

  // The pictures of everyone on screen, as they come.
  const wanted = useMemo(() => {
    const all = (view?.kinds ?? []).flatMap((k) => [...k.game.lists, ...(k.own?.lists ?? [])].flat().map((r) => r.species));
    return [...new Set([...all, ...lists.flat().map((d) => d.species)])];
  }, [view, lists]);
  useEffect(() => {
    const missing = wanted.filter((s) => !(s in icons));
    if (missing.length === 0) return;
    let live = true;
    // One without a picture is not asked for again.
    const none = Object.fromEntries(missing.map((s) => [s, ""]));
    api
      .monIcons(root, missing)
      .then((got) => live && setIcons((had) => ({ ...had, ...none, ...got })))
      .catch(() => live && setIcons((had) => ({ ...had, ...none })));
    return () => {
      live = false;
    };
  }, [root, wanted, icons]);

  // How often each one would come out, as the game shares its places out.
  const rates = seen?.rates;
  const commons = JSON.stringify(lists.map((l) => l.map((d) => d.common)));
  useEffect(() => {
    if (!rates) return;
    let live = true;
    Promise.all((JSON.parse(commons) as number[][]).map((c, i) => (c.length > 0 && rates[i] ? api.wildShares(rates[i], c) : [])))
      .then((s) => live && setShares(s))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [rates, commons]);

  const steps: { step: Step; rod?: number }[] = [
    { step: "where" },
    { step: "who" },
    ...(mode === "custom" ? (fishing ? RODS.map((_, rod) => ({ step: "list" as Step, rod })) : [{ step: "list" as Step }]) : []),
    ...(mode === "custom" && !fishing ? [{ step: "often" as Step }] : []),
    { step: "summary" },
  ];
  const { step, rod = 0 } = steps[Math.min(at, steps.length - 1)];
  const list = lists[rod] ?? [];
  const room = rates?.[rod]?.length ?? 0;
  const known = (id: string) => data.species.some((c) => c.id === id);
  const named = (id: string) => data.species.find((c) => c.id === id)?.name ?? t("wild.gone");
  const fine = (d: Draft) => known(d.species) && wrongLevels(d) === null;
  const setList = (next: Draft[]) => {
    setCopyNote(null);
    setLists(lists.map((l, i) => (i === rod ? next : l)));
  };
  const change = (i: number, what: Partial<Draft>) => setList(list.map((d, j) => (j === i ? { ...d, ...what } : d)));

  const zone = (): WildZone | null => {
    if (mode === "game" || !seen) return null;
    return { rate, lists: mode === "none" ? seen.rates.map(() => []) : toRows(lists) };
  };

  const ready: Record<Step, boolean> = {
    where: seen !== null,
    who: true,
    // A rod without anyone takes after another one: somebody has to bite with one of them.
    list: list.every(fine) && (fishing && rod < 2 ? true : lists.some((l) => l.length > 0)),
    often: true,
    summary: true,
  };

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    if (!kind) return;
    setBusy(true);
    try {
      await api.saveWild(root, map, kind, zone());
      await read();
      onSaved();
      setDone(true);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  /** Takes the Pokémon of another place, in the same way as the one on screen. */
  const copy = async () => {
    setError(null);
    setBusy(true);
    try {
      const other = (await api.readWild(root, from)).kinds.find((k) => k.kind === kind);
      const has = other && now(other).zone;
      if (!has || nobody(has)) {
        setCopyNote(t(`wild.copyNone.${way}`, { place: placeName(from) }));
      } else {
        setLists(toDrafts(has.lists));
        if (has.rate > 0) setRate(has.rate);
        setCopyNote(t("wild.copied", { place: placeName(from) }));
        setCopying(false);
      }
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = t("wild.title", { place: placeName(map) });

  if (!view || view.closed) {
    return (
      <Wizard
        guide="wild"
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
        {view ? <div className="banner warn">{t(`wild.closed.${view.closed}`)}</div> : !error && <p className="muted">{t("newMap.loading")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  if (done && seen) {
    return (
      <Wizard
        guide="wild"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <>
            <button
              className="ghost"
              id="wild-more"
              onClick={() => {
                setDone(false);
                setAt(0);
              }}
            >
              {t("wild.more")}
            </button>
            <button className="primary" onClick={onClose}>
              {t("startWizard.finish")}
            </button>
          </>
        }
      >
        <div className="banner ok">{t("wild.done")}</div>
        <Faces {...now(seen)} icons={icons} named={named} />
      </Wizard>
    );
  }

  if (copying) {
    return (
      <Wizard guide="wild" title={title} step={null} total={0} onClose={() => setCopying(false)} onBack={() => setCopying(false)} onNext={copy} nextLabel={t("wild.copyThis")} nextDisabled={from === ""} busy={busy}>
        <h3>{t("wild.askCopy")}</h3>
        <p className="muted small">{t("wild.copyHelp")}</p>
        <MapPick
          maps={maps.filter((m) => m.name !== map)}
          value={from}
          onPick={(name) => {
            setFrom(name);
            setCopyNote(null);
          }}
        />
        {copyNote && <div className="banner warn">{copyNote}</div>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const often = (r: number) => (kind === "rocks" ? t(rocksFor(r) >= 100 ? "wild.rockAlways" : "wild.rockOften", { n: rocksFor(r) }) : t("wild.steps", { n: stepsFor(r) }));

  return (
    <>
      <Wizard
        guide="wild"
        title={title}
        step={at}
        total={steps.length}
        wide={step === "list" || step === "where"}
        // Escape closes the list of Pokémon first, not the whole wizard.
        onClose={picking ? () => setPicking(false) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t("startWizard.save") : undefined}
        nextDisabled={!ready[step]}
        busy={busy}
      >
        {step === "where" && (
          <>
            <h3>{t("wild.askWhere")}</h3>
            <p className="muted small">{t("wild.whereHelp")}</p>
            <div className="choices one">
              {view.kinds.map((k) => (
                <button key={k.kind} className={k.kind === kind ? "choice active" : "choice"} data-wild={k.kind} onClick={() => start(k)}>
                  <strong>
                    {SIGNS[wayOf(k)]} {t(`wild.way.${wayOf(k)}`)} {k.own && <em className="badge">{t("wild.yours")}</em>}
                  </strong>
                  <Faces {...now(k)} icons={icons} named={named} />
                  {k.spots === 0 && <small className="muted">{t(`wild.noSpots.${k.kind}`)}</small>}
                </button>
              ))}
            </div>
          </>
        )}

        {step === "who" && seen && (
          <>
            <h3>{t(`wild.askWho.${way}`)}</h3>
            <div className="choices one">
              <button className={mode === "game" ? "choice active" : "choice"} data-mode="game" onClick={() => setMode("game")}>
                <strong>{t("wild.who.game")}</strong>
                <Faces zone={seen.game} shares={seen.game_shares} icons={icons} named={named} />
              </button>
              <button className={mode === "custom" ? "choice active" : "choice"} data-mode="custom" onClick={() => setMode("custom")}>
                <strong>{t("wild.who.custom")}</strong>
                <small className="muted">{t("wild.who.customHelp")}</small>
              </button>
              {!nobody(seen.game) && (
                <button className={mode === "none" ? "choice active" : "choice"} data-mode="none" onClick={() => setMode("none")}>
                  <strong>{t("wild.who.none")}</strong>
                  <small className="muted">{t(`wild.noneHelp.${way}`)}</small>
                </button>
              )}
            </div>
            {seen.spots === 0 && mode === "custom" && <div className="banner warn">{t(`wild.noSpotsYet.${kind}`)}</div>}
          </>
        )}

        {step === "list" && (
          <>
            <h3>{t(fishing ? `wild.askRod.${RODS[rod]}` : `wild.askList.${way}`)}</h3>
            <p className="muted small">{t("wild.listHelp", { n: room })}</p>
            {copyNote && <div className="banner ok">{copyNote}</div>}
            {list.length === 0 && <p className="muted">{t(fishing && lists.some((l) => l.length > 0) ? "wild.rodEmpty" : "wild.listEmpty")}</p>}
            {list.length > 0 && (
              <ul className="wild-list">
                {list.map((d, i) => (
                  <li key={`${d.species}:${i}`} data-row={i}>
                    {icons[d.species] ? <img className="pixel" src={icons[d.species]} alt="" /> : <i />}
                    <strong className={known(d.species) ? "" : "error-text"}>{named(d.species)}</strong>
                    <span className="levels">
                      {t("wild.levels")} <input className="amount" inputMode="numeric" aria-label={t("wild.levelMin")} value={d.min} onChange={(e) => change(i, { min: e.target.value })} /> {t("wild.to")}{" "}
                      <input className="amount" inputMode="numeric" aria-label={t("wild.levelMax")} value={d.max} onChange={(e) => change(i, { max: e.target.value })} />
                    </span>
                    <select aria-label={t("wild.howCommon")} value={d.common} onChange={(e) => change(i, { common: Number(e.target.value) })}>
                      {COMMON.map((c) => (
                        <option key={c} value={c}>
                          {t(`wild.common.${c}`)}
                        </option>
                      ))}
                    </select>
                    <span className="share" title={t("wild.outOf", { name: named(d.species), n: shares[rod]?.[i] ?? 0 })}>
                      <b style={{ width: `${shares[rod]?.[i] ?? 0}%` }} />
                      <small>{percent(shares[rod]?.[i] ?? 0)}</small>
                    </span>
                    <button className="small ghost" onClick={() => setList(list.filter((_, j) => j !== i))}>
                      {t("personWizard.teamRemove")}
                    </button>
                    {wrongLevels(d) && <span className="error-text small">{t(`wild.levelWrong.${wrongLevels(d)}`)}</span>}
                    {!known(d.species) && <span className="error-text small">{t("wild.goneHelp")}</span>}
                  </li>
                ))}
              </ul>
            )}
            <div className="actions">
              <button className={list.length === 0 ? "primary" : ""} id="wild-add" disabled={list.length >= room} onClick={() => setPicking(true)}>
                + {t(list.length === 0 ? "wild.add" : "personWizard.teamAdd")}
              </button>
              <button id="wild-copy" onClick={() => setCopying(true)}>
                ⧉ {t("wild.copy")}
              </button>
              {list.length > 0 && (
                <button className="ghost" onClick={() => setList([])}>
                  {t("wild.empty")}
                </button>
              )}
            </div>
            {list.length >= room && <p className="muted small">{t("wild.full", { n: room })}</p>}
          </>
        )}

        {step === "often" && kind && seen && (
          <>
            <h3>{t(kind === "rocks" ? "wild.askRocks" : `wild.askOften.${way}`)}</h3>
            {kind !== "rocks" && <p className="muted small">{t("wild.oftenHelp")}</p>}
            <div className="choices one">
              {ratesFor(kind, seen.game.rate, rate).map((r) => (
                <button key={r} className={r === rate ? "choice active" : "choice"} data-rate={r} onClick={() => setRate(r)}>
                  <strong>{often(r)}</strong>
                  {r === seen.game.rate && <small className="muted">{t("wild.asGame")}</small>}
                </button>
              ))}
            </div>
          </>
        )}

        {step === "summary" && seen && (
          <>
            <h3>{t("wild.summary")}</h3>
            <dl className="summary">
              <dt>{t("wild.sumPlace")}</dt>
              <dd>
                {placeName(map)}, {t(`wild.way.${way}`).toLowerCase()}
              </dd>
              <dt>{t("wild.sumWho")}</dt>
              <dd>{t(`wild.who.${mode}`)}</dd>
              {mode === "custom" && !fishing && (
                <>
                  <dt>{t("wild.sumOften")}</dt>
                  <dd>{often(rate)}</dd>
                </>
              )}
            </dl>
            {mode === "game" && <Faces zone={seen.game} shares={seen.game_shares} icons={icons} named={named} />}
            {mode === "custom" &&
              lists.map((l, i) => (
                <div key={i}>
                  {fishing && <p className="muted small">{t(`wild.rod.${RODS[i]}`)}</p>}
                  {l.length > 0 ? (
                    <ul className="wild-said">
                      {l.map((d, j) => (
                        <li key={j}>
                          {t(Number(d.min) === Number(d.max) ? "wild.saidOne" : "wild.said", { name: named(d.species), min: Number(d.min), max: Number(d.max), n: shares[i]?.[j] ?? 0 })}
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <p className="small">{t("wild.rodSame")}</p>
                  )}
                </div>
              ))}
            {seen.spots === 0 && mode === "custom" && <div className="banner warn">{t(`wild.noSpotsYet.${kind}`)}</div>}
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && (
        <Picker
          title={t("startWizard.monPick")}
          items={data.species.filter((c) => !list.some((d) => d.species === c.id)).map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value=""
          onPick={(id) => {
            setList([...list, another(id, list, lists)]);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}
