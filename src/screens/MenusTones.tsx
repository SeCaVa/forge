import { useEffect, useState } from "react";
import { api, type MenuRoom, type Menus, type MenusView } from "../lib/api";
import { COLOURS, dyed, shared } from "../lib/menus";
import { t } from "../i18n";

interface Props {
  root: string;
  view: MenusView;
  /** What would be kept, with the colours chosen so far. */
  menus: Menus;
  onChange: (tints: Menus["tints"]) => void;
  onError: (e: unknown) => void;
}

/** The colours of the game's own screens, all of them or one by one, seen on the screens themselves. */
export default function MenusTones({ root, view, menus, onChange, onError }: Props) {
  const rooms = view.rooms.map((r) => r.id);
  const [one, setOne] = useState<MenuRoom | null>(null);
  const [shown, setShown] = useState<Partial<Record<MenuRoom, string[]>>>({});
  const picked = one ? [one] : rooms;
  const colour = shared(menus.tints, picked);
  const draft = JSON.stringify(menus);

  // The screens as the game would draw them, a moment after each change.
  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      api
        .menuRooms(root, JSON.parse(draft) as Menus, one ? [one] : null)
        .then((all) => live && setShown((s) => ({ ...s, ...Object.fromEntries(all.map((r) => [r.id, r.pictures])) })))
        .catch((e) => live && onError(e));
    }, 150);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [root, draft, one, onError]);

  const pick = (c: string | null) => onChange(dyed(menus.tints, picked, c));
  const name = (r: MenuRoom) => t(`menusWizard.rooms.${r}`);
  const game = one && view.rooms.find((r) => r.id === one)?.colour;
  const picture = (r: MenuRoom, src: string | undefined) => (src ? <img src={src} width={240} height={160} alt={t("menusWizard.preview.room", { name: name(r) })} /> : <span className="tone-wait" />);

  return (
    <>
      <div className="seg tone-rooms">
        <button className={one === null ? "active" : ""} data-room="all" onClick={() => setOne(null)}>
          {t("menusWizard.rooms.all")}
        </button>
        {rooms.map((r) => (
          <button key={r} className={one === r ? "active" : ""} data-room={r} onClick={() => setOne(r)}>
            {name(r)}
            {menus.tints[r] && <i className="tone-dot" style={{ background: menus.tints[r] }} />}
          </button>
        ))}
      </div>
      <div className="swatches-row tone-colours">
        <button className={colour === null ? "swatch active" : "swatch"} data-colour="game" onClick={() => pick(null)}>
          {game && <i style={{ background: game }} />}
          {t("menusWizard.rooms.game")}
        </button>
        {COLOURS.map((c) => (
          <button key={c} className={colour === c ? "swatch active" : "swatch"} data-colour={c} aria-label={c} onClick={() => pick(c)}>
            <i style={{ background: c }} />
          </button>
        ))}
        <label className="swatch other">
          <input type="color" value={colour ?? game ?? COLOURS[0]} onChange={(e) => pick(e.target.value.toLowerCase())} />
          {t("menusWizard.colour.other")}
        </label>
      </div>
      {one ? (
        <div className="tone-grid big" data-shown={one}>
          {(shown[one] ?? [undefined]).map((src, i) => (
            <figure key={i}>{picture(one, src)}</figure>
          ))}
        </div>
      ) : (
        <div className="tone-grid" data-shown="all">
          {rooms.map((r) => (
            <button key={r} className="tone-pick" onClick={() => setOne(r)}>
              {picture(r, shown[r]?.[0])}
              <span className="small">{name(r)}</span>
            </button>
          ))}
        </div>
      )}
      <p className="muted small">{t("menusWizard.tonesNote")}</p>
    </>
  );
}
