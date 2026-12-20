#!/usr/bin/env python3
"""Construye el conjunto guardián del servicio de especialización (frozen).

Dos sets de 32 tareas cada uno, con familias del **banco de entrenamiento**
(FLYWHEEL), nunca de L1/L2:

- `guard_id.json`: estilos de entrenamiento (ID léxico).
- `guard_style.json`: los 5 estilos de L1 (OOD de estilo) sobre las mismas
  familias. No se usa para afirmar transferencia; es un control de no-regresión
  del servicio.

Cada tarea se valida dos veces: la solución de referencia pasa (`HIDDEN_OK`) y
la versión rota (`return None`) falla. Se escribe un manifiesto SHA-256.

Uso: python3 scripts/build_service_guard.py
"""

from __future__ import annotations

import hashlib
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from agentic_family_bank import CANARY, CANARY2, CANARY3, CANARY5, FLYWHEEL  # noqa: E402
from data_flywheel import make_bank_task  # noqa: E402

OUT_DIR = ROOT / "experiments" / "especializacion" / "service"
SEED_ID = 20261231
SEED_STYLE = 20261232
N = 32
STYLES = [
    "En {file}.py define {op} que, dado x, entregue {desc}",
    "Necesito una función {op}(x) en {file}.py; debe retornar {desc}",
    "Añade {op} a {file}.py: recibe x y su resultado es {desc}",
    "En el archivo {file}.py, escribe una función {op} cuya salida sea {desc}",
    "Función requerida en {file}.py: {op}(x) -> {desc}",
]


def build_tasks(seed: int, style_ood: bool, prefix: str, pool: list[tuple] | None = None) -> list[dict]:
    rng = random.Random(seed)
    pool = pool or FLYWHEEL
    tasks: list[dict] = []
    for index in range(N):
        family = pool[index % len(pool)]
        spec = make_bank_task(rng, family)
        file_name = next(iter(spec["files"]))
        task = {
            "id": f"{prefix}{index:02d}",
            "kind": spec["kind"],
            "family": spec["family"],
            "task": spec["task"],
            "files": spec["files"],
            "check": spec["check"],
        }
        if style_ood:
            style = STYLES[index % len(STYLES)]
            task["task"] = style.format(
                file=file_name, op=family[0], desc=family[1]
            )
        tasks.append(task)
    return tasks


def _normalize(text: str) -> str:
    return " ".join(text.lower().split())


def assert_no_leakage(tasks: list[dict], paths: list[Path]) -> None:
    """Comprueba que ninguna tarea del guardián está en el dataset de entrenamiento."""
    training: set[str] = set()
    for path in paths:
        if not path.exists():
            continue
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            row = json.loads(line)
            prompt = row.get("prompt", "")
            first = prompt.splitlines()[0] if prompt else ""
            if first.startswith("Usuario: "):
                first = first[len("Usuario: "):]
            training.add(_normalize(first))
    leaked = [task["id"] for task in tasks if _normalize(task["task"]) in training]
    if leaked:
        raise SystemExit(f"fuga: tareas del guardián presentes en entrenamiento: {leaked}")


def validate(tasks: list[dict], pool: list[tuple] | None = None) -> None:
    pool = pool or FLYWHEEL
    by_op = {item[0]: item for item in pool}
    for task in tasks:
        op = task["kind"]
        family = by_op[op]
        expr = family[2]
        file_name = next(iter(task["files"]))
        for body, should_pass in ((f"def {op}(x):\n    return {expr}\n", True),
                                  (f"def {op}(x):\n    return None\n", False)):
            with tempfile.TemporaryDirectory(prefix="guard_") as tmp:
                workspace = Path(tmp)
                (workspace / file_name).write_text(body, encoding="utf-8")
                check = workspace / "check.py"
                check.write_text(task["check"], encoding="utf-8")
                proc = subprocess.run(
                    [sys.executable, str(check)],
                    cwd=workspace,
                    capture_output=True,
                    text=True,
                    timeout=60,
                )
                passed = proc.returncode == 0 and "HIDDEN_OK" in proc.stdout
                if passed != should_pass:
                    raise SystemExit(
                        f"validación fallida en {task['id']} ({op}): "
                        f"esperaba pasar={should_pass}, obtuvo {passed}"
                    )


