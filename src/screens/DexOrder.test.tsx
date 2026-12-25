// @vitest-environment jsdom
// «El orden de la Pokédex», pressed as a person does, over the stand-in for the core.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type DexKind, type GameData, type Monster, type MonsView } from "../lib/api";
import DexOrder from "./DexOrder";
import { t } from "../i18n";

const ask = vi.hoisted(() => ({ said: [] as string[], yes: true }));
vi.mock("../lib/ask", () => ({
  confirmAsk: async (text: string) => {
    ask.said.push(text);
    return ask.yes;
  },
}));

const ROOT = "/home/ana/forge-proyectos/mi-aventura-en-hoenn";
const [TREECKO, MUDKIP, TORCHIC, RALTS, OWN] = ["TREECKO", "MUDKIP", "TORCHIC", "RALTS", "FORGE_PEBBLIT"].map((id) => `SPECIES_${id}`);
let root: Root;
let data: GameData;
let mons: MonsView;

const wait = (ms = 0) => act(async () => void (await new Promise((done) => setTimeout(done, ms))));
const find = <T extends HTMLElement = HTMLElement>(what: string): T => {
  const it = document.querySelector<T>(what);
  if (!it) throw new Error(`no está ${what} en ${document.body.textContent}`);
  return it;
};
/** The stand-in takes its time to answer, as the core does. */
const until = async (there: () => unknown) => {
  for (let i = 0; !there() && i < 100; i++) await wait(20);
  expect(there()).toBeTruthy();
};
const press = async (what: string) => {
  await act(async () => find(what).click());
  await wait();
};
const type = async (what: string, text: string) => {
  await act(async () => {
    const box = find<HTMLInputElement>(what);
    box.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(box, text);
    box.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await act(async () => void find(what).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })));
};
const next = () => press("footer .primary");
const rows = () => [...document.querySelectorAll<HTMLElement>("[data-dex]")].map((row) => row.dataset.dex);
const line = () => find(".dex-order .lead").textContent;
const row = (id: string, what: string) => `[data-dex="${id}"] [data-what="${what}"]`;
const pointer = (where: EventTarget, kind: string, clientY = 0) => act(async () => void where.dispatchEvent(new MouseEvent(kind, { bubbles: true, cancelable: true, clientY })));

async function show() {
  [data, mons] = [await api.gameData(ROOT), await api.readMons(ROOT)];
  await act(async () => root.render(<DexOrder root={ROOT} data={data} mons={mons} />));
  await until(() => document.querySelector("#dex-order:not(:disabled)"));
}
const open = async (kind: DexKind) => {
  await press("#dex-order");
  await press(`[data-dex-kind="${kind}"]`);
  await next();
};

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  // Everybody takes their time to read a question.
  let now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => (now += 1000));
  // Nothing is drawn here.
  vi.spyOn(api, "monIcons").mockResolvedValue({});
  [ask.said, ask.yes] = [[], true];
  await api.saveDexOrder(ROOT, { kind: "game", list: [] });
  const place = document.createElement("div");
  document.body.append(place);
  root = createRoot(place);
});
afterEach(async () => {
  await act(async () => root.unmount());
  document.body.replaceChildren();
  for (const m of (await api.readMons(ROOT)).pokemon) await api.removeMon(ROOT, m.id);
  vi.restoreAllMocks();
});

