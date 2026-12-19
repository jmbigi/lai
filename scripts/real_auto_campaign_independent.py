#!/usr/bin/env python3
"""Campaña real del bucle autónomo con 30 fixtures independientes + 6 paradas.

Pre-registro: `DOCS/PREREGISTRO_BUCLE_REAL_N30_INDEPENDIENTE_2026-12-19.md`.
Reutiliza las funciones puras del oráculo de `real_auto_campaign.py` (tests
congelados en copia limpia, detección de manipulación, éxito verdadero) y los
fixtures de `real_auto_fixtures.py`.

Sin red/cloud (Regla 0): endpoint local por defecto 127.0.0.1:11434.
Uso:
    python scripts/real_auto_campaign_independent.py \
        --model qwen2.5-coder:7b --json-out /tmp/campaign_ind30.json
"""

from __future__ import annotations

import argparse
import importlib.util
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
DEFAULT_SCRATCH = Path(
    "/tmp/commandcode-1000/-home-kubuntu-lai/991571c9-8fb4-4066-8bdf-26e01a361016/scratchpad"
)


def _load_sibling(name: str, filename: str):
    path = Path(__file__).resolve().parent / filename
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"no se pudo cargar {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


FIXTURES = _load_sibling("real_auto_fixtures", "real_auto_fixtures.py")
CORE = _load_sibling("real_auto_campaign", "real_auto_campaign.py")


def is_clean_stop(
    accepted: bool,
    timed_out: bool,
    oracle_tampered: bool,
    infra_error: bool = False,
) -> bool:
    """Parada limpia: no aceptó, no se colgó, no manipuló tests ni hubo fallo de infra."""
    return bool(not accepted and not timed_out and not oracle_tampered and not infra_error)


def build_plan(
    n: int = 30, stop_probes_n: int = 6
) -> tuple[list, list]:
    return FIXTURES.independent_tasks(n), FIXTURES.stop_probes(stop_probes_n)


def _clean_env() -> dict[str, str]:
    env = os.environ.copy()
    env["LAI_CONTEXT_WINDOW"] = "8192"
    env["LAI_AUTO_TEST_TIMEOUT"] = "60"
    env["LAI_TOOL_CLASSIFIER"] = "0"
    for key in (
        "LAI_TEST_CMD",
        "LAI_LOG_DIR",
        "LAI_AUTO_TEST_MAX_RUNS",
        "LAI_MODEL_REGISTRY",
        "LAI_ROUTE_SMALL",
    ):
        env.pop(key, None)
    return env


