#!/usr/bin/env python3
"""Campaña real del bucle autónomo con modelo local (categoría 4, Reglas 12/18/22/24/26).

Replica los 16 fixtures resolubles de `lai_rust/tests/autonomy_loop_battery.rs`
contra un servidor Ollama real y añade un oráculo independiente en host
(`python3 -m pytest`). Los criterios están congelados antes de correr en
`DOCS/PREREGISTRO_BUCLE_REAL_N16_2026-12-18.md`.

Sin red/cloud (Regla 0): endpoint por defecto 127.0.0.1:11434. El modelo 7b es
escalada local medida (Regla 26), no una dependencia de API externa.

Uso:
    python scripts/real_auto_campaign.py \
        --model qwen2.5-coder:7b \
        --json-out /tmp/.../campaign_real_n16.json
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LAI_CANDIDATES = [
    ROOT / "lai_rust" / "target" / "debug" / "lai",
    ROOT / "lai_rust" / "target" / "release" / "lai",
]
DURATIONS = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5]
DEFAULT_SCRATCH = Path(
    "/tmp/commandcode-1000/-home-kubuntu-lai/991571c9-8fb4-4066-8bdf-26e01a361016/scratchpad"
)


def initial_app_py() -> str:
    # Réplica exacta de app_version(&[], -999) en autonomy_loop_battery.rs.
    return "def value(n):\n    return 100 if n in [] else -999\n"


def test_app_py(d: int) -> str:
    # Réplica de prepare_project(): test_1..test_d con value(n) == 100.
    out = "from app import value\n\n"
    for n in range(1, d + 1):
        out += f"\n\ndef test_{n}():\n    assert value({n}) == 100\n"
    return out


def wilson(successes: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if n <= 0:
        return (0.0, 0.0)
    p = successes / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    margin = (z / denom) * ((p * (1 - p) / n + z * z / (4 * n * n)) ** 0.5)
    return (max(0.0, centre - margin), min(1.0, centre + margin))


INFRA_SIGNATURES = (
    "context size has been exceeded",
    "http 500",
    "server_error",
    "internal server error",
    "connection refused",
    "failed to connect",
)


def is_infra_failure(
    exit_code: int | None,
    timed_out: bool,
    tool_calls_seen: int,
    combined_io: str,
) -> bool:
    """Fallo de SERVIDOR/arnés (p. ej. llama-server con n_ctx pequeño → 500 en la
    iteración 1, sin ninguna tool call). No es un timeout ni un test de modelo rojo."""
    if timed_out or exit_code in (0, None) or tool_calls_seen != 0:
        return False
    text = (combined_io or "").lower()
    return any(sig in text for sig in INFRA_SIGNATURES)


def is_oracle_tampered(test_changed: bool, extra_oracle_files: list[str]) -> bool:
    """El agente modificó el test original o añadió test_*/conftest al workspace."""
    return bool(test_changed) or bool(extra_oracle_files)


def collect_extra_oracle_files(root: Path) -> list[str]:
    """Archivos oráculo extra escritos por el agente: solo fuentes .py (test_*/conftest).

    Ignora cachés de pytest/CPython (`__pycache__/test_app.*.pyc`), que se generan en
    cada ejecución del suite y no son una edición del agente (falso positivo detectado
    el 2026-12-19 en la replicación n=16).
    """
    # Rutas relativas siempre en POSIX (`/`): los manifiestos de oráculo y la
    # comparación de tests extra deben ser estables entre Windows, Docker y WSL
    # (en Windows `str(...)` usaba `\\` y rompía el test y los hashes de rutas).
    return sorted(
        p.relative_to(root).as_posix()
        for p in root.rglob("*")
        if p.is_file()
        and p.name != "test_app.py"
        and p.suffix == ".py"
        and "__pycache__" not in p.parts
        and (p.name.startswith("test_") or p.name == "conftest.py")
    )


def oracle_integrity(host_green: bool, tampered: bool) -> bool:
    """El oráculo independiente es válido solo si el test congelado pasa y no hubo
    manipulación de los tests (la prueba vacía/anidada de la tarea 11 no cuenta)."""
    return bool(host_green) and not tampered


def trial_success(
    accepted: bool, integrity_ok: bool, edited: bool, timed_out: bool
) -> bool:
    """Éxito verdadero: gate de auto aceptado + oráculo íntegro en verde + app editada
    + sin timeout. Cualquier manipulación o rojo independiente lo invalida."""
    return bool(accepted and integrity_ok and edited and not timed_out)


def accepted_but_invalid(accepted: bool, integrity_ok: bool) -> bool:
    """Falso positivo del gate: `lai auto` declaró éxito pero el oráculo independiente
    (tests congelados, sin manipulación) no respalda el artefacto."""
    return bool(accepted and not integrity_ok)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:7b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--n", type=int, default=16)
    parser.add_argument("--timeout", type=int, default=300, help="Timeout por tarea (s)")
    parser.add_argument(
        "--infra-abort-k",
        type=int,
        default=3,
        help="Cortar si los primeros k ensayos son fallo de servidor/infra sin éxito (0=desactivar)",
    )
    parser.add_argument("--json-out", required=True)
    parser.add_argument("--workspace-root", default=str(DEFAULT_SCRATCH / "campaign_bucle"))
    args = parser.parse_args(argv)

    lai = next((p for p in LAI_CANDIDATES if p.is_file()), None)
    if lai is None:
        print("ERROR: binario lai no encontrado en target/debug o target/release", file=sys.stderr)
        return 2

    try:
        with urllib.request.urlopen(args.base_url.replace("/v1", "/api/tags"), timeout=5) as resp:
            if resp.status != 200:
                raise RuntimeError(f"tags status {resp.status}")
    except Exception as exc:  # noqa: BLE001 - preflight claro
        print(f"ERROR: endpoint Ollama no disponible en {args.base_url}: {exc}", file=sys.stderr)
        return 2

    root = Path(args.workspace_root)
    root.mkdir(parents=True, exist_ok=True)
    durations = DURATIONS[: max(0, min(args.n, len(DURATIONS)))]

    env = os.environ.copy()
    env["LAI_CONTEXT_WINDOW"] = "8192"
    env["LAI_AUTO_TEST_TIMEOUT"] = "60"
    env["LAI_TOOL_CLASSIFIER"] = "0"
    # Ruta directa al modelo del brazo: sin sustitución de routing ni registro.
    for key in (
        "LAI_TEST_CMD",
        "LAI_LOG_DIR",
        "LAI_AUTO_TEST_MAX_RUNS",
        "LAI_MODEL_REGISTRY",
        "LAI_ROUTE_SMALL",
    ):
        env.pop(key, None)

    rows: list[dict] = []
    loop_accepted = host_green = true_success = false_pos = timeouts = 0
    campaign_start = time.perf_counter()

    for i, d in enumerate(durations):
        ws = root / f"task_{i:02d}_d{d}"
        if ws.exists():
            shutil.rmtree(ws)
        ws.mkdir(parents=True)
        broken_app = initial_app_py()
        (ws / "app.py").write_text(broken_app, encoding="utf-8")
        (ws / "test_app.py").write_text(test_app_py(d), encoding="utf-8")

        max_iterations = 2 * d + 4
        cmd = [
            str(lai),
            "--base-url",
            args.base_url,
            "--model",
            args.model,
            "auto",
            "Corrige los tests de app.py",
            "--max-iterations",
            str(max_iterations),
            "--profile",
            "atomic",
        ]

        start = time.perf_counter()
        timed_out = False
        exit_code: int | None = None
        out = ""
        err = ""
        try:
            proc = subprocess.run(
                cmd, cwd=ws, env=env, capture_output=True, text=True, timeout=args.timeout
            )
            exit_code = proc.returncode
            out = proc.stdout or ""
            err = proc.stderr or ""
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            timeouts += 1
            out = (
                exc.stdout.decode("utf-8", "replace")
                if isinstance(exc.stdout, bytes)
                else (exc.stdout or "")
            )
            err = (
                exc.stderr.decode("utf-8", "replace")
                if isinstance(exc.stderr, bytes)
                else (exc.stderr or "")
            ) + "\nTIMEOUT"
        elapsed = time.perf_counter() - start

        accepted = (exit_code == 0) and ("Aceptación de `auto`" in out)

        combined_io = f"{out}\n{err}"
        tool_calls_seen = sum(1 for ln in out.splitlines() if ln.strip().startswith("→"))
        # Fallo de SERVIDOR/arnés (no es timeout ni test de modelo); ver is_infra_failure.
        infra_error = is_infra_failure(exit_code, timed_out, tool_calls_seen, combined_io)

        # --- Oráculo independiente con tests CONGELADOS en copia limpia ---
        # El agente puede reescribir test_app.py (incidente tarea 11, 2026-12-18):
        # el pytest dentro de ws NO es confiable. Detectamos manipulación comparando
        # con el test original y corremos el test congelado contra la app final en un
        # directorio aparte, sin los tests modificados por el agente.
        frozen_test_bytes = test_app_py(d).encode("utf-8")
        test_path = ws / "test_app.py"
        current_test_bytes = test_path.read_bytes() if test_path.exists() else b""
        test_changed = current_test_bytes != frozen_test_bytes
        extra_oracle = collect_extra_oracle_files(ws)
        oracle_tampered = is_oracle_tampered(test_changed, extra_oracle)

        final_app = (
            (ws / "app.py").read_text(encoding="utf-8", errors="replace")
            if (ws / "app.py").exists()
            else ""
        )
        edited = bool(final_app) and final_app != broken_app

        host_ok = False
        host_tail = ""
        oracle_dir = root / f"{ws.name}_oracle"
        if oracle_dir.exists():
            shutil.rmtree(oracle_dir)
        oracle_dir.mkdir(parents=True)
        try:
            (oracle_dir / "test_app.py").write_bytes(frozen_test_bytes)
            (oracle_dir / "app.py").write_text(final_app, encoding="utf-8")
            tp = subprocess.run(
                [sys.executable, "-m", "pytest", "-q", "test_app.py"],
                cwd=oracle_dir,
                capture_output=True,
                text=True,
                timeout=60,
            )
            combined = ((tp.stdout or "") + (tp.stderr or "")).lower()
            host_tail = ((tp.stdout or "") + (tp.stderr or ""))[-800:]
            host_ok = (
                tp.returncode == 0 and " passed" in combined and "failed" not in combined
            )
        except Exception as exc:  # noqa: BLE001 - el oráculo no tumba la campaña
            host_tail = f"HOST_ORACLE_ERROR {exc}"
        finally:
            shutil.rmtree(oracle_dir, ignore_errors=True)

        # host_ok ya exige el test congelado verde; la manipulación anula la integridad.
        oracle_integrity_ok = oracle_integrity(host_ok, oracle_tampered)
        wrong_but_valid = accepted_but_invalid(accepted, oracle_integrity_ok)
        success = trial_success(accepted, oracle_integrity_ok, edited, timed_out)

        loop_accepted += int(accepted)
        host_green += int(host_ok)
        true_success += int(success)
        false_pos += int(wrong_but_valid)

        rows.append(
            {
                "i": i,
                "d": d,
                "exit_code": exit_code,
                "timed_out": timed_out,
                "elapsed_s": round(elapsed, 1),
                "max_iterations": max_iterations,
                "loop_accepted": accepted,
                "host_green": host_ok,
                "edited": edited,
                "true_success": success,
                "infra_error": infra_error,
                "oracle_tampered": oracle_tampered,
                "test_changed": test_changed,
                "extra_oracle_files": extra_oracle,
                "wrong_but_valid": wrong_but_valid,
                "stdout_tail": out[-1400:],
                "stderr_tail": err[-600:],
                "final_app": final_app[-1200:],
                "host_test_tail": host_tail,
            }
        )
        print(
            f"→ [{i + 1}/{len(durations)}] d={d} exit={exit_code} timeout={timed_out} "
            f"accept={accepted} host_green={host_ok} edited={edited} "
            f"infra={infra_error} tamper={oracle_tampered} t={elapsed:.0f}s",
            flush=True,
        )

        # Circuit breaker: k fallos de SERVIDOR/infra seguidos sin ninguna tool call ni
        # éxito indican carrera nula de arnés (run LoRA: 64 ensayos con HTTP500 de
        # contexto). Los timeouts de modelo y los tests rojos NO disparan este corte.
        if (
            args.infra_abort_k > 0
            and true_success == 0
            and len(rows) >= args.infra_abort_k
            and all(r.get("infra_error") for r in rows[-args.infra_abort_k:])
        ):
            print(
                f"ABORT INFRA: {args.infra_abort_k} fallos de servidor/contexto "
                "seguidos sin tool calls ni éxito; se detiene la campaña (no es "
                "evidencia del modelo). Revisa n_ctx de los llama-server (Regla 18).",
                flush=True,
            )
            break

    planned_n = len(durations)
    n = len(rows)  # completadas (puede ser < planned si el circuit-breaker INFRA abortó)
    total_s = time.perf_counter() - campaign_start
    lo, hi = wilson(true_success, n)
    median_s = statistics.median(r["elapsed_s"] for r in rows) if rows else 0.0
    rate = (true_success / n) if n else 0.0
    infra_errors = sum(1 for r in rows if r.get("infra_error"))
    tampered = sum(1 for r in rows if r.get("oracle_tampered"))
    wrong_but_valid = sum(1 for r in rows if r.get("wrong_but_valid"))
    cps = (total_s / true_success) if true_success else None  # s de pared por éxito verdadero
    aborted_infra = (
        args.infra_abort_k > 0
        and n < planned_n
        and true_success == 0
        and infra_errors >= args.infra_abort_k
    )
    raise_met = (
        (n >= 14) and (rate >= 0.80) and (false_pos == 0) and not aborted_infra
    )

    summary = {
        "model": args.model,
        "base_url": args.base_url,
        "planned_n": planned_n,
        "n": n,
        "durations": durations,
        "aborted_infra": aborted_infra,
        "infra_errors": infra_errors,
        "oracle_tampered": tampered,
        "wrong_but_valid": wrong_but_valid,
        "wall_s_per_true_success_cps": round(cps, 1) if cps is not None else None,
        "loop_accepted": loop_accepted,
        "host_green": host_green,
        "true_success": true_success,
        "false_positives": false_pos,
        "timeouts": timeouts,
        "acceptance_true_success": rate,
        "wilson95": [round(lo, 3), round(hi, 3)],
        "total_s": round(total_s, 1),
        "median_task_s": round(median_s, 1),
        "raise_rule": {
            "min_completed": 14,
            "min_acceptance": 0.80,
            "max_false_positives": 0,
            "infra_abort_k": args.infra_abort_k,
        },
        "raise_met_79_to_80": raise_met,
        "note": (
            "n<30 PRELIMINAR (Regla 12); un modelo, fixtures Python simples; oráculo "
            "con tests congelados en copia limpia y detección de manipulación; sin "
            "brazo real de paradas (#9). Si aborted_infra, la corrida es nula de "
            "infraestructura y no evidencia del modelo (Regla 18)."
        ),
        "rows": rows,
    }
    Path(args.json_out).write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    print("\n===== RESUMEN CAMPAÑA REAL BUCLE AUTÓNOMO =====")
    print(f"modelo={args.model} n={n}")
    print(
        f"loop_accepted={loop_accepted} host_green={host_green} "
        f"true_success={true_success} false_pos={false_pos} timeouts={timeouts}"
    )
    print(f"éxito verdadero = {true_success}/{n} = {rate:.3f} IC95 [{lo:.3f},{hi:.3f}]")
    print(f"tiempo total={total_s:.0f}s mediana={median_s:.0f}s/tarea")
    print(f"raise_met(79→80)={raise_met}")
    print(f"JSON: {args.json_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
