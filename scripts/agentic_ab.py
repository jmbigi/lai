#!/usr/bin/env python3
"""A/B agéntico pareado base vs especialista (REQ-060).

Implementa el pre-registro
`DOCS/PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md`: tareas congeladas
(`experiments/agentic_ab/tasks_v1.json`), dos brazos servidos por
`llama-server` (mismo GGUF base, solo cambia `--lora`), directorio limpio por
ensayo y verificador oculto fuera del workspace.

Éxito = returncode 0 + gate de aceptación de `auto` + verificador oculto en
verde + artefacto presente. Una aceptación con artefacto incorrecto se cuenta
como falso positivo y NO como éxito.

Además de éxito/tiempo, registra **indicadores leading** (mutaciones válidas,
errores de herramienta) y un **gate de preflight** (`--preflight N`) que aborta
si en los primeros N pares ningún brazo consigue una mutación válida: evita
gastar la corrida completa cuando el arnés o el endpoint están rotos.

Uso:
    python3 scripts/agentic_ab.py --json-out experiments/agentic_ab/runs/ab-n32.json
    python3 scripts/agentic_ab.py --preflight 4 --limit 32 --json-out out.json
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
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_LAI = ROOT / "lai_rust" / "target" / "release" / "lai"
TASKS = ROOT / "experiments" / "agentic_ab" / "tasks_v1.json"

MUTATION_TOOLS = ("write_file", "edit", "replace_lines", "apply_patch")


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
    return math.comb(n, k) * (p**k) * ((1 - p) ** (n - k))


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


def mde_paired(
    n_discordant: int, n_pairs: int, alpha: float = 0.05, power: float = 0.8
) -> float | None:
    """Diferencia mínima detectable (pp sobre TODOS los pares) para McNemar.

    Busca el menor desplazamiento `d` (en pares discordantes) tal que, si la
    probabilidad real de discordancia a favor fuera 0,5 + d/(2·n_d), la
    potencia del test exacto bilateral llegue a `power`. El efecto global es
    `d / n_pairs`, no `d / n_d` (bug corregido el 2026-12-20: dividir por las
    discordancias inflaba el MDE por el factor n_pairs/n_d).
    """
    if n_discordant <= 0 or n_pairs <= 0:
        return None
    for d in range(1, n_discordant + 1):
        p_true = 0.5 + d / (2 * n_discordant)
        prob = 0.0
        for k in range(n_discordant + 1):
            if rejects_exact(n_discordant, k, alpha):
                prob += binom_pmf(n_discordant, k, p_true)
        if prob >= power:
            return 100.0 * d / n_pairs
    return None


def percentile(values: list[float], pct: float) -> float | None:
    """Percentil nearest-rank; `None` sin datos (no se inventan latencias)."""
    if not values:
        return None
    ordered = sorted(values)
    rank = max(0, min(len(ordered) - 1, math.ceil(pct / 100.0 * len(ordered)) - 1))
    return round(ordered[rank], 2)


def parse_env(pairs: list[str], flag: str) -> dict[str, str]:
    """Convierte `--flag KEY=VALUE` repetidos en un dict; falla si falta `=`."""
    out: dict[str, str] = {}
    for item in pairs or []:
        key, sep, value = item.partition("=")
        if not sep or not key.strip():
            raise SystemExit(f"{flag} espera KEY=VALUE, recibido: {item!r}")
        out[key.strip()] = value
    return out


def classify_tool_activity(stdout: str) -> tuple[int, int]:
    """Cuenta mutaciones y mutaciones fallidas a partir de la salida de `auto`.

    Una línea `→ write_file ...` seguida de `✗ Error` es una mutación fallida.
    """
    mutations = 0
    errors = 0
    pending = False
    for line in stdout.splitlines():
        stripped = line.strip()
        if stripped.startswith("→ ") and any(
            f"→ {name} " in stripped for name in MUTATION_TOOLS
        ):
            mutations += 1
            pending = True
        elif stripped.startswith("✗ Error") and pending:
            errors += 1
            pending = False
    return mutations, errors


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
    extra_env: dict[str, str] | None = None,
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
        if extra_env:
            env.update(extra_env)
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
            stdout = (
                exc.stdout.decode("utf-8", "replace")
                if isinstance(exc.stdout, bytes)
                else (exc.stdout or "")
            )
            stderr = (
                exc.stderr.decode("utf-8", "replace")
                if isinstance(exc.stderr, bytes)
                else (exc.stderr or "")
            )

        files = sorted(
            str(p.relative_to(workspace))
            for p in workspace.rglob("*")
            if p.is_file() and not str(p.relative_to(workspace)).startswith((".lai", ".git"))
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
        mutations, mutation_errors = classify_tool_activity(stdout)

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
            "tool_errors": sum(
                1 for line in stdout.splitlines() if line.strip().startswith("✗ Error")
            ),
            "mutations": mutations,
            "mutation_errors": mutation_errors,
            "mutation_ok": max(0, mutations - mutation_errors),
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
        mutations = sum(r["mutations"] for r in arm_rows)
        mutation_ok = sum(r["mutation_ok"] for r in arm_rows)
        return {
            "n": len(arm_rows),
            "success": hits,
            "success_rate": hits / len(arm_rows) if arm_rows else 0.0,
            "wilson95": list(wilson(hits, len(arm_rows))),
            "accepted": sum(1 for r in arm_rows if r["accepted"]),
            "artifact_ok": sum(1 for r in arm_rows if r["artifact_ok"]),
            "false_positives": sum(1 for r in arm_rows if r["false_positive"]),
            "timeouts": sum(1 for r in arm_rows if r["timed_out"]),
            "mean_elapsed_s": round(
                sum(r["elapsed_s"] for r in arm_rows) / len(arm_rows), 2
            )
            if arm_rows
            else 0.0,
            "latency_p50_s": percentile([r["elapsed_s"] for r in arm_rows], 50),
            "latency_p95_s": percentile([r["elapsed_s"] for r in arm_rows], 95),
            "total_tool_calls": sum(r["tool_calls"] for r in arm_rows),
            "tool_errors": sum(r["tool_errors"] for r in arm_rows),
            "mutations": mutations,
            "mutation_ok": mutation_ok,
            "mutation_ok_rate": mutation_ok / max(1, mutations),
            # Coste por tarea resuelta (wall-clock). Inferencia local = 0 USD;
            # el recurso limitante es tiempo.
            "seconds_per_success": (
                round(sum(r["elapsed_s"] for r in arm_rows) / hits, 2) if hits else None
            ),
        }

    by_task: dict[str, dict] = {}
    for row in rows:
        by_task.setdefault(row["task"], {})[row["arm"]] = row
    complete = [pair for pair in by_task.values() if "base" in pair and "adapted" in pair]
    base_only = sum(
        1 for pair in complete if pair["base"].get("success") and not pair["adapted"].get("success")
    )
    adapted_only = sum(
        1 for pair in complete if pair["adapted"].get("success") and not pair["base"].get("success")
    )
    discordant = base_only + adapted_only
    base = arm_stats("base")
    adapted = arm_stats("adapted")
    comparable = base["n"] > 0 and adapted["n"] > 0
    diff_pp = 100.0 * (adapted["success_rate"] - base["success_rate"]) if comparable else None
    mde = mde_paired(discordant, n)
    return {
        "n_pairs": n,
        "base": base,
        "adapted": adapted,
        "base_only": base_only,
        "adapted_only": adapted_only,
        "mcnemar_p": mcnemar_exact(base_only, adapted_only),
        "diff_pp": round(diff_pp, 2) if diff_pp is not None else None,
        "comparable": comparable,
        "mde_pp_80pct_power": round(mde, 2) if mde is not None else None,
        "discordant_pairs": discordant,
    }


def bootstrap_by_family(
    pairs: list[tuple[str, bool, bool]], iterations: int = 10_000, seed: int = 42
) -> dict:
    """Bootstrap agrupado por familia para la diferencia de éxito pareada.

    `pairs` = [(family, éxito_base, éxito_adaptado)]. Se remuestrean **familias
    completas** (no tareas sueltas) para no ignorar la dependencia intrafamiliar
    (Regla 18/v10). Devuelve media e IC95 percentil de la diferencia en pp.
    """
    import random as _random

    by_family: dict[str, list[tuple[bool, bool]]] = {}
    for family, base_ok, adapted_ok in pairs:
        by_family.setdefault(family, []).append((base_ok, adapted_ok))
    families = list(by_family)
    if len(families) < 2:
        return {"families": len(families), "mean_pp": None, "ci95_pp": None}
    rng = _random.Random(seed)
    diffs: list[float] = []
    for _ in range(iterations):
        sample = [rng.choice(families) for _ in families]
        base_hits = sum(1 for f in sample for ok, _ in by_family[f] if ok)
        adapted_hits = sum(1 for f in sample for _, ok in by_family[f] if ok)
        total = sum(len(by_family[f]) for f in sample)
        if total:
            diffs.append(100.0 * (adapted_hits - base_hits) / total)
    diffs.sort()
    lo = diffs[int(0.025 * len(diffs))]
    hi = diffs[int(0.975 * len(diffs)) - 1]
    return {
        "families": len(families),
        "mean_pp": round(sum(diffs) / len(diffs), 2),
        "ci95_pp": [round(lo, 2), round(hi, 2)],
        "iterations": iterations,
    }


def preflight_verdict(summary: dict, min_pairs: int) -> tuple[bool, str]:
    """Gate barato antes de gastar la corrida completa (Regla 18/22).

    Falla si en los primeros `min_pairs` pares ningún brazo logró una mutación
    válida (arnés/endpoint roto) o si el brazo adaptado no mutó nada mientras
    la base sí (mecanismo muerto). No juzga calidad: evita quemar tiempo.
    """
    base, adapted = summary["base"], summary["adapted"]
    # Ablación de un solo brazo: no hay comparación, solo se exige que el brazo
    # presente logre actuar. Antes el gate abortaba una corrida válida de 7b.
    if base["n"] == 0 or adapted["n"] == 0:
        present = base if base["n"] else adapted
        if present["n"] == 0:
            return False, "gate: ningún brazo tiene ensayos"
        if present["mutation_ok"] == 0:
            return False, (
                f"gate: el brazo único no logró ninguna mutación válida en "
                f"{summary['n_pairs']} pares (arnés/endpoint roto)"
            )
        return True, (
            f"gate OK (brazo único): mutaciones válidas "
            f"{present['mutation_ok']}/{present['mutations']}"
        )
    if summary["n_pairs"] < min_pairs:
        return False, f"gate: solo {summary['n_pairs']} de {min_pairs} pares"
    if base["mutation_ok"] == 0 and adapted["mutation_ok"] == 0:
        return False, (
            "gate: ningún brazo logró una mutación válida en "
            f"{summary['n_pairs']} pares (arnés/endpoint roto)"
        )
    if adapted["mutation_ok"] == 0 and base["mutation_ok"] > 0:
        return False, "gate: el brazo adaptado no mutó nada mientras la base sí"
    return True, (
        f"gate OK: mutaciones válidas base={base['mutation_ok']}/{base['mutations']} "
        f"adaptado={adapted['mutation_ok']}/{adapted['mutations']}"
    )


def write_report(
    args: argparse.Namespace,
    summary: dict,
    rows: list[dict],
    tasks_path: Path,
    log_dir: Path,
    started: str,
    run_id: str,
    lai: Path,
) -> Path:
    """Escribe el JSON crudo; también se usa al abortar por gate."""
    report = {
        "schema": "lai.agentic_ab.v1",
        "run_id": run_id,
        "started_at": started,
        "finished_at": datetime.now(timezone.utc).isoformat(),
        "tasks_file": str(tasks_path.relative_to(ROOT)),
        "tasks_sha256": sha256_file(tasks_path),
        "lai_binary": str(lai),
        "lai_sha256": sha256_file(lai),
        "logs_dir": str(log_dir),
        "config": {
            "profile": args.profile,
            "max_iterations": args.max_iterations,
            "temperature": args.temperature,
            "timeout_s": args.timeout,
            "context_window": 8192,
            "tool_classifier": 0,
            "memory_inject": 0,
            "only_arm": args.only_arm,
            "preflight_pairs": args.preflight,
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
    return out


def check_endpoint(url: str, model: str, label: str, timeout: float = 5.0) -> str | None:
    """Comprueba que el endpoint responde y sirve el alias esperado.

    Falla rápido (P1.19) antes de medir: un servidor caído produce 0/N en un
    brazo con latencias de milisegundos, lo que parece un resultado científico y
    en realidad es un artefacto de infraestructura (visto 2026-12-19 con el
    brazo base caído: 0/96 en 0,06 s).
    """
    base = url.rstrip("/")
    endpoint = base + "/models"
    try:
        with urllib.request.urlopen(endpoint, timeout=timeout) as response:
            payload = json.loads(response.read().decode("utf-8"))
    except (urllib.error.URLError, OSError, ValueError) as exc:
        return f"{label}: {endpoint} no responde ({exc})"
    entries = payload.get("data") or payload.get("models") or []
    names = {entry.get("id") or entry.get("name") for entry in entries if isinstance(entry, dict)}
    if model not in names:
        return f"{label}: '{model}' no está servido en {endpoint} (disponibles: {sorted(n for n in names if n)})"
    return None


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
    parser.add_argument(
        "--preflight",
        type=int,
        default=0,
        help="Tras N pares, abortar si ningún brazo logra una mutación válida",
    )
    parser.add_argument(
        "--max-timeout-rate",
        type=float,
        default=0.35,
        help="Abortar si la tasa de timeouts supera este valor tras 40 tareas "
        "(1.0 desactiva). Evita medir con la máquina contaminada.",
    )
    parser.add_argument("--json-out", required=True)
    parser.add_argument(
        "--logs-dir", default=str(ROOT / "experiments" / "agentic_ab" / "runs" / "logs")
    )
    parser.add_argument(
        "--only-arm",
        choices=["base", "adapted"],
        default=None,
        help="Ejecutar solo un brazo (ablación de andamiaje); el resumen omite el otro",
    )
    parser.add_argument(
        "--base-env",
        action="append",
        default=[],
        metavar="KEY=VALUE",
        help="Variable de entorno extra para el brazo base (repetible)",
    )
    parser.add_argument(
        "--adapted-env",
        action="append",
        default=[],
        metavar="KEY=VALUE",
        help="Variable de entorno extra para el brazo adaptado (repetible)",
    )
    parser.add_argument(
        "--pair-order",
        choices=["parallel", "alternate"],
        default="parallel",
        help="parallel: ambos brazos a la vez (servidores distintos). "
        "alternate: secuencial y con orden alternado (mismo servidor, sin "
        "concurrencia ni varianza de caché entre brazos)",
    )
    parser.add_argument(
        "--parallel-pairs",
        type=int,
        default=1,
        help="Pares (base+adaptado) ejecutados a la vez; cada par usa un servidor por brazo",
    )
    args = parser.parse_args(argv)

    arms_to_check: list[tuple[str, str, str]] = []
    if args.only_arm != "adapted":
        arms_to_check.append((args.base_url_base, args.model_base, "base"))
    if args.only_arm != "base":
        arms_to_check.append((args.base_url_adapted, args.model_adapted, "adaptado"))
    problems = [msg for msg in (check_endpoint(*arm) for arm in arms_to_check) if msg]
    if problems:
        for message in problems:
            print(f"⛔ {message}", flush=True)
        print("⛔ preflight de endpoints fallido: no se mide", flush=True)
        return 3
    print(
        "✅ endpoints OK: " + ", ".join(f"{label}={url}" for url, _model, label in arms_to_check),
        flush=True,
    )

    base_env = parse_env(args.base_env, "--base-env")
    adapted_env = parse_env(args.adapted_env, "--adapted-env")
    lai = Path(args.lai).resolve()
    tasks_path = Path(args.tasks).resolve()
    payload = json.loads(tasks_path.read_text(encoding="utf-8"))
    tasks = payload["tasks"]
    if args.limit:
        tasks = tasks[: args.limit]

    run_id = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    log_dir = Path(args.logs_dir) / run_id
    started = datetime.now(timezone.utc).isoformat()

    def run_base(task: dict) -> dict:
        return run_trial(
            lai, args.model_base, args.base_url_base, task, "base",
            log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            base_env,
        )

    def run_adapted(task: dict) -> dict:
        return run_trial(
            lai, args.model_adapted, args.base_url_adapted, task, "adapted",
            log_dir, args.profile, args.max_iterations, args.temperature, args.timeout,
            adapted_env,
        )

    def one_pair(task: dict, index: int = 0) -> tuple[dict, dict]:
        if args.only_arm == "base":
            return run_base(task), {}
        if args.only_arm == "adapted":
            return {}, run_adapted(task)
        if args.pair_order == "alternate":
            # Mismo servidor y sin concurrencia: el orden se alterna para que
            # ningún brazo se beneficie siempre del KV cache caliente.
            if index % 2 == 0:
                return run_base(task), run_adapted(task)
            adapted = run_adapted(task)
            return run_base(task), adapted
        with ThreadPoolExecutor(max_workers=2) as pool:
            f_base = pool.submit(run_base, task)
            f_adapted = pool.submit(run_adapted, task)
            return f_base.result(), f_adapted.result()

    rows: list[dict] = []
    pairs = list(tasks)

    def timeout_guard(processed: int) -> bool:
        """Aborta si la tasa de timeouts indica contaminación de infraestructura.

        Un p50 pegado al timeout significa que otro proceso se comió la CPU/GPU
        (visto 2026-12-19: base caído y Ollama 7B cargado). Seguir midiendo gasta
        horas y produce un resultado sesgado, así que se corta y se marca.
        """
        if args.max_timeout_rate >= 1.0 or processed < 40:
            return False
        timeouts = sum(1 for row in rows if row.get("timed_out"))
        rate = timeouts / max(1, len(rows))
        if rate <= args.max_timeout_rate:
            return False
        print(
            f"⛔ tasa de timeouts {rate:.1%} > {args.max_timeout_rate:.0%} en "
            f"{processed} tareas: corrida contaminada, se aborta (no es un resultado)",
            flush=True,
        )
        partial = summarize(rows, processed)
        write_report(args, partial, rows, tasks_path, log_dir, started, run_id, lai)
        return True

    if args.parallel_pairs <= 1:
        for index, task in enumerate(pairs):
            base, adapted = one_pair(task, index)
            rows.extend([r for r in (base, adapted) if r])
            print(
                f"progreso {index + 1}/{len(pairs)} {task['id']}: "
                f"base success={base.get('success')} adapted success={adapted.get('success')}",
                flush=True,
            )
            if args.preflight and index + 1 == min(args.preflight, len(pairs)):
                partial = summarize(rows, index + 1)
                ok, message = preflight_verdict(partial, index + 1)
                print(("✅ " if ok else "⛔ ") + message, flush=True)
                if not ok:
                    write_report(args, partial, rows, tasks_path, log_dir, started, run_id, lai)
                    return 3
            if timeout_guard(index + 1):
                return 4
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
                if args.preflight and index + 1 == min(args.preflight, len(pairs)):
                    partial = summarize(rows, index + 1)
                    ok, message = preflight_verdict(partial, index + 1)
                    print(("✅ " if ok else "⛔ ") + message, flush=True)
                    if not ok:
                        write_report(args, partial, rows, tasks_path, log_dir, started, run_id, lai)
                        return 3
                if timeout_guard(index + 1):
                    return 4

    summary = summarize(rows, len(pairs))
    out = write_report(args, summary, rows, tasks_path, log_dir, started, run_id, lai)

    base, adapted = summary["base"], summary["adapted"]
    if summary["comparable"]:
        print(
            f"A/B n={len(pairs)}: base {base['success']}/{base['n']} "
            f"[{base['wilson95'][0]:.3f}-{base['wilson95'][1]:.3f}] vs "
            f"adaptado {adapted['success']}/{adapted['n']} "
            f"[{adapted['wilson95'][0]:.3f}-{adapted['wilson95'][1]:.3f}]; "
            f"diff={summary['diff_pp']:+.1f} pp; base_only={summary['base_only']} "
            f"adapted_only={summary['adapted_only']} McNemar p={summary['mcnemar_p']:.4g}; "
            f"MDE={summary['mde_pp_80pct_power']} pp; falsos positivos "
            f"base={base['false_positives']} adaptado={adapted['false_positives']}"
        )
    else:
        print(
            f"n={len(pairs)} (un solo brazo): base {base['success']}/{base['n']} "
            f"adaptado {adapted['success']}/{adapted['n']}; "
            f"mutaciones válidas base={base['mutation_ok']}/{base['mutations']} "
            f"adaptado={adapted['mutation_ok']}/{adapted['mutations']}"
        )
    print(
        f"latencia p50/p95: base {base['latency_p50_s']}/{base['latency_p95_s']} s "
        f"adaptado {adapted['latency_p50_s']}/{adapted['latency_p95_s']} s; "
        f"segundos por éxito: base {base['seconds_per_success']} "
        f"adaptado {adapted['seconds_per_success']}"
    )
    print(f"JSON: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
