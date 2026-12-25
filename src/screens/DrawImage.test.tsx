// @vitest-environment jsdom
// «Dibujarla aquí», pressed as a person does in each place that asks for a picture: what gets to the core has to be the points
// that were drawn, and nothing else.
import { act, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type CoverPreview, type CoverView, type MovieScene, type OwnNew, type OwnPiece, type OwnPreview, type OwnTiles, type Project, type ShownMovie, type ShownScene } from "../lib/api";
import { newScreening } from "../components/useShown";
import { GAME_COVER } from "../lib/cover";
import { blank, pngOf } from "../lib/drawnImage";
import { BLANK } from "../lib/movieDraft";
import { dot, type Point } from "../lib/pixels";
import { drawsHere, pointsIn, seenPng } from "../lib/seenPng";
import { t } from "../i18n";
import CoverWizard from "./CoverWizard";
import MovieSceneWizard from "./MovieSceneWizard";
import OwnTilesWizard from "./OwnTilesWizard";

const ask = vi.hoisted(() => ({ said: [] as string[], yes: true }));
vi.mock("../lib/ask", () => ({
  confirmAsk: async (text: string) => {
    ask.said.push(text);
    return ask.yes;
  },
}));
vi.mock("../components/MoviePlayer", () => ({ default: () => null }));
/** The files there are to pick, by their name. */
const files = vi.hoisted(() => ({}) as Record<string, string>);
vi.mock("../lib/image", async (real) => ({ ...(await real<typeof import("../lib/image")>()), asPng: async (file: File) => files[file.name] }));

let page: Root;
const nothing = () => {};
const wait = (ms = 0) => act(async () => void (await new Promise((done) => setTimeout(done, ms))));
/** The last of them: it is of the wizard that is over the others. */
const find = <T extends HTMLElement = HTMLButtonElement>(what: string): T => {
  const it = [...document.querySelectorAll<T>(what)].pop();
  if (!it) throw new Error(`there is no ${what} in ${document.body.textContent}`);
  return it;
};
const press = async (what: string) => {
  expect(find(what).disabled, what).toBe(false);
  await act(async () => find(what).click());
  await wait();
};
const until = async (there: () => unknown) => {
  for (let i = 0; !there() && i < 100; i++) await wait(20);
  expect(there()).toBeTruthy();
};
const next = "footer .primary";
const sheet = () => document.querySelector(".pixels-sheet");
const show = (what: ReactNode) => act(async () => page.render(what));

/** Paints these points one by one with a colour of the list. The sheet is at the size of its points. */
async function paint(colour: number, points: Point[]) {
  await press(`.pixels-colours button:nth-child(${colour + 1})`);
  for (const [x, y] of points)
    for (const what of ["pointerdown", "pointerup"]) await act(async () => void sheet()!.dispatchEvent(new MouseEvent(what, { bubbles: true, button: 0, clientX: x, clientY: y })));
}

