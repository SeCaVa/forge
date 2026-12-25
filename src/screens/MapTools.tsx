import { useCallback, useEffect, useRef, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, inTauri, type Connection, type MapIssue, type Warp } from "../lib/api";
import ErrorBox from "../components/ErrorBox";
import { wayText } from "../components/WayList";
import { placeName, placeOfId } from "../lib/places";
import { t } from "../i18n";

/** What this map is joined to: its doors, its neighbours and anything broken. */
export default function MapTools({
  root,
  map,
  onLinkDoors,
  onConnect,
  onChanged,
  onChecked,
  show,
}: {
  root: string;
  map: string;
  /** Opens the «Unir puertas» wizard. */
  onLinkDoors: () => void;
  /** Opens the «Conectar con otro mapa» wizard with the connections this map has. */
  onConnect: (current: Connection[]) => void;
  /** Called after something was removed so the map on screen can reload. */
  onChanged: () => void;
  /** Called every time the doors and connections of the map were looked at, with what is wrong with them. */
  onChecked: (issues: MapIssue[]) => void;
  /** Not 0 when something here has to be mended: the tools open and come into sight, once for each number. */
  show: number;
}) {
  const [warps, setWarps] = useState<Warp[]>([]);
  const [links, setLinks] = useState<Connection[]>([]);
  const [issues, setIssues] = useState<MapIssue[]>([]);
  const [error, setError] = useState<unknown>(null);
  const box = useRef<HTMLDetailsElement>(null);
  const checked = useRef(onChecked);
  checked.current = onChecked;

  const reload = useCallback(async () => {
    try {
      const [w, c, i] = await Promise.all([api.readWarps(root, map), api.readConnections(root, map), api.checkMap(root, map)]);
      setWarps(w);
      setLinks(c);
      setIssues(i);
      checked.current(i);
    } catch (e) {
      setError(e);
    }
  }, [root, map]);

  useEffect(() => {
    setError(null);
    void reload();
  }, [reload]);

  useEffect(() => {
    if (!show || !box.current) return;
    box.current.open = true;
    box.current.scrollIntoView({ block: "nearest" });
  }, [show]);

  const run = async (job: () => Promise<unknown>) => {
    setError(null);
    try {
      await job();
      await reload();
    } catch (e) {
      setError(e);
    }
  };

  const confirm = async (text: string) => (inTauri ? ask(text, { kind: "warning" }) : true);
  // Where a lift or a secret base leads is decided while playing; any other place that is not listed is not in the game.
  const byId = (id: string) => placeOfId(id) ?? t(id === "MAP_DYNAMIC" || id === "MAP_UNDEFINED" ? "mapTools.whilePlaying" : "mapTools.notHere");

  // A door goes together with the doors that lead to it: say which before removing them.
  const removeDoor = (index: number) =>
    run(async () => {
      const group = await api.doorGroup(root, map, index);
      const list = group.map((d) => t("mapTools.doorAt", { map: placeName(d.map), x: d.x, y: d.y })).join("\n");
      const text = t(group.length > 1 ? "mapTools.confirmRemoveGroup" : "mapTools.confirmRemove", { n: group.length }) + "\n\n" + list;
      if (!(await confirm(text))) return;
      await api.removeDoor(root, map, index);
      onChanged();
    });

  const removeLink = (c: Connection) =>
    run(async () => {
      if (!(await confirm(t("mapTools.confirmDisconnect", { map: byId(c.map) })))) return;
      await api.disconnect(root, map, c.direction, c.map);
      onChanged();
    });

  return (
    <details className="map-tools" ref={box}>
      <summary>
        {t("mapTools.title")}{" "}
        <span className="muted">
          {t("mapTools.counts", { doors: warps.length, links: links.length })}
          {issues.length > 0 && <span className="error-text"> · {t("mapTools.issueCount", { n: issues.length })}</span>}
        </span>
      </summary>
      <ErrorBox error={error} />
      <div className="columns">
        <section>
          <h3>{t("mapTools.doors")}</h3>
          {warps.length === 0 && <p className="muted">{t("mapTools.noDoors")}</p>}
          <ul>
            {warps.map((w, i) => (
              <li key={i}>
                <span>{t("mapTools.doorTo", { x: w.x, y: w.y, dest: byId(w.dest_map) })}</span>
                <button className="small ghost danger" onClick={() => removeDoor(i)}>
                  {t("mapTools.removeDoor")}
                </button>
              </li>
            ))}
          </ul>
          <button className="small" onClick={onLinkDoors}>
            ⇄ {t("doorWizard.open")}
          </button>
        </section>
        <section>
          <h3>{t("mapTools.connections")}</h3>
          {links.length === 0 && <p className="muted">{t("mapTools.noConnections")}</p>}
          <ul>
            {links.map((c) => (
              <li key={`${c.direction}:${c.map}`}>
                <span>{t("mapTools.linkTo", { side: t(`mapTools.${c.direction}`), map: byId(c.map) })}</span>
                <button className="small ghost danger" onClick={() => removeLink(c)}>
                  {t("mapTools.remove")}
                </button>
              </li>
            ))}
          </ul>
          <button className="small" onClick={() => onConnect(links)}>
            ✚ {t("connectWizard.open")}
          </button>
        </section>
      </div>
      {issues.length > 0 && (
        <>
          <h3>{t("mapTools.problems")}</h3>
          <ul className="issues error-text">
            {issues.map((i, n) => (
              <li key={n}>{wayText(i)}</li>
            ))}
          </ul>
        </>
      )}
    </details>
  );
}
