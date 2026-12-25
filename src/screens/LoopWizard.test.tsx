// @vitest-environment jsdom
// «Una cosa que se mueve» and «Ponerla en un mapa», pressed as a person does, over the stand-in for the core.
import { act, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type DrawingsView, type GameData, type MapEntry } from "../lib/api";
import type { Npc } from "../scene/model";
import { beatsOf } from "../lib/loops";
import { drawsHere } from "../lib/seenPng";
import { t } from "../i18n";
import LoopWizard from "./LoopWizard";
import PlaceLoop from "./PlaceLoop";

const ask = vi.hoisted(() => ({ said: [] as string[], yes: true }));
vi.mock("../lib/ask", () => ({
  confirmAsk: async (text: string) => {
    ask.said.push(text);
    return ask.yes;
  },
}));

const ROOT = "/home/ana/forge-proyectos/mi-aventura-en-hoenn";
const nothing = () => {};
let page: Root;
let data: GameData;
let view: DrawingsView;

const wait = (ms = 0) => act(async () => void (await new Promise((done) => setTimeout(done, ms))));
const find = <T extends HTMLElement = HTMLButtonElement>(what: string): T => {
  const it = [...document.querySelectorAll<T>(what)].pop();
  if (!it) throw new Error(`no está ${what} en ${document.body.textContent}`);
  return it;
};
const until = async (there: () => unknown) => {
  for (let i = 0; !there() && i < 100; i++) await wait(20);
  expect(there()).toBeTruthy();
};
const press = async (what: string) => {
  expect(find(what).disabled, what).toBe(false);
  await act(async () => find(what).click());
  await wait();
};
const next = "footer .primary";
const back = async () => {
  await act(async () => [...document.querySelectorAll<HTMLButtonElement>("footer button")].find((b) => b.textContent === t("wizard.back"))!.click());
  await wait();
};
const show = (what: ReactNode) => act(async () => page.render(what));
async function paint(x: number, y: number) {
  await until(() => document.querySelector(".pixels-sheet"));
  await press(".pixels-colours button:nth-child(3)");
  for (const what of ["pointerdown", "pointerup"]) await act(async () => void find(".pixels-sheet").dispatchEvent(new MouseEvent(what, { bubbles: true, button: 0, clientX: x, clientY: y })));
}
const type = (what: string, text: string) =>
  act(async () => {
    const box = find<HTMLInputElement>(what);
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(box, text);
    box.dispatchEvent(new Event("input", { bubbles: true }));
  });

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  let now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => (now += 1000));
  [ask.said, ask.yes] = [[], true];
  drawsHere();
  // Nothing has a size here.
  HTMLElement.prototype.scrollTo = () => {};
  [data, view] = await Promise.all([api.gameData(ROOT), api.readDrawings(ROOT)]);
  page = createRoot(document.body.appendChild(document.createElement("div")));
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.replaceChildren();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("una cosa que se mueve", () => {
  const open = () => show(<LoopWizard root={ROOT} data={data} view={view} pictures={{}} onClose={nothing} onSaved={nothing} />);

  it("con otro tamaño y menos dibujos pregunta antes de perder lo dibujado, y el ritmo es el de los que quedan", async () => {
    const made = vi.spyOn(api, "newThing");
    await open();
    await press('[data-pick=""]');
    await press(next);
    await press("[data-size=t16x16]");
    await press(next);
    await press("[data-count='8']");
    await press(next);
    await paint(3, 3);
    await back();
    await back();
    await press("[data-size=t32x32]");
    await press(next);
    await press("[data-count='2']");
    ask.yes = false;
    await press(next);
    expect(ask.said).toEqual([t("drawWizard.otherAsk")]);
    expect(document.querySelector("[data-count]")).toBeTruthy();
    ask.yes = true;
    await press(next);
    await paint(5, 5);
    await press(next);
    await press("[data-speed=slow]");
    await press(next);
    await type("#draw-name", "Farol");
    await press(next);
    const [, name, sheet, beats] = made.mock.lastCall!;
    expect([name, sheet.width, sheet.poses.length, beats]).toEqual(["Farol", 32, 2, beatsOf(2, { order: "round", ticks: 20, rest: 0 })]);
  });

  it("cambiar cuántos dibujos tiene, sin haber dibujado nada, no pregunta nada", async () => {
    await open();
    await press('[data-pick=""]');
    await press(next);
    await press(next);
    await press(next);
    await until(() => document.querySelector(".pixels-sheet"));
    await back();
    await press("[data-count='6']");
    await press(next);
    await back();
    await back();
    await press("[data-size=t64x64]");
    await press(next);
    await press(next);
    await until(() => document.querySelectorAll(".pixels-poses > button, .pixels-poses button").length >= 6);
    expect(ask.said).toEqual([]);
  });
});

describe("ponerla en un mapa", () => {
  let maps: MapEntry[];
  let thing: { id: string };
  beforeEach(async () => {
    const { sheet } = await api.startThing(ROOT, null, [16, 16]);
    thing = (await api.newThing(ROOT, "Veleta", { ...sheet, poses: ["1".repeat(256), "2".repeat(256)] }, beatsOf(2, { order: "round", ticks: 10, rest: 0 }))) as { id: string };
    view = await api.readDrawings(ROOT);
    maps = await api.listMaps(ROOT);
  });
  const there = (npcs: Npc[]) => {
    const kept = { npcs };
    vi.spyOn(api, "readScenes").mockImplementation(async () => structuredClone(kept) as never);
    return vi.spyOn(api, "saveScenes").mockResolvedValue(undefined as never);
  };
  const veleta = (): Npc => ({ id: "veleta", name: "Veleta", sprite: thing.id, x: 5, y: 5, movement: "look_around" as Npc["movement"], facing: "left", face_player: false, does: { kind: "say", texts: ["Señala al norte."] }, scene: [] });

  it("lo que no se pregunta se queda como estaba, y pedir otra cosa no borra su texto", async () => {
    const saved = there([veleta()]);
    const more = vi.fn();
    await show(<PlaceLoop root={ROOT} mine={view.mine} looks={{}} pictures={{}} maps={maps} map={maps[0].name} editing={veleta()} onClose={nothing} onSaved={nothing} onMore={more} />);
    for (let i = 0; i < 4 && !document.querySelector("[data-says]"); i++) {
      await until(() => !find(next).disabled);
      await press(next);
    }
    await press("[data-says=more]");
    await press(next);
    expect(saved.mock.lastCall![2].npcs).toEqual([veleta()]);
    await until(() => more.mock.calls.length);
  });

  it("en una casilla de la que hay algo que decir, la enseña y lo dice", async () => {
    there([]);
    const seen = await api.viewMap(ROOT, maps[0].name);
    const wall = seen.walk.findIndex((w) => w >> 4 !== 0);
    const at = { x: wall % seen.width, y: Math.floor(wall / seen.width) };
    const place = (doubt: boolean) => show(<PlaceLoop key={String(doubt)} root={ROOT} mine={view.mine} looks={{}} pictures={{}} maps={maps} map={maps[0].name} sprite={thing.id} at={at} doubt={doubt} onClose={nothing} onSaved={nothing} onMore={nothing} />);
    await place(true);
    await until(() => document.body.textContent!.includes(t("loop.place.spotWall")));
    await place(false);
    await until(() => document.querySelector("[data-says]"));
  });
});
