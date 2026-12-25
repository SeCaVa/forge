// @vitest-environment jsdom
// «¿Cómo se mueve?», pressed as a person does, over the stand-in for the core.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type GameData, type Moving } from "../lib/api";
import { QUIET } from "../lib/motion";
import MotionWizard from "./MotionWizard";

vi.mock("../lib/ask", () => ({ confirmAsk: async () => true }));

const ROOT = "/home/ana/forge-proyectos/mi-aventura-en-hoenn";
const [ONE, OTHER] = ["SPECIES_TREECKO", "SPECIES_MUDKIP"];
let root: Root;
let data: GameData;

const wait = (ms = 0) => act(async () => void (await new Promise((done) => setTimeout(done, ms))));
const find = <T extends HTMLElement = HTMLElement>(what: string): T => {
  const it = document.querySelector<T>(what);
  if (!it) throw new Error(`no está ${what} en ${document.body.textContent}`);
  return it;
};
const until = async (there: () => unknown) => {
  for (let i = 0; !there() && i < 100; i++) await wait(20);
  expect(there()).toBeTruthy();
};
const press = async (what: string) => {
  await until(() => !find<HTMLButtonElement>(what).disabled);
  await act(async () => find(what).click());
  await wait();
};
const next = () => press("footer .primary");
const show = async (species: string | null, told: Partial<Parameters<typeof MotionWizard>[0]> = {}) => {
  data = await api.gameData(ROOT);
  await act(async () => root.render(<MotionWizard root={ROOT} data={data} species={species} onClose={() => {}} onSaved={() => {}} onDraw={() => {}} {...told} />));
  await until(() => document.querySelector(".motion-seen"));
};

describe("cómo se mueve un Pokémon", () => {
  beforeEach(() => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    // Everybody takes their time to read a question.
    let now = 0;
    vi.spyOn(performance, "now").mockImplementation(() => (now += 1000));
    const box = document.body.appendChild(document.createElement("div"));
    root = createRoot(box);
  });
  afterEach(async () => {
    await act(async () => root.unmount());
    document.body.innerHTML = "";
    vi.restoreAllMocks();
  });

  it("se elige quién, cómo se turnan sus dibujos, qué hace, cuándo y por detrás, y se guarda solo lo cambiado", async () => {
    const saved: string[] = [];
    await show(null, { onSaved: (id) => saved.push(id) });
    expect(find<HTMLButtonElement>("footer .primary").disabled).toBe(true);
    await press(`[data-species="${ONE}"]`);
    await next();
    expect(find('[data-rhythm="first"]').getAttribute("aria-pressed")).toBe("true");
    await press('[data-rhythm="flutter"]');
    await press("#motion-mine");
    expect(document.querySelectorAll("[data-beat]")).toHaveLength(7);
    await press("#motion-longer");
    expect(document.querySelectorAll("[data-beat]")).toHaveLength(8);
    await next();
    await press('[data-group="sways"]');
    await press('[data-kind="spin"]');
    await press('[data-way="long"]');
    await next();
    await press('[data-wait="30"]');
    await next();
    await press('[data-behind="BACK_ANIM_GROW"]');
    await press("#motion-back");
    expect(find('[data-behind="BACK_ANIM_H_SHAKE"]').getAttribute("aria-pressed")).toBe("true");
    await next();
    await until(() => document.querySelector(".banner.ok"));
    const kept = await api.readMotion(ROOT, ONE);
    expect(kept.now).toMatchObject({ front: "ANIM_SPIN_LONG", wait: 30, back: "BACK_ANIM_H_SHAKE" });
    expect(kept.now.beats).toHaveLength(8);
    expect(saved).toEqual([ONE]);
    expect(Object.keys((await api.readGameMons(ROOT)).changed[ONE].motion ?? {}).sort()).toEqual(["beats", "front", "wait"]);
    // And another one from there, that is still as it came.
    await press("#motion-again");
    await press(`[data-species="${OTHER}"]`);
    await next();
    expect(find('[data-rhythm="first"]').getAttribute("aria-pressed")).toBe("true");
  });

  it("uno que se queda quieto no pregunta cuándo empieza", async () => {
    const said = vi.spyOn(api, "setMotion");
    await show(OTHER);
    await next();
    await press('[data-kind="quiet"]');
    await next();
    await press(`[data-behind="${QUIET}"]`);
    await next();
    await until(() => document.querySelector(".banner.ok"));
    expect(said.mock.calls[0][2]).toEqual({ front: QUIET, back: QUIET });
    await api.setMotion(ROOT, OTHER, {});
  });

  it("al que solo tiene un dibujo se le puede hacer otro, o seguir sin él", async () => {
    const first = await api.readMotion(ROOT, OTHER);
    const bare = { ...first.first, beats: [] };
    const answer: Moving = { ...first, now: bare, first: bare, two: false };
    vi.spyOn(api, "readMotion").mockResolvedValue(answer);
    const drawn: string[] = [];
    await show(OTHER, { onDraw: (id) => drawn.push(id) });
    await until(() => document.querySelector("#motion-second"));
    await press("#motion-second");
    expect(drawn).toEqual([OTHER]);
    await next();
    expect(document.querySelector('[data-kind="quiet"]')).toBeTruthy();
  });

  it("sin manera de darle otro dibujo, ni lo pregunta", async () => {
    const first = await api.readMotion(ROOT, OTHER);
    vi.spyOn(api, "readMotion").mockResolvedValue({ ...first, now: { ...first.now, beats: [] }, first: { ...first.first, beats: [] }, two: false, can: false });
    await show(OTHER);
    await until(() => document.querySelector('[data-kind="quiet"]'));
    expect(document.querySelector("[data-rhythm]")).toBeNull();
  });
});
