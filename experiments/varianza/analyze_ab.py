#!/usr/bin/env python3
"""Etapa 5 — Analizar el A/B de varianza y generar el informe con estadística.

Lee el JSON de `experiments/varianza/measure_variance.py` (runs con `status`,
`valid`, `variant`, `repeat`, `task`) y produce:

- tasa por variante con intervalo de Wilson (Regla 12),
- comparación **pareada** por tarea y repetición (McNemar exacto),
- dispersión entre repeticiones (sd) y repeticiones necesarias,
- desglose por estado (ok / fail / timeout / inválido),
- bloque de contexto (binario, commit, modelo, parámetros) para auditoría.

Reutiliza `wilson_interval` (swebench/estimate.py) y `mcnemar`
(swebench/compare.py) en lugar de duplicar la estadística (P1.5).

Uso:
    python3 experiments/varianza/analyze_ab.py \
        --json experiments/varianza/ab_2026-12-08.json \
        --out DOCS/AB_VARIANZA_2026-12-08.md
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(REPO / "swebench"))

from compare import mcnemar  # noqa: E402
from estimate import wilson_interval  # noqa: E402


def stats(values: list[float]) -> tuple[float, float, float, float]:
    n = len(values)
    if n == 0:
        return (0.0, 0.0, 0.0, 0.0)
    mean = sum(values) / n
    if n == 1:
        return (mean, 0.0, values[0], values[0])
    var = sum((v - mean) ** 2 for v in values) / (n - 1)
    return (mean, math.sqrt(var), min(values), max(values))


def required_repeats(sd: float, mde: float, z_alpha: float = 1.96, z_beta: float = 0.84) -> int | None:
    if mde <= 0:
        return None
    return max(2, math.ceil(((z_alpha + z_beta) * sd / mde) ** 2))


def as_compare_payload(rows: list[dict]) -> dict:
    """Adapta los runs al formato que espera `compare.mcnemar`."""
    return {
        "instances": [
            {"instance_id": f"{r['task']}#{r['repeat']}", "resolved": bool(r["success"])}
            for r in rows
        ]
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--json", required=True)
    ap.add_argument("--out", default=None)
    ap.add_argument("--mde", type=float, default=0.2)
    args = ap.parse_args(argv)

    data = json.loads(Path(args.json).read_text(encoding="utf-8"))
    runs: list[dict] = data.get("runs", [])
    ctx: dict = data.get("context", {})
    if not runs:
        print("no hay runs en el JSON", file=sys.stderr)
        return 2

    variants = sorted({r["variant"] for r in runs})
    repeats = sorted({r["repeat"] for r in runs})
    tasks = sorted({r["task"] for r in runs})

    lines = [
        "# A/B clásico vs jerárquico — análisis estadístico",
        "",
        f"- **Modelo:** `{ctx.get('model', '?')}` · **Tareas:** {len(tasks)} · "
        f"**Repeticiones:** {len(repeats)} · **Runs:** {len(runs)}",
        f"- **Temperatura:** {ctx.get('temperature', '?')} · "
        f"**Timeout:** {ctx.get('timeout_s', '?')} s · "
        f"**Iteraciones máx.:** {ctx.get('max_iterations', '?')}",
        f"- **Binario sha256:** `{str(ctx.get('lai_binary_sha256'))[:16]}…` · "
        f"**Commit:** `{str(ctx.get('git_commit'))[:7]}`",
        "- **Estado:** PRELIMINAR si la muestra es pequeña (Regla 12). No declara",
        "  superioridad salvo que el test pareado lo respalde.",
        "",
    ]

    # ---- 1. Tasa global con Wilson -------------------------------------
    lines += ["## 1. Tasa de éxito global (IC 95 % de Wilson)", "",
              "| Variante | Resueltas | Runs válidos | Tasa | IC 95 % |",
              "|---|---:|---:|---:|---|"]
    per_variant_rows: dict[str, list[dict]] = {}
    for v in variants:
        rows = [r for r in runs if r["variant"] == v and r.get("valid", True)]
        per_variant_rows[v] = rows
        ok = sum(1 for r in rows if r["success"])
        n = len(rows)
        lo, hi = wilson_interval(ok, n)
        lines.append(f"| `{v}` | {ok} | {n} | {ok / n * 100:.1f} % | "
                     f"[{lo * 100:.1f} – {hi * 100:.1f} %] |" if n else
                     f"| `{v}` | 0 | 0 | — | — |")

    # ---- 2. Desglose por estado ----------------------------------------
    lines += ["", "## 2. Desglose por estado", "",
              "| Variante | ok | fail | timeout | inválido |", "|---|---:|---:|---:|---:|"]
    for v in variants:
        c = Counter(r.get("status", "ok" if r["success"] else "fail")
                    for r in runs if r["variant"] == v)
        lines.append(f"| `{v}` | {c.get('ok', 0)} | {c.get('fail', 0)} | "
                     f"{c.get('timeout', 0)} | {c.get('invalid', 0)} |")

    # ---- 3. Tasa entre completadas (sin timeouts) ----------------------
    lines += ["", "### Tasa entre corridas completadas (timeouts excluidos)", "",
              "| Variante | Resueltas | Completadas | Tasa | IC 95 % |",
              "|---|---:|---:|---:|---|"]
    for v in variants:
        rows = [r for r in per_variant_rows[v] if r.get("status") != "timeout"]
        ok = sum(1 for r in rows if r["success"])
        n = len(rows)
        lo, hi = wilson_interval(ok, n)
        lines.append(f"| `{v}` | {ok} | {n} | {ok / n * 100:.1f} % | "
                     f"[{lo * 100:.1f} – {hi * 100:.1f} %] |" if n else
                     f"| `{v}` | 0 | 0 | — | — |")

    # ---- 4. Dispersión entre repeticiones ------------------------------
    lines += ["", "## 3. Dispersión entre repeticiones", "",
              "| Variante | " + " | ".join(f"r{i}" for i in repeats) + " | media | sd | rango |",
              "|---|" + "---|" * len(repeats) + "---|---:|---|"]
    summary = {}
    for v in variants:
        per_repeat = []
        for rep in repeats:
            rs = [r for r in per_variant_rows[v] if r["repeat"] == rep]
            per_repeat.append(sum(1 for r in rs if r["success"]) / len(rs) if rs else None)
        vals = [p for p in per_repeat if p is not None]
        mean, sd, lo, hi = stats(vals)
        summary[v] = {"mean": mean, "sd": sd, "per_repeat": per_repeat}
        cells = " | ".join("—" if p is None else f"{p * 100:.0f} %" for p in per_repeat)
        lines.append(f"| `{v}` | {cells} | {mean * 100:.1f} % | {sd * 100:.1f} pp | "
                     f"{lo * 100:.0f}–{hi * 100:.0f} % |")

    lines += ["", "### Repeticiones necesarias", ""]
    for v, s in summary.items():
        n = required_repeats(s["sd"], args.mde)
        lines.append(f"- `{v}`: sd = {s['sd'] * 100:.1f} pp → **{n}** repeticiones por "
                     f"variante para detectar {args.mde * 100:.0f} pp (α=0.05, potencia 0.8).")

    # ---- 5. Comparación pareada ----------------------------------------
    lines += ["", "## 4. Comparación pareada (McNemar exacto)", ""]
    if len(variants) >= 2:
        a, b = variants[0], variants[1]
        payload_a = as_compare_payload(per_variant_rows[a])
        payload_b = as_compare_payload(per_variant_rows[b])
        mc = mcnemar(payload_a, payload_b)
        if mc:
            lines += [
                f"Pares `{a}` vs `{b}` sobre las mismas tareas y repeticiones:",
                "",
                f"- compartidos: **{mc['shared']}**",
                f"- solo `{a}`: **{mc['a_only']}** · solo `{b}`: **{mc['b_only']}**",
                f"- ambos: {mc['both']} · ninguno: {mc['neither']}",
                f"- **p = {mc['p_value']:.4g}** ({mc.get('method', '')})",
                "",
            ]
            if mc["p_value"] >= 0.05:
                lines.append("**No significativo** (p ≥ 0.05): los datos no permiten "
                             "afirmar que una variante sea mejor.")
            else:
                lines.append(f"**Significativo** (p < 0.05): hay evidencia de diferencia "
                             f"a favor de `{a if mc['a_only'] > mc['b_only'] else b}`.")
            lines.append("")

    # ---- 6. Por tarea ---------------------------------------------------
    lines += ["## 5. Resultado por tarea (todas las repeticiones)", "",
              "| Tarea | " + " | ".join(variants) + " |",
              "|---|" + "---|" * len(variants)]
    for t in tasks:
        cells = []
        for v in variants:
            rs = [r for r in per_variant_rows[v] if r["task"] == t]
            ok = sum(1 for r in rs if r["success"])
            cells.append(f"{ok}/{len(rs)}")
        lines.append(f"| `{t}` | " + " | ".join(cells) + " |")

    # ---- 7. Duración ----------------------------------------------------
    lines += ["", "## 6. Duración media por tarea (s)", "",
              "| Variante | " + " | ".join(tasks) + " |",
              "|---|" + "---|" * len(tasks)]
    for v in variants:
        cells = []
        for t in tasks:
            rs = [r["duration_s"] for r in per_variant_rows[v] if r["task"] == t]
            cells.append(f"{sum(rs) / len(rs):.0f}" if rs else "—")
        lines.append(f"| `{v}` | " + " | ".join(cells) + " |")

    # ---- 8. Límite honesto ---------------------------------------------
    lines += [
        "",
        "## 7. Límite honesto",
        "",
        "Los resultados son de **un hardware de gama baja** (una sola GPU, modelo",
        "8B cuantizado) y de **una muestra finita**. El intervalo de Wilson y el",
        "test de McNemar acotan la incertidumbre, pero no convierten una diferencia",
        "en universal. Cualquier cifra que se cite fuera de este informe debe",
        "arrastrar su n y su IC (Regla 12).",
        "",
        "Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)",
        "",
    ]

    md = "\n".join(lines)
    print(md)
    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
        print(f"\nEscrito en {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
