// @vitest-environment jsdom
// The screens of the sound and of the movies, pressed as a person does, over the stand-in for the core.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type GameData, type Movie, type ShownMovie, type ShownScene, type SoundView } from "../lib/api";
import CryWizard from "./CryWizard";
import MovieWizard from "./MovieWizard";
import Sounds from "./Sounds";
import { t } from "../i18n";

const ask = vi.hoisted(() => ({ said: [] as string[], yes: true }));
vi.mock("../lib/ask", () => ({
  confirmAsk: async (text: string) => {
    ask.said.push(text);
    return ask.yes;
  },
}));
// Nothing is drawn here.
vi.mock("../components/MoviePlayer", () => ({ default: () => null, SceneThumb: () => null }));

const SCENE: ShownScene = {
  enter: 32, stay: 116, leave: 32, wait: false, enters: "black", leaves: "black", pictures: [""], width: 240, height: 160, left: 0, above: 0, every: 60,
  way: [[0, 0], [0, 0]], shake: 0, words: null, arrow: null, figure: null, bytes: 1000, took: [], fewer_colours: false, apart: false, hard_to_read: false, floor: 128, covered: false,
};
const VIEW: ShownMovie = { scenes: [], frames: 180, bytes: 1000, skip: true, white: false };

const ROOT = "/home/ana/forge-proyectos/mi-aventura-en-hoenn";
let root: Root;
let data: GameData;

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
const press = async (what: string | HTMLElement) => {
  await act(async () => (typeof what === "string" ? find(what) : what).click());
  await wait();
};
/** As React sees what a person types. */
const type = (what: string, text: string) =>
  act(async () => {
    const box = find<HTMLInputElement | HTMLTextAreaElement>(what);
    box.focus();
    const kind = box instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(kind.prototype, "value")!.set!.call(box, text);
    box.dispatchEvent(new Event("input", { bubbles: true }));
  });
