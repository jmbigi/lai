#!/usr/bin/env python3
"""A/B agéntico pareado base vs especialista (REQ-060).

Implementa el pre-registro
`DOCS/PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md`: 32 tareas congeladas
(`experiments/agentic_ab/tasks_v1.json`), dos brazos servidos por
`llama-server` (mismo GGUF base, solo cambia `--lora`), directorio limpio por
ensayo y verificador oculto fuera del workspace.

Éxito = returncode 0 + gate de aceptación de `auto` + verificador oculto en
verde + artefacto presente. Una aceptación con artefacto incorrecto se cuenta
como falso positivo y NO como éxito.

Uso:
    python3 scripts/agentic_ab.py --json-out experiments/agentic_ab/runs/ab-n32.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import shlex
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_LAI = ROOT / "lai_rust" / "target" / "release" / "lai"
TASKS = ROOT / "experiments" / "agentic_ab" / "tasks_v1.json"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def wilson(successes: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if n <= 0:
        return (0.0, 0.0)
    p = successes / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    margin = (z / denom) * ((p * (1 - p) / n + z * z / (4 * n * n)) ** 0.5)
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def binom_pmf(n: int, k: int, p: float) -> float:
    return math.comb(n, k) * (p ** k) * ((1 - p) ** (n - k))


def mcnemar_exact(b: int, c: int) -> float:
    """p-valor binomial exacto de dos colas para discordancias b/c."""
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(binom_pmf(n, k, 0.5) for k in range(0, min(b, c) + 1))
    return min(1.0, 2 * tail)


def rejects_exact(n_d: int, k: int, alpha: float = 0.05) -> bool:
    """¿Rechaza el test exacto bilateral con k discordancias de n_d?"""
    if n_d == 0:
        return False
    tail = sum(binom_pmf(n_d, j, 0.5) for j in range(0, min(k, n_d - k) + 1))
    return min(1.0, 2 * tail) <= alpha


def mde_paired(n_discordant: int, alpha: float = 0.05, power: float = 0.8) -> float | None:
    """Diferencia mínima detectable (pp) para McNemar con n discordancias.

    Busca el menor desplazamiento `d` (en pares discordantes) tal que, si la
    probabilidad real de discordancia a favor fuera 0,5 + d/(2·n_d), la
    potencia del test exacto bilateral llegue a `power`.
    """
    if n_discordant <= 0:
        return None
    for d in range(1, n_discordant + 1):
        p_true = 0.5 + d / (2 * n_discordant)
        prob = 0.0
        for k in range(n_discordant + 1):
            if rejects_exact(n_discordant, k, alpha):
                prob += binom_pmf(n_discordant, k, p_true)
        if prob >= power:
            return 100.0 * d / n_discordant
    return None


def run_trial(
    lai: Path,
    model: str,
    base_url: str,
    task: dict,
    arm: str,
    log_dir: Path,
    profile: str,
    max_iterations: int,
    temperature: str,
    timeout: int,
) -> dict:
    started = time.perf_counter()
    with tempfile.TemporaryDirectory(prefix=f"ab_{task['id']}_{arm}_ws_") as ws_tmp, \
         tempfile.TemporaryDirectory(prefix=f"ab_{task['id']}_{arm}_hidden_") as hidden_tmp:
        workspace = Path(ws_tmp)
        hidden = Path(hidden_tmp)
        for name, content in task["files"].items():
            (workspace / name).write_text(content, encoding="utf-8")

        check_file = hidden / "check.py"
        check_file.write_text(task["check"], encoding="utf-8")

        env = os.environ.copy()
        env.update(
            {
                "LAI_CONTEXT_WINDOW": "8192",
                "LAI_AUTO_TEST_TIMEOUT": "30",
                "LAI_TOOL_CLASSIFIER": "0",
                "LAI_MEMORY_INJECT": "0",
                "LAI_TEMPERATURE": temperature,
                "LAI_TEST_CMD": f"{shlex.quote(sys.executable)} {shlex.quote(str(check_file))}",
            }
        )
        for key in ("LAI_LOG_DIR", "LAI_MODEL_REGISTRY", "LAI_TEST_CMD_EXTRA"):
            env.pop(key, None)

        cmd = [
            str(lai),
            "--base-url",
            base_url,
            "--model",
            model,
            "auto",
            task["task"],
            "--max-iterations",
            str(max_iterations),
            "--profile",
            profile,
        ]
        timed_out = False
        try:
            proc = subprocess.run(
                cmd,
                cwd=workspace,
                env=env,
                capture_output=True,
                text=True,
                timeout=timeout,
            )
            returncode = proc.returncode
            stdout = proc.stdout or ""
            stderr = proc.stderr or ""
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            returncode = 124
            stdout = exc.stdout.decode("utf-8", "replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
            stderr = exc.stderr.decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")

        # Snapshot del artefacto esperado: el primer nombre del verificador o la
        # solución no se conoce a priori, así que se listan los archivos del
        # workspace (excluyendo directorios ocultos y sesiones de lai).
        files = sorted(
            str(p.relative_to(workspace))
            for p in workspace.rglob("*")
            if p.is_file()
            and not str(p.relative_to(workspace)).startswith((".lai", ".git"))
        )

        check = subprocess.run(
            [sys.executable, str(check_file)],
            cwd=workspace,
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
        )
        elapsed = time.perf_counter() - started

        accepted = returncode == 0 and "Aceptación de `auto`" in stdout
        artifact_ok = check.returncode == 0 and "HIDDEN_OK" in (check.stdout or "")
        tool_calls = [line.strip() for line in stdout.splitlines() if line.strip().startswith("→")]
        iterations = sum(1 for line in stdout.splitlines() if line.strip().startswith("--- Iteration"))
        log_name = f"{task['id']}.{arm}.log"
        log_dir.mkdir(parents=True, exist_ok=True)
        (log_dir / log_name).write_text(
            f"# task: {task['task']}\n# arm: {arm}\n# model: {model}\n"
            f"# base_url: {base_url}\n# rc: {returncode}\n# timeout: {timed_out}\n"
            f"# elapsed_s: {elapsed:.1f}\n\n===== STDOUT =====\n{stdout}\n\n===== STDERR =====\n{stderr}\n",
            encoding="utf-8",
        )
        return {
            "task": task["id"],
            "kind": task["kind"],
            "arm": arm,
            "returncode": returncode,
            "timed_out": timed_out,
            "accepted": accepted,
            "artifact_ok": artifact_ok,
            "success": accepted and artifact_ok,
            "false_positive": accepted and not artifact_ok,
            "tool_calls": len(tool_calls),
            "tool_call_log": tool_calls[:12],
            "iterations": iterations,
            "elapsed_s": round(elapsed, 2),
            "files": files,
            "check_stdout": (check.stdout or "")[-500:],
            "check_stderr": (check.stderr or "")[-800:],
            "stdout_tail": stdout[-2000:],
            "stderr_tail": stderr[-500:],
            "log": str(log_dir / log_name),
        }


def summarize(rows: list[dict], n: int) -> dict:
    def arm_stats(arm: str) -> dict:
        arm_rows = [r for r in rows if r["arm"] == arm]
        hits = sum(1 for r in arm_rows if r["success"])
        accepted = sum(1 for r in arm_rows if r["accepted"])
        artifacts = sum(1 for r in arm_rows if r["artifact_ok"])
        fps = sum(1 for r in arm_rows if r["false_positive"])
        return {
            "n": len(arm_rows),
            "success": hits,
            "success_rate": hits / len(arm_rows) if arm_rows else 0.0,
            "wilson95": list(wilson(hits, len(arm_rows))),
            "accepted": accepted,
            "artifact_ok": artifacts,
            "false_positives": fps,
            "timeouts": sum(1 for r in arm_rows if r["timed_out"]),
            "mean_elapsed_s": round(
                sum(r["elapsed_s"] for r in arm_rows) / len(arm_rows), 2
            ) if arm_rows else 0.0,
            "total_tool_calls": sum(r["tool_calls"] for r in arm_rows),
        }

    by_task: dict[str, dict] = {}
    for row in rows:
        by_task.setdefault(row["task"], {})[row["arm"]] = row
    complete = [pair for pair in by_task.values() if "base" in pair and "adapted" in pair]
    base_only = sum(
        1 for pair in complete
        if pair["base"].get("success") and not pair["adapted"].get("success")
    )
    adapted_only = sum(
        1 for pair in complete
        if pair["adapted"].get("success") and not pair["base"].get("success")
    )
    discordant = base_only + adapted_only
    base = arm_stats("base")
    adapted = arm_stats("adapted")
    # Ablación de un solo brazo (`--only-arm`): no hay diferencia pareada que
    # calcular. Se devuelve `None` en vez de un 0 % o un −6,2 pp engañoso.
    comparable = base["n"] > 0 and adapted["n"] > 0
    diff_pp = (
        100.0 * (adapted["success_rate"] - base["success_rate"]) if comparable else None
    )
    return {
        "n_pairs": n,
        "base": base,
        "adapted": adapted,
        "base_only": base_only,
        "adapted_only": adapted_only,
        "mcnemar_p": mcnemar_exact(base_only, adapted_only),
        "diff_pp": round(diff_pp, 2) if diff_pp is not None else None,
        "comparable": comparable,
        "mde_pp_80pct_power": (
            round(mde_paired(discordant), 2) if mde_paired(discordant) is not None else None
        ),
        "discordant_pairs": discordant,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", default=str(TASKS))
    parser.add_argument("--lai", default=str(DEFAULT_LAI))
    parser.add_argument("--base-url-base", default="http://127.0.0.1:18080/v1")
    parser.add_argument("--model-base", default="base-0.5b")
    parser.add_argument("--base-url-adapted", default="http://127.0.0.1:18081/v1")
    parser.add_argument("--model-adapted", default="adapted-0.5b")
    parser.add_argument("--profile", default="atomic")
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--temperature", default="0.2")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--limit", type=int, default=0, help="Solo las primeras N tareas (piloto)")
    parser.add_argument("--json-out", required=True)
    parser.add_argument("--logs-dir", default=str(ROOT / "experiments" / "agentic_ab" / "runs" / "logs"))
    parser.add_argument(
        "--only-arm",
        choices=["base", "adapted"],
        default=None,
        help="Ejecutar solo un brazo (ablation de andamiaje); el resumen omite el otro",
    )
    parser.add_argument(
        "--parallel-pairs",
        type=int,
        default=1,
        help="Número de pares (base+adaptado) ejecutados a la vez; cada par usa un servidor por brazo",
    )
    args = parser.parse_args(argv)

    lai = Path(args.lai).resolve()
    tasks_path = Path(args.tasks).resolve()
    payload = json.loads(tasks_path.read_text(encoding="utf-8"))
    tasks = payload["tasks"]
    if args.limit:
        tasks = tasks[: args.limit]

    run_id = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    log_dir = Path(args.logs_dir) / run_id
    started = datetime.now(timezone.utc).isoformat()

    def one_pair(task: dict) -> tuple[dict, dict]:
        if args.only_arm == "base":
            base = run_trial(
                lai, args.model_base, args.base_url_base, task, "base",
                log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            )
            return base, {}
        if args.only_arm == "adapted":
            adapted = run_trial(
                lai, args.model_adapted, args.base_url_adapted, task, "adapted",
                log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            )
            return {}, adapted
        with ThreadPoolExecutor(max_workers=2) as pool:
            f_base = pool.submit(
                run_trial,
                lai, args.model_base, args.base_url_base, task, "base",
                log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            )
            f_adapted = pool.submit(
                run_trial,
                lai, args.model_adapted, args.base_url_adapted, task, "adapted",
                log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            )
            return f_base.result(), f_adapted.result()

    rows: list[dict] = []
    pairs = list(tasks)
    if args.parallel_pairs <= 1:
        for index, task in enumerate(pairs):
            base, adapted = one_pair(task)
            rows.extend([r for r in (base, adapted) if r])
            print(
                f"progreso {index + 1}/{len(pairs)} {task['id']}: "
                f"base success={base.get('success')} adapted success={adapted.get('success')}",
                flush=True,
            )
    else:
        with ThreadPoolExecutor(max_workers=args.parallel_pairs) as pool:
            futures = [pool.submit(one_pair, task) for task in pairs]
            for index, future in enumerate(futures):
                base, adapted = future.result()
                rows.extend([r for r in (base, adapted) if r])
                print(
                    f"progreso {index + 1}/{len(pairs)} {tasks[index]['id']}: "
                    f"base success={base.get('success')} adapted success={adapted.get('success')}",
                    flush=True,
                )

    summary = summarize(rows, len(pairs))
    report = {
        "schema": "lai.agentic_ab.v1",
        "preregistration": payload.get("preregistration"),
        "run_id": run_id,
        "started_at": started,
        "finished_at": datetime.now(timezone.utc).isoformat(),
        "tasks_file": str(tasks_path.relative_to(ROOT)),
        "tasks_sha256": sha256_file(tasks_path),
        "tasks_count": len(pairs),
        "lai_binary": str(lai),
        "lai_sha256": sha256_file(lai),
        "config": {
            "profile": args.profile,
            "max_iterations": args.max_iterations,
            "temperature": args.temperature,
            "timeout_s": args.timeout,
            "context_window": 8192,
            "tool_classifier": 0,
            "memory_inject": 0,
            "arms": {
                "base": {"base_url": args.base_url_base, "model": args.model_base},
                "adapted": {"base_url": args.base_url_adapted, "model": args.model_adapted},
            },
        },
        "summary": summary,
        "trials": rows,
    }
    out = Path(args.json_out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    base, adapted = summary["base"], summary["adapted"]
    print(
        f"A/B n={len(pairs)}: base {base['success']}/{base['n']} "
        f"[{base['wilson95'][0]:.3f}-{base['wilson95'][1]:.3f}] vs "
        f"adaptado {adapted['success']}/{adapted['n']} "
        f"[{adapted['wilson95'][0]:.3f}-{adapted['wilson95'][1]:.3f}]; "
        f"diff={summary['diff_pp']:+.1f} pp; base_only={summary['base_only']} " if summary["comparable"] else
        f"(un solo brazo; sin diferencia pareada) base_only={summary['base_only']} "
        f"adapted_only={summary['adapted_only']} McNemar p={summary['mcnemar_p']:.4g}; "
        f"MDE={summary['mde_pp_80pct_power']} pp; falsos positivos "
        f"base={base['false_positives']} adaptado={adapted['false_positives']}"
    )
    print(f"JSON: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
