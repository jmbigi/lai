#!/usr/bin/env python3
"""T1a: trayectorias verificadas con profesor acotado y entrenamiento del 3B.

Flujo (reanudable, gradual, con estado en disco):

  1. COLLECT  el profesor acotado (Regla 29: NVIDIA NIM u OpenRouter, o local)
              intenta reparar funciones mutadas del repo; cada intento es un
              turno `assistant` y el resultado del test público es un turno
              `tool`. Solo se guardan trayectorias que TERMINAN con el test en
              verde. Los sitios se procesan EN PARALELO (peticiones I/O).
  2. TRAIN    LoRA del 3B sobre esas trayectorias con pérdida multi-turno
              (`assistant` sí, `tool`/`user` no) — `multiturn_labels()`.
  3. EVAL     Módulos retenidos (no vistos) + Dev6 con `lai auto`.

Causa raíz medida 2026-12-25: `nemotron-3.5-lightning-30b-a3b` es un modelo de
razonamiento; con `max_tokens=900` gastaba todo en `reasoning_content` y
devolvía `content` vacío (0/30 trayectorias). Con `enable_thinking:false`
(NIM) o `reasoning.enabled:false` (OpenRouter) responde en ~1 s sin razonar.

Reglas: 0 (local), 12, 15, 18, 22, 24, 26, 29 (excepción acotada), 34 (parada).

Uso:
    python3 experiments/calibration_ladder/run_t1a.py --teacher nvidia --workers 4
"""

from __future__ import annotations

import argparse
import ast
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
STATE = HERE / "t1a_state.json"
TRAJ = HERE / "t1a_trajectories.jsonl"
TRAIN = HERE / "t1a_train.jsonl"
VAL = HERE / "t1a_val.jsonl"
ADAPTER = HERE / "adapter_t1a"
HOLDOUT = {"scripts/merge_ab_arms.py", "scripts/evaluate_localizer.py"}

# Regla 29: profesor cloud acotado (solo enunciado sintetico + codigo PUBLICO
# del repo; nunca credenciales, rutas privadas ni datos de usuario).
PROVIDERS = {
    "ollama": ("http://127.0.0.1:11434/api/chat", "qwen3:8b", ""),
    "nvidia": ("https://integrate.api.nvidia.com/v1/chat/completions",
               "nvidia/nemotron-3.5-lightning-30b-a3b", "NVIDIA_API_KEY"),
    "qwen4": ("https://integrate.api.nvidia.com/v1/chat/completions",
              "qwen/qwen4-35b-a3b", "NVIDIA_API_KEY"),
    "openrouter": ("https://openrouter.ai/api/v1/chat/completions",
                   "nvidia/nemotron-3.5-lightning:free", "OPENROUTER_API_KEY"),
}
PROVIDER = "ollama"
MAX_CALLS = 400  # tope adicional de esta campaña (Regla 29: ≤600 totales)
LOCK = threading.Lock()
CALLS = {"n": 0, "empty": 0, "errors": 0}

spec_bt = importlib.util.spec_from_file_location("build_tasks", HERE / "build_tasks.py")
bt = importlib.util.module_from_spec(spec_bt)
assert spec_bt.loader
spec_bt.loader.exec_module(bt)

_THREAD = threading.local()
_WORK_DIRS: list[Path] = []


def load_state() -> dict:
    if STATE.exists():
        return json.loads(STATE.read_text(encoding="utf-8"))
    return {"collected": 0, "sites_done": [], "trained": False, "started": time.time()}


def save_state(state: dict) -> None:
    STATE.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")


