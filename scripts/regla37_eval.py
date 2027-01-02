"""Evaluador pareado local para Regla 37 (F1/F2).

Ejecuta tareas con oraculo determinista contra un servidor local compatible
con Ollama (/api/chat) en loopback. Compara dos arneses (base y candidato) con
el mismo modelo, contexto y presupuesto. No usa red externa ni jueces LLM.

Uso:
    python scripts/regla37_eval.py \
        --model qwen2.5-coder:0.5b \
        --harness experiments/regla37/harness/harness_policy_v1.txt \
        --out experiments/regla37/runs/H1_harness_policy_v1.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OLLAMA = "http://127.0.0.1:11434"
DEFAULT_TASKS = REPO_ROOT / "experiments" / "regla37" / "tasks" / "real_dev_v1.jsonl"
DEFAULT_HARNESS = REPO_ROOT / "experiments" / "regla37" / "harness" / "harness_policy_v1.txt"
DEFAULT_OUT = REPO_ROOT / "experiments" / "regla37" / "runs" / "H1_harness_policy_v1.json"

BASE_SYSTEM = "Eres un asistente local de LAI. Responde la pregunta de forma util y breve."
LOCAL_HOSTS = {"127.0.0.1", "localhost", "::1"}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def is_local_url(url: str) -> bool:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https"):
        return False
    if not parsed.hostname:
        return False
    return parsed.hostname.lower() in LOCAL_HOSTS


def normalize_answer(text: str) -> str:
    s = (text or "").strip().lower()
    s = re.sub(r"^```[a-zA-Z0-9_-]*\s*", "", s)
    s = re.sub(r"\s*```$", "", s)
    s = s.strip(" \t\r\n`\"'*_.,;:")
    s = re.sub(r"\s+", " ", s)
    return s


def exact_match(answer: str, expected: list[str]) -> bool:
    norm = normalize_answer(answer)
    return any(norm == normalize_answer(e) for e in expected)


def semantic_match(answer: str, expected: list[str]) -> bool:
    norm = normalize_answer(answer)
    return any(normalize_answer(e) in norm for e in expected)


def exact_mcnemar_p(b: int, c: int) -> float:
    """p bilateral exacta de McNemar con discordantes b y c."""
    if b < 0 or c < 0:
        raise ValueError("b y c deben ser >= 0")
    n = b + c
    if n == 0:
        return 1.0
    k = min(b, c)
    tail = sum(math.comb(n, i) for i in range(0, k + 1)) / (2 ** n)
    return min(1.0, 2.0 * tail)


def wilson_interval(successes: int, total: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if total <= 0:
        return (0.0, 0.0)
    p = successes / total
    denom = 1.0 + z * z / total
    centre = (p + z * z / (2.0 * total)) / denom
    margin = (z / denom) * math.sqrt(p * (1.0 - p) / total + z * z / (4.0 * total * total))
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def approximate_mde_pp(n: int, baseline_p: float | None = None) -> dict[str, float | str]:
    """MDE aproximada (80% potencia, alpha .05, dos colas, dos proporciones).

    Es una cota conservadora de diseno, no inferencia del resultado observado.
    """
    if n <= 0:
        return {"mde_conservative_pp": 0.0, "mde_at_baseline_pp": 0.0, "note": "n<=0"}
    z_a = 1.959963984540054
    z_b = 0.8416212335729143
    p = 0.5
    mde_cons = (z_a + z_b) * math.sqrt(2.0 * p * (1.0 - p) / n) * 100.0
    p_base = baseline_p if baseline_p is not None and 0.0 < baseline_p < 1.0 else 0.5
    mde_base = (z_a + z_b) * math.sqrt(2.0 * p_base * (1.0 - p_base) / n) * 100.0
    return {
        "alpha": 0.05,
        "power": 0.80,
        "mde_conservative_pp": round(mde_cons, 2),
        "mde_at_baseline_pp": round(mde_base, 2),
        "note": "aprox. dos proporciones independientes; conservadora para diseno pareado",
    }


def summarize_pairs(base_rows: list[dict[str, Any]], cand_rows: list[dict[str, Any]]) -> dict[str, Any]:
    if len(base_rows) != len(cand_rows):
        raise ValueError("brazos desparejados")
    n = len(base_rows)
    strict_pairs = [(bool(x["strict_success"]), bool(y["strict_success"])) for x, y in zip(base_rows, cand_rows)]
    sem_pairs = [(bool(x["semantic_success"]), bool(y["semantic_success"])) for x, y in zip(base_rows, cand_rows)]

    def _arm_stats(rows: list[dict[str, Any]], key: str) -> dict[str, Any]:
        success = sum(1 for r in rows if r[key])
        lo, hi = wilson_interval(success, len(rows))
        return {
            "successes": success,
            "n": len(rows),
            "rate": round(success / len(rows), 6) if rows else 0.0,
            "wilson95": [round(lo, 6), round(hi, 6)],
        }

    def _paired_stats(pairs: list[tuple[bool, bool]]) -> dict[str, Any]:
        base_s = sum(1 for a, _ in pairs if a)
        cand_s = sum(1 for _, b in pairs if b)
        b_only = sum(1 for a, b in pairs if (not a) and b)
        c_only = sum(1 for a, b in pairs if a and (not b))
        both = sum(1 for a, b in pairs if a and b)
        neither = sum(1 for a, b in pairs if (not a) and (not b))
        p = exact_mcnemar_p(b_only, c_only)
        delta = (cand_s - base_s) / len(pairs) if pairs else 0.0
        base_p = base_s / len(pairs) if pairs else 0.0
        return {
            "n": len(pairs),
            "base_successes": base_s,
            "candidate_successes": cand_s,
            "delta": round(delta, 6),
            "delta_pp": round(delta * 100.0, 2),
            "discordant_candidate_only": b_only,
            "discordant_base_only": c_only,
            "both_success": both,
            "neither_success": neither,
            "mcnemar_exact_p_two_sided": round(p, 8),
            "mde": approximate_mde_pp(len(pairs), base_p),
        }

    def _category_stats() -> dict[str, Any]:
        cats = sorted({r["category"] for r in base_rows})
        out: dict[str, Any] = {}
        for cat in cats:
            idx = [i for i, r in enumerate(base_rows) if r["category"] == cat]
            pairs = [strict_pairs[i] for i in idx]
            out[cat] = {
                "n": len(idx),
                "base_successes": sum(1 for a, _ in pairs if a),
                "candidate_successes": sum(1 for _, b in pairs if b),
                "delta": sum((int(b) - int(a)) for a, b in pairs),
                "mcnemar_exact_p_two_sided": round(
                    exact_mcnemar_p(
                        sum(1 for a, b in pairs if (not a) and b),
                        sum(1 for a, b in pairs if a and (not b)),
                    ),
                    8,
                ),
                "nota": "n<30 por categoria: PRELIMINAR (Regla 12)",
            }
        return out

    return {
        "n": n,
        "strict": {
            "base": _arm_stats(base_rows, "strict_success"),
            "candidate": _arm_stats(cand_rows, "strict_success"),
            "paired": _paired_stats(strict_pairs),
        },
        "semantic_secondary": {
            "base": _arm_stats(base_rows, "semantic_success"),
            "candidate": _arm_stats(cand_rows, "semantic_success"),
            "paired": _paired_stats(sem_pairs),
        },
        "by_category_strict": _category_stats(),
        "regla12": {
            "n_total": n,
            "interpretacion": "n>=30 global; por categoria n<30 se marca PRELIMINAR",
            "cero_exitos": "si hay 0 exitos, reportar cota superior ~3/n; no como 0%",
        },
    }


def ollama_chat(
    base_url: str,
    model: str,
    system: str,
    user: str,
    timeout_s: int,
    max_tokens: int,
    seed: int,
) -> dict[str, Any]:
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "stream": False,
        "keep_alive": "10m",
        "options": {
            "temperature": 0,
            "seed": seed,
            "num_predict": max_tokens,
            "num_ctx": 2048,
        },
    }
    req = urllib.request.Request(
        base_url.rstrip("/") + "/api/chat",
        data=json.dumps(payload, ensure_ascii=False).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    t0 = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=timeout_s) as resp:
            data = json.loads(resp.read().decode("utf-8", errors="replace"))
        elapsed = time.perf_counter() - t0
        content = (data.get("message") or {}).get("content", "")
        return {
            "ok": True,
            "content": content,
            "elapsed_s": round(elapsed, 3),
            "eval_count": data.get("eval_count"),
            "prompt_eval_count": data.get("prompt_eval_count"),
            "done_reason": data.get("done_reason"),
            "error": None,
        }
    except (urllib.error.URLError, TimeoutError, OSError, json.JSONDecodeError) as exc:
        return {
            "ok": False,
            "content": "",
            "elapsed_s": round(time.perf_counter() - t0, 3),
            "eval_count": 0,
            "prompt_eval_count": 0,
            "done_reason": None,
            "error": f"{type(exc).__name__}: {exc}",
        }


def git_head() -> str:
    try:
        proc = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=str(REPO_ROOT),
            capture_output=True, text=True, timeout=10,
        )
        return proc.stdout.strip() if proc.returncode == 0 else "unknown"
    except Exception:
        return "unknown"


def load_jsonl(path: Path) -> list[dict[str, Any]]:
    rows = []
    for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        obj = json.loads(line)
        if "id" not in obj or "prompt" not in obj or "expected" not in obj:
            raise ValueError(f"tarea invalida en linea {line_no}")
        rows.append(obj)
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Evaluador pareado local Regla 37")
    ap.add_argument("--base-url", default=DEFAULT_OLLAMA)
    ap.add_argument("--model", default="qwen2.5-coder:0.5b")
    ap.add_argument("--tasks", type=Path, default=DEFAULT_TASKS)
    ap.add_argument("--harness", type=Path, default=DEFAULT_HARNESS)
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--timeout-s", type=int, default=180)
    ap.add_argument("--max-tokens", type=int, default=40)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--limit", type=int, default=0, help="solo para humo; 0 = todas")
    ap.add_argument("--run-id", default="")
    args = ap.parse_args(argv)

    if not is_local_url(args.base_url):
        print(f"ERROR Regla 0/4: URL no local rechazada: {args.base_url}", file=sys.stderr)
        return 4
    if not args.tasks.is_file():
        print(f"ERROR: faltan tareas: {args.tasks}", file=sys.stderr)
        return 2
    if not args.harness.is_file():
        print(f"ERROR: falta arnes: {args.harness}", file=sys.stderr)
        return 2

    tasks = load_jsonl(args.tasks)
    if args.limit and args.limit > 0:
        tasks = tasks[: args.limit]
    harness_text = args.harness.read_text(encoding="utf-8")
    task_bytes = args.tasks.read_bytes()
    harness_bytes = args.harness.read_bytes()

    base_system = BASE_SYSTEM
    cand_system = BASE_SYSTEM + "\n\n" + harness_text
    run_id = args.run_id or datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    started = datetime.now(timezone.utc).isoformat()

    arms = {"base": [], "candidate": []}
    for index, task in enumerate(tasks, 1):
        for arm, system in (("base", base_system), ("candidate", cand_system)):
            res = ollama_chat(
                args.base_url, args.model, system, task["prompt"],
                args.timeout_s, args.max_tokens, args.seed,
            )
            strict = bool(res["ok"]) and exact_match(res["content"], task["expected"])
            semantic = bool(res["ok"]) and semantic_match(res["content"], task["expected"])
            row = {
                "id": task["id"],
                "category": task["category"],
                "split": task.get("split", "dev"),
                "expected": task["expected"],
                "arm": arm,
                "ok": res["ok"],
                "content": res["content"],
                "strict_success": strict,
                "semantic_success": semantic,
                "elapsed_s": res["elapsed_s"],
                "eval_count": res["eval_count"] or 0,
                "prompt_eval_count": res["prompt_eval_count"] or 0,
                "done_reason": res["done_reason"],
                "error": res["error"],
            }
            arms[arm].append(row)
            flag = "OK " if strict else ("sem" if semantic else "ERR")
            print(
                f"[{index:02d}/{len(tasks)}] {task['id']} {arm:9s} {flag} "
                f"{res['elapsed_s']:6.2f}s {res['content'].replace(chr(10),' ')[:70]!r}",
                flush=True,
            )

    summary = summarize_pairs(arms["base"], arms["candidate"])
    payload = {
        "schema": "regla37_eval_v1",
        "run_id": run_id,
        "started_utc": started,
        "finished_utc": datetime.now(timezone.utc).isoformat(),
        "repo_commit": git_head(),
        "model": args.model,
        "base_url": args.base_url,
        "local_only": True,
        "tasks": {
            "path": str(args.tasks.relative_to(REPO_ROOT)).replace("\\", "/") if args.tasks.is_relative_to(REPO_ROOT) else str(args.tasks),
            "sha256": sha256_bytes(task_bytes),
            "n": len(tasks),
        },
        "harness": {
            "path": str(args.harness.relative_to(REPO_ROOT)).replace("\\", "/") if args.harness.is_relative_to(REPO_ROOT) else str(args.harness),
            "sha256": sha256_bytes(harness_bytes),
            "policy": "harness_policy_v1",
        },
        "settings": {
            "temperature": 0,
            "seed": args.seed,
            "max_tokens": args.max_tokens,
            "timeout_s": args.timeout_s,
            "num_ctx": 2048,
            "base_system": base_system,
            "candidate_system_sha256": sha256_bytes(cand_system.encode("utf-8")),
        },
        "arms": arms,
        "summary": summary,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")

    s = summary["strict"]
    b, c = s["base"], s["candidate"]
    n = b["n"]
    print("\nRESUMEN strict (principal):")
    print(f"  base={b['successes']}/{n} ({b['rate']*100:.1f}%) "
          f"Wilson95={b['wilson95']}")
    print(f"  cand={c['successes']}/{n} ({c['rate']*100:.1f}%) "
          f"Wilson95={c['wilson95']}")
    print(f"  delta={s['paired']['delta_pp']:+.1f} pp "
          f"b={s['paired']['discordant_candidate_only']} c={s['paired']['discordant_base_only']} "
          f"McNemar p={s['paired']['mcnemar_exact_p_two_sided']}")
    print(f"  archivo: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
