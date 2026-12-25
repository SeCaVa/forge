import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { sharedText } from "../components/BaseTalk";
import { insteadOf, sceneText, stanceText } from "../screens/BaseWizard";
import { anyChanged, anyLeft, changedParts, changedTexts, merged, missing, partBack, short, trainerHint, whenText, type BaseLine, type BasePerson, type BasePlace, type BaseTrainer } from "./base";
import { confirmAsk } from "./ask";

vi.mock("./ask", () => ({ confirmAsk: vi.fn() }));

const line = (id: string, changed = false): BaseLine => ({
  id,
  when: [],
  text: { now: "hola", original: "hola", changed, tags: [], word: false },
  here: 1,
  maps: [],
});

const person = (more: Partial<BasePerson> = {}): BasePerson => ({
  n: 1,
  kind: "person",
  sprite: "a",
  x: 3,
  y: 4,
  way: "still",
  facing: "down",
  original: { sprite: "a", x: 3, y: 4, way: "still", facing: "down" },
  change: {},
  instead: null,
  movable: true,
  uses: [],
  says: [],
  fights: [],
  gives: [],
  ...more,
});

const place = (more: Partial<BasePlace> = {}): BasePlace => ({ map: "M", same: [], people: [], signs: [], scenes: [], ...more });

describe("lo que se cambia de alguien del juego", () => {
  it("lo que queda como en el juego no se guarda", () => {
    const p = person({ change: { sprite: "b", gone: false } });
    expect(merged(p, { sprite: "a" })).toBeNull();
    expect(merged(p, { at: { x: 3, y: 4 } })).toEqual({ sprite: "b" });
    expect(merged(p, { at: { x: 5, y: 4 } })).toEqual({ sprite: "b", at: { x: 5, y: 4 } });
  });

  it("hacia dónde mira solo cuenta si se queda quieto", () => {
    const p = person();
    expect(merged(p, { way: "still", facing: "down" })).toBeNull();
    expect(merged(p, { way: "still", facing: "up" })).toEqual({ way: "still", facing: "up" });
    const walks = person({ original: { sprite: "a", x: 3, y: 4, way: "wander", facing: "down" } });
    expect(merged(walks, { way: "wander", facing: "up" })).toBeNull();
    expect(merged(walks, { way: "still", facing: "down" })).toEqual({ way: "still", facing: "down" });
  });

  it("quien se mueve a su manera puede quedarse quieto y volver", () => {
    const own = person({ way: null, original: { sprite: "a", x: 3, y: 4, way: null, facing: "down" } });
    const change = merged(own, { way: "still", facing: "down" });
    expect(change).toEqual({ way: "still", facing: "down" });
    expect(merged({ ...own, change: change! }, { way: undefined, facing: undefined })).toBeNull();
  });

  it("dice cómo está", () => {
    expect(stanceText({ way: "still", facing: "left" })).toBe("quieto, mirando a la izquierda");
    expect(stanceText({ way: null, facing: "left" })).toBe("a su manera, como en el juego original");
    expect(stanceText({ way: "sides", facing: "left" })).toBe("Va y viene de lado a lado");
  });
});

