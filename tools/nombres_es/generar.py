#!/usr/bin/env python3
"""Genera crates/forge-core/data/objetos_es.json: nombre oficial en castellano
de cada objeto del motor (ITEM_*), para mostrarlo en los selectores de Forge.

Los nombres salen de las tablas CSV de PokéAPI (licencia BSD-3, ver
https://github.com/PokeAPI/pokeapi). Cada objeto se busca primero por su
constante y, si no aparece, por su nombre en inglés. Las MT y MO llevan
también el nombre del movimiento.

Uso:
    python3 generar.py <carpeta con los CSV de PokéAPI> <src/data/items.h> <salida.json>

CSV necesarios (data/v2/csv/ en el repositorio de PokéAPI):
    items.csv item_names.csv moves.csv move_names.csv
"""

import csv
import json
import re
import sys
import unicodedata

ES, EN = "7", "9"


def norm(s):
    s = unicodedata.normalize("NFKD", s.lower())
    return re.sub(r"[^a-z0-9]", "", s)


def table(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def names(rows, key):
    es, en = {}, {}
    for r in rows:
        if r["local_language_id"] == ES:
            es[r[key]] = r["name"]
        elif r["local_language_id"] == EN:
            en.setdefault(norm(r["name"]), r[key])
    return es, en


def main(csv_dir, items_h, out_path):
    item_by_ident = {norm(r["identifier"]): r["id"] for r in table(f"{csv_dir}/items.csv")}
    item_es, item_by_en = names(table(f"{csv_dir}/item_names.csv"), "item_id")
    move_by_ident = {norm(r["identifier"]): r["id"] for r in table(f"{csv_dir}/moves.csv")}
    move_es, _ = names(table(f"{csv_dir}/move_names.csv"), "move_id")

    with open(items_h, encoding="utf-8") as f:
        src = f.read()
    entry = re.compile(r'\[(ITEM_[A-Z0-9_]+)\]\s*=\s*\{\s*\.name\s*=\s*(?:ITEM_NAME|_)\("([^"]*)"\)')
    out, missing = {}, []
    for const, english in entry.findall(src):
        if const == "ITEM_NONE":
            continue
        item = item_by_ident.get(norm(const[len("ITEM_"):])) or item_by_en.get(norm(english))
        if item not in item_es:
            missing.append(english)
            continue
        name = item_es[item]
        tm = re.match(r"ITEM_(TM|HM)_(.+)", const)
        if tm and move_by_ident.get(norm(tm.group(2))) in move_es:
            name = f"{name} {move_es[move_by_ident[norm(tm.group(2))]]}"
        out[const] = name

    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f, ensure_ascii=False, indent=0, sort_keys=True)
        f.write("\n")
    print(f"{len(out)} objetos con nombre en castellano; sin traducción: {', '.join(missing) or 'ninguno'}")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
