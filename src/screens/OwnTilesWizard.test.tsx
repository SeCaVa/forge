// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { api, type OwnNew, type OwnPiece, type OwnPreview, type OwnTiles } from "../lib/api";
import OwnTilesWizard from "./OwnTilesWizard";

vi.mock("../lib/image", async (real) => ({ ...(await real<typeof import("../lib/image")>()), asPng: async (file: File) => `data:${file.name}` }));
vi.mock("../lib/ownPiece", async (real) => ({ ...(await real<typeof import("../lib/ownPiece")>()), joinPoses: async (all: string[]) => all.join("+") }));

const OLD = "data:agua.png";
/** Water one square big that moves, from an image of 48×16 with its three poses. */
const water: OwnPiece = {
  name: "Agua",
  width: 1,
  height: 1,
  imagen: OLD,
  no_background: false,
  walk: [0],
  door: null,
  hace: [],
  posturas: 3,
  fotogramas: 16,
  entera: false,
  comun: false,
  terreno: null,
  maps: [],
  doors: 0,
};
const state: OwnTiles = { using: true, grupo: "propios", titulo: null, todo: false, place: "x", lost: 0, doors: 0, others: 0, back: null, pieces: 1 };

let page: Root;
let clock = 0;
/** How many squares wide and high each image is, and what the core says of it. */
let sizes: Record<string, [number, number]>;
/** The images that have a background. */
let backed: string[];
/** How many poses there is room for. */
let room: number;
let asked: OwnNew[];

const $ = <E extends HTMLElement>(what: string) => document.querySelector<E>(what)!;
const wait = (ms: number) => (clock += ms);
const press = async (el: HTMLElement) => {
  wait(1000);
  await act(async () => el.click());
};
const next = () => $<HTMLButtonElement>("footer .primary");

/** As the core does: as many slices as poses, if they come out whole. */
async function look(_: string, __: string, is: OwnNew): Promise<OwnPreview> {
  asked.push(is);
  const size = sizes[is.imagen];
  if (!size) throw { code: "tiles_image_empty", detail: "" };
  const [wide, height] = size;
  if (wide % is.posturas) throw { code: "tiles_strip", detail: `${wide * 16} / ${is.posturas}` };
  const width = wide / is.posturas;
  if (width > 16) throw { code: "tiles_image_big", detail: `${width * 16}×${height * 16}` };
  return { imagen: "data:vista", tira: is.posturas > 1 ? "data:tira" : null, width, height, cells: Array(width * height).fill(1), background: backed.includes(is.imagen), approx: 0, off: false, fits: is.posturas <= room, alone: false, full: 3 };
}

const open = (is?: OwnPiece) => act(async () => page.render(<OwnTilesWizard root="/p" map="Pueblo" state={state} piece={is && { id: "agua", is }} onClose={() => {}} onChanged={() => {}} onPaint={() => {}} />));
const say = (which: string) => press([...document.querySelectorAll<HTMLButtonElement>(".choice")].find((b) => b.textContent!.includes(t(which)))!);
const title = () => $(".wizard-body h3").textContent;

/** «Poner otra imagen en su lugar», with this one. */
async function another(name: string, is = water) {
  await open(is);
  await say("ownTiles.edit.do.image");
  await press(next());
  await choose(name);
}
async function choose(name: string) {
  const input = $<HTMLInputElement>("input[type=file]");
  Object.defineProperty(input, "files", { value: [new File([], name)], configurable: true });
  await act(async () => void input.dispatchEvent(new Event("change", { bubbles: true })));
}

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  clock = 0;
  asked = [];
  backed = [];
  room = 4;
  sizes = { [OLD]: [3, 1], "data:otra-agua.png": [3, 1], "data:casa.png": [2, 2], "data:arbol.png": [3, 3] };
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  vi.spyOn(api, "ownHappens").mockResolvedValue([]);
  vi.spyOn(api, "ownPreview").mockImplementation(look);
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  page = createRoot(root);
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