describe("el orden de la Pokédex", () => {
  it("empieza por los de la aventura y se cambia con las flechas y con el número", async () => {
    await show();
    expect(line()).toBe(t("dexOrder.line.game"));
    await open("only");
    expect(rows()).toEqual([TREECKO, MUDKIP, TORCHIC]);
    expect(find<HTMLButtonElement>(row(TREECKO, "up")).disabled).toBe(true);
    expect(find<HTMLButtonElement>(row(TORCHIC, "down")).disabled).toBe(true);
    await press(row(TREECKO, "down"));
    expect(rows()).toEqual([MUDKIP, TREECKO, TORCHIC]);
    // The keyboard goes with the one that moves.
    expect(document.activeElement).toBe(find(row(TREECKO, "down")));
    await type(row(TORCHIC, "number"), "1");
    expect(rows()).toEqual([TORCHIC, MUDKIP, TREECKO]);
    // What is no number moves nobody, and the box says again the one it has.
    await type(row(MUDKIP, "number"), "nada");
    expect(rows()).toEqual([TORCHIC, MUDKIP, TREECKO]);
    // Its number is there to be typed over, not to be typed after.
    const box = find<HTMLInputElement>(row(MUDKIP, "number"));
    expect([document.activeElement, box.value, box.selectionStart, box.selectionEnd]).toEqual([box, "002", 0, 3]);
    await press(row(MUDKIP, "number"));
    expect(box.value).toBe("");
    await next();
    expect(find(".wizard-body").textContent).toContain(t("dexOrder.sumOnly", { n: 3 }));
    await next();
    await until(() => document.querySelector(".banner.ok"));
    expect((await api.readDexOrder(ROOT)).order).toEqual({ kind: "only", list: [TORCHIC, MUDKIP, TREECKO] });
    await press("footer .primary");
    expect(line()).toBe(t("dexOrder.line.only", { n: 3, list: "Torchic, Mudkip y Treecko" }));
  });

  it("el teclado no se pierde al ir del número a una flecha que ya no se puede pulsar", async () => {
    await show();
    await open("only");
    const box = find<HTMLInputElement>(row(TORCHIC, "number"));
    await act(async () => {
      box.focus();
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(box, "1");
      box.dispatchEvent(new Event("input", { bubbles: true }));
    });
    // As the Tab key does. The first one cannot go up.
    await act(async () => find(row(TORCHIC, "up")).focus());
    expect(rows()).toEqual([TORCHIC, TREECKO, MUDKIP]);
    expect(document.activeElement).toBe(find(row(TORCHIC, "number")));
  });

  it("avisa de los que salen y no están, y los añade", async () => {
    await show();
    await open("only");
    await press(row(MUDKIP, "out"));
    expect(rows()).toEqual([TREECKO, TORCHIC]);
    // The keyboard goes to the one that takes its place.
    expect(document.activeElement).toBe(find(row(TORCHIC, "out")));
    expect(find("#dex-order-left").textContent).toContain(t("dexOrder.forgotOne", { name: "Mudkip" }));
    // It does not stop anybody.
    await next();
    await next();
    await until(() => document.querySelector(".banner.ok"));
    await press("footer .primary");
    expect(find(".dex-order .warn-text").textContent).toContain(t("dexOrder.forgotOne", { name: "Mudkip" }));
    await press("#dex-order-add");
    await until(() => !document.querySelector(".dex-order .warn-text"));
    expect((await api.readDexOrder(ROOT)).order.list).toEqual([TREECKO, TORCHIC, MUDKIP]);
  });

  it("pone delante a los propios, que no se quitan, y a los del juego que se añadan", async () => {
    const plain = { id: "", slot: 0, name: "Pebblit", base: TREECKO, look: { kind: "same" } } as unknown as Monster;
    await api.saveMon(ROOT, plain, null, null);
    await show();
    expect(line()).toBe(t("dexOrder.line.gameOwn"));
    await open("mine_first");
    expect(rows()).toEqual([OWN]);
    expect(document.querySelector(row(OWN, "out"))).toBeNull();
    await press("#dex-order-pick");
    await act(async () => [...document.querySelectorAll<HTMLElement>(".modal.picker button")].find((b) => b.textContent?.includes("Ralts"))!.click());
    expect(rows()).toEqual([OWN, RALTS]);
    // Its number is ready to be typed over.
    expect(document.activeElement).toBe(find(row(RALTS, "number")));
    await type(row(RALTS, "number"), "1");
    expect(rows()).toEqual([RALTS, OWN]);
    expect(find(".wizard-body").textContent).toContain(t("dexOrder.behind", { n: 5 }));
    await press("#dex-order-again");
    expect(rows()).toEqual([OWN, RALTS]);
  });

  it("sin nadie en la lista no se sigue, y dice qué falta", async () => {
    await show();
    await press("#dex-order");
    expect(find('[data-dex-kind="mine_first"]').textContent).toContain(t("dexOrder.help.mine_firstAlone"));
    expect(find('[data-dex-kind="only"]').textContent).toContain(t("dexOrder.help.onlyAlone"));
    await press('[data-dex-kind="mine_first"]');
    await next();
    expect(find(".wizard-body").textContent).toContain(t("dexOrder.empty"));
    expect(find<HTMLButtonElement>("footer .primary").disabled).toBe(true);
    await press("footer .ghost");
    await press('[data-dex-kind="only"]');
    await next();
    for (const id of [TREECKO, MUDKIP, TORCHIC]) await press(row(id, "out"));
    expect(find(".wizard-body").textContent).toContain(t("dexOrder.emptyOnly"));
    expect(find<HTMLButtonElement>("footer .primary").disabled).toBe(true);
    expect(document.activeElement).toBe(find("#dex-order-pick"));
  });

  it("se arrastra, y no se pierde al cerrar sin preguntar", async () => {
    await show();
    await open("only");
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const at = this.dataset.dex ? rows().indexOf(this.dataset.dex) : -1;
      return (at < 0 ? { top: 0, bottom: 1000 } : { top: 100 + at * 40, bottom: 140 + at * 40 }) as DOMRect;
    });
    await pointer(find(`[data-dex="${TREECKO}"] .grip`), "pointerdown", 110);
    await pointer(window, "pointermove", 190);
    expect(rows()).toEqual([MUDKIP, TORCHIC, TREECKO]);
    await pointer(window, "pointermove", 150);
    expect(rows()).toEqual([MUDKIP, TREECKO, TORCHIC]);
    await pointer(window, "pointerup", 150);
    await pointer(window, "pointermove", 110);
    expect(rows()).toEqual([MUDKIP, TREECKO, TORCHIC]);
    ask.yes = false;
    await press(".modal header .ghost");
    expect(ask.said).toEqual([t("wizard.leaveAsk")]);
    expect(rows().length).toBe(3);
  });

  it("como el juego original no pregunta nada más", async () => {
    await api.saveDexOrder(ROOT, { kind: "only", list: [RALTS] });
    await show();
    expect(line()).toBe(t("dexOrder.line.onlyOne", { list: "Ralts" }));
    await open("game");
    expect(find(".wizard-body h3").textContent).toBe(t("dexOrder.summary"));
    await next();
    await until(() => document.querySelector(".banner.ok"));
    expect((await api.readDexOrder(ROOT)).order).toEqual({ kind: "game", list: [] });
  });
});
