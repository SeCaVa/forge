import { describe, expect, it } from "vitest";
import { t } from "../i18n";
import type { GameItem, GameMove, ItemsView, MovesView } from "./api";
import { itemNow, likeness, moveHint, moveNow, partsOfItem, partsOfMove, saidOf, thingsLine, wholeOf, ITEM_PARTS, MOVE_PARTS } from "./said";

const tackle: GameMove = { id: "MOVE_TACKLE", name: "Placaje", type: "TYPE_NORMAL", power: 40, accuracy: 100, pp: 35, category: "physical", text: "Un golpe.", powered: true };
const potion: GameItem = { id: "ITEM_POTION", name: "Poción", plural: "Pociones", text: "Cura 20.", price: 200, kind: "medicine", amount: { unit: "heal", n: 20 }, copies: true, named: true, priced: true, evolves: false };
const moves: MovesView = { available: true, moves: [tackle], types: [], changed: {}, own: [], room: 60, name_length: 16, lines: 2 };
const items: ItemsView = { available: true, items: [potion], changed: {}, own: [], room: 100, name_length: 19, plural_length: 21, lines: 3, max_amount: 250, max_price: 999999 };

describe("movimientos y objetos", () => {
  it("solo pregunta lo que puede ser de otra manera", () => {
    expect(partsOfMove(tackle)).toEqual([...MOVE_PARTS]);
    expect(partsOfMove({ category: "status", powered: false })).toEqual(["name", "type", "accuracy", "pp", "text"]);
    expect(partsOfItem(potion)).toEqual([...ITEM_PARTS]);
    expect(partsOfItem({ named: false, priced: false })).toEqual(["text"]);
  });

  it("no promete que una piedra nueva haga evolucionar a quien evoluciona con la del juego", () => {
    const like = (kind: GameItem["kind"], evolves: boolean) => likeness({ kind, evolves });
    expect([like("stone", true), like("held", true), like("held", false), likeness(potion)]).toEqual(["Stone", "Carried", "", ""]);
    const said = (["Stone", "Carried"] as const).flatMap((x) => [`datos.items.like.help${x}`, `datos.items.summary.like${x}`, `datos.things.like${x}`].map((key) => t(key, { name: "Piedra Fuego" })));
    for (const text of [...said, t("datos.items.whereStone")]) expect(text).toMatch(/evoluciona/);
    expect(said.filter((text) => /^(Hará|Hace) lo mismo[^,]*\.?$/.test(text))).toEqual([]);
  });

  it("los enseña como han quedado", () => {
    const now = moveNow(tackle, { name: "Topetazo", accuracy: 0 });
    expect([now.name, now.english, now.power, now.accuracy]).toEqual(["Topetazo", "Placaje", 40, 0]);
    expect(moveNow(tackle, undefined)).toEqual({ ...tackle, english: undefined });
    expect(itemNow(potion, { amount: 35 }).amount).toEqual({ unit: "heal", n: 35 });
    expect(itemNow({ ...potion, amount: undefined }, { price: 5 }).amount).toBeUndefined();
    // Never missing is a zero, and it is something said.
    expect(saidOf({ accuracy: 0 }, MOVE_PARTS)).toEqual(new Set(["accuracy"]));
    expect(moveHint(tackle, [{ id: "TYPE_NORMAL", name: "Normal" }])).toBe("Normal · físico · potencia 40");
  });

  it("dice con palabras lo que hay en el proyecto", () => {
    expect(thingsLine(moves, items)).toBe("Como el juego original.");
    const own = { ...moves, own: [{ id: "A", slot: 0, base: "MOVE_TACKLE" }], changed: { MOVE_TACKLE: { pp: 3 } } };
    expect(thingsLine(own, items)).toBe("A tu manera: 1 movimiento nuevo y 1 movimiento cambiado.");
    expect(thingsLine({ ...moves, available: false }, { ...items, available: false })).toMatch(/no sabe cambiarlos/);
  });

  it("un número escrito a mano está entre los que pueden ser", () => {
    expect([wholeOf("35", 1, 250), wholeOf("0", 1, 250), wholeOf("251", 1, 250), wholeOf("", 1, 9), wholeOf("3.5", 1, 9)]).toEqual([35, null, null, null, null]);
  });
});