describe("otra imagen para una pieza que se mueve", () => {
  it("vale una que no trae sus posturas: es una sola, y se puede seguir", async () => {
    await another("casa.png");
    expect(asked.map((a) => a.posturas)).toEqual([3, 1]);
    expect($(".wizard-body .error")).toBeNull();
    expect($(".wizard-body").textContent).toContain(t("ownTiles.pick.size", { w: 2, h: 2 }));
    expect(next().disabled).toBe(false);
  });

  it("no parte en trozos una quieta que casualmente se puede partir", async () => {
    await another("arbol.png");
    expect($(".wizard-body").textContent).toContain(t("ownTiles.pick.size", { w: 3, h: 3 }));
    expect(next().disabled).toBe(false);
  });

  it("si trae las mismas, se sigue moviendo", async () => {
    await another("otra-agua.png");
    expect(asked.map((a) => a.posturas)).toEqual([3]);
    expect($(".wizard-body").textContent).toContain(t("ownTiles.pick.sizeOne", { w: 1, h: 1 }));
    expect(next().disabled).toBe(false);
  });

  it("si lo que está mal es la imagen, lo dice", async () => {
    await another("vacia.png");
    expect($(".wizard-body .error").textContent).toContain(t("errors.tiles_image_empty"));
  });

  it("la que no vale no quita la que se acababa de elegir, y otra con sus posturas sí la cambia", async () => {
    // Seis casillas de ancho y tres posturas: entera, la tira no cabría como una sola.
    sizes = { "data:mar.png": [18, 1], "data:mar2.png": [18, 1] };
    await another("mar.png", { ...water, width: 6, walk: [0, 0, 0, 0, 0, 0], imagen: "data:mar.png" });
    await choose("vacia.png");
    expect($(".wizard-body .error").textContent).toContain(t("errors.tiles_image_empty"));
    expect($("[data-picked]").textContent).toBe("mar.png");
    expect(next().disabled).toBe(false);
    await choose("mar2.png");
    expect($(".wizard-body .error")).toBeNull();
    expect($("[data-picked]").textContent).toBe("mar2.png");
    expect([asked.at(-1)!.imagen, asked.at(-1)!.posturas]).toEqual(["data:mar2.png", 3]);
  });
});

describe("«¿Se mueve?» en una pieza nueva", () => {
  const back = () => $<HTMLButtonElement>("footer .ghost");
  /** With an image that has a background, up to that question. */
  const moves = async () => {
    sizes["data:molino.png"] = [2, 2];
    backed = ["data:molino.png"];
    await open();
    await choose("molino.png");
    await press(next());
    expect(title()).toBe(t("ownTiles.back.ask"));
    await press(next());
    expect(title()).toBe(t("ownMaps.moves.ask"));
  };

  it("si con otra postura ya no hay fondo por el que preguntar, no salta a la pregunta de después", async () => {
    await moves();
    sizes["data:molino.png+data:aspas.png"] = [4, 2];
    await say("ownMaps.moves.more");
    await choose("aspas.png");
    expect(asked.at(-1)!.posturas).toBe(2);
    expect([title(), $("#own-pace") !== null]).toEqual([t("ownMaps.moves.ask"), true]);
  });

  it("si las posturas no salen y se va atrás, se puede volver a cambiarlas", async () => {
    await moves();
    await say("ownMaps.moves.strip");
    await press([...document.querySelectorAll<HTMLButtonElement>("#own-poses button")][1]);
    expect($(".wizard-body .error").textContent).toContain(t("errors.tiles_strip"));
    expect(next().disabled).toBe(true);
    await press(back());
    await press(back());
    expect(title()).toBe(t("ownTiles.pick.ask"));
    for (let i = 0; i < 2; i++) {
      expect(next().disabled).toBe(false);
      await press(next());
    }
    expect([title(), next().disabled]).toEqual([t("ownMaps.moves.ask"), true]);
    await say("ownMaps.moves.still");
    expect(next().disabled).toBe(false);
  });

  it("y si lo que pasa es que no caben, lo dice ahí", async () => {
    room = 1;
    await moves();
    await say("ownMaps.moves.strip");
    expect($(".wizard-body .banner.error").textContent).toBe(t("ownTiles.pick.noRoom"));
    expect(next().disabled).toBe(true);
    await press(back());
    await press(back());
    await press(next());
    await press(next());
    expect([title(), next().disabled]).toEqual([t("ownMaps.moves.ask"), true]);
  });
});

