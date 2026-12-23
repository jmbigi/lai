#!/usr/bin/env python3
"""Comprueba si el equipo puede ejecutar el entrenamiento LoRA en CPU.

No importa torch, transformers ni peft: solo inspecciona rutas y módulos. Así
se puede preparar el experimento en un equipo sin GPU (y sin descargar nada)
antes de lanzar un entrenamiento que tarde horas.

Salida legible por defecto; `--json` para integrarlo en un informe. Devuelve
código 1 si falta el modelo o el dataset, y 0 si solo faltan dependencias
(opcionalmente `--require-deps` las convierte en error).
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

DEPS = ("torch", "transformers", "peft", "datasets", "accelerate", "safetensors")


def module_available(name: str) -> bool:
    try:
        return importlib.util.find_spec(name) is not None
    except (ImportError, AttributeError):
        return False


def check_model(path: Path) -> dict:
    result = {"path": str(path), "exists": path.is_dir(), "files": [], "problems": []}
    if not result["exists"]:
        result["problems"].append("modelo no encontrado")
        return result
    result["files"] = sorted(item.name for item in path.iterdir() if item.is_file())
    if "config.json" not in result["files"]:
        result["problems"].append("falta config.json")
    if not any(name.endswith((".safetensors", ".bin")) for name in result["files"]):
        result["problems"].append("faltan pesos (.safetensors o .bin)")
    tokenizer_files = ("tokenizer.json", "tokenizer_config.json", "vocab.json")
    if not any(name in result["files"] for name in tokenizer_files):
        result["problems"].append("faltan ficheros de tokenizer")
    return result


def check_jsonl(path: Path) -> dict:
    result = {"path": str(path), "exists": path.is_file(), "rows": 0, "problems": []}
    if not result["exists"]:
        result["problems"].append("dataset no encontrado")
        return result
    try:
        with path.open("r", encoding="utf-8") as handle:
            for line_no, line in enumerate(handle, 1):
                line = line.strip()
                if not line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError as exc:
                    result["problems"].append("{}:{}: JSON inválido: {}".format(path, line_no, exc))
                    continue
                if not isinstance(row, dict) or "prompt" not in row or "completion" not in row:
                    result["problems"].append(
                        "{}:{}: falta prompt o completion".format(path, line_no)
                    )
                    continue
                if not str(row["prompt"]).strip() or not str(row["completion"]).strip():
                    result["problems"].append(
                        "{}:{}: prompt o completion vacío".format(path, line_no)
                    )
                    continue
                result["rows"] += 1
    except OSError as exc:
        result["problems"].append(str(exc))
    return result


def build_report(args: argparse.Namespace) -> dict:
    model = check_model(Path(args.model).resolve())
    train = check_jsonl(Path(args.train).resolve())
    val = check_jsonl(Path(args.val).resolve()) if args.val else None
    deps = {name: module_available(name) for name in DEPS}
    problems = list(model["problems"]) + list(train["problems"])
    if val is not None:
        problems.extend(val["problems"])
    missing_deps = [name for name, available in deps.items() if not available]
    return {
        "model": model,
        "train": train,
        "val": val,
        "deps": deps,
        "missing_deps": missing_deps,
        "problems": problems,
        "ready_for_training": not problems and not missing_deps,
        "ready_for_validation": not problems,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="models/qwen2.5-coder-0.5b-instruct")
    parser.add_argument(
        "--train", default="experiments/especializacion/data/flywheel_v10_train.jsonl"
    )
    parser.add_argument("--val", default="experiments/especializacion/data/flywheel_v10_val.jsonl")
    parser.add_argument("--json", action="store_true", help="imprime el informe como JSON")
    parser.add_argument(
        "--require-deps",
        action="store_true",
        help="devuelve error si falta alguna dependencia de entrenamiento",
    )
    args = parser.parse_args()
    report = build_report(args)

    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        print("CPU readiness (sin importar torch/peft)")
        print("  modelo: {} -> {}".format(report["model"]["path"], "OK" if not report["model"]["problems"] else "FALTA"))
        print("  train:  {} filas -> {}".format(report["train"]["rows"], "OK" if not report["train"]["problems"] else "FALTA"))
        if report["val"] is not None:
            print("  val:    {} filas -> {}".format(report["val"]["rows"], "OK" if not report["val"]["problems"] else "FALTA"))
        print("  deps:   {}".format(", ".join(report["missing_deps"]) or "todas presentes"))
        print("  listo para validar: {}".format(report["ready_for_validation"]))
        print("  listo para entrenar: {}".format(report["ready_for_training"]))
        for problem in report["problems"]:
            print("  ! {}".format(problem))

    if report["problems"]:
        return 1
    if args.require_deps and report["missing_deps"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
