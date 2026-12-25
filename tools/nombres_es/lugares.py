#!/usr/bin/env python3
"""Genera crates/forge-core/data/lugares_es.json: cómo se llama en castellano
cada sitio del motor (MAPSEC_*), para que Forge lo muestre así también en un
proyecto que parte del juego en inglés.

Los nombres salen del motor en castellano. Cada sitio lleva también su nombre
en inglés: si en el proyecto ya no se llama así, es que la persona se lo ha
cambiado y Forge muestra el suyo.

Uso:
    python3 lugares.py <motor en inglés> <motor en castellano> <salida.json>
"""

import json
import sys

SECTIONS = "src/data/region_map/region_map_sections.json"


def names(engine):
    with open(f"{engine}/{SECTIONS}", encoding="utf-8") as f:
        return {s["id"]: s["name"] for s in json.load(f)["map_sections"] if s.get("name")}


def main(english, spanish, out_path):
    en, es = names(english), names(spanish)
    out = {k: [en[k], es[k]] for k in en if k in es and en[k] != es[k]}
    with open(out_path, "w", encoding="utf-8") as f:
        f.write("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in sorted(out.items())) + "\n}\n")
    print(f"{len(out)} sitios; se llaman igual: {sorted(set(en) - set(out))}")


if __name__ == "__main__":
    main(*sys.argv[1:])