describe("que vuelva la persona del juego", () => {
  it("pregunta antes de quitar a la tuya", async () => {
    const back = vi.fn(async () => {});
    vi.mocked(confirmAsk).mockResolvedValueOnce(false);
    await insteadOf("Paquita", back);
    expect(vi.mocked(confirmAsk).mock.lastCall![0]).toContain("«Paquita»");
    expect(back).not.toHaveBeenCalled();
    vi.mocked(confirmAsk).mockResolvedValueOnce(true);
    await insteadOf("Paquita", back);
    expect(back).toHaveBeenCalledOnce();
    // and it is the only way there is to do it
    const wizard = readFileSync(join(__dirname, "../screens/BaseWizard.tsx"), "utf8");
    expect(wizard.match(/insteadOf\(instead, .*api\.baseGiveBack/g)?.length).toBe(wizard.match(/api\.baseGiveBack/g)!.length);
  });
});

describe("lo que se dice", () => {
  it("dice cuándo con palabras normales, de fuera adentro", () => {
    expect(whenText([], () => "")).toBe("Al hablarle");
    expect(whenText([], () => "", "read")).toBe("Al leerlo");
    expect(whenText([{ kind: "rematch" }, { kind: "lose" }], () => "")).toBe("Cuando quiere la revancha, al perder contra ti");
    expect(whenText([{ kind: "lacks", item: "ITEM_X" }], (id) => (id === "ITEM_X" ? "Poción" : id))).toBe("Si no llevas Poción");
    expect(whenText([{ kind: "badge", n: 3 }], () => "")).toBe("Si tienes la medalla número 3");
  });

  it("avisa de lo especial que se ha quitado", () => {
    const tags = [
      { tag: "{JUGADOR}", kind: "player" },
      { tag: "{OBJETO}", kind: "item" },
    ];
    expect(missing("Hola, {JUGADOR}.", tags)).toEqual([tags[1]]);
    expect(missing("{OBJETO} para {JUGADOR}", tags)).toEqual([]);
  });

  it("avisa si el texto se dice en más sitios", () => {
    expect(sharedText({ here: 1, maps: [] })).toBeNull();
    expect(sharedText({ here: 2, maps: [] })).toContain("para los dos");
    expect(sharedText({ here: 4, maps: [] })).toContain("3 más");
    expect(sharedText({ here: 1, maps: ["Uno"] })).toContain("otros sitios");
    expect(sharedText({ here: 3, maps: ["A", "B", "C", "D", "E", "F"] })).toMatch(/lo dicen 2 más aquí.* y \d más/);
  });

  it("corta lo largo sin partir los saltos de línea", () => {
    expect(short("una\nlínea  y otra")).toBe("una línea y otra");
    expect(short("abcdef", 4)).toBe("abc…");
  });
});

describe("lo que hay en un lugar", () => {
  const sign = { id: "s", tiles: [{ x: 1, y: 1 }], hidden: null, gone: false, says: [line("t1", true)] };
  const scene = { id: "e", tiles: [], gone: false, says: [line("t1", true), line("t2")], fights: [], who: [1, 1, 9] };

  it("sabe si queda algo que quitar", () => {
    expect(anyLeft(place(), true)).toBe(false);
    expect(anyLeft(place({ people: [person({ change: { gone: true } })] }), true)).toBe(false);
    const ball = place({ people: [person({ kind: "item" })], signs: [{ ...sign, hidden: "ITEM_X" }] });
    expect(anyLeft(ball, false)).toBe(false);
    expect(anyLeft(ball, true)).toBe(true);
    expect(anyLeft(place({ scenes: [scene] }), false)).toBe(true);
    expect(anyLeft(place({ scenes: [{ ...scene, gone: true }], signs: [{ ...sign, gone: true }] }), true)).toBe(false);
  });

  it("sabe si algo no está como en el juego, sin contar a quien tiene su propia vuelta", () => {
    expect(anyChanged(place({ people: [person()], signs: [sign], scenes: [scene] }))).toBe(false);
    expect(anyChanged(place({ people: [person({ change: { sprite: "b" } })] }))).toBe(true);
    expect(anyChanged(place({ people: [person({ change: { gone: true, instead: "x" }, instead: "Ana" })] }))).toBe(false);
    expect(anyChanged(place({ signs: [{ ...sign, gone: true }] }))).toBe(true);
  });

  it("cuenta cada texto cambiado una vez", () => {
    expect(changedTexts(place({ signs: [sign], scenes: [scene] }))).toEqual(["t1"]);
  });

  it("dice dónde empieza una escena y con quién", () => {
    const here = { people: [person()] };
    expect(sceneText(scene, here, () => "Ana")).toBe("Al llegar, con: Ana");
    expect(sceneText({ ...scene, tiles: [{ x: 2, y: 7 }], who: [] }, here, () => "Ana")).toBe("Al pisar la casilla 2, 7");
  });
});

describe("los entrenadores del juego", () => {
  const original: BaseTrainer = { name: "Luis", pic: "p", class: "c", items: [], team: [{ species: "S", level: 5, moves: [] }] };

  it("dice qué partes no son como en el juego", () => {
    expect(changedParts(original, original)).toEqual([]);
    // Without a thing to hold is the same said in two ways.
    expect(changedParts({ ...original, team: [{ species: "S", level: 5, item: null, moves: [] }] }, original)).toEqual([]);
    const now: BaseTrainer = { ...original, class: "d", skill: "hard", team: [{ species: "S", level: 6, moves: [] }] };
    expect(changedParts(now, original)).toEqual(["name", "team", "skill"]);
  });

  it("devuelve una parte sin tocar las demás, y nada si era la última", () => {
    const now: BaseTrainer = { ...original, pic: "q", items: ["ITEM_X"] };
    const next = partBack(now, original, "pic");
    expect(next).toEqual({ ...original, items: ["ITEM_X"] });
    expect(partBack(next!, original, "items")).toBeNull();
    expect(partBack({ ...original, name: "Eva", class: "d" }, original, "name")).toBeNull();
    expect(partBack({ ...original, skill: "easy" }, original, "skill")).toBeNull();
  });

  it("dice qué combate es", () => {
    expect(trainerHint({ rematch: 2, maps: [], unused: true })).toBe("revancha 2 · no sale en el juego");
    expect(trainerHint({ was: "Petra", rematch: 0, maps: ["A"], unused: false })).toBe("antes Petra · A");
    expect(trainerHint({ rematch: 0, maps: ["A", "B", "C"], unused: false })).toMatch(/^A; B…$/);
  });
});
