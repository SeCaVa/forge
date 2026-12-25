// @vitest-environment jsdom
// «Pokémon nuevo» con un dibujo de la persona: lo que ya había elegido no se pierde por probar otro.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { api, type GameData, type MonKit, type MonModel, type MonShown, type Monster, type MonsView } from "../lib/api";
import PokemonWizard from "./PokemonWizard";

vi.mock("../lib/image", async (real) => ({ ...(await real<typeof import("../lib/image")>()), asPng: async (file: File) => `data:${file.name}` }));

const shown = (front: string): MonShown => ({ seen: { front, back: "data:detras", shiny: "data:raro", icon: "data:icono" }, tints: [], notes: { smaller: false, fewer_colours: false, solid: false } });
const model: MonModel = { types: ["TYPE_GRASS"], stats: [40, 45, 35, 65, 55, 70], abilities: ["A", "ABILITY_NONE", "ABILITY_NONE"], moves: [], dex: { category: "Geco", height: 5, weight: 50, text: "Trepa." }, evolves: [] };
const mon: Monster = { id: "BICHO", slot: 0, name: "Bicho", base: "SPECIES_TREECKO", look: { kind: "same" } };
const data = { species: [{ id: "SPECIES_TREECKO", name: "Treecko" }], items: [], music: [], sprites: [] } as unknown as GameData;
const kit: MonKit = { available: true, bases: ["SPECIES_TREECKO"], types: [], moves: [], abilities: [], stones: [] };

let page: Root;
let clock = 0;
const $ = <E extends HTMLElement = HTMLButtonElement>(what: string) => document.querySelector<E>(what)!;
const press = async (el: HTMLElement) => {
  clock += 1000;
  await act(async () => el.click());
};
const next = () => $("footer .primary");
const back = () => press($("footer .ghost"));
const title = () => $(".wizard-body h3").textContent;
const picked = () => $("[data-picked]").textContent;
const choose = async (name: string) => {
  const input = $<HTMLInputElement>("input[type=file]");
  Object.defineProperty(input, "files", { value: [new File([], name)], configurable: true });
  await act(async () => void input.dispatchEvent(new Event("change", { bubbles: true })));
};
/** Up to the question that asks this. */
const upTo = async (question: string) => {
  for (let i = 0; i < 100 && title() !== question; i++) {
    if (!next().disabled) await press(next());
    // The name is looked at a moment after it is written.
    await act(async () => void (await new Promise((done) => setTimeout(done, 20))));
  }
  expect(title()).toBe(question);
};

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  vi.spyOn(api, "textPreview").mockResolvedValue({ bad_char: null } as never);
  vi.spyOn(api, "monKit").mockResolvedValue(kit);
  vi.spyOn(api, "monModel").mockResolvedValue({ model, shown: shown("data:treecko") });
  vi.spyOn(api, "monPreview").mockImplementation(async (_, __, front, behind) => {
    if ([front, behind].includes("data:vacia.png")) throw { code: "pokemon_art_empty", detail: "" };
    return shown(front!);
  });
  const place = document.createElement("div");
  document.body.append(place);
  page = createRoot(place);
  await act(async () => page.render(<PokemonWizard root="/p" data={data} mons={{ faces: {}, pokemon: [mon] } as unknown as MonsView} editing={mon} cry={null} cries={false} onClose={() => {}} onSaved={() => {}} onDraw={() => {}} />));
  await upTo(t("monWizard.look.ask"));
  await press($("[data-look=own]"));
  await press(next());
  await choose("bicho.png");
});
afterEach(async () => {
  await act(async () => page.unmount());
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

describe("un Pokémon con un dibujo de la persona", () => {
  it("un dibujo que el juego no puede usar no quita el que había, ni por delante ni por detrás", async () => {
    expect([picked(), next().disabled]).toEqual(["bicho.png", false]);
    await choose("vacia.png");
    expect($(".wizard-body .error").textContent).toContain(t("errors.pokemon_art_empty"));
    expect([picked(), next().disabled]).toEqual(["bicho.png", false]);
    expect($<HTMLImageElement>(".mon-faces img").src).toBe("data:bicho.png");

    await press(next());
    await press($("[data-behind=true]"));
    await choose("espalda.png");
    expect([picked(), next().disabled]).toEqual(["espalda.png", false]);
    await choose("vacia.png");
    expect($(".wizard-body .error").textContent).toContain(t("errors.pokemon_art_empty"));
    expect([picked(), next().disabled]).toEqual(["espalda.png", false]);
  });

  it("si falta el de detrás y se va atrás a poner otro por delante, se puede seguir", async () => {
    await press(next());
    await press($("[data-behind=true]"));
    expect(next().disabled).toBe(true);
    await back();
    await choose("otro.png");
    expect([picked(), next().disabled]).toEqual(["otro.png", false]);
    expect($<HTMLImageElement>(".mon-faces img").src).toBe("data:otro.png");
    await press(next());
    expect([title(), next().disabled]).toEqual([t("monWizard.behind.ask"), true]);
  });
});
