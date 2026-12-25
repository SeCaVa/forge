import { useCallback, useEffect, useRef, useState } from "react";
import { api, LOOK_AGAIN, type ChangedThing, type CopiesView, type ProjectCopy } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import { changesOf, copyTitle, COPY_NAME_MAX, leaveNote, touchedLine, when } from "../lib/copies";
import ErrorBox, { errorText } from "../components/ErrorBox";
import Wizard from "../components/Wizard";
import { t } from "../i18n";

interface Props {
  root: string;
  /** The game is being made: there is no going back meanwhile. */
  building: boolean;
  /** Writes what is still only on screen: a copy is of what is in the files. */
  flush: () => Promise<void>;
  onClose: () => void;
  /** To take the whole project away in a file. */
  onTake: () => void;
}

/** What is on the window: the list, the name of a copy (a new one, or one there is), one of them, or the last question. */
type At = { is: "list" } | { is: "name"; copy: ProjectCopy | null } | { is: "one" | "sure"; copy: ProjectCopy };

const typed = (text: string) => text.split(/\s+/).filter(Boolean).join(" ");

/** «Copias»: how the project was at other moments, and the way back to any of them. */
export default function Copies({ root, building, flush, onClose, onTake }: Props) {
  const [view, setView] = useState<CopiesView | null>(null);
  const [at, setAt] = useState<At>({ is: "list" });
  const [name, setName] = useState("");
  const [things, setThings] = useState<ChangedThing[] | null>(null);
  /** What is being done, to say so. */
  const [busy, setBusy] = useState<"save" | "back" | "drop" | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);
  /** The copy on the page. Looking at one takes seconds: what is told about another that was left does not go there. */
  const open = useRef<symbol | null>(null);
  const flushing = useRef(flush);
  flushing.current = flush;

  const read = useCallback(async () => {
    setView(await api.copies(root));
  }, [root]);

  useEffect(() => {
    flushing
      .current()
      .then(read)
      .catch(setError);
  }, [read]);

  const go = (to: At) => {
    open.current = null;
    setError(null);
    setDone(null);
    setAt(to);
  };

  const openOne = (copy: ProjectCopy) => {
    go({ is: "one", copy });
    setThings(null);
    if (copy.same) return;
    // Each time it is opened is another one, also the same copy again.
    const mine = Symbol();
    open.current = mine;
    api.copyChanges(root, copy.id).then(
      (all) => open.current === mine && setThings(all),
      (e) => open.current === mine && setError(e),
    );
  };

  const work = async (what: Exclude<typeof busy, null>, job: () => Promise<void>) => {
    setBusy(what);
    setError(null);
    try {
      await job();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(null);
    }
  };

  const keep = (copy: ProjectCopy | null) =>
    work("save", async () => {
      if (copy) await api.nameCopy(root, copy.id, typed(name));
      else {
        await flush();
        await api.saveCopy(root, typed(name));
      }
      await read();
      go({ is: "list" });
      setDone(t(copy ? "copias.nombrada" : "copias.guardada", { nombre: typed(name) }));
    });

  const drop = async (copy: ProjectCopy) => {
    if (!(await confirmAsk(t("copias.borrarPregunta", { cual: copyTitle(copy) })))) return;
    await work("drop", async () => {
      await api.removeCopy(root, copy.id);
      await read();
      go({ is: "list" });
      setDone(t("copias.borrada"));
    });
  };

  const back = (copy: ProjectCopy) =>
    work("back", async () => {
      await flush();
      await api.goBack(root, copy.id);
      leaveNote(t("copias.vuelta", { cuando: when(copy.at) }));
      // Nothing on screen is as it was: the project is opened again.
      window.dispatchEvent(new CustomEvent(LOOK_AGAIN, { detail: "copy" }));
    });

  const askName = (copy: ProjectCopy | null) => {
    setName(copy?.name ?? "");
    go({ is: "name", copy });
  };

  const good = typed(name) !== "" && [...typed(name)].length <= COPY_NAME_MAX;
  const listing = at.is === "list";
  const footer = {
    list: (
      <>
        <button className="ghost" onClick={onTake} disabled={busy !== null}>
          📦 {t("copias.llevar.abrir")}
        </button>
        <button onClick={onClose}>{t("copias.cerrar")}</button>
      </>
    ),
    name: null,
    one: at.is === "one" && (
      <>
        <button className="ghost" onClick={() => go({ is: "list" })} disabled={busy !== null}>
          {t("wizard.back")}
        </button>
        <button className="ghost" id="copy-drop" onClick={() => drop(at.copy)} disabled={busy !== null}>
          {t("copias.borrar")}
        </button>
        <button className="ghost" onClick={() => askName(at.copy)} disabled={busy !== null}>
          {t(at.copy.name ? "copias.otroNombre" : "copias.ponerNombre")}
        </button>
        <button className="primary" id="copy-back" onClick={() => go({ is: "sure", copy: at.copy })} disabled={busy !== null || at.copy.same || building}>
          {t("copias.volver")}
        </button>
      </>
    ),
    sure: at.is === "sure" && (
      <>
        <button className="ghost" onClick={() => openOne(at.copy)} disabled={busy !== null}>
          {t("wizard.back")}
        </button>
        <button className="primary" id="copy-back-sure" onClick={() => back(at.copy)} disabled={busy !== null || building}>
          {t("copias.volverSi")}
        </button>
      </>
    ),
  }[at.is];

  return (
    <Wizard
      guide="copy"
      title={t("copias.titulo")}
      step={null}
      page={at.is}
      total={0}
      wide
      busy={busy !== null}
      onClose={onClose}
      onBack={at.is === "name" ? () => (at.copy ? openOne(at.copy) : go({ is: "list" })) : undefined}
      onNext={at.is === "name" ? () => void keep(at.copy) : undefined}
      nextLabel={at.is === "name" ? t(at.copy ? "copias.ponerNombre" : "copias.guardar") : undefined}
      nextDisabled={!good}
      footer={footer || undefined}
    >
      {listing && (
        <>
          <p>{t("copias.intro", { n: view?.last ?? 30 })}</p>
          <div className="row">
            <button className="primary" id="copy-new" onClick={() => askName(null)} disabled={busy !== null}>
              + {t("copias.guardar")}
            </button>
          </div>
          {done && <div className="banner ok">{done}</div>}
          {view?.problem && (
            <div className="banner warn">
              <strong>{t("copias.sinCopia")}</strong> <span>{errorText(view.problem)}</span>
            </div>
          )}
          {!view && !error && <p className="muted">{t("copias.mirando")}</p>}
          {view?.copies.length === 0 && <p className="muted">{t("copias.ninguna")}</p>}
          <ul className="copy-list">
            {view?.copies.map((c) => (
              <li key={c.id}>
                <button className={c.name ? "copy named" : "copy"} data-copy={c.id} onClick={() => openOne(c)} disabled={busy !== null}>
                  <span className="copy-mark" aria-hidden>
                    {c.name ? "⭐" : "🕘"}
                  </span>
                  <span>
                    <strong>{copyTitle(c)}</strong>
                    <small>{when(c.at)}</small>
                    <small className="muted">{touchedLine(c)}</small>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}

      {at.is === "name" && (
        <>
          <h3>{t(at.copy ? "copias.preguntaOtroNombre" : "copias.preguntaNombre")}</h3>
          <input autoFocus value={name} maxLength={COPY_NAME_MAX} placeholder={t("copias.nombreEjemplo")} onChange={(e) => setName(e.target.value)} />
          <p className="muted small">{t("copias.nombreAyuda")}</p>
          {busy === "save" && <p className="muted">{t("copias.guardando")}</p>}
        </>
      )}

      {at.is === "one" && (
        <>
          <h3>{copyTitle(at.copy)}</h3>
          <p className="muted">{when(at.copy.at)}</p>
          {at.copy.same ? (
            <p>{t("copias.igualLargo")}</p>
          ) : things ? (
            <>
              <p>{t("copias.siVuelves")}</p>
              <ul className="copy-changes">
                {changesOf(things).map((c, i) => (
                  <li key={i}>
                    <strong>{c.title}</strong>
                    {c.lines.map((l) => (
                      <span key={l.what} className={`copy-${l.what}`}>
                        {t(`copias.efecto.${l.what}`, { cuales: l.names })}
                      </span>
                    ))}
                    {c.lines.length === 0 && <span>{t("copias.efecto.todo")}</span>}
                  </li>
                ))}
              </ul>
              {things.length === 0 && <p className="muted">{t("copias.cambiadoPoco")}</p>}
            </>
          ) : (
            !error && <p className="muted">{t("copias.mirando")}</p>
          )}
          {building && <p className="warn-text">{t("copias.compilando")}</p>}
        </>
      )}

      {at.is === "sure" && (
        <>
          <h3>{t("copias.preguntaVolver", { cuando: when(at.copy.at) })}</h3>
          <p>{t("copias.volverTodo")}</p>
          <p>{t("copias.volverDeshacer")}</p>
          {busy === "back" && <p className="muted">{t("copias.volviendo")}</p>}
        </>
      )}
      <ErrorBox error={error} />
    </Wizard>
  );
}