def ask(messages, retries: int = 2) -> str:
    """Profesor por API. `enable_thinking`/`reasoning` desactivados (medido)."""
    url, model, key_env = PROVIDERS[PROVIDER]
    if PROVIDER == "ollama":
        payload = {
            "model": model,
            "messages": messages,
            "stream": False,
            "think": False,
            "options": {"num_predict": 600, "temperature": 0.0},
        }
        headers = {"Content-Type": "application/json"}
    elif PROVIDER == "openrouter":
        payload = {
            "model": model,
            "messages": messages,
            "temperature": 0.0,
            "max_tokens": 900,
            "reasoning": {"enabled": False},
        }
        headers = {
            "Content-Type": "application/json",
            "Authorization": "Bearer " + os.environ.get(key_env, ""),
        }
    else:  # nvidia / qwen4: NIM con thinking desactivado (medido 2026-12-25)
        payload = {
            "model": model,
            "messages": messages,
            "temperature": 0.0,
            "max_tokens": 900,
            "chat_template_kwargs": {"enable_thinking": False},
        }
        headers = {
            "Content-Type": "application/json",
            "Authorization": "Bearer " + os.environ.get(key_env, ""),
        }
    with LOCK:
        if CALLS["n"] >= MAX_CALLS:
            return ""
        CALLS["n"] += 1
    for attempt in range(retries + 1):
        request = urllib.request.Request(
            url,
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                data = json.loads(response.read().decode("utf-8"))
            if PROVIDER == "ollama":
                content = ((data.get("message") or {}).get("content") or "").strip()
            else:
                choices = data.get("choices") or []
                content = ((choices[0].get("message") or {}).get("content") or "").strip() if choices else ""
            if not content:
                with LOCK:
                    CALLS["empty"] += 1
            return content
        except (urllib.error.URLError, TimeoutError, KeyError, IndexError) as exc:
            with LOCK:
                CALLS["errors"] += 1
                CALLS["last_error"] = f"{type(exc).__name__}: {str(exc)[:160]}"
            if attempt == retries:
                return ""
            time.sleep(2 ** attempt)
    return ""


def parse_edit(text: str) -> tuple[str, str] | None:
    import re

    match = re.search(r"\{.*\}", text, re.S)
    if not match:
        return None
    try:
        data = json.loads(match.group(0))
    except json.JSONDecodeError:
        return None
    old, new = data.get("old"), data.get("new")
    if not isinstance(old, str) or not isinstance(new, str) or not old.strip():
        return None
    if old.split() == new.split():
        return None
    return old, new


def apply_edit(code: str, fn_name: str, old: str, new: str) -> str | None:
    start, end = bt.function_span(code, fn_name)
    lines = code.splitlines()
    fn_text = "\n".join(lines[start - 1 : end])
    if fn_text.count(old) != 1:
        return None
    new_fn = fn_text.replace(old, new, 1)
    rebuilt = "\n".join(lines[: start - 1] + new_fn.splitlines() + lines[end:]) + "\n"
    try:
        ast.parse(rebuilt)
    except SyntaxError:
        return None
    return rebuilt


def thread_work() -> Path:
    work = getattr(_THREAD, "work", None)
    if work is None or not work.exists():
        work = Path(tempfile.mkdtemp(prefix="t1a_"))
        bt.copy_subset(work)
        _THREAD.work = work
        with LOCK:
            _WORK_DIRS.append(work)
    return work


def build_jobs(state: dict) -> list[dict]:
    done = set(state.get("sites_done") or [])
    jobs: list[dict] = []
    for module_rel, fn_name, test_rel in bt.TARGETS:
        module_path = ROOT / module_rel
        original = module_path.read_text(encoding="utf-8")
        fn_src = bt.function_text(original, fn_name)
        for site_index, site in enumerate(bt.candidates(fn_src)):
            key = f"{module_rel}::{fn_name}::{site_index}"
            if key in done:
                continue
            mutant = bt.apply_mutations(fn_src, [site])
            try:
                ast.parse(mutant)
            except SyntaxError:
                continue
            jobs.append(
                {
                    "key": key,
                    "module_rel": module_rel,
                    "fn_name": fn_name,
                    "test_rel": test_rel,
                    "original": original,
                    "fn_src": fn_src,
                    "mutant": mutant,
                }
            )
    return jobs


def run_site(job: dict, deadline: float, state: dict) -> bool:
    work = thread_work()
    module_rel = job["module_rel"]
    fn_name = job["fn_name"]
    test_rel = job["test_rel"]
    original = job["original"]
    mutant = job["mutant"]
    module_path = work / module_rel
    solved = False
    try:
        if bt.run_test(work, test_rel) != 0:
            return False
        module_path.write_text(original.replace(job["fn_src"], mutant, 1), encoding="utf-8")
        if bt.run_test(work, test_rel) == 0:
            return False
        tail = bt.test_output(work, test_rel)
        test_source = (work / test_rel).read_text(encoding="utf-8")[:2500]
        messages = [
            {
                "role": "system",
                "content": (
                    "Eres un ingeniero de Python. Se ha introducido UNA mutación en un "
                    "operador o constante de la función (no en docstrings, comentarios ni "
                    "mensajes). Devuelve SOLO JSON con \"old\" (línea exacta a sustituir, "
                    "copiada del bloque) y \"new\" (su corrección mínima). Una sola "
                    "corrección por respuesta; no reescribas mensajes ni docstrings."
                ),
            },
            {
                "role": "user",
                "content": (
                    f"ARCHIVO: {module_rel}\nFUNCIÓN: {fn_name}\n\n"
                    f"ESTADO ACTUAL (roto):\n```python\n{mutant}\n```\n\n"
                    f"TEST PÚBLICO ({test_rel}):\n```python\n{test_source}\n```\n\n"
                    f"El test público falla con:\n{tail[-600:]}"
                ),
            },
        ]
        current_full = original.replace(job["fn_src"], mutant, 1)
        for _turn in range(4):
            if time.time() > deadline:
                break
            answer = ask(messages)
            edit = parse_edit(answer)
            messages.append({"role": "assistant", "content": answer[:1200]})
            if not edit:
                messages.append(
                    {"role": "user", "content": "FORMATO_INVALIDO: devuelve JSON {old,new}"}
                )
                continue
            # `apply_edit` opera sobre el módulo COMPLETO (no solo la función).
            rebuilt = apply_edit(current_full, fn_name, *edit)
            if rebuilt is None:
                messages.append(
                    {"role": "user", "content": "EDICION_INVALIDA: 'old' debe aparecer una vez y compilar"}
                )
                continue
            module_path.write_text(rebuilt, encoding="utf-8")
            ok = bt.run_test(work, test_rel) == 0
            messages.append(
                {
                    "role": "user",
                    "content": "TEST_OK" if ok else "TEST_FAIL\n" + bt.test_output(work, test_rel)[-500:],
                }
            )
            current_full = rebuilt
            if ok:
                solved = True
                break
        if solved:
            with LOCK:
                with TRAJ.open("a", encoding="utf-8") as handle:
                    handle.write(
                        json.dumps(
                            {
                                "messages": messages,
                                "module": module_rel,
                                "function": fn_name,
                                "split": "holdout" if module_rel in HOLDOUT else "train",
                            },
                            ensure_ascii=False,
                        )
                        + "\n"
                    )
        return solved
    finally:
        try:
            module_path.write_text(original, encoding="utf-8")
        except OSError:
            pass


def collect(deadline: float, state: dict, workers: int) -> dict:
    jobs = build_jobs(state)
    print(f"[collect] pendientes={len(jobs)} workers={workers}", flush=True)
    done_count = 0
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = {pool.submit(run_site, job, deadline, state): job for job in jobs}
        try:
            for future in as_completed(futures):
                job = futures[future]
                try:
                    solved = future.result()
                except Exception as exc:  # el fallo de un sitio no detiene el barrido
                    print(f"[collect] error {job['key']}: {type(exc).__name__}: {exc}", flush=True)
                    solved = False
                now = time.time()
                with LOCK:
                    state.setdefault("sites_done", []).append(job["key"])
                    if solved:
                        state["collected"] = state.get("collected", 0) + 1
                    state["calls_total"] = state.get("calls_total", 0) + 0  # calls aparte
                    save_state(state)
                    done_count += 1
                    print(
                        f"[collect] {done_count}/{len(jobs)} {job['key']} solved={solved} "
                        f"total={state['collected']} calls={CALLS['n']} empty={CALLS['empty']} "
                        f"errors={CALLS['errors']}",
                        flush=True,
                    )
                if now > deadline or CALLS["n"] >= MAX_CALLS:
                    for pending in futures:
                        pending.cancel()
                    break
        finally:
            pass
    for work in _WORK_DIRS:
        shutil.rmtree(work, ignore_errors=True)
    _WORK_DIRS.clear()
    return state


def split_train(state: dict) -> None:
    TRAJ.touch(exist_ok=True)
    rows = [json.loads(line) for line in TRAJ.read_text(encoding="utf-8").splitlines() if line.strip()]
    train = [row for row in rows if row["split"] == "train"]
    val = [row for row in rows if row["split"] == "holdout"]
    TRAIN.write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in train), encoding="utf-8")
    VAL.write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in val), encoding="utf-8")
    print(f"[split] train={len(train)} val={len(val)}", flush=True)