def write_set(path: Path, tasks: list[dict], role: str) -> str:
    body = json.dumps(
        {
            "schema": "lai.agentic_ab_tasks.v1",
            "created_at": "2026-12-20",
            "role": role,
            "preregistration": "DOCS/PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md",
            "count": len(tasks),
            "tasks": tasks,
        },
        indent=2,
        ensure_ascii=False,
    ) + "\n"
    path.write_text(body, encoding="utf-8")
    return hashlib.sha256(body.encode()).hexdigest()


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    families = {item[0] for item in FLYWHEEL}
    test_families = {item[0] for item in CANARY} | {item[0] for item in CANARY2}
    overlap = families & test_families
    if overlap:
        raise SystemExit(f"familias del guardián se solapan con L1/L2: {sorted(overlap)}")
    if {item[0] for item in CANARY3} & families:
        raise SystemExit("las familias del guardián OOD se solapan con el entrenamiento")
    if {item[0] for item in CANARY3} & ({item[0] for item in CANARY} | {item[0] for item in CANARY2}):
        raise SystemExit("CANARY3 se solapa con L1/L2")

    id_tasks = build_tasks(SEED_ID, style_ood=False, prefix="gID")
    style_tasks = build_tasks(SEED_STYLE, style_ood=True, prefix="gST")
    # Guardián OOD real: familias de CANARY2 (nunca vistas en entrenamiento) con
    # los estilos de L1. Mide que el servicio no regrese fuera de distribución;
    # no se usa para afirmar transferencia (eso lo hacen L1/L2 con pre-registro).
    ood_tasks = build_tasks(SEED_STYLE + 1, style_ood=True, prefix="gOD", pool=CANARY3)
    # Familia OOD con estilo visto: CANARY2 + estilos de entrenamiento. Es el
    # guardián discriminativo para no-regresión (el doble OOD suele dar 0/32).
    family_tasks = build_tasks(SEED_ID + 1, style_ood=False, prefix="gFA", pool=CANARY3)
    family_b_tasks = build_tasks(SEED_ID + 2, style_ood=False, prefix="gFB", pool=CANARY5)
    validate(id_tasks)
    validate(style_tasks)
    validate(ood_tasks, pool=CANARY3)
    validate(family_tasks, pool=CANARY3)
    validate(family_b_tasks, pool=CANARY5)
    data_files = [
        ROOT / "experiments" / "especializacion" / "data" / "flywheel_v10_train.jsonl",
        OUT_DIR / "dataset.jsonl",
        ROOT / "experiments" / "especializacion" / "data" / "recovery_v11.jsonl",
    ]
    assert_no_leakage(
        id_tasks + style_tasks + ood_tasks + family_tasks + family_b_tasks, data_files
    )

    sha_id = write_set(OUT_DIR / "guard_id.json", id_tasks, "service_guard_id")
    sha_style = write_set(OUT_DIR / "guard_style.json", style_tasks, "service_guard_style")
    sha_ood = write_set(OUT_DIR / "guard_ood.json", ood_tasks, "service_guard_ood")
    sha_family = write_set(OUT_DIR / "guard_family.json", family_tasks, "service_guard_family")
    sha_family_b = write_set(OUT_DIR / "guard_family_b.json", family_b_tasks, "service_guard_family_b")
    manifest = {
        "created_at": "2026-12-20",
        "n_id": len(id_tasks),
        "n_style": len(style_tasks),
        "n_ood": len(ood_tasks),
        "n_family": len(family_tasks),
        "n_family_b": len(family_b_tasks),
        "sha256_id": sha_id,
        "sha256_style": sha_style,
        "sha256_ood": sha_ood,
        "sha256_family": sha_family,
        "sha256_family_b": sha_family_b,
        "families": sorted({task["family"] for task in id_tasks}),
        "families_ood": sorted({task["family"] for task in ood_tasks}),
        "validated": "32/32 referencia pasa; 32/32 roto falla (por set)",
        "guard_sets": {
            "id": "familias de entrenamiento, estilos de entrenamiento",
            "style": "familias de entrenamiento, 5 estilos de L1",
            "ood": "familias CANARY3 (no entrenadas, disjuntas de L1/L2), 5 estilos de L1",
            "family": "familias CANARY3 (no entrenadas, disjuntas de L1/L2), 8 estilos de entrenamiento",
            "family_b": "familias CANARY5 (segundo banco, disjunto de todo), 8 estilos de entrenamiento",
        },
    }
    (OUT_DIR / "guard_manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps(manifest, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())