describe("cambiar de idea en una pieza", () => {
  const back = () => $<HTMLButtonElement>("footer .ghost");
  const marked = () => [...document.querySelectorAll<HTMLButtonElement>(".own-cell.is-press")].map((b) => b.querySelector(".own-mark") !== null);
  /** Four squares in a row, with the grass on the third one. */
  const grass = async () => {
    sizes["data:prado.png"] = [4, 1];
    vi.mocked(api.ownHappens).mockResolvedValue([{ id: "hierba", grupo: "suelo", paso: 1, fijo: true }]);
    await open();
    await choose("prado.png");
    await press(next());
    await press(next());
    expect(title()).toBe(t("ownMaps.does.ask"));
    await say("ownMaps.does.yes");
    await press($("#own-things button"));
    await press(document.querySelectorAll<HTMLButtonElement>(".own-cell.is-press")[2]);
    expect(marked()).toEqual([false, false, true, false]);
  };

  it("«No» y otra vez «Sí» deja las casillas como estaban", async () => {
    await grass();
    await say("ownMaps.does.no");
    expect(marked()).toEqual([]);
    await say("ownMaps.does.yes");
    expect(marked()).toEqual([false, false, true, false]);
  });

  it("mirar cómo sería con posturas y volver a dejarla quieta, también", async () => {
    await grass();
    await press(back());
    await say("ownMaps.moves.strip");
    expect(asked.at(-1)!.posturas).toBe(2);
    await say("ownMaps.moves.still");
    await press(next());
    expect(marked()).toEqual([false, false, true, false]);
    // Another image has its own answers.
    await press(back());
    await press(back());
    sizes["data:lago.png"] = [4, 1];
    await choose("lago.png");
    await press(next());
    await press(next());
    await say("ownMaps.does.yes");
    await press($("#own-things button"));
    expect(marked()).toEqual([false, false, false, false]);
  });

  it("también si se sigue adelante y se vuelve", async () => {
    await grass();
    await say("ownMaps.does.no");
    await press(next());
    await press(back());
    await say("ownMaps.does.yes");
    expect(marked()).toEqual([false, false, true, false]);
  });

  /** «¿Pasa algo en ella?» of a piece there is, once it is another image; and the grass on that square, if it is said. */
  const does = async (square?: number) => {
    while (title() !== t("ownMaps.does.ask")) await press(next());
    if (square === undefined) return;
    await say("ownMaps.does.yes");
    await press($("#own-things button"));
    // With one square there is nothing to press.
    await press(document.querySelectorAll<HTMLButtonElement>(".own-cell.is-press")[square]);
  };
  const things = () => [...document.querySelectorAll(".own-cell")].map((c) => c.querySelector(".own-mark") !== null);

  it("lo marcado en una imagen no aparece en otra que con posturas es del mismo tamaño", async () => {
    vi.mocked(api.ownHappens).mockResolvedValue([{ id: "hierba", grupo: "suelo", paso: 1, fijo: true }]);
    sizes = { ...sizes, "data:cuatro.png": [4, 1], "data:ocho.png": [8, 1] };
    await another("cuatro.png", { ...water, posturas: 1 });
    await does(2);
    expect(things()).toEqual([false, false, true, false]);
    await press(back());
    await press(back());
    await choose("ocho.png");
    await press(next());
    await say("ownMaps.moves.strip");
    await does();
    expect(things()).toEqual([false, false, false, false]);
  });

  it("ni en la imagen que la pieza ya tenía", async () => {
    vi.mocked(api.ownHappens).mockResolvedValue([{ id: "hierba", grupo: "suelo", paso: 1, fijo: true }]);
    sizes = { "data:agua.png": [4, 1], "data:cuatro.png": [4, 1] };
    await another("cuatro.png", { ...water, width: 2, walk: [0, 0], posturas: 2 });
    await press(next());
    await say("ownMaps.moves.still");
    await does(2);
    await press(back());
    await say("ownMaps.moves.strip");
    while (title() !== t("ownTiles.edit.ask")) await press(back());
    await say("ownTiles.edit.do.look");
    await press(next());
    await say("ownMaps.moves.still");
    await does();
    expect(things()).toEqual([false, false, false, false]);
  });

  it("probar una imagen de otro tamaño y poner después la buena no borra lo que la pieza ya hacía", async () => {
    vi.mocked(api.ownHappens).mockResolvedValue([{ id: "hierba", grupo: "suelo", paso: 1, fijo: true }]);
    await another("casa.png", { ...water, posturas: 1, hace: ["hierba"] });
    sizes["data:hierba.png"] = [1, 1];
    await choose("hierba.png");
    await does();
    expect(things()).toEqual([true]);
  });
});
