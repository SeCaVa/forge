import { useEffect, useState } from "react";
import { api, type GameData, type MapEntry, type MapView, type NewGame, type NewGameView, type Project } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import MapPick from "../components/MapPick";
import Picker from "../components/Picker";
import TilePicker, { type Cell } from "../components/TilePicker";
import Wizard from "../components/Wizard";
import { ground } from "../lib/tiles";
import { placeName } from "../lib/places";
import { t } from "../i18n";

interface Props {
  project: Project;
  game: NewGameView;
  maps: MapEntry[];
  data: GameData | null;
  /** The map open in the editor, offered first. */
  current: string | null;
  onClose: () => void;
  onSaved: (settings: NewGame) => void;
}

type Step = "how" | "map" | "tile" | "money" | "shoes" | "mon" | "summary";
type MoneyMode = "original" | "none" | "custom";

/** «Dónde empiezas»: the truck of the original game or a tile of any map, and what the player carries. */
export default function StartWizard({ project, game, maps, data, current, onClose, onSaved }: Props) {
  const root = project.root;
  const had = game.settings;
  const [at, setAt] = useState(0);
  const [how, setHow] = useState<"original" | "custom">(had.start ? "custom" : "original");
  const [map, setMap] = useState(had.start?.map ?? current ?? "");
  const [view, setView] = useState<MapView | null>(null);
  const [cell, setCell] = useState<Cell | null>(had.start ? { x: had.start.x, y: had.start.y } : null);
  const [moneyMode, setMoneyMode] = useState<MoneyMode>(had.money === null ? "original" : had.money === 0 ? "none" : "custom");
  const [moneyText, setMoneyText] = useState(String(had.money ?? 1000));
  const [shoes, setShoes] = useState(had.running_shoes);
  const [hasMon, setHasMon] = useState(had.first_mon !== null);
  // One of the person's own may have been taken away since it was chosen.
  const [species, setSpecies] = useState(() => (data && !data.species.some((c) => c.id === had.first_mon?.species) ? "" : (had.first_mon?.species ?? "")));
  const [levelText, setLevelText] = useState(String(had.first_mon?.level ?? 5));
  const [picking, setPicking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);

  const steps: Step[] = how === "custom" ? ["how", "map", "tile", "money", "shoes", "mon", "summary"] : ["how", "money", "shoes", "mon", "summary"];
  const step = steps[Math.min(at, steps.length - 1)];

  // The picture of the chosen map, for the list and for choosing the tile.
  useEffect(() => {
    if (how !== "custom" || !map || view?.name === map) return;
    let live = true;
    api
      .viewMap(root, map)
      .then((v) => {
        if (!live) return;
        setView(v);
        // A tile kept from before only counts on the map it was chosen on.
        setCell((c) => (c && had.start?.map === map && c.x < v.width && c.y < v.height ? c : null));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, how, map, view?.name, had.start?.map]);

  const money = Number(moneyText);
  const moneyOk = moneyMode !== "custom" || (/^\d+$/.test(moneyText.trim()) && money <= game.max_money);
  const level = Number(levelText);
  const levelOk = /^\d+$/.test(levelText.trim()) && level >= 1 && level <= 100;
  const speciesName = data?.species.find((c) => c.id === species)?.name ?? species;

  const spot = view && cell ? ground(view, cell) : null;
  const blocked = spot === "wall";
  const occupied = view && cell ? view.events.some((e) => e.x === cell.x && e.y === cell.y) : false;

  const ready: Record<Step, boolean> = {
    how: true,
    map: map !== "" && view?.name === map,
    tile: cell !== null && !blocked,
    money: moneyOk,
    shoes: true,
    mon: !hasMon || (species !== "" && levelOk),
    summary: true,
  };

  const settings = (): NewGame => ({
    ...had,
    start: how === "custom" && cell ? { map, x: cell.x, y: cell.y } : null,
    money: moneyMode === "original" ? null : moneyMode === "none" ? 0 : money,
    running_shoes: shoes,
    first_mon: hasMon ? { species, level } : null,
  });

  const next = async () => {
    setError(null);
    if (step !== "summary") {
      setAt(at + 1);
      return;
    }
    setBusy(true);
    try {
      onSaved(await api.saveNewGame(root, settings()));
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
        guide="begin"
        title={t("startWizard.title")}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("startWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("startWizard.done")}</div>
      </Wizard>
    );
  }

  const moneyWords = moneyMode === "original" ? t("startWizard.sumOriginal") : moneyMode === "none" ? t("journey.noMoney") : t("journey.money", { n: money });

  return (
    <>
      <Wizard
        guide="begin"
        title={t("startWizard.title")}
        step={at}
        total={steps.length}
        wide={step === "tile" || step === "map"}
        // Escape closes the list of Pokémon first, not the whole wizard.
        onClose={picking ? () => setPicking(false) : onClose}
        onBack={at > 0 ? () => setAt(at - 1) : undefined}
        onNext={next}
        nextLabel={step === "summary" ? t("startWizard.save") : undefined}
        nextDisabled={!ready[step]}
        busy={busy}
      >
        {step === "how" && (
          <>
            <h3>{t("startWizard.askHow")}</h3>
            <p className="muted small">{t("startWizard.howHelp")}</p>
            <div className="choices">
              <button className={how === "original" ? "choice active" : "choice"} onClick={() => setHow("original")}>
                <strong>
                  {project.manifest.game === "firered" ? "🏠" : "🚚"} {t("startWizard.how.original")}
                </strong>
                <small className="muted">{t(`startWizard.how.originalHelp.${project.manifest.game}`)}</small>
              </button>
              <button className={how === "custom" ? "choice active" : "choice"} onClick={() => setHow("custom")}>
                <strong>📍 {t("startWizard.how.custom")}</strong>
                <small className="muted">{t("startWizard.how.customHelp")}</small>
              </button>
            </div>
          </>
        )}

        {step === "map" && (
          <>
            <h3>{t("startWizard.askMap")}</h3>
            <p className="muted small">{t("startWizard.mapHelp")}</p>
            <MapPick short maps={maps} value={map} onPick={setMap} current={current} />
            {map && (
              <figure className="map-preview">
                {view?.name === map ? <img className="pixel" src={view.imagen} alt={placeName(map)} /> : <span className="muted small">{t("newMap.loading")}</span>}
                <figcaption className="muted small">{placeName(map)}</figcaption>
              </figure>
            )}
          </>
        )}

        {step === "tile" && view && (
          <>
            <h3>{t("startWizard.askTile", { map: placeName(view.name) })}</h3>
            <p className="muted small">{t(game.settings.hero ? "startWizard.tileHelpNoSpeech" : "startWizard.tileHelp")}</p>
            <TilePicker key={view.name} plain view={view} value={cell} onPick={setCell} />
            {cell && blocked && <div className="banner error">{t("startWizard.tileBlocked")}</div>}
            {cell && !blocked && occupied && <div className="banner warn">{t("startWizard.tileBusy")}</div>}
            {cell && !occupied && spot === "water" && <div className="banner warn">{t("startWizard.tileWater")}</div>}
            {cell && !occupied && spot === "land" && <div className="banner ok">{t("startWizard.tileOk")}</div>}
          </>
        )}

        {step === "money" && (
          <>
            <h3>{t("startWizard.askMoney")}</h3>
            <div className="choices">
              <button className={moneyMode === "original" ? "choice active" : "choice"} onClick={() => setMoneyMode("original")}>
                <strong>{t("startWizard.money.original")}</strong>
                <small className="muted">{t("startWizard.money.originalHelp", { n: game.original_money })}</small>
              </button>
              <button className={moneyMode === "none" ? "choice active" : "choice"} onClick={() => setMoneyMode("none")}>
                <strong>{t("startWizard.money.none")}</strong>
                <small className="muted">{t("startWizard.money.noneHelp")}</small>
              </button>
              <button className={moneyMode === "custom" ? "choice active" : "choice"} onClick={() => setMoneyMode("custom")}>
                <strong>{t("startWizard.money.custom")}</strong>
                <small className="muted">{t("startWizard.money.customHelp")}</small>
              </button>
            </div>
            {moneyMode === "custom" && (
              <div className="row">
                <label>
                  {t("startWizard.moneyAmount")}{" "}
                  <input className="amount" inputMode="numeric" autoFocus value={moneyText} onChange={(e) => setMoneyText(e.target.value)} />
                </label>
                {!moneyOk && <span className="error-text small">{t("startWizard.moneyLimit", { max: game.max_money })}</span>}
              </div>
            )}
          </>
        )}

        {step === "shoes" && (
          <>
            <h3>{t("startWizard.askShoes")}</h3>
            <div className="choices">
              <button className={!shoes ? "choice active" : "choice"} onClick={() => setShoes(false)}>
                <strong>{t("startWizard.shoes.no")}</strong>
                <small className="muted">{t("startWizard.shoes.noHelp")}</small>
              </button>
              <button className={shoes ? "choice active" : "choice"} onClick={() => setShoes(true)}>
                <strong>👟 {t("startWizard.shoes.yes")}</strong>
                <small className="muted">{t("startWizard.shoes.yesHelp")}</small>
              </button>
            </div>
          </>
        )}

        {step === "mon" && (
          <>
            <h3>{t("startWizard.askMon")}</h3>
            <div className="choices">
              <button className={!hasMon ? "choice active" : "choice"} onClick={() => setHasMon(false)}>
                <strong>{t("startWizard.mon.none")}</strong>
                <small className="muted">{t("startWizard.mon.noneHelp")}</small>
              </button>
              <button className={hasMon ? "choice active" : "choice"} onClick={() => setHasMon(true)}>
                <strong>{t("startWizard.mon.one")}</strong>
                <small className="muted">{t("startWizard.mon.oneHelp")}</small>
              </button>
            </div>
            {hasMon && (
              <div className="row">
                <span className="label">{t("startWizard.monWhich")}</span>
                <button onClick={() => setPicking(true)} disabled={!data}>
                  {species ? speciesName : t("startWizard.monPick")}
                </button>
                <label>
                  {t("startWizard.monLevel")} <input className="amount" inputMode="numeric" value={levelText} onChange={(e) => setLevelText(e.target.value)} />
                </label>
                {!levelOk && <span className="error-text small">{t("startWizard.monLevelLimit")}</span>}
              </div>
            )}
          </>
        )}

        {step === "summary" && (
          <>
            <h3>{t("startWizard.summary")}</h3>
            <dl className="summary">
              <dt>{t("startWizard.sumWhere")}</dt>
              <dd>{how === "custom" ? t("journey.startCustom", { map: placeName(map) }) : t(`journey.startOriginal.${project.manifest.game}`)}</dd>
              <dt>{t("startWizard.sumMoney")}</dt>
              <dd>{moneyWords}</dd>
              <dt>{t("startWizard.sumShoes")}</dt>
              <dd>{shoes ? t("startWizard.sumYes") : t("startWizard.sumOriginal")}</dd>
              <dt>{t("startWizard.sumMon")}</dt>
              <dd>{hasMon ? t("startWizard.sumMonValue", { name: speciesName, level }) : t("startWizard.sumNoMon")}</dd>
            </dl>
            {how === "custom" && view && cell && (
              <figure className="map-preview start-preview">
                <div className="start-stage">
                  <img className="pixel" src={view.imagen} alt={placeName(map)} />
                  <span
                    className="start-dot"
                    title={t("journey.startHere")}
                    style={{ left: `${((cell.x + 0.5) / view.width) * 100}%`, top: `${((cell.y + 0.5) / view.height) * 100}%` }}
                  />
                </div>
              </figure>
            )}
            {how === "custom" && <p className="muted small">{t(`startWizard.noteCustom.${project.manifest.game}`)}</p>}
            {how === "custom" && !hasMon && <div className="banner warn">{t("startWizard.noteWild")}</div>}
          </>
        )}
        <ErrorBox error={error} />
      </Wizard>
      {picking && data && (
        <Picker
          title={t("startWizard.monPick")}
          items={data.species.map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value={species}
          onPick={(id) => {
            setSpecies(id);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </>
  );
}
