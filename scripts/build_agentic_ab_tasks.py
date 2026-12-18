#!/usr/bin/env python3
"""Genera y congela la batería agéntica v1 (REQ-060, pre-registro 2026-12-18).

Escribe `experiments/agentic_ab/tasks_v1.json` con 32 tareas y su SHA-256. Cada
tarea declara archivos iniciales, el enunciado y el verificador oculto. El
verificador se ejecuta con cwd = workspace y debe imprimir `HIDDEN_OK`.

Los nombres, valores y operaciones se eligieron distintos de los 8 casos
documentados en
`experiments/forgetting/runs/peft-agentic-v2-trajectories-manifest.json`
(`nota.txt`, `saludo.txt`, `contador.txt`, `datos.md`, `suma.py`, `eco.py`,
`lista.py`, `saludo.py`). El creador es determinista: reejecutarlo debe
reproducir exactamente el mismo JSON.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "tasks_v1.json"


def exact_text(expected: str, path: str) -> str:
    """Verificador de contenido exacto (ignora solo espacios finales)."""
    return (
        "from pathlib import Path\n"
        f"p = Path({path!r})\n"
        "assert p.is_file(), f'falta {p}'\n"
        "content = p.read_text(encoding='utf-8')\n"
        f"assert content.strip() == {expected!r}.strip(), f'contenido={{content!r}}'\n"
        "print('HIDDEN_OK')\n"
    )


def module_fn(module: str, fn: str, cases: list[tuple[str, str]]) -> str:
    """Verificador que importa el módulo y comprueba casos concretos."""
    lines = [
        "import sys",
        "sys.path.insert(0, '.')",
        f"from {module} import {fn}",
    ]
    for call, expected in cases:
        lines.append(f"_got = {fn}({call})")
        if expected in ("True", "False"):
            lines.append(f"assert _got is {expected}, _got")
        else:
            lines.append(f"assert _got == {expected}, _got")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


TASKS: list[dict] = [
    # --- A. Crear archivo de texto con contenido exacto (6) ---
    {
        "id": "a01",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo precio.txt con exactamente el texto 34.75",
        "check": exact_text("34.75", "precio.txt"),
    },
    {
        "id": "a02",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo ciudad.txt con exactamente la palabra Montevideo",
        "check": exact_text("Montevideo", "ciudad.txt"),
    },
    {
        "id": "a03",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo version.txt con exactamente el texto v2.3.1",
        "check": exact_text("v2.3.1", "version.txt"),
    },
    {
        "id": "a04",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo resumen.md con exactamente la línea # Resumen",
        "check": exact_text("# Resumen", "resumen.md"),
    },
    {
        "id": "a05",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo estado.txt con exactamente la palabra en_progreso",
        "check": exact_text("en_progreso", "estado.txt"),
    },
    {
        "id": "a06",
        "kind": "create_text",
        "files": {},
        "task": "Crea el archivo codigo.txt con exactamente el texto ZX-4821",
        "check": exact_text("ZX-4821", "codigo.txt"),
    },
    # --- B. Crear módulo Python con función (8) ---
    {
        "id": "b07",
        "kind": "create_fn",
        "files": {},
        "task": "Crea doble.py con una función duplicar(n) que devuelva n multiplicado por 2",
        "check": module_fn("doble", "duplicar", [("3", "6"), ("0", "0"), ("-4", "-8")]),
    },
    {
        "id": "b08",
        "kind": "create_fn",
        "files": {},
        "task": "Crea area.py con una función area_rect(base, altura) que devuelva base por altura",
        "check": module_fn(
            "area", "area_rect", [("2, 3", "6"), ("5, 0", "0"), ("1.5, 4", "6.0")]
        ),
    },
    {
        "id": "b09",
        "kind": "create_fn",
        "files": {},
        "task": "Crea mayus.py con una función gritar(texto) que devuelva texto en mayúsculas",
        "check": module_fn(
            "mayus", "gritar", [("'abc'", "'ABC'"), ("'Ya'", "'YA'"), ("''", "''")]
        ),
    },
    {
        "id": "b10",
        "kind": "create_fn",
        "files": {},
        "task": "Crea resta.py con una función restar(a, b) que devuelva a menos b",
        "check": module_fn("resta", "restar", [("9, 4", "5"), ("0, 5", "-5"), ("-2, -2", "0")]),
    },
    {
        "id": "b11",
        "kind": "create_fn",
        "files": {},
        "task": "Crea promedio.py con una función promedio(a, b) que devuelva la media de a y b",
        "check": module_fn(
            "promedio", "promedio", [("2, 4", "3.0"), ("1, 2", "1.5"), ("-2, 2", "0.0")]
        ),
    },
    {
        "id": "b12",
        "kind": "create_fn",
        "files": {},
        "task": "Crea inverso.py con una función invertir(texto) que devuelva texto al revés",
        "check": module_fn(
            "inverso", "invertir", [("'abc'", "'cba'"), ("'12'", "'21'"), ("''", "''")]
        ),
    },
    {
        "id": "b13",
        "kind": "create_fn",
        "files": {},
        "task": "Crea paridad.py con una función es_par(n) que devuelva True si n es par y False si no",
        "check": module_fn(
            "paridad", "es_par", [("4", "True"), ("7", "False"), ("0", "True")]
        ),
    },
    {
        "id": "b14",
        "kind": "create_fn",
        "files": {},
        "task": "Crea largo.py con una función largo(texto) que devuelva el número de caracteres",
        "check": module_fn("largo", "largo", [("'abcd'", "4"), ("''", "0"), ("'xy'", "2")]),
    },
    # --- C. Corregir módulo Python existente (8) ---
    {
        "id": "c15",
        "kind": "fix_fn",
        "files": {"tiempo.py": "def minutos(horas):\n    return 0\n"},
        "task": "Corrige tiempo.py para que minutos(horas) devuelva horas multiplicado por 60",
        "check": module_fn("tiempo", "minutos", [("2", "120"), ("0", "0"), ("1.5", "90.0")]),
    },
    {
        "id": "c16",
        "kind": "fix_fn",
        "files": {"descuento.py": "def precio_final(precio):\n    return precio\n"},
        "task": "Corrige descuento.py para que precio_final(precio) aplique un descuento del 15 por ciento",
        "check": module_fn(
            "descuento", "precio_final", [("100", "85.0"), ("200", "170.0"), ("0", "0.0")]
        ),
    },
    {
        "id": "c17",
        "kind": "fix_fn",
        "files": {"etiqueta.py": "def etiqueta(nombre):\n    return nombre\n"},
        "task": "Corrige etiqueta.py para que etiqueta(nombre) devuelva el nombre precedido por '# '",
        "check": module_fn(
            "etiqueta", "etiqueta", [("'abc'", "'# abc'"), ("'x'", "'# x'"), ("''", "'# '")]
        ),
    },
    {
        "id": "c18",
        "kind": "fix_fn",
        "files": {"absoluto.py": "def absoluto(n):\n    return n\n"},
        "task": "Corrige absoluto.py para que absoluto(n) devuelva el valor absoluto de n",
        "check": module_fn("absoluto", "absoluto", [("-5", "5"), ("5", "5"), ("0", "0")]),
    },
    {
        "id": "c19",
        "kind": "fix_fn",
        "files": {"maximo.py": "def mayor(a, b):\n    return a\n"},
        "task": "Corrige maximo.py para que mayor(a, b) devuelva el mayor de los dos",
        "check": module_fn("maximo", "mayor", [("3, 8", "8"), ("9, 2", "9"), ("4, 4", "4")]),
    },
    {
        "id": "c20",
        "kind": "fix_fn",
        "files": {"conteo.py": "def palabras(texto):\n    return 1\n"},
        "task": "Corrige conteo.py para que palabras(texto) devuelva cuántas palabras tiene texto",
        "check": module_fn(
            "conteo", "palabras", [("'a b c'", "3"), ("'uno'", "1"), ("'dos tres'", "2")]
        ),
    },
    {
        "id": "c21",
        "kind": "fix_fn",
        "files": {"inicial.py": "def inicial(nombre):\n    return 'X'\n"},
        "task": "Corrige inicial.py para que inicial(nombre) devuelva el primer carácter de nombre",
        "check": module_fn(
            "inicial", "inicial", [("'ana'", "'a'"), ("'Zoe'", "'Z'"), ("'7up'", "'7'")]
        ),
    },
    {
        "id": "c22",
        "kind": "fix_fn",
        "files": {"unir.py": "def unir(a, b):\n    return a\n"},
        "task": "Corrige unir.py para que unir(a, b) devuelva a y b separados por un espacio",
        "check": module_fn(
            "unir", "unir", [("'a', 'b'", "'a b'"), ("'x', 'y'", "'x y'"), ("'', 'z'", "' z'")]
        ),
    },
    # --- D. Cambiar el contenido de un archivo existente (4) ---
    {
        "id": "d23",
        "kind": "edit_text",
        "files": {"puerto.txt": "8080\n"},
        "task": "Cambia el contenido de puerto.txt de 8080 a 9090",
        "check": exact_text("9090", "puerto.txt"),
    },
    {
        "id": "d24",
        "kind": "edit_text",
        "files": {"origen.txt": "viejo\n"},
        "task": "Cambia el contenido de origen.txt de viejo a renovado",
        "check": exact_text("renovado", "origen.txt"),
    },
    {
        "id": "d25",
        "kind": "edit_text",
        "files": {"limite.txt": "10\n"},
        "task": "Cambia el contenido de limite.txt de 10 a 25",
        "check": exact_text("25", "limite.txt"),
    },
    {
        "id": "d26",
        "kind": "edit_text",
        "files": {"tema.txt": "claro\n"},
        "task": "Cambia el contenido de tema.txt de claro a oscuro",
        "check": exact_text("oscuro", "tema.txt"),
    },
    # --- E. Crear archivos de varias líneas / constantes (6) ---
    {
        "id": "e27",
        "kind": "create_multiline",
        "files": {},
        "task": "Crea config.ini con exactamente dos líneas: [app] y puerto=7070",
        "check": exact_text("[app]\npuerto=7070", "config.ini"),
    },
    {
        "id": "e28",
        "kind": "create_multiline",
        "files": {},
        "task": "Crea secuencia.txt con exactamente tres líneas: alfa, beta y gamma",
        "check": exact_text("alfa\nbeta\ngamma", "secuencia.txt"),
    },
    {
        "id": "e29",
        "kind": "create_multiline",
        "files": {},
        "task": "Crea guia.md con exactamente el texto: # Guia y en la segunda línea Paso 1",
        "check": exact_text("# Guia\n\nPaso 1", "guia.md"),
    },
    {
        "id": "e30",
        "kind": "create_multiline",
        "files": {},
        "task": "Crea pares.txt con exactamente dos líneas: uno y dos",
        "check": exact_text("uno\ndos", "pares.txt"),
    },
    {
        "id": "e31",
        "kind": "create_const",
        "files": {},
        "task": "Crea constantes.py con exactamente la línea LIMITE = 17",
        "check": (
            "from pathlib import Path\n"
            "p = Path('constantes.py')\n"
            "assert p.is_file(), 'falta constantes.py'\n"
            "content = p.read_text(encoding='utf-8').strip()\n"
            "assert content == 'LIMITE = 17', f'contenido={content!r}'\n"
            "print('HIDDEN_OK')\n"
        ),
    },
    {
        "id": "e32",
        "kind": "create_json",
        "files": {},
        "task": "Crea estado.json con un objeto JSON que tenga activo en true",
        "check": (
            "import json\n"
            "from pathlib import Path\n"
            "p = Path('estado.json')\n"
            "assert p.is_file(), 'falta estado.json'\n"
            "data = json.loads(p.read_text(encoding='utf-8'))\n"
            "assert data == {'activo': True}, f'datos={data!r}'\n"
            "print('HIDDEN_OK')\n"
        ),
    },
]


def main() -> int:
    seen: set[str] = set()
    for task in TASKS:
        assert task["id"] not in seen, task["id"]
        seen.add(task["id"])
        assert "task" in task and "check" in task and "files" in task
        compile(task["check"], f"<check {task['id']}>", "exec")
    payload = {
        "schema": "lai.agentic_ab_tasks.v1",
        "created_at": "2026-12-18",
        "preregistration": "DOCS/PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md",
        "count": len(TASKS),
        "tasks": TASKS,
    }
    body = json.dumps(payload, indent=2, ensure_ascii=False, sort_keys=False) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(body, encoding="utf-8")
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    print(f"{OUT}  tasks={len(TASKS)}  sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
