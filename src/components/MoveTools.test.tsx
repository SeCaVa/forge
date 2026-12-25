// @vitest-environment jsdom
// «Animar» and «Traer una animación», pressed as a person does: what they change, what they leave alone and how it goes back.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { onConsole, ROW, type Colour, type Drawing } from "../lib/pixels";
import { drawsHere } from "../lib/seenPng";
import { t } from "../i18n";
import type { Strip } from "./MoveTools";
import PixelEditor from "./PixelEditor";

const [W, H] = [16, 16];
const pose = (from: number) => Uint8Array.from({ length: W * H }, (_, i) => (i % W >= 4 && i % W < 12 && i >= from * W && i < 14 * W ? 1 + (i % 3) : 0));
const empty = () => new Uint8Array(W * H);
const drawing = (...poses: Uint8Array[]): Drawing => ({ width: W, height: H, poses, colours: Array.from({ length: ROW }, (_, n): Colour => onConsole([n * 16, n * 16, n * 16])), shiny: null, looks: [] });

let page: Root;
const seen = vi.fn<(d: Drawing) => void>();
const find = (what: string) => document.querySelector<HTMLButtonElement>(what);
const press = async (what: string | HTMLElement) => {
  const it = typeof what === "string" ? find(what)! : what;
  await act(async () => it.click());
};
const show = (d: Drawing, groups: string[], more: { strip?: Strip; onTimes?: (ms: number[], these: number[]) => void } = {}) =>
  act(async () => page.render(<PixelEditor drawing={d} onChange={seen} poses={d.poses.map((_, n) => `P${n}`)} groups={groups} {...more} />));
const key = (name: string, ctrlKey = false) => act(async () => void window.dispatchEvent(new KeyboardEvent("keydown", { key: name, ctrlKey })));
const last = () => seen.mock.lastCall![0];

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  drawsHere();
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  page = createRoot(root);
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.innerHTML = "";
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  seen.mockReset();
});

describe("que se mueva solo", () => {
  it("solo se ofrece en las posturas que van con otra", async () => {
    await show(drawing(pose(4), pose(5), pose(6)), ["front/", "front/", "back/"]);
    expect(find("#draw-animate")).not.toBeNull();
    // Nobody said how to put an image in them.
    expect(find("#draw-strip")).toBeNull();
    await press(document.querySelectorAll<HTMLElement>(".pixels-poses button")[2]);
    expect(find("#draw-animate")).toBeNull();
  });

  it("cambia las otras posturas de una vez, y «Deshacer» las devuelve de una vez", async () => {
    const d = drawing(pose(4), pose(5), pose(6), empty());
    await show(d, ["go/", "go/", "back/", "go/"]);
    await press("#draw-animate");
    expect(document.querySelectorAll("[data-effect]").length).toBe(10);
    expect(document.body.textContent).toContain(t("draw.animate.replaces"));
    expect(find("#animate-use")!.disabled).toBe(true);
    await press("[data-effect=bounce]");
    await press("#animate-use");
    expect(find(".animate-ask")).toBeNull();
    const [a, b, c, e] = last().poses;
    expect([a, c]).toEqual([d.poses[0], d.poses[2]]);
    expect(b).not.toEqual(d.poses[1]);
    expect(e.some((x) => x !== 0)).toBe(true);
    await key("z", true);
    expect(last().poses).toEqual(d.poses);
  });

  it("no avisa de nada si las otras están vacías, y sale de la primera que tenga algo", async () => {
    await show(drawing(empty(), pose(5)), ["go/", "go/"]);
    await press("#draw-animate");
    expect(document.body.textContent).not.toContain(t("draw.animate.replacesOne"));
    await press("[data-effect=shake]");
    await press("#animate-use");
    expect(last().poses[0]).toEqual(pose(5));
  });

  it("sin nada dibujado no se puede, y lo dice", async () => {
    await show(drawing(empty(), empty()), ["go/", "go/"]);
    expect(find("#draw-animate")!.disabled).toBe(true);
    expect(find("#draw-animate")!.title).toBe(t("draw.animate.openEmpty"));
  });

  it("con la ventana abierta las teclas no tocan el dibujo que hay detrás", async () => {
    // The sheet is in a window too, that waits under this one.
    const back = document.getElementById("root")!;
    back.className = "modal-back";
    await show(drawing(pose(4), pose(5)), ["go/", "go/"]);
    await key("a", true);
    await press("#draw-animate");
    expect(back.inert).toBe(true);
    await key("Delete");
    expect(seen).not.toHaveBeenCalled();
    await key("Escape");
    expect(find(".animate-ask")).toBeNull();
    await key("Delete");
    expect(last().poses[0]).toEqual(empty());
  });
});

