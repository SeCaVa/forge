#!/usr/bin/env python3
"""Genera crates/forge-core/data/motor_es.json: cómo se llaman en castellano
las clases de entrenador (TRAINER_CLASS_*), los Pokémon (SPECIES_*), los
movimientos (MOVE_*) y las habilidades (ABILITY_*) que en el motor en inglés
tienen otro nombre, para que Forge los muestre así también en un proyecto que
parte del juego en inglés.

Los nombres salen del motor en castellano. Cada uno lleva también el inglés:
si en el proyecto ya no se llama así, es que la persona se lo ha cambiado y
Forge muestra el suyo.

Los nombres de lo que en el motor solo tiene un nombre de programador (los
personajes, los retratos, la música, los sonidos y las formas de los Pokémon) y
los tipos, que el juego abrevia, están escritos a mano en crates/forge-core/data/nombres_es.json.

Uso:
    python3 motor.py <motor en inglés> <motor en castellano> <salida.json>
"""

import glob
import json
import re
import sys


def classes(engine):
    text = open(f"{engine}/src/battle_main.c", encoding="utf-8").read()
    named = re.findall(r'\[(TRAINER_CLASS_\w+)\]\s*=\s*\{\s*_\("([^"]+)"\)', text)
    # Escritas como las lee Forge (trainers::classes).
    return {k: v.replace("{PKMN}", "PKMN").replace("{POKEBLOCK}", "POKÉBLOCK") for k, v in named}


def species(engine):
    out = {}
    for path in sorted(glob.glob(f"{engine}/src/data/pokemon/species_info/*.h")):
        current = None
        for line in open(path, encoding="utf-8"):
            if line.startswith("#define"):
                current = None
            entry = re.match(r"\s*\[(SPECIES_\w+)\]\s*=", line)
            name = re.search(r'\.speciesName\s*=\s*_\("([^"]+)"\)', line)
            if entry:
                current = entry[1]
            if name and current:
                out[current] = name[1]
                current = None
    return out


def named(rel, prefix):
    """Los `.name` de una tabla de entradas `[PREFIJO_X] =`."""

    def names(engine):
        out, current = {}, None
        for line in open(f"{engine}/{rel}", encoding="utf-8"):
            entry = re.match(r"\s*\[(" + prefix + r"\w+)\]\s*=", line)
            name = re.match(r'\s*\.name\s*=\s*\w*\("([^"]+)"\)', line)
            if entry:
                current = entry[1]
            if name and current:
                out[current] = name[1]
                current = None
        return out

    return names


KINDS = (
    ("clases", classes),
    ("especies", species),
    ("movimientos", named("src/data/moves_info.h", "MOVE_")),
    ("habilidades", named("src/data/abilities.h", "ABILITY_")),
)


def main(english, spanish, out_path):
    out = {}
    for key, names in KINDS:
        en, es = names(english), names(spanish)
        out[key] = {k: [en[k], es[k]] for k in sorted(en) if k in es and en[k].replace("'", "’") != es[k]}
        print(f"{key}: {len(out[key])} de {len(en)}")
    with open(out_path, "w", encoding="utf-8") as f:
        rows = lambda t: ",\n".join(f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in t.items())
        f.write("{\n" + ",\n".join(f"{json.dumps(k)}: {{\n{rows(t)}\n}}" for k, t in out.items()) + "\n}\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