def train() -> None:
    cmd = [
        sys.executable,
        str(ROOT / "experiments" / "especializacion" / "train_lora.py"),
        "--model",
        str(Path.home() / "models" / "hf" / "Qwen2.5-3B-Instruct"),
        "--train",
        str(TRAIN),
        "--val",
        str(VAL),
        "--out",
        str(ADAPTER),
        "--epochs",
        "2",
        "--max-seq-len",
        "1408",
        "--load-in-4bit",
        "--device",
        "cuda",
        "--eval-steps",
        "10",
        "--save-steps",
        "10",
    ]
    print("[train] " + " ".join(cmd), flush=True)
    subprocess.run(cmd, check=False)


def main() -> int:
    global PROVIDER, MAX_CALLS
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=float, default=8.0)
    parser.add_argument("--min-trajectories", type=int, default=10)
    parser.add_argument("--teacher", default="ollama", choices=sorted(PROVIDERS))
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--max-calls", type=int, default=MAX_CALLS)
    args = parser.parse_args()

    PROVIDER = args.teacher
    MAX_CALLS = args.max_calls
    (HERE / "t1a_provider.txt").write_text(
        f"teacher={args.teacher} model={PROVIDERS[args.teacher][1]} workers={args.workers} "
        f"max_calls={MAX_CALLS} started={time.strftime('%Y-%m-%dT%H:%M:%S')}\n",
        encoding="utf-8",
    )
    deadline = time.time() + args.hours * 3600
    state = load_state()
    TRAJ.touch(exist_ok=True)
    print(f"[t1a] inicio; ya recogidas={state.get('collected', 0)}", flush=True)

    if not (ADAPTER / "metrics.json").exists():
        collect(deadline, state, args.workers)
        with LOCK:
            state["last_run"] = {
                "teacher": args.teacher,
                "calls": CALLS["n"],
                "empty": CALLS["empty"],
                "errors": CALLS["errors"],
                "finished": time.strftime("%Y-%m-%dT%H:%M:%S"),
            }
            save_state(state)
        split_train(state)
        if state.get("collected", 0) >= args.min_trajectories:
            train()
        else:
            print(
                f"[t1a] solo {state.get('collected', 0)} trayectorias (< {args.min_trajectories});"
                " no se entrena (evitar sobreajuste a 4 ejemplos)",
                flush=True,
            )
    print(f"[t1a] fin; llamadas al profesor={CALLS['n']}", flush=True)
    with (HERE / "t1a_calls.txt").open("a", encoding="utf-8") as handle:
        handle.write(
            f"{time.strftime('%Y-%m-%dT%H:%M:%S')} teacher={PROVIDER} calls={CALLS['n']} "
            f"empty={CALLS['empty']} errors={CALLS['errors']}\n"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
