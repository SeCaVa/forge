// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { api, type WordsLook, type WordsView } from "../lib/api";
import WordsWizard from "./WordsWizard";

const view: WordsView = {
  words: { words: { pokedex: { one: "Cuaderno" } } },
  known: [{ kind: "pokedex", name: "Pokédex", feminine: true, letters: 7 }],
  spanish: true,
  title: "POKEMON EMER",
  most: 20,
  most_title: 12,
  available: true,
};
const NOTHING: WordsLook = { changed: 3, samples: [], wrapped: 0, issues: [], longer: 0, longest: [], shortened: [], signs: [] };

let page: Root;
let clock = 0;

/** Up to the last step, «así queda», with this answer of the core. */
async function looked(look: Partial<WordsLook>) {
  vi.spyOn(api, "lookWords").mockResolvedValue({ ...NOTHING, ...look });
  await act(async () => page.render(<WordsWizard root="/p" view={view} onClose={() => {}} onSaved={() => {}} />));
  for (let n = 0; n < 10 && vi.mocked(api.lookWords).mock.calls.length === 0; n++) {
    clock += 1000;
    await act(async () => document.querySelector<HTMLButtonElement>("footer .primary")!.click());
  }
}

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  vi.spyOn(Date, "now").mockImplementation(() => clock);
  document.body.innerHTML = "<div id='page'></div>";
  page = createRoot(document.getElementById("page")!);
});
afterEach(async () => {
  await act(async () => page.unmount());
  vi.restoreAllMocks();
});

describe("los letreros dibujados, en «así queda»", () => {
  const signs = Array.from({ length: 8 }, (_, n) => ({ before: `data:antes${n}`, after: `data:queda${n}` }));

  it("se ven unos pocos, como estaban y como quedan, y los demás si se piden", async () => {
    await looked({ signs });
    expect(document.body.textContent).toContain(t("mundo.words.look.signs"));
    const some = [...document.querySelectorAll(".mundo-signs")].map((list) => [...list.querySelectorAll("img")].map((i) => i.getAttribute("src")));
    expect(some.map((s) => s.length)).toEqual([12, 4]);
    expect(some[0].slice(0, 2)).toEqual(["data:antes0", "data:queda0"]);
    expect(document.querySelector("details summary")!.textContent).toBe(t("mundo.words.look.moreSigns", { n: 2 }));
  });

  it("si no cambia ninguno, no se habla de ellos", async () => {
    await looked({});
    expect(document.body.textContent).toContain(t("mundo.words.look.agree"));
    expect(document.body.textContent).not.toContain(t("mundo.words.look.signs"));
    expect(document.querySelector("img")).toBeNull();
  });
});
