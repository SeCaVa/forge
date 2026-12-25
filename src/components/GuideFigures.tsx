import { t } from "../i18n";

// The drawings of the guide, made here: Forge brings no pictures.

/** The game each one has, and the patch with what is yours, make your game. */
export function PatchFigure() {
  const box = (what: "game" | "patch" | "mine", help?: string) => (
    <div className={`patch-box ${what}`}>
      <strong>{t(`guia.figures.patch.${what}`)}</strong>
      {help && <small>{t(help)}</small>}
    </div>
  );
  return (
    <div className="guide-figure patch-figure" role="img" aria-label={t("guia.figures.patch.alt")}>
      {box("game", "guia.figures.patch.gameHelp")}
      <span aria-hidden>+</span>
      {box("patch", "guia.figures.patch.patchHelp")}
      <span aria-hidden>=</span>
      {box("mine")}
    </div>
  );
}

/** One square of a map, in the units of the drawing. */
const SQ = 24;
const [WIDE, TALL] = [9, 6];

/** A house on the squares of a map, with somebody beside to see how big it is. */
export function SquaresFigure() {
  const line = (n: number, down: boolean) =>
    down ? <path key={`d${n}`} d={`M${n * SQ} 0V${TALL * SQ}`} /> : <path key={`a${n}`} d={`M0 ${n * SQ}H${WIDE * SQ}`} />;
  return (
    <figure className="guide-figure squares-figure">
      <svg viewBox={`-2 -20 ${WIDE * SQ + 4} ${TALL * SQ + 24}`} role="img" aria-label={t("guia.figures.squares.alt")}>
        <rect className="ground" width={WIDE * SQ} height={TALL * SQ} />
        {/* The house: 5 squares by 4, with its door in the middle. */}
        <g transform={`translate(${SQ} ${SQ})`}>
          <path className="roof" d={`M0 ${SQ * 2}L${SQ / 2} 0H${SQ * 4.5}L${SQ * 5} ${SQ * 2}Z`} />
          <rect className="wall" y={SQ * 2} width={SQ * 5} height={SQ * 2} />
          <rect className="door" x={SQ * 2 + 3} y={SQ * 3 + 1} width={SQ - 6} height={SQ - 1} />
          <rect className="glass" x={SQ * 0.75} y={SQ * 2.5} width={SQ * 0.8} height={SQ * 0.7} />
          <rect className="glass" x={SQ * 3.45} y={SQ * 2.5} width={SQ * 0.8} height={SQ * 0.7} />
        </g>
        <g transform={`translate(${SQ * 7} ${SQ * 4})`}>
          <circle className="head" cx={SQ / 2} cy={SQ * 0.32} r={SQ * 0.24} />
          <rect className="body" x={SQ * 0.25} y={SQ * 0.55} width={SQ * 0.5} height={SQ * 0.42} rx={3} />
        </g>
        <g className="grid">
          {Array.from({ length: WIDE + 1 }, (_, n) => line(n, true))}
          {Array.from({ length: TALL + 1 }, (_, n) => line(n, false))}
        </g>
        <path className="measure" d={`M${SQ} -5H${SQ * 6}M${SQ} -9V-1M${SQ * 6} -9V-1`} />
        <rect className="one" x={SQ * 7} y={SQ * 4} width={SQ} height={SQ} />
      </svg>
      <figcaption>
        <span className="measure-key">{t("guia.figures.squares.wide")}</span>
        <span className="player-key">{t("guia.figures.squares.player")}</span>
      </figcaption>
    </figure>
  );
}
