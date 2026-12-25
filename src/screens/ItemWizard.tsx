import { useState } from "react";
import { api, isForgeError, type GameItem, type ItemSaid, type ItemsView, type OwnItem } from "../lib/api";
import { itemNow, likeness, partsOfItem, saidOf, wholeOf, type ItemPart } from "../lib/said";
import { ListAsk, NameAsk, NumberAsk, oddIn, OneAsk, Summary, TextAsk, textTold, TickAsk } from "../components/Asks";
import { useChecked, useTextCheck } from "../components/useChecked";
import ErrorBox from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";
import { inGame, tGame } from "../lib/tongue";

/** An item of the game that is changed (`id`: which one), or one of the person's own (`own`: the one there is). */
export type ItemJob = { kind: "game"; id?: string } | { kind: "own"; own?: OwnItem };

interface Props {
  root: string;
  view: ItemsView;
  /** The picture of each item. */
  icons: Record<string, string>;
  job: ItemJob;
  onClose: () => void;
  onSaved: () => void;
}

type Step = "which" | "does" | "like" | "name" | "plural" | "look" | "parts" | ItemPart | "summary";

/** The answers, as they are typed. */
interface Row {
  name: string;
  /** Empty: what Forge works out from the name. */
  plural: string;
  text: string;
  price: string;
  amount: string;
}
const NOTHING: Row = { name: "", plural: "", text: "", price: "", amount: "" };
const rowOf = (i: GameItem): Row => ({ name: inGame(i), plural: "", text: i.text, price: String(i.price), amount: String(i.amount?.n ?? "") });
/** How something that does nothing looks if nothing is said. */
const LETTER = "ITEM_LETTER";

