#!/usr/bin/env python3
"""Genera el corpus de creación + edición para el adaptador v14 (Regla 39).

Motivación (Reglas 18/24/39): el adaptador v13 (`adapter-v13-flywheel`) se
entrenó SOLO con `flywheel_v10_train.jsonl` (174 muestras de edición sobre
archivos existentes; cero creación). En la prueba E2E de la Regla 39 el modelo
ignoró `write_file` y repitió `edit` sobre un archivo inexistente (2 intentos,
tarea canónica y con guidance explícita). Este generador crea datos de
CREACIÓN de `.py` con `print` (el suelo de la Regla 39) de forma determinista
y reproducible (sin RNG; listas fijas), más ediciones post-creación para el
paso B de la prueba.

Salidas:
  - flywheel_v11_create_train.jsonl  (solo lo generado aquí)
  - flywheel_v11_train.jsonl         (v10 (edición) + create_transcripts_v6
    (creación general) + generado aquí) — el que usa el entrenamiento v14.

Uso:
  python experiments/especializacion/data/gen_flywheel_v11_create.py
"""
from __future__ import annotations

import json
from pathlib import Path

DATA = Path(__file__).resolve().parent

NAMES = [
    "hola", "saludo", "prueba", "bienvenida", "mensaje", "ejemplo", "demo",
    "tarea", "aviso", "nota", "salida", "inicio", "presentacion", "contador",
    "reporte", "bitacora",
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
EDIT_PAIRS = [
    ("hola", "hola desde lai"),        # paso B canónico de la Regla 39
    ("hola mundo", "Hola desde LAI"),
    ("buenos dias", "buenas tardes"),
    ("funciona", "funciona correctamente"),
    ("prueba", "prueba superada"),
    ("todo bien", "todo perfecto"),
]


def write_file_call(path: str, content: str) -> str:
    return json.dumps(
        {"tool": "write_file", "args": {"path": path, "content": content}},
        ensure_ascii=False,
    )


def edit_call(path: str, old: str, new: str) -> str:
    return json.dumps(
        {"tool": "edit", "args": {"path": path, "old_string": old, "new_string": new}},
        ensure_ascii=False,
    )


def main() -> None:
    samples: list[dict] = []
    seen: set[tuple[str, str]] = set()

    def add(prompt: str, completion: str, kind: str, family: str) -> None:
        key = (prompt, completion)
        if key in seen:
            return
        seen.add(key)
        samples.append(
            {
                "prompt": prompt,
                "completion": completion,
                "kind": kind,
                "family": family,
                "source": "flywheel_v11_create",
            }
        )

    # 1) Creación DIRECTA: el primer tool call es write_file (coincide con la
    #    regla del sistema de `auto`: "your FIRST tool call MUST be write_file").
    i = 0
    for phrasing in PHRASINGS:
        for name in NAMES:
            msg = MSGS[i % len(MSGS)]
            task = phrasing.format(f=name, m=msg)
            add(
                f"Usuario: {task}\nAsistente: ",
                write_file_call(f"{name}.py", f"print('{msg}')"),
                "create_py_print",
                name,
            )
            i += 1

    # Canónica exacta de la Regla 39 (declarada: el smoke test del proyecto
    # aparece en el entrenamiento; la generalización se mide con variantes).
    add(
        "Usuario: Crea hola.py que imprima: hola\nAsistente: ",
        write_file_call("hola.py", "print('hola')"),
        "create_py_print",
        "hola",
    )

    # 2) Creación con read_file previo fallido (patrón de create_transcripts_v6):
    #    el modelo aprende a comprobar y crear cuando el archivo no existe.
    for name in ("hola", "saludo", "prueba", "mensaje", "ejemplo"):
        msg = "hola" if name == "hola" else MSGS[NAMES.index(name) % len(MSGS)]
        task = f"Crea {name}.py que imprima: {msg}"
        prompt = (
            f"Usuario: {task}\n"
            f'Asistente: {{"tool": "read_file", "args": {{"path": "{name}.py"}}}}\n'
            f"Herramienta (read_file): Error: {name}.py: No such file or directory\n"
            "Asistente: "
        )
        add(prompt, write_file_call(f"{name}.py", f"print('{msg}')"),
            "create_after_read_error", name)

    # 3) Edición POST-creación (paso B de la Regla 39): read_file devuelve el
    #    contenido actual y se pide cambiar el saludo.
    for name, (old_msg, new_msg) in zip(NAMES, EDIT_PAIRS * 3):
        task = f"Edita {name}.py para que imprima: {new_msg}"
        prompt = (
            f"Usuario: {task}\n"
            f'Asistente: {{"tool": "read_file", "args": {{"path": "{name}.py"}}}}\n'
            f"Herramienta (read_file):\nprint('{old_msg}')\n"
            "\nAsistente: "
        )
        add(
            prompt,
            edit_call(f"{name}.py", f"print('{old_msg}')", f"print('{new_msg}')"),
            "edit_py_print",
            name,
        )

    out_create = DATA / "flywheel_v11_create_train.jsonl"
    with out_create.open("w", encoding="utf-8", newline="\n") as fh:
        for s in samples:
            fh.write(json.dumps(s, ensure_ascii=False) + "\n")

    # Corpus combinado para el entrenamiento v14.
    combined: list[str] = []
    for fname in (
        "flywheel_v10_train.jsonl",        # edición (preserva el skill v13)
        "create_transcripts_v6.jsonl",     # creación general (txt/md/fn)
    ):
        p = DATA / fname
        combined.extend(p.read_text(encoding="utf-8").splitlines())
    combined.extend(
        json.dumps(s, ensure_ascii=False) for s in samples
    )
    out_train = DATA / "flywheel_v11_train.jsonl"
    out_train.write_text("\n".join(combined) + "\n", encoding="utf-8", newline="\n")

    print(f"generadas: {len(samples)} muestras -> {out_create.name}")
    print(f"combinado: {len(combined)} muestras -> {out_train.name}")


if __name__ == "__main__":
    main()
