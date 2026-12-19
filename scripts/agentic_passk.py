#!/usr/bin/env python3
"""pass@k con verificador sobre una batería agéntica (REQ-053).

Reutiliza `scripts/agentic_ab.py` (mismo aislamiento, verificador oculto y
configuración) y ejecuta `k` intentos por tarea y brazo. Éxito pass@k = al
menos uno de los k intentos pasa el verificador (best-of-k con oráculo
perfecto).

Uso:
    python3 scripts/agentic_passk.py --k 3 --json-out experiments/agentic_ab/runs/passk-canary2.json
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import agentic_ab as ab  # noqa: E402


def pass_at_k(successes_per_task: list[bool], k: int, n: int) -> float:
    """Estimador insesgado de pass@k (Chen et al. 2021) para n intentos."""
    c = sum(successes_per_task)
    if n - c < k:
        return 1.0
    return 1.0 - math.comb(n - c, k) / math.comb(n, k)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", default=str(ab.ROOT / "experiments" / "agentic_ab" / "canary_v2.json"))
    parser.add_argument("--lai", default=str(ab.DEFAULT_LAI))
    parser.add_argument("--base-url-base", default="http://127.0.0.1:18080/v1")
    parser.add_argument("--model-base", default="base-0.5b")
    parser.add_argument("--base-url-adapted", default="http://127.0.0.1:18081/v1")
    parser.add_argument("--model-adapted", default="adapted-0.5b")
    parser.add_argument("--profile", default="atomic")
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--temperature", default="0.2")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--k", type=int, default=3)
    parser.add_argument("--parallel-pairs", type=int, default=2)
    parser.add_argument("--json-out", required=True)
    parser.add_argument("--logs-dir", default=str(ab.ROOT / "experiments" / "agentic_ab" / "runs" / "logs-passk"))
    args = parser.parse_args(argv)

    lai = Path(args.lai).resolve()
    tasks_path = Path(args.tasks).resolve()
    tasks = json.loads(tasks_path.read_text(encoding="utf-8"))["tasks"]
    run_id = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    log_dir = Path(args.logs_dir) / run_id

    def attempt(task: dict, arm: str, index: int) -> dict:
        if arm == "base":
            row = ab.run_trial(
                lai, args.model_base, args.base_url_base, task, "base", log_dir,
                args.profile, args.max_iterations, args.temperature, args.timeout,
            )
        else:
            row = ab.run_trial(
                lai, args.model_adapted, args.base_url_adapted, task, "adapted", log_dir,
                args.profile, args.max_iterations, args.temperature, args.timeout,
            )
        row["attempt"] = index
        return row

    jobs = [(task, arm, i) for task in tasks for arm in ("base", "adapted") for i in range(args.k)]
    rows: list[dict] = []
    started = time.perf_counter()
    done = 0
    with ThreadPoolExecutor(max_workers=max(1, args.parallel_pairs) * 2) as pool:
        futures = [pool.submit(attempt, t, a, i) for (t, a, i) in jobs]
        for fut in futures:
            rows.append(fut.result())
            done += 1
            if done % 16 == 0:
                print(f"progreso {done}/{len(jobs)} ensayos", flush=True)

    elapsed = time.perf_counter() - started
    summary: dict[str, dict] = {}
    for arm in ("base", "adapted"):
        arm_rows = [r for r in rows if r["arm"] == arm]
        per_task: dict[str, list[bool]] = {}
        for r in arm_rows:
            per_task.setdefault(r["task"], []).append(bool(r["success"]))
        hits_k = sum(1 for v in per_task.values() if any(v))
        n_tasks = len(per_task)
        # Estimador insesgado por tarea (Chen et al. 2021) y media:
        #   pass@k(task) = 1 - C(n-c, k) / C(n, k)
        # con n = intentos de esa tarea y c = éxitos.
        per_task_estimates = [
            pass_at_k(v, args.k, len(v)) for v in per_task.values() if v
        ]
        per_task_p1 = [
            pass_at_k(v, 1, len(v)) for v in per_task.values() if v
        ]
        pk = sum(per_task_estimates) / max(1, len(per_task_estimates))
        p1 = sum(per_task_p1) / max(1, len(per_task_p1))
        summary[arm] = {
            "tasks": n_tasks,
            "attempts": len(arm_rows),
            "tasks_with_any_success": hits_k,
            "pass_at_1_estimate": round(p1, 4),
            "pass_at_k_estimate": round(pk, 4),
            "wilson95_pass_at_k": list(ab.wilson(hits_k, n_tasks)),
            "success_attempts": sum(1 for r in arm_rows if r["success"]),
            "mutation_ok": sum(r["mutation_ok"] for r in arm_rows),
            "mutations": sum(r["mutations"] for r in arm_rows),
            "elapsed_s": round(sum(r["elapsed_s"] for r in arm_rows), 1),
            "seconds_per_solved_task": round(
                sum(r["elapsed_s"] for r in arm_rows) / max(1, hits_k), 1
            ),
        }

    # McNemar por tarea: pass@k base vs adaptado.
    per_task_arm: dict[str, dict[str, bool]] = {}
    for r in rows:
        per_task_arm.setdefault(r["task"], {}).setdefault(r["arm"], False)
        per_task_arm[r["task"]][r["arm"]] = per_task_arm[r["task"]][r["arm"]] or r["success"]
    base_only = sum(1 for v in per_task_arm.values() if v.get("base") and not v.get("adapted"))
    adapted_only = sum(1 for v in per_task_arm.values() if v.get("adapted") and not v.get("base"))

    report = {
        "schema": "lai.agentic_passk.v1",
        "run_id": run_id,
        "preregistration": "DOCS/PREREGISTRO_AGENTIC_PASSK_CANARY2_2026-12-18.md",
        "tasks_file": str(tasks_path.relative_to(ab.ROOT)),
        "tasks_sha256": ab.sha256_file(tasks_path),
        "lai_sha256": ab.sha256_file(lai),
        "k": args.k,
        "config": {
            "profile": args.profile,
            "max_iterations": args.max_iterations,
            "temperature": args.temperature,
            "timeout_s": args.timeout,
            "context_window": 8192,
        },
        "started_at": datetime.now(timezone.utc).isoformat(),
        "elapsed_s": round(elapsed, 1),
        "summary": summary,
        "mcnemar": {
            "base_only": base_only,
            "adapted_only": adapted_only,
            "p": ab.mcnemar_exact(base_only, adapted_only),
        },
        "trials": rows,
    }
    out = Path(args.json_out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    for arm, s in summary.items():
        print(
            f"{arm}: pass@{args.k} {s['tasks_with_any_success']}/{s['tasks']} "
            f"[{s['wilson95_pass_at_k'][0]:.3f}-{s['wilson95_pass_at_k'][1]:.3f}] "
            f"(est. {s['pass_at_k_estimate']:.3f}); mutaciones {s['mutation_ok']}/{s['mutations']}; "
            f"s/tarea resuelta {s['seconds_per_solved_task']}"
        )
    print(f"McNemar pass@k: base_only={base_only} adapted_only={adapted_only} p={report['mcnemar']['p']:.4g}")
    print(f"JSON: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
