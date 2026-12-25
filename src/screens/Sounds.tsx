import { useState } from "react";
import { api, type Cry, type GameData, type Monster, type Song, type SongUse, type SoundView } from "../lib/api";
import { BATTLES, battlesChanged, clock, left, room, soundChanged, SONG_NAME_MAX } from "../lib/sound";
import { placeName } from "../lib/places";
import { confirmAsk } from "../lib/ask";
import ErrorBox from "../components/ErrorBox";
import Listen from "../components/Listen";
import BattleMusicWizard from "./BattleMusicWizard";
import CryWizard from "./CryWizard";
import SongWizard from "./SongWizard";
import { t } from "../i18n";

interface Props {
  root: string;
  /** `null` while it is being read. */
  view: SoundView | null;
  data: GameData | null;
  own: Monster[];
  kanto: boolean;
  /** Something is not as it was: the lists of songs too. */
  onChanged: () => void;
}

const listed = (parts: string[]): string => (parts.length < 2 ? parts.join("") : t("journey.coverAnd", { list: parts.slice(0, -1).join(", "), last: parts[parts.length - 1] }));

/** What the person has done with the sound of the game, in words. */
export function soundsLine(view: SoundView): string {
  if (!soundChanged(view)) return t("journey.original");
  const [songs, cries] = [view.songs.length, Object.keys(view.cries).length];
  const parts = [
    songs > 0 && t(songs === 1 ? "sonido.line.songsOne" : "sonido.line.songs", { n: songs }),
    cries > 0 && t(cries === 1 ? "sonido.line.criesOne" : "sonido.line.cries", { n: cries }),
    battlesChanged(view.battle) > 0 && t("sonido.line.battles"),
  ].filter((p): p is string => !!p);
  return t("journey.coverMine", { list: listed(parts) });
}

/** Where a song is heard, in words. */
export const useText = (u: SongUse): string => t(`sonido.use.${u.kind}`, { name: u.kind === "trainer" || u.kind === "movie" ? (u.name ?? "") : placeName(u.name ?? "") });

