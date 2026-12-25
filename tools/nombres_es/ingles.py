#!/usr/bin/env python3
"""Genera crates/forge-core/data/objetos_en.json: cómo se llama en inglés cada
objeto del motor (ITEM_*), para que Forge en inglés lo muestre así también en
un proyecto que parte del juego en castellano.

Cada uno lleva también el nombre que tiene en el motor en castellano: si en el
proyecto ya no se llama así, es que la persona se lo ha cambiado y Forge
muestra el suyo. Las MT y MO llevan también el nombre del movimiento.

Los nombres en inglés de lo que en el motor solo tiene un nombre de programador
están escritos a mano en crates/forge-core/data/nombres_en.json, con las mismas
claves que nombres_es.json. Las clases, los Pokémon, los movimientos, las
habilidades y los sitios ya llevan los dos nombres (motor.py y lugares.py).

Uso:
    python3 ingles.py <motor en inglés> <motor en castellano> <salida.json>
"""

import json
import re
import sys

from motor import named


def items(engine):
    entry = re.compile(r'\[(ITEM_[A-Z0-9_]+)\]\s*=\s*\{\s*\.name\s*=\s*\w+\("([^"]*)"\)')
    with open(f"{engine}/src/data/items.h", encoding="utf-8") as f:
        return dict(entry.findall(f.read()))


def main(english, spanish, out_path):
    en, es = items(english), items(spanish)
    moves = named("src/data/moves_info.h", "MOVE_")(english)
    out = {}
    for const, name in sorted(en.items()):
        if const == "ITEM_NONE" or const not in es or name.startswith("?"):
            continue
        machine = re.match(r"ITEM_(?:TM|HM)_(.+)", const)
        if machine and f"MOVE_{machine[1]}" in moves:
            name = f"{name} {moves['MOVE_' + machine[1]]}"
        if name != es[const]:
            out[const] = [name, es[const]]
    with open(out_path, "w", encoding="utf-8") as f:
        f.write("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in out.items()) + "\n}\n")
    print(f"{len(out)} de {len(en)} objetos")


if __name__ == "__main__":
    main(*sys.argv[1:])
