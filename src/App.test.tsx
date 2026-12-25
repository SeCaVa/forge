// @vitest-environment jsdom
// The whole app with the pretend project of the browser: what the sidebar and «Llévame allí» do with it.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { has, setLanguage, t } from "./i18n";
import { api } from "./lib/api";
import { openGuide, PLACES, type Going, type PartId, type Place } from "./lib/guide";
import { GROUPS, SECTION_ICON, sectionName, type Section } from "./lib/sections";
import type { Thing } from "./scene/model";

let page: Root;

const $ = <E extends HTMLElement>(what: string) => document.querySelector<E>(what)!;
const press = (el: HTMLElement) => act(async () => el.click());
/** Lets what was asked for arrive and be drawn, until what is expected is there. */
async function until(done: () => void) {
  const end = performance.now() + 4000;
  for (;;) {
    await act(() => new Promise((r) => setTimeout(r, 20)));
    try {
      return done();
    } catch (e) {
      if (performance.now() > end) throw e;
    }
  }
}
const at = (s: Section) => $(`[data-section="${s}"]`);
/** What the sidebar says is on screen. */
const here = () => [...document.querySelectorAll<HTMLElement>(".sidebar [aria-current=page]")].map((e) => e.dataset.section ?? e.id);
const title = () => $(".toolbar h1").textContent;
const panel = () => $("#map-menu-panel");
const key = (name: string, on: EventTarget = document.activeElement!) => act(async () => void on.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true })));

async function openProject() {
  await until(() => expect($("ul.recent button")).toBeTruthy());
  await press($("ul.recent button"));
  await until(() => expect(at("route")).toBeTruthy());
}
/** To the maps, with their list read. */
async function seeMaps() {
  await press(at("maps"));
  await until(() => expect($(".map")).toBeTruthy());
}
async function openMap() {
  await seeMaps();
  await press($(".map"));
  await until(() => expect($("#map-menu")).toBeTruthy());
}
/** The guide at one of its parts, over whatever is on screen. */
async function read(part: PartId) {
  await act(async () => openGuide(part));
  await until(() => expect($("#guide-search")).toBeTruthy());
}

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  // Nothing is laid out nor drawn here: all there is counts as seen, except what waits hidden.
  Object.defineProperty(HTMLElement.prototype, "offsetParent", {
    configurable: true,
    get(this: HTMLElement) {
      return this.closest("[hidden]") ? null : this.parentElement;
    },
  });
  HTMLElement.prototype.scrollIntoView = () => {};
  HTMLCanvasElement.prototype.getContext = () => null;
  HTMLCanvasElement.prototype.toDataURL = () => "data:,";
  setLanguage("es");
  const root = document.createElement("div");
  document.body.append(root);
  page = createRoot(root);
  await act(async () => page.render(<App />));
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

describe("el menú de la izquierda", () => {
  it("sin un proyecto tiene solo lo de Forge", async () => {
    await until(() => expect($("ul.recent")).toBeTruthy());
    expect([...document.querySelectorAll(".sidebar button")].map((b) => b.id)).toEqual(["nav-home", "nav-guide", "nav-settings", "nav-setup"]);
    expect(here()).toEqual(["nav-home"]);
  });

  it("lleva a cada parte del proyecto, y la barra de arriba la llama igual", async () => {
    await openProject();
    expect(here()).toEqual(["route"]);
    expect([...document.querySelectorAll(".nav-group h2")].map((h) => h.textContent)).toEqual(GROUPS.map((g) => t(`nav.groups.${g.id}`)));
    const all: Section[] = ["route", ...GROUPS.flatMap((g) => g.sections)];
    expect(new Set(all).size).toBe(Object.keys(SECTION_ICON).length);
    expect([...document.querySelectorAll<HTMLElement>("[data-section]")].map((e) => e.dataset.section)).toEqual(all);
    for (const s of [...all.slice(1), all[0]]) {
      await press(at(s));
      await until(() => expect(here()).toEqual([s]));
      expect(title()).toContain(sectionName(s));
    }
  });

  it("al entrar en una parte se vuelve a leer lo que enseña", async () => {
    await openProject();
    const story = vi.spyOn(api, "readStory");
    await press(at("story"));
    await until(() => expect(here()).toEqual(["story"]));
    expect(story).toHaveBeenCalledTimes(1);
  });

  it("desde la guía vuelve al proyecto, en la parte que se pulsa", async () => {
    await openProject();
    await press(at("mons"));
    await until(() => expect(here()).toEqual(["mons"]));
    await press($("#nav-guide"));
    expect(here()).toEqual(["nav-guide"]);
    expect(at("mons").classList).toContain("waits");
    expect($(".project").closest("[hidden]")).not.toBeNull();
    await press(at("sounds"));
    await until(() => expect(here()).toEqual(["sounds"]));
    expect($(".project").closest("[hidden]")).toBeNull();
    expect($("#guide-search")).toBeNull();
  });

  it("los ajustes se abren encima del proyecto, y «Mis juegos» lo cierra", async () => {
    await openProject();
    await press(at("drawings"));
    await until(() => expect(here()).toEqual(["drawings"]));
    await press($("#nav-settings"));
    await until(() => expect(here()).toEqual(["nav-settings"]));
    // The guide over them goes back to the project, as its button says.
    await press($("#nav-guide"));
    await press($("#guide-back"));
    expect(here()).toEqual(["drawings"]);
    await press($("#nav-home"));
    await until(() => expect(here()).toEqual(["nav-home"]));
    expect($(".project")).toBeNull();
    expect($("[data-section]")).toBeNull();
  });

  it("al cambiar de idioma, el proyecto se abre otra vez en el nuevo", async () => {
    await openProject();
    await press($("#nav-settings"));
    const again = vi.spyOn(api, "openProject");
    await act(async () => setLanguage("en"));
    await until(() => expect(again).toHaveBeenCalledTimes(1));
    expect(here()).toEqual(["nav-settings"]);
    await press(at("maps"));
    await until(() => expect(title()).toContain("Maps"));
  });
});

