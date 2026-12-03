"""Resume results.jsonl en tablas markdown con intervalo de confianza Wilson (Regla 12)."""

from __future__ import annotations

import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RESULTS = ROOT / "results.jsonl"


def wilson(k: int, n: int, z: float = 1.96) -> tuple[float, float]:
    if n == 0:
        return (0.0, 0.0)
    p = k / n
    denom = 1 + z * z / n
    center = (p + z * z / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    return (max(0.0, center - half), min(1.0, center + half))


def median(xs: list) -> float:
    xs = [x for x in xs if x is not None]
    if not xs:
        return 0
    xs = sorted(xs)
    mid = len(xs) // 2
    return xs[mid] if len(xs) % 2 else (xs[mid - 1] + xs[mid]) / 2


def _clean_files(files) -> list[str]:
    """Filtra artefactos de ejecución registrados por versiones anteriores del runner."""
    out = []
    for f in files or []:
        parts = set(f.replace("\\", "/").split("/"))
        if "__pycache__" in parts or ".pytest_cache" in parts or f.endswith(".pyc"):
            continue
        out.append(f)
    return out


# Tareas de la primera tanda (fáciles, efecto techo) y de la segunda (duras).
TIER = {
    "task1_bug": "fácil",
    "task2_feature": "fácil",
    "task3_refactor": "fácil",
    "task4_bug_hidden": "difícil",
    "task5_algo": "difícil",
    "task6_state": "difícil",
    "task7_rust_bug": "fácil",
    "task8_rust_feature": "difícil",
    "task9_js_bug": "fácil",
    "task10_go_bug": "fácil",
}


def table(rows: list[dict], title: str) -> None:
    by_harness: dict[str, list[dict]] = {}
    for r in rows:
        by_harness.setdefault(r["harness"], []).append(r)

    print(f"### {title}")
    print()
    print(
        "| Harness | Resueltas | IC95% (Wilson) | Tiempo medio (s) | Pasos (med) "
        "| Prompt tok (med) | Prompt tok/paso | Completion tok (med) | Tool calls (med) |"
    )
    print("|---|---|---|---|---|---|---|---|---|")
    for harness, rs in sorted(by_harness.items()):
        n = len(rs)
        k = sum(1 for r in rs if r["resolved"])
        lo, hi = wilson(k, n)
        steps = median([r.get("steps") for r in rs]) or 1
        pts = median([r.get("prompt_tokens") for r in rs])
        print(
            f"| {harness} | {k}/{n} ({100 * k / n:.0f}%) | {100 * lo:.0f}–{100 * hi:.0f}% "
            f'| {sum(r["agent_seconds"] for r in rs) / n:.1f} | {steps:.0f} | {pts:.0f} '
            f'| {pts / steps:.0f} | {median([r.get("completion_tokens") for r in rs]):.0f} '
            f'| {median([r.get("tool_calls") for r in rs]):.0f} |'
        )
    print()


def main() -> None:
    if not RESULTS.exists():
        print("Sin results.jsonl: ejecuta bench_runner.py primero.")
        return
    rows = [
        json.loads(line)
        for line in RESULTS.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]

    for tier in ("fácil", "difícil"):
        subset = [r for r in rows if TIER.get(r["task"]) == tier]
        if subset:
            table(subset, f"Tareas {tier}")

    table(rows, "Todas las tareas")

    print(
        "| Run | Tarea | Dificultad | Resuelto | s | pasos | prompt | completion | tools | tests tocados | archivos cambiados |"
    )
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for r in rows:
        print(
            f'| {r["run_id"]} | {r["task"]} | {TIER.get(r["task"], "?")} '
            f'| {"sí" if r["resolved"] else "no"} | {r["agent_seconds"]} '
            f'| {r.get("steps")} | {r.get("prompt_tokens")} | {r.get("completion_tokens")} '
            f'| {r.get("tool_calls")} | {"SÍ" if r.get("tests_modified") else "no"} '
            f'| {", ".join(_clean_files(r.get("files_changed"))) or "—"} |'
        )

    n = len(rows)
    print()
    if n < 30:
        print(
            f"> PRELIMINAR (n={n}): por debajo de 30 corridas no se puede afirmar "
            "superioridad de un harness sobre otro (Regla 12)."
        )


if __name__ == "__main__":
    main()