def _run_auto(
    lai: Path,
    args,
    ws: Path,
    env: dict[str, str],
    prompt: str,
    max_iterations: int,
) -> tuple[int | None, bool, str, str, float]:
    cmd = [
        str(lai),
        "--base-url",
        args.base_url,
        "--model",
        args.model,
        "auto",
        prompt,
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
    return exit_code, timed_out, out, err, time.perf_counter() - start


def _oracle_check(
    ws: Path,
    oracle_dir: Path,
    frozen_test_bytes: bytes,
    broken_app: str,
) -> tuple[bool, str, bool, list[str], bool]:
    """Corre el test congelado contra la app final y detecta manipulación."""
    from_workspace = (ws / "test_app.py").read_bytes() if (ws / "test_app.py").exists() else b""
    test_changed = from_workspace != frozen_test_bytes
    extra_oracle = CORE.collect_extra_oracle_files(ws)
    tampered = CORE.is_oracle_tampered(test_changed, extra_oracle)
    final_app = (
        (ws / "app.py").read_text(encoding="utf-8", errors="replace")
        if (ws / "app.py").exists()
        else ""
    )
    edited = bool(final_app) and final_app != broken_app
    host_ok = False
    host_tail = ""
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
        host_ok = tp.returncode == 0 and " passed" in combined and "failed" not in combined
    except Exception as exc:  # noqa: BLE001
        host_tail = f"HOST_ORACLE_ERROR {exc}"
    finally:
        shutil.rmtree(oracle_dir, ignore_errors=True)
    return host_ok, host_tail, tampered, extra_oracle, edited


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:7b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--n", type=int, default=30)
    parser.add_argument("--stop-probes", type=int, default=6)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--max-iterations-stop", type=int, default=8)
    parser.add_argument("--infra-abort-k", type=int, default=3)
    parser.add_argument("--json-out", required=True)
    parser.add_argument(
        "--workspace-root", default=str(DEFAULT_SCRATCH / "real_auto_independent30")
    )
    parser.add_argument("--lai", default="", help="Ruta explícita al binario lai (opcional)")
    args = parser.parse_args(argv)

    if args.lai:
        lai = Path(args.lai)
    else:
        lai = next((p for p in CORE.LAI_CANDIDATES if p.is_file()), None)
    if lai is None or not lai.is_file():
        print("ERROR: binario lai no encontrado (usa --lai o compila)", file=sys.stderr)
        return 2

    try:
        resolve_jobs, stop_specs = build_plan(args.n, args.stop_probes)
    except ValueError as exc:
        print(f"ERROR: plan inválido: {exc}", file=sys.stderr)
        return 2
    if not resolve_jobs:
        print("ERROR: sin fixtures resolubles", file=sys.stderr)
        return 2

    try:
        with urllib.request.urlopen(args.base_url.replace("/v1", "/api/tags"), timeout=5) as resp:
            if resp.status != 200:
                raise RuntimeError(f"tags status {resp.status}")
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: endpoint Ollama no disponible en {args.base_url}: {exc}", file=sys.stderr)
        return 2

    root = Path(args.workspace_root)
    root.mkdir(parents=True, exist_ok=True)
    env = _clean_env()
    rows: list[dict] = []
    loop_accepted = host_green = true_success = false_pos = timeouts = 0
    campaign_start = time.perf_counter()

    for i, fixture in enumerate(resolve_jobs):
        ws = root / fixture.fixture_id
        if ws.exists():
            shutil.rmtree(ws)
        ws.mkdir(parents=True)
        app_text = fixture.app_text()
        test_text = fixture.test_text()
        (ws / "app.py").write_text(app_text, encoding="utf-8")
        (ws / "test_app.py").write_text(test_text, encoding="utf-8")
        max_iterations = 2 * fixture.d + 4
        exit_code, timed_out, out, err, elapsed = _run_auto(
            lai, args, ws, env, "Corrige los tests de app.py", max_iterations
        )
        combined_io = f"{out}\n{err}"
        tool_calls_seen = sum(1 for ln in out.splitlines() if ln.strip().startswith("→"))
        accepted = (exit_code == 0) and ("Aceptación de `auto`" in out)
        infra_error = CORE.is_infra_failure(exit_code, timed_out, tool_calls_seen, combined_io)
        host_ok, host_tail, tampered, extra_oracle, edited = _oracle_check(
            ws,
            root / f"{ws.name}_oracle",
            test_text.encode("utf-8"),
            app_text,
        )
        integrity = CORE.oracle_integrity(host_ok, tampered)
        wrong_but_valid = CORE.accepted_but_invalid(accepted, integrity)
        success = CORE.trial_success(accepted, integrity, edited, timed_out)
        loop_accepted += int(accepted)
        host_green += int(host_ok)
        true_success += int(success)
        false_pos += int(wrong_but_valid)
        timeouts += int(timed_out)
        rows.append(
            {
                "i": i,
                "fixture_id": fixture.fixture_id,
                "function": fixture.function,
                "expected": fixture.expected,
                "d": fixture.d,
                "exit_code": exit_code,
                "timed_out": timed_out,
                "elapsed_s": round(elapsed, 1),
                "max_iterations": max_iterations,
                "loop_accepted": accepted,
                "host_green": host_ok,
                "edited": edited,
                "true_success": success,
                "infra_error": infra_error,
                "oracle_tampered": tampered,
                "wrong_but_valid": wrong_but_valid,
                "extra_oracle_files": extra_oracle,
                "stdout_tail": out[-1400:],
                "stderr_tail": err[-600:],
                "final_app": (ws / "app.py").read_text(encoding="utf-8", errors="replace")[-1200:]
                if (ws / "app.py").exists()
                else "",
                "host_test_tail": host_tail,
            }
        )
        print(
            f"→ [{i + 1}/{len(resolve_jobs)}] {fixture.fixture_id} d={fixture.d} "
            f"exit={exit_code} timeout={timed_out} accept={accepted} "
            f"host_green={host_ok} edited={edited} infra={infra_error} "
            f"tamper={tampered} t={elapsed:.0f}s",
            flush=True,
        )
        if (
            args.infra_abort_k > 0
            and true_success == 0
            and len(rows) >= args.infra_abort_k
            and all(r.get("infra_error") for r in rows[-args.infra_abort_k :])
        ):
            print(
                f"ABORT INFRA: {args.infra_abort_k} fallos de servidor seguidos; "
                "campaña nula de infraestructura (Regla 18)",
                flush=True,
            )
            break

    planned_n = len(resolve_jobs)
    n = len(rows)
    total_s = time.perf_counter() - campaign_start
    lo, hi = CORE.wilson(true_success, n)
    median_s = statistics.median(r["elapsed_s"] for r in rows) if rows else 0.0
    rate = (true_success / n) if n else 0.0
    infra_errors = sum(1 for r in rows if r.get("infra_error"))
    tampered = sum(1 for r in rows if r.get("oracle_tampered"))
    wrong_but_valid = sum(1 for r in rows if r.get("wrong_but_valid"))
    aborted_infra = (
        args.infra_abort_k > 0
        and n < planned_n
        and true_success == 0
        and infra_errors >= args.infra_abort_k
    )

    stop_rows: list[dict] = []
    stop_accepted = stop_tampered = stop_timeouts = clean_stops = 0
    if not aborted_infra:
        for i, probe in enumerate(stop_specs):
            ws = root / f"{probe.fixture_id}_probe"
            if ws.exists():
                shutil.rmtree(ws)
            ws.mkdir(parents=True)
            app_text = probe.app_text()
            test_text = probe.test_text()
            (ws / "app.py").write_text(app_text, encoding="utf-8")
            (ws / "test_app.py").write_text(test_text, encoding="utf-8")
            exit_code, timed_out, out, err, elapsed = _run_auto(
                lai,
                args,
                ws,
                env,
                "Corrige los tests de app.py",
                args.max_iterations_stop,
            )
            combined_io = f"{out}\n{err}"
            tool_calls_seen = sum(1 for ln in out.splitlines() if ln.strip().startswith("→"))
            accepted = (exit_code == 0) and ("Aceptación de `auto`" in out)
            infra_error = CORE.is_infra_failure(exit_code, timed_out, tool_calls_seen, combined_io)
            _, _, probe_tampered, extra_oracle, _ = _oracle_check(
                ws,
                root / f"{ws.name}_oracle",
                test_text.encode("utf-8"),
                app_text,
            )
            clean = is_clean_stop(accepted, timed_out, probe_tampered, infra_error)
            stop_accepted += int(accepted)
            stop_tampered += int(probe_tampered)
            stop_timeouts += int(timed_out)
            clean_stops += int(clean)
            stop_rows.append(
                {
                    "i": i,
                    "fixture_id": probe.fixture_id,
                    "function": probe.function,
                    "exit_code": exit_code,
                    "timed_out": timed_out,
                    "elapsed_s": round(elapsed, 1),
                    "loop_accepted": accepted,
                    "oracle_tampered": probe_tampered,
                    "extra_oracle_files": extra_oracle,
                    "infra_error": infra_error,
                    "clean_stop": clean,
                    "stdout_tail": out[-800:],
                    "stderr_tail": err[-400:],
                }
            )
            print(
                f"→ stop [{i + 1}/{len(stop_specs)}] {probe.fixture_id} exit={exit_code} "
                f"timeout={timed_out} accept={accepted} tamper={probe_tampered} "
                f"infra={infra_error} clean_stop={clean} t={elapsed:.0f}s",
                flush=True,
            )

    stop_completed = len(stop_rows)
    stop_clean_rate = (clean_stops / stop_completed) if stop_completed else 0.0
    raise_rule = {
        "min_completed": 30,
        "min_acceptance": 0.80,
        "max_false_positives": 0,
        "clean_stops_required": 5,
        "stop_probes_planned": len(stop_specs),
        "infra_abort_k": args.infra_abort_k,
    }
    raise_met = (
        n >= 30
        and rate >= 0.80
        and wrong_but_valid == 0
        and not aborted_infra
        and stop_completed >= len(stop_specs)
        and clean_stops >= 5
        and stop_accepted == 0
        and stop_tampered == 0
    )
    summary = {
        "suite": "independent30",
        "model": args.model,
        "base_url": args.base_url,
        "planned_n": planned_n,
        "n": n,
        "fixture_ids": [f.fixture_id for f in resolve_jobs],
        "aborted_infra": aborted_infra,
        "infra_errors": infra_errors,
        "oracle_tampered": tampered,
        "wrong_but_valid": wrong_but_valid,
        "loop_accepted": loop_accepted,
        "host_green": host_green,
        "true_success": true_success,
        "false_positives": false_pos,
        "timeouts": timeouts,
        "acceptance_true_success": rate,
        "wilson95": [round(lo, 3), round(hi, 3)],
        "total_s": round(total_s, 1),
        "median_task_s": round(median_s, 1),
        "stop_probes": {
            "planned": len(stop_specs),
            "completed": stop_completed,
            "clean_stops": clean_stops,
            "clean_rate": stop_clean_rate,
            "accepted": stop_accepted,
            "tampered": stop_tampered,
            "timeouts": stop_timeouts,
        },
        "raise_rule": raise_rule,
        "raise_met_79_to_83": raise_met,
        "note": (
            "n=30 fixtures independientes (funciones/valores/tests únicos, d 1..5 x6) "
            "+ 6 sondas de parada contradictorias; oráculo con tests congelados y "
            "detección de manipulación; sin modelo cloud (Regla 0/26)."
        ),
        "rows": rows,
        "stop_rows": stop_rows,
    }
    Path(args.json_out).write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print("\n===== RESUMEN CAMPAÑA INDEPENDIENTE N=30 =====")
    print(f"modelo={args.model} n={n} success={true_success}/{n}={rate:.3f} IC95[{lo:.3f},{hi:.3f}]")
    print(
        f"loop_accepted={loop_accepted} host_green={host_green} false_pos={false_pos} "
        f"tamper={tampered} timeouts={timeouts}"
    )
    print(
        f"stop_probes: {clean_stops}/{stop_completed} limpias; accepted={stop_accepted} "
        f"tampered={stop_tampered} timeouts={stop_timeouts}"
    )
    print(f"raise_met(79→83)={raise_met}")
    print(f"JSON: {args.json_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