describe("«Este mapa»", () => {
  const TOOLS = ["door-open", "connect-open", "resize-open", "wild-open", "place-open", "base-open", "auto-add"];

  it("tiene lo que se hace con el mapa entero, cada cosa con su explicación", async () => {
    await openProject();
    await openMap();
    expect(panel()).toBeNull();
    await press($("#map-menu"));
    expect($("#map-menu").getAttribute("aria-expanded")).toBe("true");
    const rows = [...panel().querySelectorAll("button")];
    expect(rows.map((b) => b.id)).toEqual(TOOLS);
    for (const b of rows) expect(b.querySelector("small")!.textContent, b.id).not.toBe("");
  });

  it("se cierra con Escape, al pulsar fuera y al elegir, y el teclado no se pierde", async () => {
    await openProject();
    await openMap();
    await press($("#map-menu"));
    $("#map-menu").focus();
    await key("ArrowDown");
    expect(document.activeElement!.id).toBe(TOOLS[0]);
    await key("ArrowUp");
    expect(document.activeElement!.id).toBe(TOOLS.at(-1));
    await key("Escape");
    expect(panel()).toBeNull();
    expect(document.activeElement!.id).toBe("map-menu");

    await press($("#map-menu"));
    await act(async () => void panel().querySelector("button")!.dispatchEvent(new Event("pointerdown", { bubbles: true })));
    expect(panel()).not.toBeNull();
    await act(async () => void document.body.dispatchEvent(new Event("pointerdown", { bubbles: true })));
    expect(panel()).toBeNull();

    await press($("#map-menu"));
    await press($("#connect-open"));
    expect(panel()).toBeNull();
    await until(() => expect($(".modal")).toBeTruthy());
  });

  it("se cierra al salir de él con el tabulador", async () => {
    await openProject();
    await openMap();
    await press($("#map-menu"));
    await act(async () => panel().querySelector<HTMLButtonElement>("button:not(:disabled)")!.focus());
    expect(panel()).toBeTruthy();
    await act(async () => $("#build").focus());
    expect(panel()).toBeNull();
  });

  it("la lista de lo que ha puesto va plegada, y se abre sola si algo está mal", async () => {
    const sign = { id: "cartel", x: 3, y: 3, does: { kind: "sign", text: "Hola" } } as Thing;
    vi.spyOn(api, "readScenes").mockResolvedValue({ format: 1, npcs: [], autos: [], things: [sign] });
    await openProject();
    await openMap();
    await until(() => expect($("#map-made")).toBeTruthy());
    const list = () => $<HTMLDetailsElement>("#map-made");
    expect(list().open).toBe(false);
    expect(list().querySelector("summary")!.textContent).toContain(t("cosas.count.signsOne", { n: 1 }));
    const wrong = { map: $(".map.active").dataset.map!, npc: null, thing: sign.id, step: null, code: "empty", detail: "", stops: true };
    vi.spyOn(api, "build").mockResolvedValue({ ok: false, rom_path: null, diagnosis: null, issues: [wrong], maps: [], pokemon: [], wild: [], base: [] });
    await press($("#build"));
    await until(() => expect(list().open).toBe(true));
  });

  it("lo que todavía no se puede elegir dice por qué", async () => {
    // What the game has never gets to be read.
    vi.spyOn(api, "gameData").mockReturnValue(new Promise(() => {}));
    await openProject();
    await openMap();
    await press($("#map-menu"));
    for (const id of ["wild-open", "place-open", "base-open", "auto-add"]) {
      expect($<HTMLButtonElement>(`#${id}`).disabled, id).toBe(true);
      expect($(`#${id} small`).textContent, id).toBe(t("mapMenu.reading"));
    }
    expect($<HTMLButtonElement>("#door-open").disabled).toBe(false);
  });
});

