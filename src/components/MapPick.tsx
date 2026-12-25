import { useEffect, useMemo, useRef, useState } from "react";
import type { MapEntry } from "../lib/api";
import { looksFor, placeName } from "../lib/places";
import { enterPicks } from "../lib/search";
import { t } from "../i18n";

interface Props {
  maps: MapEntry[];
  /** Folder name of the chosen one; empty when there is none yet. */
  value: string;
  onPick: (name: string) => void;
  /** The one that is open, told apart in the list. */
  current?: string | null;
  /** Leaves room for what is shown under the list. */
  short?: boolean;
}

/** Chooses a map of the game: by looking for it, or straight from the list. */
export default function MapPick({ maps, value, onPick, current, short }: Props) {
  const [typed, setTyped] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const shown = useMemo(
    () =>
      maps
        .filter(looksFor(typed))
        // The map that is open comes first, then the ones made here, then the game's.
        .sort((a, b) => Number(b.name === current) - Number(a.name === current) || Number(b.own) - Number(a.own)),
    [maps, typed, current],
  );

  // Coming back to the question, the answer given before is in sight.
  useEffect(() => {
    list.current?.querySelector(".active")?.scrollIntoView({ block: "nearest" });
  }, []);

  return (
    <>
      <input
        data-browse
        autoFocus
        placeholder={t("project.filter")}
        value={typed}
        onChange={(e) => setTyped(e.target.value)}
        onKeyDown={enterPicks(typed, shown[0]?.name, value, onPick)}
      />
      <div className={short ? "pick-list short" : "pick-list"} ref={list}>
        {shown.map((m) => (
          <button key={m.name} className={m.name === value ? "active" : ""} data-map={m.name} title={placeName(m.name)} onClick={() => onPick(m.name)}>
            <span>{placeName(m.name)}</span>
            {(m.name === current || m.own) && <small className="muted">{t(m.name === current ? "mapPick.open" : "mapPick.own")}</small>}
          </button>
        ))}
        {shown.length === 0 && <p className="muted small">{t("mapPick.none", { typed: typed.trim() })}</p>}
      </div>
    </>
  );
}
