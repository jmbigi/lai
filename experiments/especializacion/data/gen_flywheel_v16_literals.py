#!/usr/bin/env python3
"""Genera flywheel v16: edicion de literales exactos (print con expresiones).

Diagnostico de la reevaluacion post-fix v15 (2027-01-02, Regla 39):
- Con FUZZY_EDIT_THRESHOLD=0.97 el arnes ya no corrompe suma.py, pero el
  modelo repite 4 veces el mismo `edit` invalido:
  old_string="print('2 + 2')" contra el archivo "print('2 + 2 = 4')".
- El modelo no llama a read_file, recorta el literal y no copia la linea
  exacta que la pista del error le ofrece. El corpus v15 solo edita mensajes
  planos ("hola", "buenas tardes") sin operadores ni signo '='.

v16 anade 96 muestras deterministas de lectura -> edicion exacta de la linea
completa `print('expr')` -> final, con nombres y expresiones aritmeticas
nuevas, disjuntas de la suite held-out v15 (auditoria mecanica incluida).

Salidas:
- flywheel_v16_literals_train.jsonl  (solo las muestras nuevas)
- flywheel_v16_train.jsonl           (flywheel_v15_train + nuevas)
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

DATA = Path(__file__).resolve().parent
REPO = DATA.parents[2]
SUITE = REPO / "experiments/especializacion/regla39_suite_generalizacion.json"

# Nombres y expresiones nuevos: no contienen ningun token de la suite v15.
NAMES = [
    "resta", "producto", "cociente", "potencia", "area", "perimetro",
    "volumen", "promedio", "importe", "descuento", "propina", "interes",
]
# (expresion_actual, expresion_nueva); incluye casos con prefijo comun para
# forzar a copiar la linea completa (incluido el sufijo " = resultado").
EXPR_PAIRS = [
    ("4 + 4 = 8", "4 + 5 = 9"),
    ("7 + 2 = 9", "7 + 3 = 10"),
    ("10 - 3 = 7", "10 - 4 = 6"),
    ("20 - 8 = 12", "15 - 6 = 9"),
    ("6 * 7 = 42", "6 * 8 = 48"),
    ("8 * 4 = 32", "5 * 6 = 30"),
    ("8 / 2 = 4", "18 / 3 = 6"),
    ("5 ** 2 = 25", "10 / 5 = 2"),
]
EDIT_PHRASINGS = [
    "Edita {f}.py para que imprima: {new}",
    "Modifica {f}.py para que muestre por pantalla: {new}",
    "Cambia la salida de {f}.py a: {new}",
    "Actualiza {f}.py para que imprima exactamente: {new}",
]
EDIT_FINAL = [
    "Listo. Edite {f} para que imprima: {new}.",
    "Hecho. {f} ahora imprime: {new}.",
    "Archivo {f} actualizado correctamente.",
    "Listo: {f} imprime '{new}'.",
]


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


def edit_result(path: str, before: int = 1, after: int = 1) -> str:
    return f"Edited {path}: 1 reemplazo(s), {before} \u2192 {after} l\u00edneas"


def read_result(path: str, line: str) -> str:
    return f"{path}: lines 1-1 of 1\n     1\t{line}"


def literal_edit_read_sample(name: str, old: str, new: str, variant: int) -> dict:
    f = f"{name}.py"
    old_content = f"print('{old}')"
    new_content = f"print('{new}')"
    phrasing = EDIT_PHRASINGS[variant % len(EDIT_PHRASINGS)]
    final = EDIT_FINAL[variant % len(EDIT_FINAL)].format(f=f, new=new)
    return {
        "kind": "literal_edit_read",
        "family": "read_edit_exact_literal",
        "source": "v16_literals",
        "messages": [
            {"role": "user", "content": phrasing.format(f=name, new=new)},
            {"role": "assistant", "content": read_call(f)},
            {"role": "tool", "content": read_result(f, old_content)},
            {"role": "assistant", "content": edit_call(f, old_content, new_content)},
            {"role": "tool", "content": edit_result(f)},
            {"role": "assistant", "content": final},
        ],
    }


def heldout_tokens() -> tuple[list[str], list[str]]:
    suite = json.loads(SUITE.read_text(encoding="utf-8"))
    names: set[str] = set()
    messages: set[str] = set()
    for pair in suite["pairs"]:
        names.add(pair["id"])
        for key in ("create_task", "edit_task"):
            task = pair[key]
            if ": " in task:
                messages.add(task.split(": ", 1)[1])
    return sorted(names), sorted(messages)


def assert_no_heldout(rows: list[dict], label: str, *, bare_names: bool) -> None:
    import re

    text = json.dumps(rows, ensure_ascii=False).lower()
    names, messages = heldout_tokens()
    hits: list[str] = []
    for name in names:
        if f"{name.lower()}.py" in text:
            hits.append(f"{name}.py")
        if bare_names and re.search(
            rf"(?<![a-z0-9_]){re.escape(name.lower())}(?![a-z0-9_])", text
        ):
            hits.append(name)
    for msg in messages:
        if msg.lower() in text:
            hits.append(msg)
    if hits:
        raise SystemExit(f"[v16] ERROR contaminacion held-out en {label}: {hits}")


def load_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def main() -> int:
    samples: list[dict] = []
    for ni, name in enumerate(NAMES):
        for pi, (old, new) in enumerate(EXPR_PAIRS):
            samples.append(literal_edit_read_sample(name, old, new, ni + pi))

    # Dedupe determinista por contenido de messages.
    seen: set[str] = set()
    unique: list[dict] = []
    for sample in samples:
        key = json.dumps(sample["messages"], ensure_ascii=False, sort_keys=True)
        if key in seen:
            continue
        seen.add(key)
        unique.append(sample)
    samples = unique

    assert_no_heldout(samples, "nuevas v16", bare_names=True)
    new_path = DATA / "flywheel_v16_literals_train.jsonl"
    with new_path.open("w", encoding="utf-8", newline="\n") as fh:
        for sample in samples:
            fh.write(json.dumps(sample, ensure_ascii=False) + "\n")

    base_path = DATA / "flywheel_v15_train.jsonl"
    base = load_jsonl(base_path)
    combined = base + samples
    assert_no_heldout(base, "base v15", bare_names=False)
    assert_no_heldout(combined, "combinado v16", bare_names=False)

    combined_path = DATA / "flywheel_v16_train.jsonl"
    with combined_path.open("w", encoding="utf-8", newline="\n") as out:
        for sample in combined:
            out.write(json.dumps(sample, ensure_ascii=False) + "\n")

    print(f"v16_literals={len(samples)} base_v15={len(base)} v16_train={len(combined)}")
    print(
        "auditoria held-out: OK (nuevas sin nombres/mensajes v15; combinado sin "
        "archivos .py ni mensajes v15)"
    )
    print(
        "nota: base v15 contiene la palabra generica 'suma' en prompts legacy "
        "('la suma de los elementos'), no 'suma.py' ni tareas/mensajes held-out"
    )
    print(f"escrito: {new_path.name}, {combined_path.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