describe("un juego que se está creando", () => {
  const bar = () => $("[role=progressbar]");
  beforeEach(() => void ((globalThis as { __mockPace?: number }).__mockPace = 0.4));
  afterEach(() => void delete (globalThis as { __mockPace?: number }).__mockPace);

  it("su barra sigue ahí al volver al proyecto, sin poder empezar otro, y dice cuándo ha terminado", async () => {
    await openProject();
    await press($("#build"));
    await until(() => expect(bar()).toBeTruthy());
    await press($("#nav-home"));
    await until(() => expect(bar()).toBeFalsy());
    await openProject();
    expect(bar()).toBeTruthy();
    for (const which of ["#play", "#build", "#export"]) expect($<HTMLButtonElement>(which).disabled, which).toBe(true);
    await until(() => expect($(".status").textContent).toContain(t("project.ended")));
    expect(bar()).toBeFalsy();
    for (const which of ["#play", "#build", "#export"]) expect($<HTMLButtonElement>(which).disabled, which).toBe(false);
  });
});

describe("«Llévame allí»", () => {
  /** Where each tool of «Este mapa» is told in the guide. */
  const inPanel = (Object.keys(PLACES) as Place[]).filter((p) => (PLACES[p] as Going & { map?: unknown }).map === "menu");

  /** Presses it in the guide. */
  const take = async (place: Place) => {
    await read("map");
    await press($(`[data-go="${place}"]`));
  };

  it("abre «Este mapa» y señala la fila", async () => {
    expect(inPanel.length).toBe(6);
    await openProject();
    await openMap();
    for (const place of inPanel) {
      await take(place);
      await until(() => expect($("#map-menu-panel .pointed"), place).toBeTruthy());
      expect(`#${$(".pointed").id}`).toBe(PLACES[place].point[0]);
      expect(document.activeElement).toBe($(".pointed"));
      expect(here()).toEqual(["maps"]);
    }
    // The ones that are always in sight leave it closed.
    await take("paint");
    await until(() => expect($("#paint-open.pointed")).toBeTruthy());
    expect(panel()).toBeNull();
  });

  it("sin un mapa abierto, abre uno de los suyos o señala dónde elegirlo", async () => {
    await openProject();
    await take("doors");
    await until(() => expect($("#map-find.pointed")).toBeTruthy());
    expect(panel()).toBeNull();
    await press($("#nav-home"));

    const maps = await act(() => api.listMaps("/p"));
    vi.spyOn(api, "listMaps").mockResolvedValue(maps.map((m, n) => ({ ...m, own: n === 0 })));
    await openProject();
    await seeMaps();
    await take("doors");
    await until(() => expect($("#door-open.pointed")).toBeTruthy());
    expect($(".map-name strong").dataset.map).toBe(maps[0].name);
  });
});

describe("«Mis juegos»", () => {
  const cards = () => [...document.querySelectorAll(".cards h2")].map((h) => h.textContent);

  it("empieza por seguir con el último juego o, si no hay ninguno, por hacer uno", async () => {
    await until(() => expect(cards()).toEqual([t("home.continue"), t("home.new")]));
    await act(async () => page.render(null));
    const settings = await act(() => api.readSettings());
    vi.spyOn(api, "readSettings").mockResolvedValue({ ...settings, recent: [] });
    await act(async () => page.render(<App />));
    await until(() => expect(cards()).toEqual([t("home.new"), t("home.recent")]));
  });
});

it("cada parte del proyecto tiene su nombre", () => {
  for (const s of Object.keys(SECTION_ICON)) expect(has(`nav.sections.${s}`), s).toBe(true);
});