/** The person's songs, the cries that have changed and the music of the battles. */
export default function Sounds({ root, view, data, own, kanto, onChanged }: Props) {
  const [open, setOpen] = useState<{ what: "song"; song: Song | null } | { what: "cry"; species: string | null } | { what: "battles" } | null>(null);
  const [naming, setNaming] = useState<{ id: string; name: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  if (!view || !data) return <p className="muted mons">{t("journey.loading")}</p>;

  const act = async (what: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await what();
      onChanged();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const rename = () => {
    if (!naming) return;
    const name = naming.name.trim();
    const was = view.songs.find((s) => s.id === naming.id)?.name;
    setNaming(null);
    if (name && name !== was) void act(() => api.renameSong(root, naming.id, name));
  };
  const remove = async (s: Song) => {
    const lines = [t("sonido.removeAsk", { name: s.name })];
    if (s.uses.length > 0) lines.push(t("sonido.removeUses", { list: listed(s.uses.map(useText)) }));
    if (s.uses.some((u) => u.kind === "scene")) lines.push(t("sonido.removeScenes"));
    if (await confirmAsk(lines.join("\n\n"))) await act(() => api.removeSong(root, s.id));
  };
  const cryBack = async (id: string, c: Cry) => {
    // What the person recorded is only in the project: it is not to go by pressing the button next to another one.
    if (c.kind !== "own" || (await confirmAsk(t("sonido.cryBackAsk", { name: species(id) })))) await act(() => api.removeCry(root, id));
  };
  const species = (id: string) => data.species.find((c) => c.id === id)?.name ?? "…";
  const song = (id: string) => data.music.find((m) => m.id === id)?.name ?? "…";
  const cryText = (c: Cry, id: string) => {
    if (c.kind === "own") return t("sonido.cryIs.own");
    const like = own.find((m) => `SPECIES_FORGE_${m.id}` === id)?.base ?? id;
    return c.kind === "changed" && c.species === like ? t("sonido.cryIs.changed") : t(`sonido.cryIs.${c.kind}Of`, { name: species(c.species) });
  };
  const free = left(view.space);
  const battles = [
    ...BATTLES.flatMap((k) => (view.battle[k] ? [{ key: k as string, name: t(`sonido.battle.${k}.name`), song: view.battle[k] ?? "" }] : [])),
    ...view.trainers.flatMap((p) => (view.battle.people?.[p.key] ? [{ key: p.key, name: t("sonido.battle.against", { name: p.name }), song: view.battle.people[p.key] }] : [])),
  ];
  const cries = Object.entries(view.cries).filter(([id]) => data.species.some((c) => c.id === id));

  return (
    <section className="mons sounds">
      <header>
        <div>
          <p className="lead">{t("sonido.intro")}</p>
        </div>
        <button className="primary" id="song-new" disabled={!view.available || view.songs.length >= view.room} onClick={() => setOpen({ what: "song", song: null })}>
          + {t("sonido.add")}
        </button>
      </header>
      {!view.available && <p className="warn-text">{t("sonido.missing")}</p>}
      <ErrorBox error={error} />

      <h3>{t("sonido.mine")}</h3>
      {view.songs.length === 0 && <p className="muted">{t("sonido.mineNone")}</p>}
      <ul className="mon-list">
        {view.songs.map((s) => (
          <li key={s.id} data-song={s.id}>
            <Listen id={s.id} name={s.name} get={() => api.hear(root, s.id)} />
            <div>
              {naming?.id === s.id ? (
                <form
                  className="row"
                  onSubmit={(e) => {
                    e.preventDefault();
                    rename();
                  }}
                >
                  <input autoFocus maxLength={SONG_NAME_MAX} aria-label={t("sonido.rename")} value={naming.name} onChange={(e) => setNaming({ ...naming, name: e.target.value })} onKeyDown={(e) => e.key === "Escape" && setNaming(null)} />
                  <button className="small primary" disabled={naming.name.trim() === ""}>
                    {t("drawings.keepName")}
                  </button>
                </form>
              ) : (
                <h3>{s.name}</h3>
              )}
              <p className="muted small">
                {t(`sonido.kind.${s.kind}`)} · {clock(s.made.seconds)} · {t(s.again ? "sonido.goesRound" : "sonido.once")} · {room(s.made.bytes)}
              </p>
              <p className="small">{s.uses.length === 0 ? t("sonido.unused") : t("sonido.used", { list: listed(s.uses.map(useText)) })}</p>
            </div>
            <div className="actions">
              <button disabled={busy} onClick={() => setOpen({ what: "song", song: s })}>
                {t("sonido.change")}
              </button>
              <button className="ghost" disabled={busy} onClick={() => setNaming({ id: s.id, name: s.name })}>
                {t("sonido.rename")}
              </button>
              <button className="ghost danger" disabled={busy} onClick={() => void remove(s)}>
                {t("sonido.remove")}
              </button>
            </div>
          </li>
        ))}
      </ul>

      <div className="sound-part">
        <h3>{t("sonido.battles")}</h3>
        <button id="battle-music" disabled={!view.available || busy} onClick={() => setOpen({ what: "battles" })}>
          {t("sonido.battlesChange")}
        </button>
      </div>
      {battles.length === 0 && <p className="muted">{t("sonido.battlesNone")}</p>}
      <ul className="mon-list">
        {battles.map((b) => (
          <li key={b.key} data-battle-song={b.key}>
            <Listen id={b.song} name={song(b.song)} get={() => api.hear(root, b.song)} />
            <div>
              <h3>{song(b.song)}</h3>
              <p className="muted small">{b.name}</p>
            </div>
          </li>
        ))}
      </ul>

      <div className="sound-part">
        <h3>{t("sonido.cries")}</h3>
        <button id="cry-new" disabled={!view.available || busy} onClick={() => setOpen({ what: "cry", species: null })}>
          {t("sonido.criesChange")}
        </button>
      </div>
      {cries.length === 0 && <p className="muted">{t("sonido.criesNone")}</p>}
      <ul className="mon-list">
        {cries.map(([id, c]) => (
          <li key={id} data-cry-of={id}>
            <Listen id={id} name={species(id)} get={() => api.hear(root, id)} />
            <div>
              <h3>{species(id)}</h3>
              <p className="muted small">{cryText(c, id)}</p>
            </div>
            <div className="actions">
              <button disabled={busy} onClick={() => setOpen({ what: "cry", species: id })}>
                {t("sonido.change")}
              </button>
              <button className="ghost" disabled={busy} onClick={() => void cryBack(id, c)}>
                {t("sonido.cryBack")}
              </button>
            </div>
          </li>
        ))}
      </ul>

      <p className="muted small" id="sound-room">
        {view.space.own > 0 && `${t("sonido.roomOwn", { room: room(view.space.own) })} `}
        {free === null ? t("sonido.roomUnknown") : t("sonido.roomLeft", { room: room(free), size: room(view.space.size) })}
      </p>

      {open?.what === "song" && <SongWizard root={root} view={view} editing={open.song} onClose={() => setOpen(null)} onSaved={onChanged} />}
      {open?.what === "cry" && <CryWizard root={root} data={data} cries={view.cries} own={own} species={open.species} onClose={() => setOpen(null)} onSaved={onChanged} />}
      {open?.what === "battles" && <BattleMusicWizard root={root} data={data} view={view} kanto={kanto} onClose={() => setOpen(null)} onSaved={onChanged} />}
    </section>
  );
}
