#!/usr/bin/env python3
"""Genera el set CANARIO de familias distintas (generalización, 2026-12-18).

Motivo (crítica de diseño experimental): un único set congelado de 32 tareas
puede ser idiosincrásico y, además, sus familias ya se usaron en un piloto. Este
canario usa **familias de tarea que no aparecen** en `tasks_v1.json`:

| v1 (set congelado)                    | canario (este archivo)                   |
|---|---|
| crear texto exacto                    | añadir línea / quitar línea              |
| crear función                         | añadir función a módulo existente        |
| corregir función                      | corregir operador / off-by-one / método  |
| editar texto                          | cambiar argumento por defecto            |
| multilínea / JSON                     | clase con método / dos funciones / CSV   |

Se creó **después** del entrenamiento del adaptador v2, así que sirve como
comprobación de generalización (no de fuga: no puede garantizar que el modelo
no haya visto patrones similares en su preentrenamiento, y eso se declara).

Uso: python3 scripts/build_agentic_canary.py
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

OUT = (
    Path(__file__).resolve().parent.parent
    / "experiments"
    / "agentic_ab"
    / "canary_v1.json"
)


def exact(path: str, expected: str) -> str:
    return (
        "from pathlib import Path\n"
        f"p = Path({path!r})\n"
        "assert p.is_file(), f'falta {p}'\n"
        "content = p.read_text(encoding='utf-8').strip()\n"
        f"assert content == {expected!r}.strip(), f'contenido={{content!r}}'\n"
        "print('HIDDEN_OK')\n"
    )


def module_check(module: str, calls: list[str]) -> str:
    lines = ["import sys", "sys.path.insert(0, '.')", f"import {module}"]
    for call in calls:
        # El mensaje se construye con repr para no anidar comillas en el assert.
        lines.append(f"assert {call}, {('falló: ' + call)!r}")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


TASKS: list[dict] = [
    # --- F1: añadir una línea a un archivo existente (2 familias) ---
    {
        "id": "k01",
        "kind": "append_line",
        "files": {"notas.txt": "primera\n"},
        "task": "Añade la línea final a notas.txt de modo que contenga dos líneas: primera y segunda",
        "check": exact("notas.txt", "primera\nsegunda"),
    },
    {
        "id": "k02",
        "kind": "append_line",
        "files": {"lista.txt": "alfa\n"},
        "task": "Añade la línea omega al final de lista.txt para que tenga alfa y omega",
        "check": exact("lista.txt", "alfa\nomega"),
    },
    # --- F2: quitar una línea de un archivo existente ---
    {
        "id": "k03",
        "kind": "remove_line",
        "files": {"config.txt": "host=local\npuerto=8080\n"},
        "task": "Elimina de config.txt la línea puerto=8080 y deja solo host=local",
        "check": exact("config.txt", "host=local"),
    },
    {
        "id": "k04",
        "kind": "remove_line",
        "files": {"tareas.txt": "uno\ndos\ntres\n"},
        "task": "Elimina de tareas.txt la línea dos y deja uno y tres",
        "check": exact("tareas.txt", "uno\ntres"),
    },
    # --- F3: añadir una función a un módulo existente ---
    {
        "id": "k05",
        "kind": "add_function",
        "files": {"mates.py": "def sumar(a, b):\n    return a + b\n"},
        "task": "Añade a mates.py una función restar(a, b) que devuelva a menos b, sin cambiar sumar",
        "check": module_check(
            "mates", ["mates.sumar(2, 2) == 4", "mates.restar(5, 3) == 2", "mates.restar(0, 4) == -4"]
        ),
    },
    {
        "id": "k06",
        "kind": "add_function",
        "files": {"texto.py": "def unir(a, b):\n    return a + b\n"},
        "task": "Añade a texto.py una función separar(texto, sep) que devuelva texto dividido por sep, sin cambiar unir",
        "check": module_check(
            "texto",
            [
                "texto.unir('a', 'b') == 'ab'",
                "texto.separar('a-b-c', '-') == ['a', 'b', 'c']",
            ],
        ),
    },
    # --- F4: corregir operador / off-by-one / método de cadena ---
    {
        "id": "k07",
        "kind": "fix_operator",
        "files": {"compara.py": "def mayor_que(a, b):\n    return a < b\n"},
        "task": "Corrige compara.py para que mayor_que(a, b) devuelva True solo si a es mayor que b",
        "check": module_check(
            "compara",
            ["compara.mayor_que(3, 2) is True", "compara.mayor_que(2, 3) is False", "compara.mayor_que(2, 2) is False"],
        ),
    },
    {
        "id": "k08",
        "kind": "fix_offbyone",
        "files": {"rango.py": "def hasta(n):\n    return [i for i in range(n)]\n"},
        "task": "Corrige rango.py para que hasta(n) devuelva los números del 0 al n inclusive",
        "check": module_check(
            "rango", ["rango.hasta(0) == [0]", "rango.hasta(3) == [0, 1, 2, 3]", "rango.hasta(1) == [0, 1]"]
        ),
    },
    {
        "id": "k09",
        "kind": "fix_method",
        "files": {"grito.py": "def en_minusculas(texto):\n    return texto.upper()\n"},
        "task": "Corrige grito.py para que en_minusculas(texto) devuelva texto en minúsculas",
        "check": module_check(
            "grito",
            ["grito.en_minusculas('ABC') == 'abc'", "grito.en_minusculas('Ya') == 'ya'"],
        ),
    },
    {
        "id": "k10",
        "kind": "fix_dict",
        "files": {"acceso.py": "def valor(datos, clave):\n    return datos[clave]\n"},
        "task": "Corrige acceso.py para que valor(datos, clave) devuelva el texto 'falta' si la clave no existe y el valor si existe",
        "check": module_check(
            "acceso",
            ["acceso.valor({'a': 1}, 'a') == 1", "acceso.valor({'a': 1}, 'b') == 'falta'"],
        ),
    },
    # --- F5: cambiar un argumento por defecto ---
    {
        "id": "k11",
        "kind": "change_default",
        "files": {"saludo.py": "def saludar(nombre, saludo='Hola'):\n    return saludo + ' ' + nombre\n"},
        "task": "Cambia en saludo.py el valor por defecto de saludo a 'Buenas' manteniendo el resto igual",
        "check": module_check(
            "saludo",
            ["saludo.saludar('ana') == 'Buenas ana'", "saludo.saludar('ana', 'Hola') == 'Hola ana'"],
        ),
    },
    {
        "id": "k12",
        "kind": "change_default",
        "files": {"escala.py": "def convertir(n, factor=1):\n    return n * factor\n"},
        "task": "Cambia en escala.py el valor por defecto de factor a 10 manteniendo el resto igual",
        "check": module_check(
            "escala", ["escala.convertir(2) == 20", "escala.convertir(2, 3) == 6"]
        ),
    },
    # --- F6: clase con método / dos funciones / CSV ---
    {
        "id": "k13",
        "kind": "class_method",
        "files": {},
        "task": "Crea contador.py con una clase Contador cuyo método valor() devuelva 0 al crearse",
        "check": module_check("contador", ["contador.Contador().valor() == 0"]),
    },
    {
        "id": "k14",
        "kind": "two_functions",
        "files": {},
        "task": "Crea utilidades.py con dos funciones: doble(n) que devuelva n por 2 y triple(n) que devuelva n por 3",
        "check": module_check(
            "utilidades",
            ["utilidades.doble(4) == 8", "utilidades.triple(4) == 12", "utilidades.doble(0) == 0"],
        ),
    },
    {
        "id": "k15",
        "kind": "csv_line",
        "files": {},
        "task": "Crea registro.csv con exactamente la línea: ana,3,true",
        "check": exact("registro.csv", "ana,3,true"),
    },
    # --- F7: recusión con caso base ---
    {
        "id": "k16",
        "kind": "fix_recursion",
        "files": {"cuenta.py": "def atras(n):\n    return atras(n - 1)\n"},
        "task": "Corrige cuenta.py para que atras(n) devuelva una lista desde n hasta 0 y termine",
        "check": module_check(
            "cuenta", ["cuenta.atras(0) == [0]", "cuenta.atras(2) == [2, 1, 0]"]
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
        "role": "canary_generalization",
        "preregistration": "DOCS/PREREGISTRO_AGENTIC_CANARY_2026-12-18.md",
        "families_not_in": "experiments/agentic_ab/tasks_v1.json",
        "count": len(TASKS),
        "tasks": TASKS,
    }
    body = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(body, encoding="utf-8")
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    print(f"{OUT}  tasks={len(TASKS)}  sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
