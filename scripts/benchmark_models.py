#!/usr/bin/env python3
"""Smoke benchmark de código avanzado para modelos locales.

No es un benchmark estadístico: ejecuta UNA tarea avanzada (TokenBucket) y
tests independientes con pytest. Sirve para detectar modelos que solo generan
código "con forma" pero fallan casos límite.

Uso:
    python3 scripts/benchmark_models.py \
        --model qwen2.5:1.5b=http://127.0.0.1:11434/v1 \
        --model qwen2.5-coder:7b=http://127.0.0.1:11434/v1 \
        --model qwen3:8b=http://127.0.0.1:11434/v1 \
        --json /tmp/model-bench.json

Los servidores de modelos entrenados se declaran igual:
    --model base-0.5b=http://127.0.0.1:18090/v1 \
    --model adapted-0.5b=http://127.0.0.1:18091/v1

Requisitos: `lai` construido (release o debug), `pytest` y los servidores
OpenAI-compatible ya levantados. No descarga modelos ni toca el repositorio.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

PROMPT = (
    "Implementa en Python 3.10+ un limitador de tasa token bucket en "
    "rate_limiter.py. Requisitos: clase TokenBucket con __init__(rate: float, "
    "capacity: int, clock: Callable[[], float] = time.monotonic); "
    "acquire(tokens: int = 1) -> bool no bloqueante, thread-safe con "
    "threading.Lock; tokens_available() -> float; validar rate > 0, capacity > 0 "
    "y tokens > 0 lanzando ValueError; usar solo la stdlib; type hints y "
    "docstrings. No uses dependencias externas."
)

TEST_CODE = '''\
import threading

import pytest

from rate_limiter import TokenBucket


class FakeClock:
    def __init__(self) -> None:
        self.now = 0.0

    def __call__(self) -> float:
        return self.now


def test_burst_then_refill() -> None:
    clock = FakeClock()
    bucket = TokenBucket(rate=1.0, capacity=2, clock=clock)

    assert bucket.tokens_available() == 2
    assert bucket.acquire() is True
    assert bucket.acquire() is True
    assert bucket.acquire() is False

    clock.now = 0.5
    assert bucket.tokens_available() == 0.5
    assert bucket.acquire() is False

    clock.now = 1.0
    assert bucket.acquire() is True
    assert bucket.acquire() is False

    clock.now = 10.0
    assert bucket.tokens_available() == 2


def test_validation() -> None:
    with pytest.raises(ValueError):
        TokenBucket(rate=0, capacity=1)
    with pytest.raises(ValueError):
        TokenBucket(rate=1, capacity=0)

    bucket = TokenBucket(rate=1, capacity=1)
    with pytest.raises(ValueError):
        bucket.acquire(0)
    with pytest.raises(ValueError):
        bucket.acquire(-1)


def test_fractional_rate_is_valid() -> None:
    bucket = TokenBucket(rate=0.5, capacity=1)
    assert bucket.tokens_available() == 1


def test_docstrings() -> None:
    assert TokenBucket.__doc__
    assert TokenBucket.acquire.__doc__
    assert TokenBucket.tokens_available.__doc__


def test_thread_safety() -> None:
    bucket = TokenBucket(rate=1.0, capacity=5)
    results: list[bool] = []
    lock = threading.Lock()

    def worker() -> None:
        result = bucket.acquire()
        with lock:
            results.append(result)

    threads = [threading.Thread(target=worker) for _ in range(20)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()

    assert sum(results) == 5
'''


def default_binary() -> Path:
    for candidate in (
        ROOT / "lai_rust" / "target" / "release" / "lai",
        ROOT / "lai_rust" / "target" / "debug" / "lai",
    ):
        if candidate.is_file():
            return candidate
    found = shutil.which("lai")
    return Path(found) if found else ROOT / "lai_rust" / "target" / "debug" / "lai"


def parse_model(raw: str, default_url: str) -> tuple[str, str]:
    name, sep, url = raw.partition("=")
    if not sep:
        return raw, default_url
    if not name or not url:
        raise argparse.ArgumentTypeError(f"modelo inválido: {raw!r}")
    return name, url


def run_model(
    binary: Path,
    model: str,
    base_url: str,
    timeout: int,
    max_seconds: int,
    temperature: str | None,
) -> dict:
    started = time.time()
    with tempfile.TemporaryDirectory(prefix="lai-model-bench-") as tmp:
        work = Path(tmp)
        env = {**os.environ}
        if temperature is not None:
            env["LAI_TEMPERATURE"] = temperature
        try:
            proc = subprocess.run(
                [
                    str(binary),
                    "--model",
                    model,
                    "--base-url",
                    base_url,
                    "code",
                    PROMPT,
                    "rate_limiter.py",
                    "--yolo",
                    "--max-seconds",
                    str(max_seconds),
                ],
                cwd=work,
                capture_output=True,
                text=True,
                timeout=timeout,
                check=False,
                env=env,
            )
            code_output = proc.stdout + proc.stderr
            code_exit = proc.returncode
        except subprocess.TimeoutExpired:
            return {
                "model": model,
                "base_url": base_url,
                "code_exit": -1,
                "generated": False,
                "pytest_exit": None,
                "passed": 0,
                "failed": 0,
                "score": 0,
                "seconds": round(time.time() - started, 1),
                "summary": "timeout generando código",
                "tail": "",
            }

        solution = work / "rate_limiter.py"
        generated = solution.is_file()
        passed = failed = 0
        pytest_exit = None
        summary = "no generado"
        if generated:
            (work / "test_rate_limiter.py").write_text(TEST_CODE, encoding="utf-8")
            try:
                test = subprocess.run(
                    [sys.executable, "-m", "pytest", "-q", "test_rate_limiter.py"],
                    cwd=work,
                    capture_output=True,
                    text=True,
                    timeout=120,
                    check=False,
                )
                pytest_exit = test.returncode
                output = test.stdout + test.stderr
                passed_match = re.search(r"(\d+) passed", output)
                failed_match = re.search(r"(\d+) failed", output)
                error_match = re.search(r"(\d+) error", output)
                passed = int(passed_match.group(1)) if passed_match else 0
                failed = int(failed_match.group(1)) if failed_match else 0
                if error_match and failed == 0:
                    failed = int(error_match.group(1))
                summary = " ".join(line.strip() for line in output.splitlines() if line.strip())[-200:]
            except subprocess.TimeoutExpired:
                pytest_exit = -1
                summary = "timeout ejecutando pytest"

        total = passed + failed
        score = round(100 * passed / total) if total else 0
        return {
            "model": model,
            "base_url": base_url,
            "code_exit": code_exit,
            "generated": generated,
            "pytest_exit": pytest_exit,
            "passed": passed,
            "failed": failed,
            "score": score,
            "seconds": round(time.time() - started, 1),
            "summary": summary,
            "tail": "\n".join(code_output.strip().splitlines()[-6:]),
        }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--model",
        action="append",
        required=True,
        help="modelo o modelo=url (repetible); si no lleva url se usa --base-url",
    )
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--lai", type=Path, default=None, help="binario de lai")
    parser.add_argument("--timeout", type=int, default=240, help="timeout por modelo (s)")
    parser.add_argument("--max-seconds", type=int, default=120, help="límite interno de lai code")
    parser.add_argument("--temperature", default=None, help="temperatura (LAI_TEMPERATURE)")
    parser.add_argument("--json", type=Path, default=None, help="archivo JSON de salida")
    args = parser.parse_args()

    binary = (args.lai or default_binary()).resolve()
    if not binary.is_file():
        print(f"ERROR: no existe el binario {binary}", file=sys.stderr)
        return 2

    models = [parse_model(raw, args.base_url) for raw in args.model]
    results = [
        run_model(binary, model, url, args.timeout, args.max_seconds, args.temperature)
        for model, url in models
    ]

    print(f"{'Modelo':<22} {'Code':>5} {'Gen':>5} {'Pytest':>7} {'OK':>4} {'Fail':>4} {'Nota':>5} {'Seg':>6}")
    for r in results:
        print(
            f"{r['model']:<22} {r['code_exit']:>5} {str(r['generated']):>5} "
            f"{str(r['pytest_exit']):>7} {r['passed']:>4} {r['failed']:>4} "
            f"{r['score']:>5} {r['seconds']:>6}"
        )

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(
            json.dumps(results, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        print(f"\nJSON: {args.json}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