const enter = async (what: string) => {
  await act(async () => void find(what).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })));
  await wait();
};
const next = () => press("footer .primary");
const back = () => press("footer .ghost");
const question = () => find(".wizard-body h3").textContent;

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  // Everybody takes their time to read a question.
  let now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => (now += 1000));
  [ask.said, ask.yes] = [[], true];
  data = await api.gameData(ROOT);
  const place = document.createElement("div");
  document.body.append(place);
  root = createRoot(place);
});
afterEach(async () => {
  await act(async () => root.unmount());
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

describe("los gritos", () => {
  // Drawn again when the screen asks for it, which can be while the test waits: one `act` inside another stops React.
  const draw = async () => {
    const view: SoundView = await api.readSound(ROOT);
    root.render(<Sounds root={ROOT} view={view} data={data} own={[]} kanto={false} onChanged={() => void draw()} />);
  };
  const show = async () => {
    await act(draw);
    await wait();
  };
  const buttons = (id: string) => find(`[data-cry-of="${id}"] .actions .ghost`);

  it("no se quita la grabación de alguien sin preguntar", async () => {
    const [one, other] = data.species;
    await api.saveCry(ROOT, one.id, { kind: "own" }, "data:audio/wav;base64,AAAA");
    await api.saveCry(ROOT, other.id, { kind: "other", species: one.id }, null);
    await show();
    ask.yes = false;
    await press(buttons(one.id));
    expect(ask.said).toEqual([t("sonido.cryBackAsk", { name: one.name })]);
    expect(Object.keys((await api.readSound(ROOT)).cries).sort()).toEqual([one.id, other.id].sort());
    ask.yes = true;
    await press(buttons(one.id));
    await until(() => !document.querySelector(`[data-cry-of="${one.id}"]`));
    expect(Object.keys((await api.readSound(ROOT)).cries)).toEqual([other.id]);
    // One that can be chosen again in a moment is not asked about.
    ask.said = [];
    await press(buttons(other.id));
    await until(() => !document.querySelector(`[data-cry-of="${other.id}"]`));
    expect(ask.said).toEqual([]);
    expect((await api.readSound(ROOT)).cries).toEqual({});
  });

  it("avisa de que la grabación se pierde al elegir otro grito", async () => {
    const one = data.species[0];
    await act(async () => root.render(<CryWizard root={ROOT} data={data} cries={{ [one.id]: { kind: "own", seconds: 1, bytes: 1 } }} own={[]} species={one.id} onClose={() => {}} onSaved={() => {}} />));
    const told = () => document.body.textContent?.includes(t("sonido.cry.lost"));
    expect(told()).toBe(false);
    await press('[data-cry="same"]');
    expect(told()).toBe(true);
    await press('[data-cry="own"]');
    expect(told()).toBe(false);
  });

  it("con Intro se elige el primero que sale al buscar, y no el de antes", async () => {
    const [first, second] = data.species.filter((s, _, all) => all.filter((o) => o.name.includes(s.name)).length === 1);
    await act(async () => root.render(<CryWizard root={ROOT} data={data} cries={{}} own={[]} species={null} onClose={() => {}} onSaved={() => {}} />));
    await press(`[data-species="${first.id}"]`);
    await type("#cry-search", second.name);
    await enter("#cry-search");
    expect(find(".pick-list .active").dataset.species).toBe(second.id);
    // The next one is «that is what I meant».
    await enter("#cry-search");
    expect(question()).toBe(t("sonido.cry.ask", { name: second.name }));
  });
});

describe("las películas", () => {
  const saved: Movie[] = [];
  const show = async () => {
    await act(async () => root.render(<MovieWizard root={ROOT} id={null} data={data} people={{}} onClose={() => {}} onSaved={(m) => saved.push(m)} />));
    await until(() => document.querySelector("#movie-name"));
    await type("#movie-name", "Final");
    await next();
  };
  // The stand-in draws on a canvas, and here there is none.
  beforeEach(() => void vi.spyOn(api, "movieView").mockImplementation(async (_, movie) => ({ ...VIEW, scenes: movie.scenes.map(() => SCENE) })));
  const scenes = () => [...document.querySelectorAll(".movie-scenes strong")].map((s) => s.textContent);

  it("el letrero dice lo último que se ha contestado", async () => {
    await show();
    await type("#movie-sign", "Estudio Pepito presenta");
    await next();
    expect(scenes()).toEqual(["«Estudio Pepito presenta»"]);
    await back();
    await type("#movie-sign", "Estudio PEPITA presenta");
    await next();
    expect(scenes()).toEqual(["«Estudio PEPITA presenta»"]);
    await back();
    await press('[data-answer="no"]');
    await next();
    expect(scenes()).toEqual([]);
    await back();
    await press('[data-answer="yes"]');
    await next();
    expect(scenes()).toEqual(["«Estudio PEPITA presenta»"]);
  });

  it("con el letrero de más no se sigue hasta que sobra una escena menos", async () => {
    await show();
    await next();
    const copy = () => press('[data-scene="0"] .movie-scene-tools button:nth-child(3)');
    for (let n = scenes().length; n < 12; n++) await copy();
    // The one of the sign goes, and with another in its place there is no room for the sign.
    await press('[data-scene="0"] .danger');
    await copy();
    expect(scenes()).toHaveLength(12);
    const told = () => document.body.textContent?.includes(t("errors.movie_scenes"));
    const stopped = () => find<HTMLButtonElement>("footer .primary").disabled;
    expect([told(), stopped()]).toEqual([false, false]);
    await back();
    await type("#movie-sign", "Estudio PEPITA presenta");
    await next();
    expect([scenes()[0], scenes().length, told(), stopped()]).toEqual(["«Estudio PEPITA presenta»", 13, true, true]);
    await press('[data-scene="12"] .danger');
    expect([told(), stopped()]).toEqual([false, false]);
  });

  it("los segundos de una escena se pueden borrar para escribir otros", async () => {
    await show();
    await next();
    await press(".movie-scene-open");
    const step = () => document.querySelector<HTMLElement>(".movie-scene")?.dataset.step;
    for (let at = step(); at !== "time"; at = step()) {
      await press(find(".movie-scene").closest(".modal")!.querySelector<HTMLElement>("footer .primary")!);
      await until(() => step() !== at);
    }
    const box = () => find<HTMLInputElement>("#movie-seconds");
    const chosen = (s: number) => find(`.movie-scene [data-answer="${s}"]`).getAttribute("aria-pressed");
    expect([box().value, chosen(3)]).toEqual(["3", "true"]);
    await type("#movie-seconds", "");
    expect(box().value).toBe("");
    await type("#movie-seconds", "8");
    expect([box().value, chosen(8)]).toEqual(["8", "true"]);
    // One that cannot be is left as it is typed, and put right on leaving the box.
    await type("#movie-seconds", "90");
    expect(box().value).toBe("90");
    await act(async () => box().blur());
    expect(box().value).toBe("60");
    // Left empty, there stays the one there was; and the buttons say it too.
    await type("#movie-seconds", "");
    await act(async () => box().blur());
    expect(box().value).toBe("60");
    await press('.movie-scene [data-answer="4"]');
    expect(box().value).toBe("4");
  });
});