/** «Cambiar un objeto» and «Objeto nuevo»: which one or what it does, its name, and what of it is another. */
export default function ItemWizard({ root, view, icons, job, onClose, onSaved }: Props) {
  const mine = job.kind === "own";
  const had = mine ? job.own : undefined;
  const start = mine ? (had?.base ?? "") : (job.id ?? "");
  const saidAt = (id: string): ItemSaid | undefined => (mine ? had : view.changed[id]);
  const find = (id: string) => view.items.find((i) => i.id === id);
  const first = find(start);
  const filled = (i: GameItem | undefined, said: ItemSaid | undefined): Row => {
    if (!i) return { ...NOTHING, name: said?.name ?? "", plural: said?.plural ?? "", text: said?.text ?? "" };
    return { ...rowOf(itemNow(i, said)), plural: said?.plural ?? "" };
  };

  const [at, setAt] = useState(0);
  /** A new one that does nothing is only for somebody to ask for it. */
  const [story, setStory] = useState(!!had && !had.base);
  const [id, setId] = useState(first ? start : "");
  const [look, setLook] = useState(had?.look ?? (had && !had.base ? LETTER : ""));
  const [parts, setParts] = useState<Set<ItemPart>>(() => saidOf(saidAt(start), first ? partsOfItem(first) : []));
  const [row, setRow] = useState<Row>(() => filled(first, saidAt(start)));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);

  const base = story ? undefined : find(id);
  const alike = base ? likeness(base) : "";
  const offered = base ? partsOfItem(base).filter((p) => !mine || p !== "name") : [];
  const asked = offered.filter((p) => parts.has(p));
  const named = mine ? [] : asked.filter((p) => p !== "name");
  const steps: Step[] = mine
    ? [...(had ? [] : ["does" as const]), ...(story || (had && first) ? [] : ["like" as const]), "name", "plural", "look", ...(story ? (["text"] as const) : (["parts", ...asked] as const)), "summary"]
    : [...(job.id && first ? [] : ["which" as const]), "parts", ...(asked.includes("name") ? (["name", "plural"] as const) : []), ...named, "summary"];
  const step = steps[Math.min(at, steps.length - 1)];
  const goTo = (s: Step) => setAt(Math.max(0, steps.indexOf(s)));
  const set = (more: Partial<Row>) => setRow((r) => ({ ...r, ...more }));

  /** Another one: what is asked starts out as it is now. A new one keeps the name it has been given. */
  const pick = (now: string) => {
    const i = find(now);
    if (!i) return;
    setId(now);
    setParts(mine ? new Set() : saidOf(view.changed[now], partsOfItem(i)));
    setRow({ ...filled(i, mine ? undefined : view.changed[now]), ...(mine ? { name: row.name, plural: row.plural } : {}) });
  };

  const nameCheck = useTextCheck(root, row.name);
  const odd = oddIn(row.name, nameCheck.found?.bad_char);
  const pluralCheck = useTextCheck(root, row.plural);
  const pluralOdd = oddIn(row.plural, pluralCheck.found?.bad_char);
  const lines = useChecked(`${row.name}\n${row.text}`, () => api.itemText(root, row.name, row.text));
  const told = textTold(lines.found, lines.settled, row.text);
  const several = row.plural.trim() || (lines.found?.plural ?? "");

  const said = (): ItemSaid => {
    const has = (p: ItemPart) => asked.includes(p);
    return {
      ...(mine || has("name") ? { name: row.name.trim(), ...(row.plural.trim() ? { plural: row.plural.trim() } : {}) } : {}),
      ...(has("amount") ? { amount: Number(row.amount) } : {}),
      ...(has("price") ? { price: Number(row.price) } : {}),
      ...(has("text") || story ? { text: row.text.trim().replace(/\s+/g, " ") } : {}),
    };
  };

  const ready = ((): boolean => {
    if (step === "which" || step === "like") return !!base;
    if (step === "name") return row.name.trim() !== "" && !odd;
    if (step === "plural") return lines.settled && several !== "" && several.length <= view.plural_length && !pluralOdd;
    if (step === "amount") return wholeOf(row.amount, 1, view.max_amount) !== null;
    if (step === "price") return wholeOf(row.price, 0, view.max_price) !== null;
    if (step === "text") return told !== "wrong";
    return true;
  })();
  const original = !mine && asked.length === 0;
  const shown = mine ? row.name.trim() || t("datos.items.new") : base ? itemNow(base, view.changed[id]).name : "";
  /** The item it looks like. */
  const looks = look || (story ? LETTER : id);
  const face = had && looks === (had.look ?? had.base ?? LETTER) ? (icons[`ITEM_FORGE_${had.id}`] ?? icons[looks]) : icons[looks];

  const next = async () => {
    setError(null);
    if (step !== "summary") return setAt(at + 1);
    setBusy(true);
    try {
      const all = said();
      if (mine) await api.saveItem(root, { ...all, id: had?.id ?? "", slot: had?.slot ?? 0, ...(story ? {} : { base: id }), ...(looks !== (story ? "" : id) ? { look: looks } : {}) });
      else await api.changeItem(root, id, all);
      onSaved();
      setDone(all.name ?? base?.name ?? "");
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const title = mine ? (had ? t("datos.items.titleOwn", { name: had.name ?? "" }) : t("datos.items.titleNew")) : t("datos.items.title");
  if (done !== null) {
    return (
      <Wizard
        guide="item"
        title={title}
        step={null}
        total={steps.length}
        onClose={onClose}
        footer={
          <button className="primary" onClick={onClose}>
            {t("datos.finish")}
          </button>
        }
      >
        <div className="banner ok">{t(mine ? (had ? "datos.items.doneOwn" : "datos.items.doneNew") : original ? "datos.items.doneOriginal" : "datos.items.done", { name: done })}</div>
        <p>{t(mine ? (story ? "datos.items.whereStory" : alike === "Stone" ? "datos.items.whereStone" : "datos.items.whereNow") : "datos.items.everywhere")}</p>
        {mine && <p className="muted small">{t("datos.items.drawIt")}</p>}
      </Wizard>
    );
  }

  const amountOf = (n: string) => t(`datos.items.amount.${base?.amount?.unit ?? "heal"}`, { n });
  const word = (p: ItemPart, r: Row): string => ({ name: r.name.trim(), amount: amountOf(r.amount), price: t("datos.items.price.of", { n: r.price }), text: r.text })[p];
  const refused = isForgeError(error) && error.code === "item_invalid" ? /^(\S+) ?(.*)$/.exec(error.detail) : null;
  const mend = refused && ((refused[1] === "char" ? "name" : refused[1].split("_")[0]) as Step);
  const listOf = (all: GameItem[]) =>
    all.map((i) => {
      const now = mine ? i : itemNow(i, view.changed[i.id]);
      return { id: i.id, name: now.name, english: now.english, image: icons[i.id] ?? "", hint: `${t(`datos.items.kind.${i.kind}`)}${!mine && view.changed[i.id] ? ` · ${t("datos.changedMark")}` : ""}` };
    });
  // What it looks like if nothing is said goes first, and what is only for the story looks like an important thing.
  const far = (i: GameItem) => (i.id === (story ? LETTER : id) ? 0 : story && i.kind === "key" ? 1 : 2);
  const pictures = [...view.items].sort((a, b) => far(a) - far(b));

  return (
    <Wizard
      guide="item"
      title={title}
      step={at}
      total={steps.length}
      wide
      onClose={onClose}
      onBack={at > 0 ? () => setAt(at - 1) : undefined}
      onNext={next}
      nextLabel={step === "summary" ? t(mine && !had ? "datos.create" : "datos.save") : undefined}
      nextDisabled={!ready && !(step === "plural" && !lines.settled)}
      checking={(step === "name" && row.name.trim() !== "" && !odd && !nameCheck.settled) || (step === "plural" && !lines.settled) || (step === "text" && told === "checking")}
      busy={busy}
    >
      <h3>{t(`datos.items.${step}.ask`, { name: shown })}</h3>
      {step !== "summary" && <p className="muted small">{t(step === "amount" ? `datos.items.amount.${base?.amount?.unit}Help` : step === "like" ? `datos.items.like.help${alike}` : `datos.items.${step}.help`, { name: base?.name ?? "" })}</p>}

      {step === "does" && (
        <OneAsk
          list={(["like", "story"] as const).map((x) => ({ id: x, name: t(`datos.items.does.${x}`), help: t(`datos.items.does.${x}Help`) }))}
          value={story ? "story" : "like"}
          onPick={(x) => {
            setStory(x === "story");
            if ((x === "story") !== story) set({ text: x === "story" ? "" : (find(id)?.text ?? "") });
          }}
        />
      )}

      {(step === "which" || step === "like") && (
        <ListAsk id="item-search" value={id} onPick={pick} items={listOf(mine ? view.items.filter((i) => i.copies) : view.items)}>
          {base && (
            <>
              {icons[id] && <img className="pixel" src={icons[id]} width={72} height={72} alt="" />}
              <strong>{mine ? base.name : shown}</strong>
              <small className="muted">{base.priced ? t("datos.items.price.of", { n: itemNow(base, mine ? undefined : view.changed[id]).price }) : t("datos.items.price.none")}</small>
              <small>{itemNow(base, mine ? undefined : view.changed[id]).text}</small>
            </>
          )}
        </ListAsk>
      )}

      {step === "name" && <NameAsk id="item-name" value={row.name} onChange={(name) => set({ name })} most={view.name_length} odd={odd} was={mine || !base ? undefined : inGame(base)} />}

      {step === "plural" && (
        <>
          <p className="datos-said">{tGame("datos.items.plural.said", { several: several || "…" })}</p>
          <NameAsk
            id="item-plural"
            value={row.plural || (lines.found?.plural ?? "")}
            onChange={(plural) => set({ plural })}
            most={view.plural_length}
            odd={pluralOdd}
            help={several.length > view.plural_length ? t("datos.items.issue.plural_long", { detail: `${several.length}/${view.plural_length}` }) : t("datos.nameHelp", { max: view.plural_length })}
          />
        </>
      )}

      {step === "look" && (
        <div className="pick-grid item-grid">
          {pictures.map((i) => (
            <button key={i.id} className={i.id === looks ? "active" : ""} data-look={i.id} title={i.name} aria-pressed={i.id === looks} onClick={() => setLook(i.id)}>
              {icons[i.id] && <img className="pixel" src={icons[i.id]} alt="" />}
              <span>{i.name}</span>
            </button>
          ))}
        </div>
      )}

      {step === "parts" && (
        <>
          <TickAsk<ItemPart> list={offered.map((p) => ({ id: p, name: t(`datos.items.part.${p}${p === "amount" ? `_${base?.amount?.unit}` : ""}`), help: base ? t("datos.now", { what: word(p, rowOf(base)) }) : "" }))} value={parts} onChange={setParts} />
          {original && <p className="muted small">{t(view.changed[id] ? "datos.backToGame" : "datos.nothingYet")}</p>}
        </>
      )}

      {step === "amount" && base?.amount && (
        <>
          <NumberAsk id="item-amount" label={t(`datos.items.part.amount_${base.amount.unit}`)} value={row.amount} onChange={(amount) => set({ amount })} least={1} most={view.max_amount} was={base.amount.n} unit={t(`datos.items.amount.${base.amount.unit}Unit`)} />
          {!asked.includes("text") && <p className="muted small">{t("datos.items.amount.text")}</p>}
        </>
      )}

      {step === "price" && base && (
        <>
          <NumberAsk bare id="item-price" label={t("datos.items.part.price")} value={row.price} onChange={(price) => set({ price })} least={0} most={view.max_price} was={base.price} unit={t("cosas.priceUnit")} />
          <p className="muted small">{t("datos.items.price.sell")}</p>
        </>
      )}

      {step === "text" && <TextAsk id="item-text" value={row.text} onChange={(text) => set({ text })} shown={lines.found} was={base?.text} help={t("datos.items.text.lines", { n: view.lines })} />}

      {step === "summary" && (
        <>
          {mine && face && (
            <div className="drawn-seen">
              <img className="pixel" src={face} width={72} height={72} alt="" />
            </div>
          )}
          <Summary
            rows={[
              ...(mine ? ([[t("datos.items.summary.does"), base ? t(`datos.items.summary.like${alike}`, { name: base.name }) : t("datos.items.summary.story")]] as [string, string][]) : []),
              ...(mine ? ([[t("datos.items.summary.several"), several]] as [string, string][]) : []),
              ...(story ? ([[t("datos.items.part.text"), row.text]] as [string, string][]) : []),
              ...asked.flatMap((p): [string, string][] => [
                [t(`datos.items.part.${p}${p === "amount" ? `_${base?.amount?.unit}` : ""}`), word(p, row)],
                ...(p === "name" ? ([[t("datos.items.summary.several"), several]] as [string, string][]) : []),
              ]),
            ]}
          />
          <p className="muted small">{t(original ? "datos.items.summary.original" : !mine ? "datos.items.summary.rest" : story ? "datos.items.summary.restStory" : "datos.items.summary.restOwn", { name: base?.name ?? "" })}</p>
          {refused ? (
            <div className="banner error" role="alert">
              <strong>{t(`datos.items.issue.${refused[1]}`, { detail: refused[2] })}</strong>
              {mend && steps.includes(mend) && (
                <button className="link" onClick={() => goTo(mend)}>
                  {t("datos.fix")}
                </button>
              )}
            </div>
          ) : (
            <ErrorBox error={error} />
          )}
        </>
      )}
    </Wizard>
  );
}
