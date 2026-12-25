import { useEffect, useState, type ReactNode } from "react";
import ErrorBox from "../components/ErrorBox";
import { api, type OwnGroup } from "../lib/api";
import { t } from "../i18n";

/** Names to press instead of writing one. */
const NAMES = ["town", "wood", "indoors", "cave", "coast", "road"] as const;
const NAME = 40;

/** A group for a map, asked in one or more screens of the wizard that has them. */
export interface GroupPick {
  /** The screens there are to ask it. */
  steps: string[];
  /** Whether a screen has its answer. */
  ready: (step: string) => boolean;
  view: (step: string) => ReactNode;
  /** The groups have been read. */
  read: boolean;
  /** What was chosen, to say it. */
  title: string;
  /** The map would lose what it has of the game's basics, or of the images it has now. */
  loses: boolean;
  /** Makes the group if it is a new one, and returns its id. */
  take: () => Promise<string | null>;
}

const titleOf = (g: OwnGroup) => g.titulo ?? t("ownMaps.group.first");

/**
 * «¿Con qué imágenes tuyas?»: one of the person's groups or a new one, with
 * the basics of the game or without. `map`: one like the map it is for.
 * `other`: only the ones that map does not have. `turn`: changes when they
 * have to be read again.
 */
export function useOwnGroup(root: string, map: string | null, other: boolean, turn = 0): GroupPick {
  const [all, setAll] = useState<OwnGroup[] | null>(null);
  const [error, setError] = useState<unknown>(null);
  /** The id of a group, or `new`. */
  const [chosen, setChosen] = useState<string | null>(null);
  const [whole, setWhole] = useState(false);
  const [title, setTitle] = useState("");
  const [withId, setWith] = useState<string | null>(null);
  /** The one made by a try that failed later, not to make it twice. */
  const [made, setMade] = useState<string | null>(null);

  useEffect(() => {
    if (!map) return;
    let live = true;
    setAll(null);
    setError(null);
    setMade(null);
    api
      .ownGroups(root, map)
      .then((read) => {
        if (!live) return;
        setAll(read);
        setChosen(read.find((g) => !other || !g.puesto)?.id ?? "new");
        setWhole(read.some((g) => g.puesto && g.todo));
      })
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, map, other, turn]);

  const groups = all?.filter((g) => !other || !g.puesto) ?? null;
  const old = groups?.find((g) => g.id === chosen);
  const shareable = (all ?? []).filter((g) => g.todo);
  // A map with nothing of the game's has no basics to stay with.
  const bare = (all ?? []).some((g) => g.puesto && g.todo);
  const taken = (all ?? []).some((g) => titleOf(g).toLowerCase() === title.trim().toLowerCase());
  const steps = [...(groups?.length || error ? ["group"] : []), ...(chosen === "new" ? [...(bare ? [] : ["groupKind"]), ...(whole && shareable.length ? ["groupWith"] : []), "groupName"] : [])];

  const ready = (step: string) => (step === "groupName" ? title.trim() !== "" && !taken : step === "group" ? chosen !== null : true);

  const take = async () => {
    if (!map) return null;
    if (old) return old.id;
    if (made) return made;
    const id = await api.createOwnGroup(root, map, title.trim(), whole, whole ? withId : null);
    setMade(id);
    return id;
  };

  const choice = (key: string, active: boolean, onClick: () => void, name: string, help: string) => (
    <button key={key} className={active ? "choice active" : "choice"} onClick={onClick}>
      <strong>{name}</strong>
      <small className="muted">{help}</small>
    </button>
  );

  const view = (step: string) => {
    if (step === "group")
      return (
        <>
          <h3>{t("ownMaps.group.ask")}</h3>
          <p className="muted small">{t("ownMaps.group.help")}</p>
          <div className="choices">
            {(groups ?? []).map((g) =>
              choice(
                g.id,
                chosen === g.id,
                () => setChosen(g.id),
                titleOf(g),
                `${t(g.piezas + g.comunes === 1 ? "ownMaps.group.pieceOne" : "ownMaps.group.pieces", { n: g.piezas + g.comunes, full: g.lleno })} ${t(g.todo ? "ownMaps.group.isWhole" : "ownMaps.group.isBasic")}`,
              ),
            )}
            {choice("new", chosen === "new", () => setChosen("new"), `＋ ${t("ownMaps.group.new")}`, t("ownMaps.group.newHelp"))}
          </div>
          <ErrorBox error={error} />
        </>
      );
    if (step === "groupKind")
      return (
        <>
          <h3>{t("ownMaps.kind.ask")}</h3>
          <div className="choices">
            {choice("basic", !whole, () => setWhole(false), t("ownMaps.kind.basic"), t("ownMaps.kind.basicHelp"))}
            {choice("whole", whole, () => setWhole(true), t("ownMaps.kind.whole"), t("ownMaps.kind.wholeHelp"))}
          </div>
        </>
      );
    if (step === "groupWith")
      return (
        <>
          <h3>{t("ownMaps.with.ask")}</h3>
          <p className="muted small">{t("ownMaps.with.help")}</p>
          <div className="choices">
            {choice("none", withId === null, () => setWith(null), t("ownMaps.with.none"), t("ownMaps.with.noneHelp"))}
            {shareable.map((g) => choice(g.id, withId === g.id, () => setWith(g.id), t("ownMaps.with.one", { name: titleOf(g) }), t("ownMaps.with.oneHelp")))}
          </div>
        </>
      );
    if (step === "groupName")
      return (
        <>
          <h3>{t("ownMaps.name.ask")}</h3>
          <div className="seg">
            {NAMES.map((k) => (
              <button key={k} className={title === t(`ownMaps.name.${k}`) ? "active" : ""} onClick={() => setTitle(t(`ownMaps.name.${k}`))}>
                {t(`ownMaps.name.${k}`)}
              </button>
            ))}
          </div>
          <input value={title} maxLength={NAME} placeholder={t("ownMaps.name.placeholder")} onChange={(e) => setTitle(e.target.value)} />
          {taken && <div className="banner warn">{t("ownMaps.name.taken")}</div>}
          <p className="muted small">{t("ownMaps.name.help")}</p>
        </>
      );
    return null;
  };

  return { steps, ready, view, read: all !== null || error !== null, title: old ? titleOf(old) : title.trim(), loses: old ? !old.conserva : whole && !shareable.find((g) => g.id === withId)?.conserva, take };
}
