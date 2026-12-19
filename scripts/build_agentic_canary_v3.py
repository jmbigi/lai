#!/usr/bin/env python3
"""Genera el canario v3: familias que NO están en v1/v2 ni en el flywheel v8.

Sirve para medir **transferencia** tras entrenar con el flywheel amplio: mismas
operaciones básicas, familias y nombres nuevos.

Uso: python3 scripts/build_agentic_canary_v3.py
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v3.json"


def mod(module: str, calls: list[str]) -> str:
    lines = ["import sys", "sys.path.insert(0, '.')", f"from {module} import *"]
    for call in calls:
        lines.append(f"assert {call}, {('falló: ' + call)!r}")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


TASKS = [
    {"id": "n01", "kind": "join", "files": {"junta.py": "def unir(lista):\n    return ''\n"},
     "task": "Corrige junta.py para que unir(lista) devuelva los elementos separados por comas",
     "check": mod("junta", ["unir(['a','b','c']) == 'a,b,c'", "unir([]) == ''"])},
    {"id": "n02", "kind": "unique", "files": {"unico.py": "def unicos(lista):\n    return lista\n"},
     "task": "Corrige unico.py para que unicos(lista) quite los elementos repetidos conservando el orden",
     "check": mod("unico", ["unicos([1,2,1,3]) == [1,2,3]", "unicos([]) == []"])},
    {"id": "n03", "kind": "swap", "files": {"inter.py": "def intercambiar(a, b):\n    return a, b\n"},
     "task": "Corrige inter.py para que intercambiar(a, b) devuelva los valores al revés",
     "check": mod("inter", ["intercambiar(1, 2) == (2, 1)"])},
    {"id": "n04", "kind": "clamp", "files": {"limita.py": "def limitar(n, bajo, alto):\n    return n\n"},
     "task": "Corrige limita.py para que limitar(n, bajo, alto) recorte n al rango [bajo, alto]",
     "check": mod("limita", ["limitar(5, 0, 10) == 5", "limitar(-1, 0, 10) == 0", "limitar(11, 0, 10) == 10"])},
    {"id": "n05", "kind": "slice", "files": {"corta.py": "def primeros(lista, n):\n    return lista\n"},
     "task": "Corrige corta.py para que primeros(lista, n) devuelva los n primeros elementos",
     "check": mod("corta", ["primeros([1,2,3,4], 2) == [1,2]", "primeros([1], 5) == [1]"])},
    {"id": "n06", "kind": "dict_keys", "files": {"claves.py": "def claves(d):\n    return []\n"},
     "task": "Corrige claves.py para que claves(d) devuelva una lista con las claves del diccionario",
     "check": mod("claves", ["claves({'a':1,'b':2}) == ['a','b']", "claves({}) == []"])},
    {"id": "n07", "kind": "replace", "files": {"cambia.py": "def cambiar(texto):\n    return texto\n"},
     "task": "Corrige cambia.py para que cambiar(texto) reemplace guion por espacio",
     "check": mod("cambia", ["cambiar('a-b-c') == 'a b c'"])},
    {"id": "n08", "kind": "parse_int", "files": {"entero.py": "def a_entero(texto):\n    return 0\n"},
     "task": "Corrige entero.py para que a_entero(texto) devuelva el entero o -1 si no se puede",
     "check": mod("entero", ["a_entero('42') == 42", "a_entero('x') == -1"])},
    {"id": "n09", "kind": "max_list", "files": {"mayor2.py": "def mayor(lista):\n    return 0\n"},
     "task": "Corrige mayor2.py para que mayor(lista) devuelva el valor máximo",
     "check": mod("mayor2", ["mayor([3,9,2]) == 9"])},
    {"id": "n10", "kind": "sum_list", "files": {"suma3.py": "def total(lista):\n    return 0\n"},
     "task": "Corrige suma3.py para que total(lista) devuelva la suma",
     "check": mod("suma3", ["total([1,2,3]) == 6", "total([]) == 0"])},
    {"id": "n11", "kind": "reverse", "files": {"alreves.py": "def alreves(lista):\n    return lista\n"},
     "task": "Corrige alreves.py para que alreves(lista) devuelva la lista invertida",
     "check": mod("alreves", ["alreves([1,2,3]) == [3,2,1]"])},
    {"id": "n12", "kind": "palindrome", "files": {"palin.py": "def es_palindromo(texto):\n    return False\n"},
     "task": "Corrige palin.py para que es_palindromo(texto) devuelva True si se lee igual al revés",
     "check": mod("palin", ["es_palindromo('ana') is True", "es_palindromo('casa') is False"])},
    {"id": "n13", "kind": "count_char", "files": {"cuenta2.py": "def cuantas(texto, c):\n    return 0\n"},
     "task": "Corrige cuenta2.py para que cuantas(texto, c) cuente cuántas veces aparece c",
     "check": mod("cuenta2", ["cuantas('banana', 'a') == 3", "cuantas('abc', 'z') == 0"])},
    {"id": "n14", "kind": "ini_file", "files": {},
     "task": "Crea ajustes.ini con exactamente dos líneas: [app] y modo=test",
     "check": ("from pathlib import Path\np=Path('ajustes.ini')\nassert p.is_file()\n"
               "assert p.read_text().strip() == '[app]\\nmodo=test', repr(p.read_text())\nprint('HIDDEN_OK')\n")},
    {"id": "n15", "kind": "flatten", "files": {"plano.py": "def plano(listas):\n    return listas\n"},
     "task": "Corrige plano.py para que plano(listas) devuelva una sola lista con todos los elementos",
     "check": mod("plano", ["plano([[1,2],[3]]) == [1,2,3]", "plano([]) == []"])},
    {"id": "n16", "kind": "title", "files": {"titulo.py": "def titulo(texto):\n    return texto\n"},
     "task": "Corrige titulo.py para que titulo(texto) ponga en mayúscula la primera letra de cada palabra",
     "check": mod("titulo", ["titulo('hola mundo') == 'Hola Mundo'"])},
]

SOLUTIONS = {
    "n01": {"junta.py": "def unir(lista):\n    return ','.join(lista)\n"},
    "n02": {"unico.py": "def unicos(lista):\n    out = []\n    for x in lista:\n        if x not in out:\n            out.append(x)\n    return out\n"},
    "n03": {"inter.py": "def intercambiar(a, b):\n    return b, a\n"},
    "n04": {"limita.py": "def limitar(n, bajo, alto):\n    return max(bajo, min(n, alto))\n"},
    "n05": {"corta.py": "def primeros(lista, n):\n    return lista[:n]\n"},
    "n06": {"claves.py": "def claves(d):\n    return list(d.keys())\n"},
    "n07": {"cambia.py": "def cambiar(texto):\n    return texto.replace('-', ' ')\n"},
    "n08": {"entero.py": "def a_entero(texto):\n    try:\n        return int(texto)\n    except ValueError:\n        return -1\n"},
    "n09": {"mayor2.py": "def mayor(lista):\n    return max(lista)\n"},
    "n10": {"suma3.py": "def total(lista):\n    return sum(lista)\n"},
    "n11": {"alreves.py": "def alreves(lista):\n    return list(reversed(lista))\n"},
    "n12": {"palin.py": "def es_palindromo(texto):\n    return texto == texto[::-1]\n"},
    "n13": {"cuenta2.py": "def cuantas(texto, c):\n    return texto.count(c)\n"},
    "n14": {"ajustes.ini": "[app]\nmodo=test\n"},
    "n15": {"plano.py": "def plano(listas):\n    return [x for l in listas for x in l]\n"},
    "n16": {"titulo.py": "def titulo(texto):\n    return texto.title()\n"},
}


def main() -> int:
    for task in TASKS:
        compile(task["check"], task["id"], "exec")
    payload = {
        "schema": "lai.agentic_ab_tasks.v1",
        "created_at": "2026-12-19",
        "role": "canary_generalization_v3",
        "preregistration": "DOCS/PREREGISTRO_FLYWHEEL_V8_2026-12-19.md",
        "count": len(TASKS),
        "tasks": TASKS,
    }
    body = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(body, encoding="utf-8")
    # Soluciones de referencia para el validador
    sol = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v3_solutions.json"
    sol.write_text(json.dumps(SOLUTIONS, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{OUT} tasks={len(TASKS)} sha256={hashlib.sha256(body.encode()).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
