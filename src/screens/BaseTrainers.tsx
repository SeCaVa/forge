import { useEffect, useMemo, useState } from "react";
import { api, type GameData, type MonKit, type TrainerMaterial } from "../lib/api";
import { changedParts, partBack, trainerHint, type BaseMon, type BaseTrainer, type TrainerEntry, type TrainerPart, type TrainerShape } from "../lib/base";
import type { Skill } from "../scene/model";
import { enterPicks, finder, oncePerName } from "../lib/search";
import { placeName } from "../lib/places";
import ErrorBox from "../components/ErrorBox";
import Picker from "../components/Picker";
import Wizard from "../components/Wizard";
import { useTextCheck } from "../components/useChecked";
import { t } from "../i18n";

interface Props {
  root: string;
  data: GameData;
  /** The one to begin with, instead of the list of all of them. */
  trainer?: string;
  onClose: () => void;
  /** One of them has been changed, or is as in the game again. */
  onSaved?: (trainer: string) => void;
  /** To draw a new one without leaving: `made` is told who. Nothing if this project takes nobody new. */
  onDraw?: (made: (id: string) => void) => void;
}

const ICONS: Record<TrainerPart, string> = { pic: "🧍", name: "🏷", team: "🐾", items: "🧪", skill: "🧠" };
const SHOWN = 200;
/** Letters the file of trainers reads as something else. */
const NOT_IN_NAMES = /[\\/*#={}'"@()|:;]/;

/** «Entrenadores del juego»: everybody the game makes one fight, to be found and changed. */
export default function BaseTrainers({ root, data, trainer, onClose, onSaved, onDraw }: Props) {
  const [list, setList] = useState<TrainerEntry[] | null>(null);
  const [material, setMaterial] = useState<TrainerMaterial | null>(null);
  const [filter, setFilter] = useState("");
  const [only, setOnly] = useState(false);
  const [open, setOpen] = useState<string | null>(trainer ?? null);
  const [error, setError] = useState<unknown>(null);
  const [rev, setRev] = useState(0);

  useEffect(() => {
    let live = true;
    api
      .trainerMaterial(root)
      .then((m) => live && setMaterial(m))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, rev]);
  useEffect(() => {
    if (open) return;
    let live = true;
    api
      .baseTrainers(root)
      .then((l) => live && setList(l))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, open]);

  const found = useMemo(() => {
    const is = finder(filter);
    return (list ?? []).filter((e) => (!only || e.changed) && is(e.name, e.english, e.was, ...e.maps.map(placeName)));
  }, [list, filter, only]);

  if (open && material) {
    return (
      <Trainer
        key={open}
        root={root}
        data={data}
        id={open}
        material={material}
        // Reached from somebody of a map, that is where it goes back to.
        onBack={trainer ? undefined : () => setOpen(null)}
        onClose={onClose}
        onSaved={() => onSaved?.(open)}
        onDraw={onDraw && ((made) => onDraw((id) => (setRev((n) => n + 1), made(id))))}
      />
    );
  }
  const changed = (list ?? []).filter((e) => e.changed).length;
  return (
    <Wizard
      guide="gameTrainers"
      title={t("base.trainers.title")}
      step={null}
      total={0}
      wide="extra"
      onClose={onClose}
      footer={
        <button className="primary" onClick={onClose}>
          {t("wild.close")}
        </button>
      }
    >
      <ErrorBox error={error} />
      {!list || !material ? (
        !error && <p className="muted">{t("newMap.loading")}</p>
      ) : (
        <>
          <p className="muted">{t("base.trainers.intro")}</p>
          <div className="row base-search">
            <input autoFocus placeholder={t("base.trainers.search")} value={filter} onChange={(e) => setFilter(e.target.value)} />
            {changed > 0 && (
              <button className={only ? "active" : ""} id="only-changed" onClick={() => setOnly(!only)}>
                {t("base.trainers.changed", { n: changed })}
              </button>
            )}
          </div>
          <ul className="people base-trainers">
            {found.slice(0, SHOWN).map((e) => (
              <li key={e.id}>
                <button className="person base-row" data-trainer={e.id} onClick={() => setOpen(e.id)}>
                  {material.pictures[e.pic] ? <img className="pixel" src={material.pictures[e.pic]} alt="" loading="lazy" /> : <span className="auto-pic">⚔️</span>}
                  <span className="person-text">
                    <strong>{e.name}</strong>
                    <span className="muted small">{trainerHint(e)}</span>
                  </span>
                  {e.changed && <em className="base-mark">{t("base.mark.changed")}</em>}
                </button>
              </li>
            ))}
          </ul>
          <p className="muted small">
            {t(found.length === 1 ? "picker.one" : "picker.count", { n: found.length })}
            {found.length > SHOWN && ` · ${t("picker.more")}`}
          </p>
        </>
      )}
    </Wizard>
  );
}

const levelOk = (n: number) => Number.isInteger(n) && n >= 1 && n <= 100;

interface TrainerProps {
  root: string;
  data: GameData;
  id: string;
  material: TrainerMaterial;
  onBack?: () => void;
  onClose: () => void;
  onSaved: () => void;
  onDraw?: (made: (id: string) => void) => void;
}

/** One of them: what they are now, and one question for each thing that is changed. */
function Trainer({ root, data, id, material, onBack, onClose, onSaved, onDraw }: TrainerProps) {
  const [shape, setShape] = useState<TrainerShape | null>(null);
  const [draft, setDraft] = useState<BaseTrainer | null>(null);
  const [part, setPart] = useState<TrainerPart | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [told, setTold] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    api
      .baseTrainer(root, id)
      .then((s) => live && setShape(s))
      .catch((e) => live && setError(e));
    return () => {
      live = false;
    };
  }, [root, id]);

  // The faces of the ones they carry, asked for as they are chosen.
  const wanted = [...new Set([...(shape?.now.team ?? []), ...(draft?.team ?? [])].map((m) => m.species))].filter((s) => s && !(s in icons)).join("|");
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    api
      .monIcons(root, wanted.split("|"))
      .then((more) => live && setIcons((all) => ({ ...all, ...more })))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [root, wanted]);

  const typedName = draft?.name.trim() ?? "";
  const check = useTextCheck(root, typedName);

  const named = (list: "items" | "species", which: string) => data[list].find((c) => c.id === which)?.name ?? t("base.trainer.unknown");
  const classOf = (which: string) => material.kit.classes.find((c) => c.id === which);
  /** What the battle says: a game in English has its own word for it. */
  const classSaid = (c: ReturnType<typeof classOf>) => c?.game ?? c?.english ?? c?.name;
  const said = (tr: BaseTrainer) => [classSaid(classOf(tr.class)), shape?.named === false ? "" : tr.name].filter(Boolean).join(" ");

  if (!shape) {
    return (
      <Wizard guide="gameTrainers" title={t("base.trainers.title")} step={null} total={0} onClose={onClose} footer={<button onClick={onClose}>{t("wild.close")}</button>}>
        {!error && <p className="muted">{t("newMap.loading")}</p>}
        <ErrorBox error={error} />
      </Wizard>
    );
  }

  const title = t("base.trainer.title", { name: said(shape.now) });
  const { now, original } = shape;
  const keep = async (next: BaseTrainer | null, say: string) => {
    setBusy(true);
    setError(null);
    try {
      await api.saveBaseTrainer(root, id, next && changedParts(next, original).length > 0 ? next : null);
      setShape(await api.baseTrainer(root, id));
      setPart(null);
      setDraft(null);
      setTold(say);
      onSaved();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const start = (which: TrainerPart) => {
    setError(null);
    setTold(null);
    setDraft({ ...now, items: [...now.items], team: now.team.map((m) => ({ ...m, moves: [...m.moves] })) });
    setPart(which);
  };

  const teamLine = (tr: BaseTrainer) => tr.team.map((m) => t("startWizard.sumMonValue", { name: named("species", m.species), level: m.level })).join(", ");
  const nameLine = (tr: BaseTrainer) => said(tr) || t("base.trainer.unknown");
  const lines: Record<TrainerPart, (tr: BaseTrainer) => string> = {
    pic: (tr) => material.kit.pics.find((p) => p.id === tr.pic)?.name ?? t("base.trainer.ownPic"),
    name: nameLine,
    team: teamLine,
    items: (tr) => (tr.items.length > 0 ? tr.items.map((i) => named("items", i)).join(", ") : t("base.trainer.noItems")),
    skill: (tr) => (tr.skill ? t(`personWizard.skill.${tr.skill}`) : t("base.trainer.skillGame")),
  };

  if (!part || !draft) {
    const parts = changedParts(now, original);
    return (
      <Wizard
        guide="gameTrainers"
        title={title}
        step={null}
        total={0}
        wide
        onClose={onClose}
        busy={busy}
        footer={
          <>
            {onBack && (
              <button className="ghost" id="base-back" onClick={onBack} disabled={busy}>
                {t("wizard.back")}
              </button>
            )}
            <button className="primary" onClick={onClose} disabled={busy}>
              {t("wild.close")}
            </button>
          </>
        }
      >
        <div className="fighter-card">
          {material.pictures[now.pic] && <img className="pixel" src={material.pictures[now.pic]} alt="" />}
          <div className="wide-text">
            <h3>{said(now)}</h3>
            <ul className="base-team">
              {now.team.map((m, i) => (
                <li key={i}>
                  {icons[m.species] && <img className="pixel" src={icons[m.species]} alt="" />}
                  {t("startWizard.sumMonValue", { name: named("species", m.species), level: m.level })}
                </li>
              ))}
            </ul>
            {shape.double && <p className="muted small">{t("base.trainer.double")}</p>}
          </div>
        </div>
        {told && <div className="banner ok">{told}</div>}
        <ErrorBox error={error} />
        <h4>{t("base.trainer.ask")}</h4>
        <div className="choices one">
          {(Object.keys(ICONS) as TrainerPart[]).map((p) => (
            <button key={p} className="choice" data-part={p} disabled={busy} onClick={() => start(p)}>
              <strong>
                {ICONS[p]} {t(p === "name" && !shape.named ? "base.trainer.part.class" : `base.trainer.part.${p}`)}
              </strong>
              <small className="muted">{t(parts.includes(p) ? "base.nowChanged" : "base.nowOriginal", { now: lines[p](now) })}</small>
            </button>
          ))}
          {parts.length > 0 && (
            <button className="choice" data-part="original" disabled={busy} onClick={() => keep(null, t("base.backDone"))}>
              <strong>↩ {t("base.trainer.original")}</strong>
              <small className="muted">{t("base.trainer.originalHelp", { name: said(original) })}</small>
            </button>
          )}
        </div>
      </Wizard>
    );
  }

  const change = (what: Partial<BaseTrainer>) => setDraft({ ...draft, ...what });
  const oddLetter = typedName.match(NOT_IN_NAMES)?.[0];
  // The game's own name for them is right, whatever it has inside.
  const nameSame = typedName === original.name;
  const nameBad = typedName === "" || nameSame ? null : (oddLetter ?? check.found?.bad_char ?? null);
  const long = !nameSame && [...typedName].length > shape.name_max;
  const least = shape.double ? 2 : 1;
  const ready: Record<TrainerPart, boolean> = {
    pic: draft.pic !== "",
    name: !shape.named || (typedName !== "" && !long && nameBad === null),
    team: draft.team.length >= least && draft.team.every((m) => m.species !== "" && levelOk(m.level)),
    items: draft.items.every((i) => i !== ""),
    skill: true,
  };
  const same = JSON.stringify(draft) === JSON.stringify(now);
  const back = partBack(now, original, part);
  const mine = changedParts(now, original).includes(part);

  return (
    <Wizard
      guide="gameTrainers"
      title={title}
      step={1}
      total={2}
      wide={part === "pic" || part === "team" ? "extra" : true}
      onClose={onClose}
      busy={busy}
      onBack={() => {
        setPart(null);
        setDraft(null);
        setError(null);
      }}
      onNext={() => keep({ ...draft, name: typedName }, t("base.saved"))}
      nextLabel={t("base.save")}
      nextDisabled={!ready[part] || same}
      checking={part === "name" && shape.named && !nameSame && !oddLetter && typedName !== "" && !check.settled}
    >
      {part === "pic" && <Pics draft={draft} material={material} original={original} onChange={change} onDraw={onDraw} />}
      {part === "name" && (
        <>
          <h3>{t(shape.named ? "personWizard.askFighterName" : "base.trainer.askClass")}</h3>
          <p className="muted small">{t(shape.named ? "personWizard.fighterNameHelp" : "base.trainer.namedByPlayer", { max: shape.name_max })}</p>
          <div className="fighter-card">
            {material.pictures[draft.pic] && <img className="pixel" src={material.pictures[draft.pic]} alt="" />}
            <div>
              {shape.named && <input id="fighter-name" autoFocus aria-label={t("personWizard.askFighterName")} maxLength={shape.name_max + 4} value={draft.name} onChange={(e) => change({ name: e.target.value })} />}
              {long && <p className="error-text small">{t("personWizard.fighterNameLong", { max: shape.name_max })}</p>}
              {nameBad && <p className="error-text small">{t("text.bad", { c: nameBad })}</p>}
              <label>
                {t("personWizard.askClass")}
                <select id="fighter-class" value={draft.class} onChange={(e) => change({ class: e.target.value })}>
                  {!classOf(draft.class) && <option value={draft.class}>{t("base.trainer.unknown")}</option>}
                  {oncePerName(material.kit.classes, draft.class).map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
              <p className="fighter-says">
                {t("personWizard.inBattle")} <strong>{said({ ...draft, name: typedName })}</strong>
              </p>
            </div>
          </div>
        </>
      )}
      {part === "team" && <Team root={root} shape={shape} team={draft.team} least={least} data={data} icons={icons} named={named} onChange={(team) => change({ team })} />}
      {part === "items" && <Items items={draft.items} max={shape.items_max} data={data} named={named} onChange={(items) => change({ items })} />}
      {part === "skill" && (
        <>
          <h3>{t("personWizard.askSkill", { name: said(now) })}</h3>
          <div className="choices one">
            {([null, "easy", "normal", "hard"] as (Skill | null)[]).map((s) => (
              <button key={String(s)} className={(draft.skill ?? null) === s ? "choice active" : "choice"} data-skill={String(s)} onClick={() => change({ skill: s })}>
                <strong>{t(s ? `personWizard.skill.${s}` : "base.trainer.skillGame")}</strong>
                <small className="muted">{t(s ? `personWizard.skill.${s}Help` : "base.trainer.skillGameHelp")}</small>
              </button>
            ))}
          </div>
        </>
      )}
      {mine && (
        <div>
          <button className="small" id="part-original" disabled={busy} onClick={() => keep(back, t("base.backDone"))}>
            ↩ {t("base.trainer.partOriginal", { was: lines[part](original) })}
          </button>
        </div>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}

interface PicsProps {
  draft: BaseTrainer;
  original: BaseTrainer;
  material: TrainerMaterial;
  onChange: (what: Partial<BaseTrainer>) => void;
  onDraw?: (made: (id: string) => void) => void;
}

function Pics({ draft, original, material, onChange, onDraw }: PicsProps) {
  const [filter, setFilter] = useState("");
  const found = finder(filter);
  const list = material.kit.pics.filter((p) => material.pictures[p.id] && found(p.name, p.english));
  // Their own picture may be one that is not in the list.
  const odd = filter.trim() === "" && material.pictures[original.pic] && !list.some((p) => p.id === original.pic);
  const pick = (pic: string) => onChange({ pic });
  return (
    <>
      <h3>{t("base.trainer.askPic")}</h3>
      <p className="muted small">{t("base.trainer.picHelp")}</p>
      <input data-browse autoFocus placeholder={t("picker.search")} value={filter} onChange={(e) => setFilter(e.target.value)} onKeyDown={enterPicks(filter, list[0]?.id, draft.pic, pick)} />
      <div className="pick-grid fighter-grid">
        {onDraw && filter.trim() === "" && (
          <button className="draw-new" onClick={() => onDraw(pick)}>
            <span className="no-picture" aria-hidden>
              ✏
            </span>
            <span>{t("personWizard.drawNewTrainer")}</span>
          </button>
        )}
        {odd && (
          <button className={draft.pic === original.pic ? "active" : ""} onClick={() => pick(original.pic)}>
            <img className="pixel" src={material.pictures[original.pic]} alt="" />
            <span>{t("base.look.original")}</span>
          </button>
        )}
        {list.map((p) => (
          <button key={p.id} className={p.id === draft.pic ? "active" : ""} data-pic={p.id} title={p.name} onClick={() => pick(p.id)}>
            <img className="pixel" src={material.pictures[p.id]} alt="" />
            <span>{p.name}</span>
          </button>
        ))}
      </div>
    </>
  );
}

type Named = (list: "items" | "species", id: string) => string;

interface TeamProps {
  root: string;
  shape: TrainerShape;
  team: BaseMon[];
  least: number;
  data: GameData;
  icons: Record<string, string>;
  named: Named;
  onChange: (team: BaseMon[]) => void;
}

/** What is being chosen of one of the team: which one it is, what it carries, or one of its moves. */
type Picking = { row: number; what: "species" | "item" | "move"; slot?: number };

function Team({ root, shape, team, least, data, icons, named, onChange }: TeamProps) {
  const [picking, setPicking] = useState<Picking | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [kit, setKit] = useState<MonKit | null>(null);
  const [levels, setLevels] = useState<string[]>(team.map((m) => String(m.level)));

  // The moves are many: only read once there is one to show by its name.
  const need = open !== null || team.some((m) => m.moves.length > 0);
  useEffect(() => {
    if (!need || kit) return;
    let live = true;
    api
      .monKit(root)
      .then((k) => live && setKit(k))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [root, need, kit]);

  const move = (id: string) => kit?.moves.find((m) => m.id === id)?.name ?? "…";
  const set = (row: number, what: Partial<BaseMon>) => onChange(team.map((m, i) => (i === row ? { ...m, ...what } : m)));
  const setLevel = (row: number, typed: string) => {
    setLevels(levels.map((l, i) => (i === row ? typed : l)));
    set(row, { level: /^\d+$/.test(typed.trim()) ? Number(typed) : 0 });
  };
  const at = picking ? team[picking.row] : null;
  const picked = (id: string) => {
    if (!picking || !at) return;
    if (picking.what === "species") set(picking.row, { species: id, moves: [] });
    if (picking.what === "item") set(picking.row, { item: id });
    if (picking.what === "move") {
      const slot = picking.slot ?? at.moves.length;
      const moves = [...at.moves];
      moves[slot] = id;
      // The same one twice is of no use to anybody.
      set(picking.row, { moves: moves.filter((m, i) => moves.indexOf(m) === i) });
    }
    setPicking(null);
  };
  const choices = {
    species: () => data.species.map((c) => ({ id: c.id, name: c.name, hint: c.english })),
    item: () => data.items.map((c) => ({ id: c.id, name: c.name, hint: c.english })),
    move: () => (kit?.moves ?? []).map((m) => ({ id: m.id, name: m.name, hint: m.english })),
  };
  const titles = { species: "startWizard.monPick", item: "personWizard.pickItem", move: "base.trainer.pickMove" };

  return (
    <>
      <h3>{t("personWizard.askTeam", { name: shape.named ? shape.now.name : t("base.trainer.they") })}</h3>
      <p className="muted small">{t("personWizard.teamHelp", { max: shape.team_max })}</p>
      {shape.double && <div className={team.length < 2 ? "banner error" : "banner info"}>{t("base.trainer.double")}</div>}
      <ol className="base-fighters">
        {team.map((m, i) => (
          <li key={i}>
            <div className="row">
              <span className="base-icon">{icons[m.species] && <img className="pixel" src={icons[m.species]} alt="" />}</span>
              <button className={m.species ? "" : "primary"} data-member={i} onClick={() => setPicking({ row: i, what: "species" })}>
                {m.species ? named("species", m.species) : t("startWizard.monPick")}
              </button>
              <label>
                {t("startWizard.monLevel")} <input className="amount" data-level={i} inputMode="numeric" value={levels[i] ?? ""} onChange={(e) => setLevel(i, e.target.value)} />
              </label>
              <button className="small" data-more={i} aria-expanded={open === i} onClick={() => setOpen(open === i ? null : i)}>
                {t("base.trainer.more", {
                  carries: m.item ? t("base.trainer.holds", { item: named("items", m.item) }) : t("base.trainer.noItem"),
                  moves: m.moves.length > 0 ? m.moves.map(move).join(", ") : t("base.trainer.ownMoves"),
                })}{" "}
                {open === i ? "▴" : "▾"}
              </button>
              {team.length > least && (
                <button
                  className="small ghost"
                  onClick={() => {
                    setOpen(null);
                    setLevels(levels.filter((_, j) => j !== i));
                    onChange(team.filter((_, j) => j !== i));
                  }}
                >
                  {t("personWizard.teamRemove")}
                </button>
              )}
            </div>
            {!levelOk(m.level) && <span className="error-text small">{t("startWizard.monLevelLimit")}</span>}
            {open === i && (
              <div className="base-more">
                <div className="row">
                  <span className="label">{t("base.trainer.carries")}</span>
                  <button className="small" data-item={i} onClick={() => setPicking({ row: i, what: "item" })}>
                    {m.item ? named("items", m.item) : t("base.trainer.nothing")}
                  </button>
                  {m.item && (
                    <button className="small ghost" onClick={() => set(i, { item: null })}>
                      {t("personWizard.teamRemove")}
                    </button>
                  )}
                </div>
                <div className="row">
                  <span className="label">{t("base.trainer.moves")}</span>
                  {m.moves.map((id, slot) => (
                    <span key={slot} className="base-move">
                      <button className="small" onClick={() => setPicking({ row: i, what: "move", slot })}>
                        {move(id)}
                      </button>
                      <button className="small ghost" aria-label={t("personWizard.teamRemove")} onClick={() => set(i, { moves: m.moves.filter((_, j) => j !== slot) })}>
                        ✕
                      </button>
                    </span>
                  ))}
                  {m.moves.length < shape.moves_max && (
                    <button className="small" data-move={i} disabled={!kit} onClick={() => setPicking({ row: i, what: "move" })}>
                      + {t("base.trainer.addMove")}
                    </button>
                  )}
                </div>
                <p className="muted small">{t(m.moves.length === 0 ? "base.trainer.ownMovesHelp" : "base.trainer.movesHelp")}</p>
              </div>
            )}
          </li>
        ))}
      </ol>
      {team.length < shape.team_max && (
        <div>
          <button
            className="small"
            id="team-add"
            onClick={() => {
              const level = team[team.length - 1]?.level || 5;
              setLevels([...levels, String(level)]);
              onChange([...team, { species: "", level, item: null, moves: [] }]);
            }}
          >
            + {t("personWizard.teamAdd")}
          </button>
        </div>
      )}
      {picking && at && (
        <Picker
          title={t(titles[picking.what])}
          items={choices[picking.what]()}
          value={picking.what === "species" ? at.species : picking.what === "item" ? (at.item ?? "") : (at.moves[picking.slot ?? -1] ?? "")}
          onPick={picked}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}

function Items({ items, max, data, named, onChange }: { items: string[]; max: number; data: GameData; named: Named; onChange: (items: string[]) => void }) {
  const [picking, setPicking] = useState<number | null>(null);
  return (
    <>
      <h3>{t("base.trainer.askItems")}</h3>
      <p className="muted small">{t("base.trainer.itemsHelp", { max })}</p>
      <ol className="team">
        {items.map((i, n) => (
          <li key={n}>
            <button data-item={n} onClick={() => setPicking(n)}>
              {named("items", i)}
            </button>
            <button className="small ghost" onClick={() => onChange(items.filter((_, j) => j !== n))}>
              {t("personWizard.teamRemove")}
            </button>
          </li>
        ))}
      </ol>
      {items.length === 0 && <p>{t("base.trainer.noItems")}</p>}
      {items.length < max && (
        <div>
          <button className="small" id="item-add" onClick={() => setPicking(items.length)}>
            + {t("base.trainer.addItem")}
          </button>
        </div>
      )}
      {picking !== null && (
        <Picker
          title={t("personWizard.pickItem")}
          items={data.items.map((c) => ({ id: c.id, name: c.name, hint: c.english }))}
          value={items[picking] ?? ""}
          onPick={(id) => {
            onChange(picking < items.length ? items.map((x, j) => (j === picking ? id : x)) : [...items, id]);
            setPicking(null);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </>
  );
}