const LIST = blank(1, 1).colours;
const [DARK, RED, YELLOW] = [1, 14, 15];
const seen = (colour: number, points: Point[]) => points.map(([x, y]) => [x, y, ...LIST[colour]]);
const drawnIn = (png: string) => pointsIn(seenPng(png)).sort((a, b) => a[1] - b[1] || a[0] - b[0]);
/** Picks one of the files. */
const choose = async (name: string) => {
  const input = find<HTMLInputElement>("input[type=file]");
  Object.defineProperty(input, "files", { value: [new File([], name)], configurable: true });
  await act(async () => void input.dispatchEvent(new Event("change", { bubbles: true })));
  await wait();
};
/** An image that was there before, with these points. */
const image = (w: number, h: number, points: Point[]) => {
  const d = blank(w, h);
  return pngOf({ ...d, poses: [dot(d, d.poses[0], points, DARK)] });
};

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  let now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => (now += 1000));
  [ask.said, ask.yes] = [[], true];
  drawsHere();
  const place = document.createElement("div");
  document.body.append(place);
  page = createRoot(place);
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.replaceChildren();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("una pieza de los mapas", () => {
  const state: OwnTiles = { using: true, grupo: "propios", titulo: null, todo: false, place: "x", lost: 0, doors: 0, others: 0, back: null, pieces: 0 };
  let asked: OwnNew[];
  let added: OwnNew[];

  beforeEach(() => {
    [asked, added] = [[], []];
    vi.spyOn(api, "ownHappens").mockResolvedValue([]);
    vi.spyOn(api, "ownPreview").mockImplementation(async (_, __, is): Promise<OwnPreview> => {
      asked.push(is);
      const { w, h } = seenPng(is.imagen);
      const [width, height] = [w / 16 / is.posturas, h / 16];
      return { imagen: is.imagen, tira: is.posturas > 1 ? is.imagen : null, width, height, cells: Array(width * height).fill(1), background: true, approx: 0, off: false, fits: true, alone: false, full: 3 };
    });
    vi.spyOn(api, "addOwnPiece").mockImplementation(async (_, __, is) => {
      added.push(is);
      return { id: "una" } as never;
    });
  });
  const open = (piece?: { id: string; is: OwnPiece }) => show(<OwnTilesWizard root="/p" map="Pueblo" state={state} piece={piece} onClose={nothing} onChanged={nothing} onPaint={nothing} />);
  /** To the last question, with what each one says by itself. */
  const finish = async () => {
    for (let i = 0; i < 9 && !document.querySelector("#own-name, .wizard-body input:not([type])"); i++) await press(next);
    const box = find<HTMLInputElement>(".wizard-body input");
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(box, "Mi árbol");
      box.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await press(next);
  };

  it("se elige cuánto ocupa, se pinta y llega con esos puntos, sin tocarle el fondo", async () => {
    await open();
    await press("[data-draw=new]");
    await press("[data-size=tree]");
    await press(next);
    expect(find(next).disabled).toBe(true);
    await paint(DARK, [[0, 0], [31, 47]]);
    await paint(RED, [[16, 20]]);
    await press(next);
    expect(sheet()).toBeNull();
    const points = [...seen(DARK, [[0, 0]]), ...seen(RED, [[16, 20]]), ...seen(DARK, [[31, 47]])];
    await until(() => asked.length);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual(points);
    await finish();
    expect(added).toHaveLength(1);
    expect([drawnIn(added[0].imagen), added[0].sinFondo, added[0].posturas]).toEqual([points, false, 1]);
  });

  it("con otro tamaño no se pasa de lo que cabe, y al volver a preguntarlo lo dibujado sigue ahí", async () => {
    await open();
    await press("[data-draw=new]");
    await press("[data-size=other]");
    expect(find("[data-side=wide] button:first-of-type").disabled).toBe(true);
    for (let i = 0; i < 15; i++) await press("[data-side=wide] button:last-of-type");
    expect(find("[data-side=wide] button:last-of-type").disabled).toBe(true);
    await press(next);
    expect(sheet()!.getAttribute("style")).toContain("width: 256px; height: 16px");
    await paint(DARK, [[120, 15]]);
    await press("footer .ghost, footer button:not(.primary)");
    await press("[data-side=high] button:last-of-type");
    await press(next);
    await press(next);
    await until(() => asked.length);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual(seen(DARK, [[120, 31]]));
    expect(ask.said).toEqual([]);
  });

  it("si en el tamaño nuevo se pierde algo, lo pregunta antes", async () => {
    await open();
    await press("[data-draw=new]");
    await press("[data-size=tree]");
    await press(next);
    await paint(DARK, [[1, 1]]);
    await press("footer .ghost, footer button:not(.primary)");
    await press("[data-size=one]");
    ask.yes = false;
    await press(next);
    expect(ask.said).toEqual([t("drawImage.size.lose")]);
    expect(sheet()).toBeNull();
  });

  it("un suelo con orillas enseña qué va en cada casilla, y luego ya está dicho que las tiene", async () => {
    await open();
    await press("[data-draw=new]");
    await press("[data-size=corners]");
    await press(next);
    expect([...document.querySelectorAll(".pixels-sheet .mark")].map((m) => m.textContent).join("")).toBe("↖↑↗◤◥←●→◣◢↙↓↘●●");
    await paint(DARK, [[20, 20]]);
    await press(next);
    await until(() => asked.length);
    await finish();
    expect(added[0].terreno).not.toBeNull();
    expect(drawnIn(added[0].imagen)).toEqual(seen(DARK, [[20, 20]]));
  });

  it("las posturas de una que se mueve empiezan iguales y se pintan ahí", async () => {
    await open();
    await press("[data-draw=new]");
    await press(next);
    await paint(DARK, [[2, 2]]);
    await press(next);
    await until(() => !find(next).disabled);
    await press(next);
    await act(async () => [...document.querySelectorAll<HTMLElement>(".choice")].find((c) => c.textContent!.includes(t("ownMaps.moves.more")))!.click());
    await press("[data-draw=new]");
    await press("[data-poses='3']");
    await press(next);
    // Mientras son todas iguales no se mueve nada.
    expect(find(next).disabled).toBe(true);
    // «Animar» hace las demás de la primera; y «Deshacer» las deja como estaban.
    await press("#draw-animate");
    await press("[data-effect=bounce]");
    await press("#animate-use");
    expect(find(next).disabled).toBe(false);
    await press("button[title='Ctrl+Z']");
    expect(find(next).disabled).toBe(true);
    await press(".pixels-poses button:nth-child(2)");
    await paint(RED, [[5, 5]]);
    await press(next);
    await until(() => asked.at(-1)!.posturas === 3);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual([...seen(DARK, [[2, 2], [18, 2], [34, 2]]), ...seen(RED, [[21, 5]])]);

    // Deja de moverse y se retoca: las posturas eran de la de antes, y no vuelven a taparla.
    const say = (which: string) => act(async () => [...document.querySelectorAll<HTMLElement>(".choice")].find((c) => c.textContent!.includes(t(which)))!.click());
    await say("ownMaps.moves.still");
    await press("footer .ghost, footer button:not(.primary)");
    await press("[data-draw=touch]");
    await until(sheet);
    await paint(YELLOW, [[9, 9]]);
    await press(next);
    await until(() => !find(next).disabled);
    await press(next);
    await say("ownMaps.moves.more");
    expect([asked.at(-1)!.posturas, drawnIn(asked.at(-1)!.imagen)]).toEqual([1, [...seen(DARK, [[2, 2]]), ...seen(YELLOW, [[9, 9]])]]);
  });

  it("si no se puede mirar cómo queda, se dice y el dibujo sigue ahí", async () => {
    await open();
    await press("[data-draw=new]");
    await press(next);
    await paint(DARK, [[2, 2]]);
    vi.mocked(api.ownPreview).mockRejectedValueOnce({ code: "tiles_image_bad", detail: "" });
    await press(next);
    await until(() => document.body.textContent!.includes(t("errors.tiles_image_bad")));
    await press("[data-draw=touch]");
    await until(sheet);
    await paint(RED, [[3, 3]]);
    await press(next);
    await until(() => asked.length);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual([...seen(DARK, [[2, 2]]), ...seen(RED, [[3, 3]])]);
  });

  it("la que ya hay se abre como es, y sin cambiarle nada no hay nada que usar", async () => {
    // Dijo tres posturas, y no se puede partir en tres: es una sola.
    const was = image(16, 16, [[3, 3]]);
    const is = { name: "Flor", width: 1, height: 1, imagen: was, no_background: false, walk: [0], door: null, hace: [], posturas: 3, fotogramas: 16, entera: false, comun: false, terreno: null, maps: [], doors: 0 };
    await open({ id: "flor", is });
    await act(async () => [...document.querySelectorAll<HTMLElement>(".choice")].find((c) => c.textContent!.includes(t("ownTiles.edit.do.image")))!.click());
    await press(next);
    await press("[data-draw=touch]");
    await until(sheet);
    expect(find(next).disabled).toBe(true);
    await paint(YELLOW, [[4, 3]]);
    // Salir sin usarla lo pregunta, y quedarse la deja como estaba.
    ask.yes = false;
    await act(async () => void window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    await wait();
    expect(ask.said).toEqual([t("wizard.leaveAsk")]);
    expect(sheet()).not.toBeNull();
    await press(next);
    await until(() => asked.length);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual([...seen(DARK, [[3, 3]]), ...seen(YELLOW, [[4, 3]])]);
    expect(asked.at(-1)!.posturas).toBe(1);
  });

  const say = (which: string) => act(async () => [...document.querySelectorAll<HTMLElement>(".choice")].find((c) => c.textContent!.includes(t(which)))!.click());
  const back = "footer .ghost, footer button:not(.primary)";
  const title = () => find(".wizard-body h3").textContent;
  const picked = () => find("[data-picked]").textContent;
  const flower = { name: "Flor", width: 1, height: 1, no_background: false, walk: [0], door: null, hace: [], posturas: 1, fotogramas: 16, entera: false, comun: false, terreno: null, maps: [], doors: 0 };
  const change = async (which: string) => {
    await open({ id: "flor", is: { ...flower, imagen: image(16, 16, [[3, 3]]) } });
    await say(which);
    await press(next);
  };
  /** From «¿Se mueve?»: two poses, and a point more in the second one. */
  const drawPoses = async () => {
    await say("ownMaps.moves.more");
    await press("[data-draw=new]");
    await press("[data-poses='2']");
    await press(next);
    await press(".pixels-poses button:nth-child(2)");
    await paint(RED, [[5, 5]]);
    await press(next);
    await until(() => asked.at(-1)!.posturas === 2);
  };

  it("volver a la primera pregunta y seguir con la misma respuesta no borra lo dibujado, y con otra lo pregunta", async () => {
    await change("ownTiles.edit.do.image");
    await press("[data-draw=touch]");
    await until(sheet);
    await paint(YELLOW, [[4, 3]]);
    await press(next);
    await until(() => !find(next).disabled);
    await press(back);
    expect(title()).toBe(t("ownTiles.edit.ask"));
    await press(next);
    expect([picked(), ask.said]).toEqual([t("drawImage.mine"), []]);
    const drawn = [...seen(DARK, [[3, 3]]), ...seen(YELLOW, [[4, 3]])];
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual(drawn);

    await press(back);
    await say("ownTiles.edit.do.look");
    ask.yes = false;
    await press(next);
    expect([title(), ask.said]).toEqual([t("ownTiles.edit.ask"), [t("ownTiles.edit.drawnLost")]]);
    // Con la de antes, ahí sigue.
    await say("ownTiles.edit.do.image");
    await press(next);
    expect([picked(), ask.said.length]).toEqual([t("drawImage.mine"), 1]);
    await press(back);
    await say("ownTiles.edit.do.look");
    ask.yes = true;
    await press(next);
    await until(() => !find(next).disabled);
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual(seen(DARK, [[3, 3]]));
  });

  it("tampoco se pierden así las posturas dibujadas", async () => {
    await change("ownTiles.edit.do.look");
    await until(() => title() === t("ownTiles.back.ask") && !find(next).disabled);
    await press(next);
    await drawPoses();
    while (title() !== t("ownTiles.edit.ask")) await press(back);
    await press(next);
    await wait();
    expect([asked.at(-1)!.posturas, ask.said]).toEqual([2, []]);
  });

  it("una imagen que el juego no puede usar no quita la dibujada", async () => {
    files["foto.png"] = image(320, 320, [[0, 0], [319, 319]]);
    files["bien.png"] = image(16, 16, [[8, 8]]);
    const looks = vi.mocked(api.ownPreview).getMockImplementation()!;
    vi.mocked(api.ownPreview).mockImplementation(async (...all) => {
      if (seenPng(all[2].imagen).w / all[2].posturas > 256) throw { code: "tiles_image_big", detail: "" };
      return looks(...all);
    });
    await open();
    await press("[data-draw=new]");
    await press(next);
    await paint(DARK, [[2, 2]]);
    await press(next);
    await until(() => !find(next).disabled);
    await choose("foto.png");
    expect(document.body.textContent).toContain(t("errors.tiles_image_big"));
    expect(picked()).toBe(t("drawImage.mine"));
    await press("[data-draw=touch]");
    await until(sheet);
    await press(".modal:last-of-type header .ghost");
    expect(find(next).disabled).toBe(false);
    // La que sí puede, se usa.
    await choose("bien.png");
    expect(picked()).toBe("bien.png");
    expect(document.body.textContent).not.toContain(t("errors.tiles_image_big"));
    expect(drawnIn(asked.at(-1)!.imagen)).toEqual(seen(DARK, [[8, 8]]));
  });

  it("al dibujar las posturas de una imagen con fondo se sigue en «¿Se mueve?», donde se elige lo rápido que va", async () => {
    files["molino.png"] = image(16, 16, [[3, 3]]);
    await open();
    await choose("molino.png");
    await press(next);
    expect(title()).toBe(t("ownTiles.back.ask"));
    await press(next);
    await drawPoses();
    expect([title(), !!document.querySelector("#own-pace")]).toEqual([t("ownMaps.moves.ask"), true]);
  });
});

describe("la portada", () => {
  const cover: CoverView = { settings: { ...GAME_COVER, skip_intro: true }, available: true, has_logo: false, logo_width: 182, logo_height: 60, has_picture: true, has_intro: false } as CoverView;
  const kept = image(240, 160, [[7, 7]]);

  it("el logo se dibuja a su tamaño y el fondo se retoca, y los dos llegan con sus puntos", async () => {
    const looked: (string | null)[][] = [];
    vi.spyOn(api, "coverPreview").mockImplementation(async (_, __, logo, back) => (looked.push([logo, back]), { imagen: kept, fit: null, filled: null } as unknown as CoverPreview));
    const alone = vi.spyOn(api, "coverAlone").mockImplementation(async (_, __, picked) => picked ?? kept);
    const save = vi.spyOn(api, "saveCover").mockResolvedValue(GAME_COVER);
    const onSaved = vi.fn();
    await show(<CoverWizard project={{ root: "/p", manifest: { game: "emerald" } } as unknown as Project} cover={cover} data={null} people={{}} onClose={nothing} onSaved={onSaved} />);
    const to = async (what: string) => {
      for (let i = 0; i < 9 && !document.querySelector(what); i++) await press(next);
    };
    const question = async (says: string) => {
      for (let i = 0; i < 9 && find(".wizard-body h3").textContent !== says; i++) await press(next);
    };
    await question(t("coverWizard.askLogo"));
    await press("[data-answer=mine]");
    await press("[data-draw=new]");
    expect(sheet()!.getAttribute("style")).toContain("width: 182px; height: 60px");
    await paint(RED, [[0, 0], [181, 59]]);
    // Una sola pregunta, pero lo pintado no se pierde sin preguntar.
    ask.yes = false;
    await press(".modal header .ghost");
    expect([ask.said, !!sheet()]).toEqual([[t("wizard.leaveAsk")], true]);
    // Si el juego no puede con él, tampoco: la hoja sigue abierta y dice por qué.
    vi.mocked(api.coverPreview).mockRejectedValueOnce({ code: "logo_bad", detail: "" });
    await press(next);
    expect(find(".modal").textContent).toContain(t("errors.logo_bad"));
    expect(sheet()).not.toBeNull();
    await press(next);
    expect(sheet()).toBeNull();
    const logo = seen(RED, [[0, 0], [181, 59]]);
    expect(drawnIn(looked.find(([l]) => l)![0]!)).toEqual(logo);

    await question(t("coverWizard.askBack"));
    await press("[data-answer=mine]");
    await to("[data-draw=touch]");
    await press("[data-draw=touch]");
    await until(sheet);
    // La que se guardó otro día la da el juego.
    expect(alone).toHaveBeenLastCalledWith("/p", false, null);
    expect(sheet()!.getAttribute("style")).toContain("width: 240px; height: 160px");
    expect(find(next).disabled).toBe(true);
    await paint(YELLOW, [[239, 159]]);
    await press(next);

    await until(() => !find(next).disabled);
    for (let i = 0; i < 9 && !save.mock.calls.length; i++) await press(next);
    const [, , l, b] = save.mock.calls[0];
    expect(drawnIn(l!)).toEqual(logo);
    expect(drawnIn(b!)).toEqual([...seen(DARK, [[7, 7]]), ...seen(YELLOW, [[239, 159]])]);
  });
});

describe("una escena de una película", () => {
  const scene = (pictures: string[]): ShownScene => ({
    enter: 32, stay: 116, leave: 32, wait: false, enters: "black", leaves: "black", pictures, width: 240, height: 160, left: 0, above: 0, every: 60,
    way: [[0, 0], [0, 0]], shake: 0, words: null, arrow: null, figure: null, bytes: 1000, took: [], fewer_colours: false, apart: false, hard_to_read: false, floor: 128, covered: false,
  });

  it("se dibuja la pantalla entera, y otra que se turna con ella empieza igual", async () => {
    const mine: Record<string, string> = {};
    // Lo que enseña el juego ya no dice qué quedó sin pintar: se abre lo que se dibujó.
    const shown = pngOf(blank(240, 160));
    vi.spyOn(api, "movieView").mockImplementation(async (_, movie): Promise<ShownMovie> => ({ scenes: movie.scenes.map((s) => scene(s.pictures.map(() => shown))), frames: 180, bytes: 1000, skip: true, white: false }));
    const done: MovieScene[] = [];
    await show(
      <MovieSceneWizard root="/p" movie="intro" n={0} scene={BLANK} picked={{}} screening={newScreening()} mostPictures={3} data={null} people={{}}
        onPicture={(png) => {
          const name = `nueva${Object.keys(mine).length + 1}`;
          mine[name] = png;
          return name;
        }}
        onClose={nothing} onDone={(s) => done.push(s)} />,
    );
    await until(() => !find("[data-answer=draw]").disabled);
    await press("[data-answer=draw]");
    expect(sheet()!.getAttribute("style")).toContain("width: 240px; height: 160px");
    await paint(DARK, [[0, 0], [120, 80]]);
    await press(next);
    await until(() => !document.querySelector<HTMLButtonElement>("[data-draw=new]")?.disabled);
    await press("[data-draw=new]");
    await until(sheet);
    expect(find(next).disabled).toBe(true);
    await paint(YELLOW, [[239, 159]]);
    await press(next);
    // Mirar cómo queda con un color no las pierde.
    await press("[data-answer=colour]");
    expect(document.querySelector("[data-draw=touch]")).toBeNull();
    await press("[data-answer=image]");
    expect(drawnIn(mine.nueva1)).toEqual(seen(DARK, [[0, 0], [120, 80]]));
    expect(drawnIn(mine.nueva2)).toEqual([...seen(DARK, [[0, 0], [120, 80]]), ...seen(YELLOW, [[239, 159]])]);
    // Each question waits for the core to have looked at the scene.
    for (let i = 0; i < 50 && !done.length; i++) {
      await press(next);
      await wait(50);
    }
    expect(done[0].pictures).toEqual(["nueva1", "nueva2"]);
  });

  it("después de mirar un color, dibujar otra no se lleva la que ya estaba dibujada", async () => {
    vi.spyOn(api, "movieView").mockImplementation(async (_, movie): Promise<ShownMovie> => ({ scenes: movie.scenes.map((s) => scene(s.pictures.map(() => image(240, 160, [[0, 0]])))), frames: 180, bytes: 1000, skip: true, white: false }));
    let n = 0;
    await show(<MovieSceneWizard root="/p" movie="intro" n={0} scene={BLANK} picked={{}} screening={newScreening()} mostPictures={3} data={null} people={{}} onPicture={() => `nueva${++n}`} onClose={nothing} onDone={nothing} />);
    const drawOne = async (which: string) => {
      await until(() => !find(which).disabled);
      await press(which);
      await until(sheet);
      await paint(RED, [[n + 5, 5]]);
      await press(next);
    };
    await drawOne("[data-answer=draw]");
    await press("[data-answer=colour]");
    // Desde aquí la cambiaría por otra sin decir nada: primero vuelve, y entonces se dibuja una más.
    expect(document.querySelector("[data-answer=draw]")).toBeNull();
    await press("[data-answer=image]");
    await drawOne("[data-draw=new]");
    expect(document.querySelectorAll(".movie-pictures li")).toHaveLength(2);
  });
});
