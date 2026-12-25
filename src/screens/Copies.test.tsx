// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type ChangedThing, type ProjectCopy } from "../lib/api";
import Copies from "./Copies";

const copy = (id: string, more: Partial<ProjectCopy> = {}): ProjectCopy => ({ id, at: 1_000_000, name: `Copia ${id}`, why: "asked", about: null, to: null, forge: "0.1.0", same: false, touched: [], ...more });
const gone = (name: string): ChangedThing[] => [{ kind: "story", place: null, new: [name], changed: [], gone: [] }];

let page: Root;
let clock = 0;

/** What is asked for is done when the test says. */
function later<T>() {
  let give!: (v: T) => void;
  let fail!: (e: unknown) => void;
  const answer = new Promise<T>((yes, no) => ([give, fail] = [yes, no]));
  return { answer, give: (v: T) => act(async () => give(v)), fail: (e: unknown) => act(async () => fail(e)) };
}
const $ = <E extends HTMLElement>(what: string) => document.querySelector<E>(what)!;
const press = (el: HTMLElement) => act(async () => el.click());
const wait = (ms: number) => (clock += ms);
/** «Atrás»: always the first one of the bottom. */
const goBack = () => press($("footer button"));

async function open(copies: ProjectCopy[]) {
  vi.spyOn(api, "copies").mockResolvedValue({ copies, last: 30, problem: null });
  await act(async () => page.render(<Copies root="/p" building={false} flush={async () => {}} onClose={() => {}} onTake={() => {}} />));
  wait(1000);
}

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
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

describe("la ventana de las copias", () => {
  it("no toma por un sí el segundo clic de uno doble", async () => {
    vi.spyOn(api, "copyChanges").mockResolvedValue([]);
    const goes = vi.spyOn(api, "goBack").mockResolvedValue({ files: 0, saved: null });
    await open([copy("a")]);
    await press($("[data-copy=a]"));
    wait(1000);
    await press($("#copy-back"));
    // The question has just come, and the button that says yes is where the other one was.
    wait(120);
    await press($("#copy-back-sure"));
    expect(goes).not.toHaveBeenCalled();
    wait(1000);
    await press($("#copy-back-sure"));
    expect(goes).toHaveBeenCalledWith("/p", "a");
  });

  it("deja guardar con Intro en el nombre", async () => {
    const saves = vi.spyOn(api, "saveCopy").mockResolvedValue(copy("b"));
    await open([]);
    await press($("#copy-new"));
    wait(1000);
    const box = $<HTMLInputElement>(".wizard-body input");
    const enter = () => act(async () => void box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })));
    // Without a name there is nothing to save yet.
    await enter();
    expect(saves).not.toHaveBeenCalled();
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(box, "Antes del gimnasio");
      box.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await enter();
    expect(saves).toHaveBeenCalledWith("/p", "Antes del gimnasio");
  });

  it("no enseña bajo una copia lo que ha cambiado desde otra", async () => {
    const asked = { a: later<ChangedThing[]>(), b: later<ChangedThing[]>(), c: later<ChangedThing[]>() };
    vi.spyOn(api, "copyChanges").mockImplementation((_, id) => asked[id as keyof typeof asked].answer);
    await open([copy("a"), copy("b"), copy("c")]);
    const see = async (id: string) => {
      await press($(`[data-copy=${id}]`));
      wait(1000);
    };
    await see("a");
    await goBack();
    wait(1000);
    await see("b");
    await asked.a.give(gone("Uno"));
    expect($(".wizard-body").textContent).not.toContain("Uno");
    await asked.b.give(gone("Dos"));
    expect($(".copy-changes").textContent).toContain("Dos");
    // Nor what went wrong with one that was left: not under another one, nor in the list.
    await goBack();
    wait(1000);
    await see("c");
    await goBack();
    await asked.c.fail({ code: "copies_gone", detail: "" });
    expect($(".wizard-body .error")).toBeNull();
  });
});
