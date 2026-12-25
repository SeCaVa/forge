import { useEffect, useState } from "react";
import { api, type RemovePlan } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { quoted } from "../lib/format";
import { placeName } from "../lib/places";
import { listed } from "../lib/said";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The map of the person's that goes. */
  map: string;
  /** What they have put in it, counted. Empty if there is nothing. */
  made: string;
  onClose: () => void;
  /** The map is no longer in the project. */
  onRemoved: () => void;
}

/** «Quitar este mapa»: what goes with it, or what has to be changed before, and then it goes. */
export default function RemoveMapWizard({ root, map, made, onClose, onRemoved }: Props) {
  const [plan, setPlan] = useState<RemovePlan | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  /** The name it had: once it goes, nothing says it. */
  const [done, setDone] = useState<string | null>(null);

  useEffect(() => {
    let here = true;
    api
      .removePlan(root, map)
      .then((p) => here && setPlan(p))
      .catch((e) => here && setError(e));
    return () => {
      here = false;
    };
  }, [root, map]);

  const remove = async () => {
    setBusy(true);
    setError(null);
    const name = placeName(map);
    try {
      await api.removeMap(root, map);
      setDone(name);
      onRemoved();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  if (done !== null) {
    return (
      <Wizard
        guide="map"
        title={t("removeMap.title")}
        step={null}
        total={1}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("doorWizard.finish")}
          </button>
        }
      >
        <div className="banner ok">{t("removeMap.done", { map: quoted(done) })}</div>
        <p>{t("removeMap.doneBack")}</p>
        <p className="muted small">{t("removeMap.doneSaved")}</p>
      </Wizard>
    );
  }

  const places = (names: string[]) => listed(names.map((n) => quoted(placeName(n))));
  return (
    <Wizard guide="map" title={t("removeMap.title")} step={0} total={1} onClose={onClose} onNext={remove} nextLabel={t("removeMap.apply")} nextDisabled={!plan || plan.blocked !== null} busy={busy}>
      <h3>{t("removeMap.ask", { map: quoted(placeName(map)) })}</h3>
      {!plan && !error && <p className="muted">{t("newMap.loading")}</p>}
      {plan?.blocked === "start" && <div className="banner error">{t("removeMap.startBlock")}</div>}
      {(plan?.blocked === "leads" || plan?.blocked === "fights") && (
        <div className="banner error">
          {t(plan.blocked === "leads" ? "removeMap.leadsBlock" : "removeMap.fightsBlock")}
          <ul className="issues">
            {plan.leads.map((l, i) => (
              <li key={i}>{l.name ? t("removeMap.lead", { who: quoted(l.name), map: quoted(placeName(l.map)) }) : t("removeMap.leadThing", { map: quoted(placeName(l.map)) })}</li>
            ))}
          </ul>
        </div>
      )}
      {plan && plan.blocked === null && (
        <>
          <p>{t("removeMap.what")}</p>
          <dl className="summary">
            {made && (
              <>
                <dt>{t("removeMap.made")}</dt>
                <dd>{made}</dd>
              </>
            )}
            {plan.doors.length > 0 && (
              <>
                <dt>{t("removeMap.doors")}</dt>
                <dd>{t("removeMap.doorsIn", { maps: places(plan.doors) })}</dd>
              </>
            )}
            {plan.neighbours.length > 0 && (
              <>
                <dt>{t("removeMap.neighbours")}</dt>
                <dd>{places(plan.neighbours)}</dd>
              </>
            )}
            {plan.chapter !== null && (
              <>
                <dt>{t("removeMap.chapter")}</dt>
                <dd>{quoted(plan.chapter)}</dd>
              </>
            )}
          </dl>
          <p className="muted small">{t("removeMap.copy")}</p>
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
