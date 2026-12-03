#!/usr/bin/env python3
"""Prueba de carga del gateway (Regla 11: medir una variable a la vez).

Envía N peticiones de chat con concurrencia C a través del gateway y reporta
latencia (p50/p95/máx), throughput y tasa de error. No inventa cifras: si el
gateway no responde, falla en voz alta.

Uso:
    python scripts/gateway_load_test.py --requests 40 --concurrency 4
    python scripts/gateway_load_test.py --url http://127.0.0.1:8081 --json

Nota: si llama.cpp está ocupado por otra tarea (p. ej. una corrida de
SWE-bench), la latencia medida incluye esa contención. Anótalo al publicar.
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed


def one_request(url: str, api_key: str, prompt: str, max_tokens: int, timeout: float):
    payload = {
        "model": "qwen3-8b",
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": 0.0,
        "chat_template_kwargs": {"enable_thinking": False},
    }
    request = urllib.request.Request(
        f'{url.rstrip("/")}/v1/chat/completions',
        data=json.dumps(payload).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {api_key}",
        },
        method="POST",
    )
    started = time.perf_counter()
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            body = response.read()
        elapsed = time.perf_counter() - started
        data = json.loads(body)
        ok = bool(data.get("choices"))
        return {"ok": ok, "seconds": elapsed, "error": "" if ok else "sin choices"}
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as exc:
        return {
            "ok": False,
            "seconds": time.perf_counter() - started,
            "error": str(exc)[:120],
        }


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    index = min(len(ordered) - 1, int(round(fraction * (len(ordered) - 1))))
    return ordered[index]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--url", default="http://127.0.0.1:8081")
    parser.add_argument("--api-key", default="open")
    parser.add_argument("--requests", type=int, default=20)
    parser.add_argument("--concurrency", type=int, default=4)
    parser.add_argument("--max-tokens", type=int, default=32)
    parser.add_argument("--timeout", type=float, default=300.0)
    parser.add_argument("--prompt", default="Responde solo con la palabra OK.")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    if args.requests < 1 or args.concurrency < 1:
        parser.error("--requests y --concurrency deben ser >= 1")

    started = time.perf_counter()
    results = []
    with ThreadPoolExecutor(max_workers=args.concurrency) as pool:
        futures = [
            pool.submit(
                one_request, args.url, args.api_key, args.prompt, args.max_tokens, args.timeout
            )
            for _ in range(args.requests)
        ]
        for future in as_completed(futures):
            results.append(future.result())
    wall = time.perf_counter() - started

    ok = [r for r in results if r["ok"]]
    latencies = [r["seconds"] for r in ok]
    report = {
        "url": args.url,
        "requests": args.requests,
        "concurrency": args.concurrency,
        "ok": len(ok),
        "failed": len(results) - len(ok),
        "error_rate": (len(results) - len(ok)) / len(results),
        "wall_seconds": wall,
        "throughput_rps": len(ok) / wall if wall > 0 else 0.0,
        "latency_p50": percentile(latencies, 0.50),
        "latency_p95": percentile(latencies, 0.95),
        "latency_max": max(latencies) if latencies else 0.0,
        "latency_mean": statistics.fmean(latencies) if latencies else 0.0,
        "errors": sorted({r["error"] for r in results if r["error"]})[:5],
    }

    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        print(
            f'Gateway load test: {report["requests"]} peticiones, '
            f'concurrencia {report["concurrency"]}'
        )
        print(
            f'  ok: {report["ok"]}  fallidas: {report["failed"]}  '
            f'tasa de error: {report["error_rate"] * 100:.1f} %'
        )
        print(
            f'  throughput: {report["throughput_rps"]:.2f} req/s '
            f'({report["wall_seconds"]:.1f} s en total)'
        )
        print(
            f'  latencia p50: {report["latency_p50"]:.2f} s  '
            f'p95: {report["latency_p95"]:.2f} s  máx: {report["latency_max"]:.2f} s'
        )
        for error in report["errors"]:
            print(f"  error: {error}")

    return 0 if report["failed"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
