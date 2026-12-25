import { useState } from "react";
import { createPortal } from "react-dom";
import { api, type GameData, type Movie } from "../lib/api";
import { confirmAsk } from "../lib/ask";
import MovieWizard from "../screens/MovieWizard";
import { t } from "../i18n";
import ErrorBox from "./ErrorBox";
import { useModal } from "./useModal";

interface Props {
  root: string;
  /** The movies there are, or `null` while they are read. */
  movies: Movie[] | null;
  /** Why they could not be read. */
  error: unknown;
  value: string;
  data: GameData;
  people: Record<string, string>;
  /** There is one more, one less, or one is not as it was. */
  onChanged: () => void;
  onPick: (id: string) => void;
  onClose: () => void;
}

/** Which movie a scene plays: one of the person's, or a new one that is made here. */
export default function MoviePick({ root, movies, error, value, data, people, onChanged, onPick, onClose }: Props) {
  /** The one that is being made (`null`: a new one). */
  const [filming, setFilming] = useState<{ id: string | null } | null>(null);
  const [made, setMade] = useState<string | null>(null);
  const [failed, setFailed] = useState<unknown>(null);
  const back = useModal(onClose);

  const remove = async (m: Movie) => {
    if (!(await confirmAsk(t("movie.pick.removeAsk", { name: m.name })))) return;
    setFailed(null);
    try {
      await api.removeMovie(root, m.id);
      onChanged();
    } catch (e) {
      setFailed(e);
    }
  };

  return (
    <>
      {createPortal(
        <div className="modal-back" ref={back} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
          <div className="modal movie-pick" role="dialog" aria-modal="true" aria-label={t("movie.pick.title")} tabIndex={-1}>
            <header>
              <h2>{t("movie.pick.title")}</h2>
              <button className="ghost" onClick={onClose} aria-label={t("common.cancel")}>
                ✕
              </button>
            </header>
            <ErrorBox error={error ?? failed} />
            {!movies && !error && <p className="muted">{t("movie.pick.loading")}</p>}
            {movies && <p className="muted small">{t(movies.length === 0 ? "movie.pick.none" : "movie.pick.help")}</p>}
            <ul className="movie-scenes">
              {movies?.map((m) => (
                <li key={m.id} data-movie={m.id}>
                  <button className={m.id === value ? "movie-scene-open active" : "movie-scene-open"} aria-pressed={m.id === value} onClick={() => onPick(m.id)}>
                    <span className="movie-scene-text">
                      <strong>🎞 {m.name}</strong>
                      <small className="muted">
                        {t(m.scenes.length === 1 ? "movie.pick.scene" : "movie.pick.scenes", { n: m.scenes.length })} · {t(`movie.pick.after.${m.after}`)}
                      </small>
                    </span>
                  </button>
                  <span className="movie-scene-tools">
                    <button className="ghost" aria-label={t("movie.pick.edit", { name: m.name })} title={t("movie.pick.edit", { name: m.name })} onClick={() => setFilming({ id: m.id })}>
                      ✎
                    </button>
                    <button className="ghost danger" aria-label={t("movie.pick.remove", { name: m.name })} title={t("movie.pick.remove", { name: m.name })} onClick={() => void remove(m)}>
                      ✕
                    </button>
                  </span>
                </li>
              ))}
            </ul>
            {movies && (
              <button className={movies.length === 0 ? "primary" : ""} data-answer="new" onClick={() => setFilming({ id: null })}>
                ＋ {t("movie.pick.new")}
              </button>
            )}
          </div>
        </div>,
        document.body,
      )}
      {filming && (
        <MovieWizard
          root={root}
          id={filming.id}
          data={data}
          people={people}
          onSaved={(m) => {
            if (filming.id === null) setMade(m.id);
            onChanged();
          }}
          // A new one was made for this scene: it is the one it plays.
          onClose={() => (made ? onPick(made) : setFilming(null))}
        />
      )}
    </>
  );
}