describe("traer algo que se mueve", () => {
  /** A GIF of one point, with these times in hundredths of a second. */
  const gif = (...times: number[]) =>
    Uint8Array.from([...[..."GIF89a"].map((c) => c.charCodeAt(0)), 1, 0, 1, 0, 0x80, 0, 0, 200, 0, 0, 0, 0, 200, ...times.flatMap((t) => [0x21, 0xf9, 4, 0, t, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0]), 0x3b]);
  const bring = async (bytes: Uint8Array) => {
    const file = { name: "a.gif", slice: (a: number, b: number) => ({ arrayBuffer: async () => bytes.slice(a, b).buffer }) };
    const input = document.querySelector<HTMLInputElement>("#draw-strip-file")!;
    Object.defineProperty(input, "files", { value: [file], configurable: true });
    await act(async () => void input.dispatchEvent(new Event("change", { bubbles: true })));
    await act(async () => void (await new Promise((done) => setTimeout(done, 20))));
  };
  beforeEach(() => {
    vi.stubGlobal("ImageData", class {});
    vi.spyOn(HTMLCanvasElement.prototype, "toDataURL").mockReturnValue("data:image/png;base64,AAAA");
  });

  it("un GIF llena las posturas que van juntas, y dice cuánto se ve cada una", async () => {
    const d = drawing(pose(4), pose(6), pose(5));
    const made = { ...d, poses: [pose(8), d.poses[1], pose(9)] };
    const strip = vi.fn<Strip>(async () => ({ drawing: made, notes: ["Una nota"] }));
    const onTimes = vi.fn();
    await show(d, ["go/", "back/", "go/"], { strip, onTimes });
    await bring(gif(8, 12, 24, 6));
    expect(strip.mock.lastCall!.slice(1)).toEqual([[0, 2], "data:image/png;base64,AAAA"]);
    expect(document.body.textContent).toContain("Una nota");
    expect(document.body.textContent).toContain(t("draw.strip.tooMany", { n: 4, most: 2 }));
    expect(onTimes).not.toHaveBeenCalled();
    await press("#strip-use");
    expect(onTimes).toHaveBeenCalledWith([200, 300], [0, 2]);
    expect(last()).toBe(made);
    await key("z", true);
    expect(last()).toBe(d);
  });

  it("uno roto, o algo que el núcleo no quiere, se dice en la misma ventana y no cambia nada", async () => {
    const strip = vi.fn<Strip>(async () => Promise.reject({ code: "drawing_image_empty", detail: "" }));
    await show(drawing(pose(4), pose(5)), ["go/", "go/"], { strip });
    await bring(gif(8, 12).slice(0, 40));
    expect(document.body.textContent).toContain(t("errors.drawing_gif_bad"));
    expect(find("#strip-use")!.disabled).toBe(true);
    await key("Escape");
    await bring(gif(8, 12));
    expect(document.body.textContent).toContain(t("errors.drawing_image_empty"));
    expect(find("#strip-use")!.disabled).toBe(true);
    expect(seen).not.toHaveBeenCalled();
  });
});
