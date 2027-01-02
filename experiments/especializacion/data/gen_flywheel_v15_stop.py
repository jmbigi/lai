#!/usr/bin/env python3
"""Genera flywheel v15: ensenar al modelo a TERMINAR tras el resultado OK de la tool.

Diagnostico del E2E v14 (Regla 39, 2027-01-02):
- El modelo crea hola.py con write_file, pero nunca emite texto final:
  vuelve a llamar a `edit` y corrompe el archivo ("Hola World", etc.).
- Su corpus (v10/v11) solo tenia turnos assistant de tool-call; no habia
  ejemplos de "tool result OK -> texto final corto sin JSON".

v15 anade muestras deterministas con esquema `messages` (user -> assistant
tool call -> role tool con el resultado EXACTO del arnes -> assistant texto
final en espanol). Se combinan con flywheel_v11_train.jsonl (459).

Salidas:
- flywheel_v15_stop_train.jsonl  (solo las muestras nuevas)
- flywheel_v15_train.jsonl       (v11_train + nuevas, orden determinista)
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

DATA = Path(__file__).resolve().parent

NAMES = [
    "hola", "saludo", "prueba", "bienvenida", "mensaje", "ejemplo",
    "demo", "tarea", "aviso", "nota", "salida", "inicio",
    "presentacion", "contador", "reporte", "bitacora",
]
MSGS = [
    "hola", "hola mundo", "Hola desde LAI", "buenos dias", "funciona",
    "sistema listo", "prueba correcta", "todo bien", "bienvenido a lai",
]
PHRASINGS = [
    "Crea {f}.py que imprima: {m}",
    "Escribe el archivo {f}.py con print del mensaje: {m}",
    "Crea un archivo {f}.py que muestre por pantalla: {m}",
    "Genera {f}.py para imprimir: {m}",
]
# (mensaje_actual, mensaje_nuevo)
EDIT_PAIRS = [
    ("hola", "hola desde lai"),
    ("hola mundo", "Hola desde LAI"),
    ("buenos dias", "buenas tardes"),
    ("funciona", "funciona correctamente"),
    ("prueba", "prueba superada"),
    ("todo bien", "todo perfecto"),
]
EDIT_FINAL = [
    "Listo. Edite {f}.py para que imprima: {m}.",
    "Hecho. {f}.py ahora imprime: {m}.",
    "Archivo {f}.py actualizado correctamente.",
]
CREATE_FINAL = [
    "Listo. Cree {f}.py que imprime: {m}.",
    "Archivo {f}.py creado correctamente.",
    "He creado {f}.py con el mensaje solicitado.",
    "Listo: {f}.py imprime '{m}'.",
]


def write_call(path: str, content: str) -> str:
    return json.dumps(
        {"tool": "write_file", "args": {"path": path, "content": content}},
        ensure_ascii=False,
    )


def edit_call(path: str, old: str, new: str) -> str:
    return json.dumps(
        {
            "tool": "edit",
            "args": {"path": path, "old_string": old, "new_string": new},
        },
        ensure_ascii=False,
    )


def read_call(path: str) -> str:
    return json.dumps({"tool": "read_file", "args": {"path": path}}, ensure_ascii=False)


def write_result(path: str, content: str) -> str:
    return f"Written to {path} ({len(content.encode('utf-8'))} chars)"


def edit_result(path: str, before: int = 1, after: int = 1) -> str:
    return f"Edited {path}: 1 reemplazo(s), {before} \u2192 {after} l\u00edneas"


def read_result(path: str, line: str) -> str:
    return f"{path}: lines 1-1 of 1\n     1\t{line}"


def create_sample(name: str, msg: str, phrasing: str, variant: int) -> dict:
    f = f"{name}.py"
    content = f"print('{msg}')"
    final = CREATE_FINAL[variant % len(CREATE_FINAL)].format(f=f, m=msg)
    return {
        "kind": "stop_create",
        "family": "create_direct",
        "source": "v15_stop",
        "messages": [
            {"role": "user", "content": phrasing.format(f=name, m=msg)},
            {"role": "assistant", "content": write_call(f, content)},
            {"role": "tool", "content": write_result(f, content)},
            {"role": "assistant", "content": final},
        ],
    }


def canonical_create(variant: int) -> dict:
    f = "hola.py"
    content = "print('hola')"
    final = [
        "Listo. Cree hola.py que imprime: hola.",
        "Archivo hola.py creado correctamente.",
        "He creado hola.py con el mensaje solicitado.",
        "Listo: hola.py imprime 'hola'.",
    ][variant % 4]
    return {
        "kind": "stop_create",
        "family": "canonical",
        "source": "v15_stop",
        "messages": [
            {"role": "user", "content": "Crea hola.py que imprima: hola"},
            {"role": "assistant", "content": write_call(f, content)},
            {"role": "tool", "content": write_result(f, content)},
            {"role": "assistant", "content": final},
        ],
    }


def edit_direct_sample(name: str, old: str, new: str, variant: int) -> dict:
    f = f"{name}.py"
    old_content = f"print('{old}')"
    new_content = f"print('{new}')"
    final = EDIT_FINAL[variant % len(EDIT_FINAL)].format(f=f, m=new)
    return {
        "kind": "stop_edit",
        "family": "edit_direct",
        "source": "v15_stop",
        "messages": [
            {"role": "user", "content": f"Edita {f} para que imprima: {new}"},
            {"role": "assistant", "content": edit_call(f, old_content, new_content)},
            {"role": "tool", "content": edit_result(f)},
            {"role": "assistant", "content": final},
        ],
    }


def edit_read_sample(name: str, old: str, new: str, variant: int) -> dict:
    f = f"{name}.py"
    old_content = f"print('{old}')"
    new_content = f"print('{new}')"
    final = EDIT_FINAL[variant % len(EDIT_FINAL)].format(f=f, m=new)
    return {
        "kind": "stop_edit",
        "family": "read_edit_direct",
        "source": "v15_stop",
        "messages": [
            {"role": "user", "content": f"Edita {f} para que imprima: {new}"},
            {"role": "assistant", "content": read_call(f)},
            {"role": "tool", "content": read_result(f, old_content)},
            {"role": "assistant", "content": edit_call(f, old_content, new_content)},
            {"role": "tool", "content": edit_result(f)},
            {"role": "assistant", "content": final},
        ],
    }


def main() -> int:
    samples: list[dict] = []

    # A. Creacion directa: 4 phrasings x 16 nombres = 64
    for pi, phrasing in enumerate(PHRASINGS):
        for i in range(len(NAMES)):
            name = NAMES[i]
            msg = MSGS[i % len(MSGS)]
            samples.append(create_sample(name, msg, phrasing, pi + i))

    # Canonica explicita (4 variantes de texto final) para el caso Regla 39.
    for v in range(4):
        samples.append(canonical_create(v))

    # B. Edicion directa: 6 pares x 2 variantes de texto final = 12
    for i, (old, new) in enumerate(EDIT_PAIRS):
        for v in range(2):
            samples.append(edit_direct_sample("hola", old, new, i + v))

    # C. Lectura -> edicion -> final: 6 pares x 2 variantes = 12
    for i, (old, new) in enumerate(EDIT_PAIRS):
        for v in range(2):
            samples.append(edit_read_sample("hola", old, new, i + v + 1))

    # Dedupe determinista por contenido de messages
    seen: set[str] = set()
    unique: list[dict] = []
    for s in samples:
        key = json.dumps(s["messages"], ensure_ascii=False, sort_keys=True)
        if key in seen:
            continue
        seen.add(key)
        unique.append(s)
    samples = unique

    stop_path = DATA / "flywheel_v15_stop_train.jsonl"
    with stop_path.open("w", encoding="utf-8", newline="\n") as fh:
        for s in samples:
            fh.write(json.dumps(s, ensure_ascii=False) + "\n")

    base_path = DATA / "flywheel_v11_train.jsonl"
    combined_path = DATA / "flywheel_v15_train.jsonl"
    n_base = 0
    with combined_path.open("w", encoding="utf-8", newline="\n") as out:
        with base_path.open("r", encoding="utf-8") as base:
            for line in base:
                line = line.strip()
                if not line:
                    continue
                out.write(line + "\n")
                n_base += 1
        for s in samples:
            out.write(json.dumps(s, ensure_ascii=False) + "\n")

    kinds: dict[str, int] = {}
    for s in samples:
        kinds[s["kind"]] = kinds.get(s["kind"], 0) + 1
    print(f"v15_stop={len(samples)} kinds={kinds}")
    print(f"base={n_base} v15_train={n_base + len(samples)}")
    print(f"escrito: {stop_path.name}, {combined_path.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
