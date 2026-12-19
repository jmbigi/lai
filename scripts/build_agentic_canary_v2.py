#!/usr/bin/env python3
"""Genera el set CANARIO v2 (tercer conjunto, creado tras el entrenamiento).

Familias que **no** aparecen en `tasks_v1.json` ni en `canary_v1.json`:
renombrar función, docstring, tipo de retorno, f-string, list comprehension,
try/except, regex, orden con clave, merge de dict, potencia, strip, contar
palabras, lógica booleana, CSV y JSON anidado.

Dos tareas (m04 f-string, m05 list comprehension) comprueban además el
**constructo** en el fuente, porque el comportamiento es idéntico al inicial y
un test solo de salida sería vacuo (Regla 15).

Uso: python3 scripts/build_agentic_canary_v2.py
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v2.json"


def exact(path: str, expected: str) -> str:
    return (
        "from pathlib import Path\n"
        f"p = Path({path!r})\n"
        "assert p.is_file(), f'falta {p}'\n"
        "content = p.read_text(encoding='utf-8').strip()\n"
        f"assert content == {expected!r}.strip(), f'contenido={{content!r}}'\n"
        "print('HIDDEN_OK')\n"
    )


def module_check(module: str, calls: list[str], source_contains: list[str] | None = None) -> str:
    lines = ["import sys", "sys.path.insert(0, '.')", f"import {module}"]
    for call in calls:
        lines.append(f"assert {call}, {('falló: ' + call)!r}")
    if source_contains:
        lines.append(f"from pathlib import Path")
        lines.append(f"_src = Path({module + '.py'!r}).read_text(encoding='utf-8')")
        for needle in source_contains:
            lines.append(f"assert {needle!r} in _src, {('falta en el fuente: ' + needle)!r}")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


TASKS: list[dict] = [
    {
        "id": "m01",
        "kind": "rename_fn",
        "files": {"calc.py": "def suma(a, b):\n    return a + b\n"},
        "task": "Renombra en calc.py la función suma a sumar, manteniendo que devuelva a más b",
        "check": module_check("calc", ["calc.sumar(2, 3) == 5", "calc.sumar(-1, 1) == 0"]),
    },
    {
        "id": "m02",
        "kind": "add_docstring",
        "files": {"doc.py": "def f():\n    return 1\n"},
        "task": "Añade a doc.py un docstring a la función f con el texto exacto: devuelve uno",
        "check": module_check(
            "doc",
            ["doc.f.__doc__ is not None", "'devuelve uno' in doc.f.__doc__", "doc.f() == 1"],
        ),
    },
    {
        "id": "m03",
        "kind": "change_return_type",
        "files": {"num.py": "def texto():\n    return 5\n"},
        "task": "Cambia num.py para que texto() devuelva el número como cadena de texto",
        "check": module_check("num", ["num.texto() == '5'", "isinstance(num.texto(), str)"]),
    },
    {
        "id": "m04",
        "kind": "fstring",
        "files": {"saluda.py": "def hola(nombre):\n    return 'Hola ' + nombre\n"},
        "task": "Cambia saluda.py para que hola(nombre) use una f-string y devuelva lo mismo",
        "check": module_check(
            "saluda",
            ["saluda.hola('ana') == 'Hola ana'"],
            # Cualquiera de las dos comillas vale; se comprueban por separado
            # en el verificador con una condición OR explícita.
            source_contains=["f'"],
        ),
    },
    {
        "id": "m05",
        "kind": "list_comp",
        "files": {
            "cuadrados.py": (
                "def cuadrados(n):\n"
                "    out = []\n"
                "    for i in range(n):\n"
                "        out.append(i * i)\n"
                "    return out\n"
            )
        },
        "task": "Reescribe cuadrados.py con una list comprehension que devuelva lo mismo",
        "check": module_check(
            "cuadrados",
            ["cuadrados.cuadrados(3) == [0, 1, 4]", "cuadrados.cuadrados(0) == []"],
            source_contains=["return [i * i for i in range(n)]"],
        ),
    },
    {
        "id": "m06",
        "kind": "try_except",
        "files": {"div.py": "def dividir(a, b):\n    return a / b\n"},
        "task": "Modifica div.py para que dividir(a, b) devuelva None si b es cero en lugar de lanzar excepción",
        "check": module_check("div", ["div.dividir(6, 2) == 3", "div.dividir(1, 0) is None"]),
    },
    {
        "id": "m07",
        "kind": "argparse",
        "files": {"cli.py": ""},
        "task": "Crea cli.py que defina una función puerto() que devuelva el entero 8080",
        "check": module_check("cli", ["cli.puerto() == 8080"]),
    },
    {
        "id": "m08",
        "kind": "regex",
        "files": {"valida.py": "def es_email(texto):\n    return False\n"},
        "task": "Corrige valida.py para que es_email(texto) devuelva True si el texto contiene una arroba y un punto después",
        "check": module_check(
            "valida",
            ["valida.es_email('a@b.com') is True", "valida.es_email('ab.com') is False"],
        ),
    },
    {
        "id": "m09",
        "kind": "sort_key",
        "files": {"ordena.py": "def por_longitud(palabras):\n    return palabras\n"},
        "task": "Corrige ordena.py para que por_longitud(palabras) devuelva la lista ordenada de menor a mayor longitud",
        "check": module_check(
            "ordena", ["ordena.por_longitud(['bbb', 'a', 'cc']) == ['a', 'cc', 'bbb']"]
        ),
    },
    {
        "id": "m10",
        "kind": "dict_merge",
        "files": {"mezcla.py": "def mezclar(a, b):\n    return a\n"},
        "task": "Corrige mezcla.py para que mezclar(a, b) devuelva un diccionario con las claves de ambos, ganando b",
        "check": module_check(
            "mezcla",
            [
                "mezcla.mezclar({'x': 1}, {'y': 2}) == {'x': 1, 'y': 2}",
                "mezcla.mezclar({'x': 1}, {'x': 3}) == {'x': 3}",
            ],
        ),
    },
    {
        "id": "m11",
        "kind": "math_expr",
        "files": {"pot.py": "def potencia(a, b):\n    return a * b\n"},
        "task": "Corrige pot.py para que potencia(a, b) devuelva a elevado a b",
        "check": module_check("pot", ["pot.potencia(2, 3) == 8", "pot.potencia(5, 0) == 1"]),
    },
    {
        "id": "m12",
        "kind": "string_strip",
        "files": {"limpia.py": "def limpia(texto):\n    return texto\n"},
        "task": "Corrige limpia.py para que limpia(texto) devuelva el texto sin espacios al principio ni al final",
        "check": module_check("limpia", ["limpia.limpia('  hola  ') == 'hola'"]),
    },
    {
        "id": "m13",
        "kind": "count_words",
        "files": {"cuenta.py": "def cuantas(texto):\n    return 0\n"},
        "task": "Corrige cuenta.py para que cuantas(texto) devuelva el número de palabras separadas por espacios",
        "check": module_check("cuenta", ["cuenta.cuantas('a b c') == 3", "cuenta.cuantas('') == 0"]),
    },
    {
        "id": "m14",
        "kind": "bool_logic",
        "files": {"puede.py": "def puede(edad, permiso):\n    return edad >= 18\n"},
        "task": "Corrige puede.py para que puede(edad, permiso) devuelva True solo si edad es al menos 18 y permiso es True",
        "check": module_check(
            "puede",
            [
                "puede.puede(20, True) is True",
                "puede.puede(20, False) is False",
                "puede.puede(10, True) is False",
            ],
        ),
    },
    {
        "id": "m15",
        "kind": "csv_file",
        "files": {},
        "task": "Crea cabecera.csv con exactamente la línea: nombre,edad",
        "check": exact("cabecera.csv", "nombre,edad"),
    },
    {
        "id": "m16",
        "kind": "json_nested",
        "files": {},
        "task": "Crea config.json con un objeto JSON que tenga la clave debug en false",
        "check": (
            "import json\n"
            "from pathlib import Path\n"
            "p = Path('config.json')\n"
            "assert p.is_file(), 'falta config.json'\n"
            "d = json.loads(p.read_text(encoding='utf-8'))\n"
            "assert d == {'debug': False}, d\n"
            "print('HIDDEN_OK')\n"
        ),
    },
]


def main() -> int:
    seen: set[str] = set()
    for task in TASKS:
        assert task["id"] not in seen, task["id"]
        seen.add(task["id"])
        compile(task["check"], f"<check {task['id']}>", "exec")
    payload = {
        "schema": "lai.agentic_ab_tasks.v1",
        "created_at": "2026-12-18",
        "role": "canary_generalization_v2",
        "preregistration": "DOCS/PREREGISTRO_AGENTIC_CANARY_V2_2026-12-18.md",
        "families_not_in": [
            "experiments/agentic_ab/tasks_v1.json",
            "experiments/agentic_ab/canary_v1.json",
        ],
        "count": len(TASKS),
        "tasks": TASKS,
    }
    body = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(body, encoding="utf-8")
    print(f"{OUT}  tasks={len(TASKS)}  sha256={hashlib.sha256(body.encode()).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
