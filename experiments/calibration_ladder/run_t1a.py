#!/usr/bin/env python3
"""T1a: trayectorias verificadas con profesor local y entrenamiento del 3B.

Flujo (reanudable, con estado en disco):

  1. COLLECT  el profesor local (Ollama 8B) intenta reparar funciones mutadas
              del repo; cada intento es un turno `assistant` y el resultado del
              test público es un turno `tool`. Solo se guardan trayectorias que
              TERMINAN con el test en verde.
  2. TRAIN    LoRA del 3B sobre esas trayectorias con pérdida multi-turno
              (`assistant` sí, `tool`/`user` no) — la corrección que MenteE v1
              no aplicó.
  3. EVAL     Módulos retenidos (no vistos) + Dev6 con `lai auto`.

Reglas: 0 (local), 12, 15, 18, 22, 24, 26, 34 (checkpoints/parada).

Uso:
    python3 experiments/calibration_ladder/run_t1a.py --hours 8
"""

from __future__ import annotations

import argparse
import ast
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
STATE = HERE / "t1a_state.json"
TRAJ = HERE / "t1a_trajectories.jsonl"
TRAIN = HERE / "t1a_train.jsonl"
VAL = HERE / "t1a_val.jsonl"
ADAPTER = HERE / "adapter_t1a"
OLLAMA = "http://127.0.0.1:11434/api/chat"
TEACHER = "qwen3:8b"

# Regla 29: profesor cloud acotado (solo enunciado sintetico + codigo PUBLICO
# del repo; nunca credenciales, rutas privadas ni datos de usuario).
PROVIDERS = {
    "ollama": ("http://127.0.0.1:11434/api/chat", "qwen3:8b", ""),
    "nvidia": ("https://integrate.api.nvidia.com/v1/chat/completions",
               "nvidia/nemotron-3.5-lightning-30b-a3b", "NVIDIA_API_KEY"),
    "openrouter": ("https://openrouter.ai/api/v1/chat/completions",
                   "nvidia/nemotron-3.5-lightning:free", "OPENROUTER_API_KEY"),
}
PROVIDER = "ollama"
CALLS = {"n": 0}
HOLDOUT = {"scripts/merge_ab_arms.py", "scripts/evaluate_localizer.py"}

spec_bt = importlib.util.spec_from_file_location("build_tasks", HERE / "build_tasks.py")
bt = importlib.util.module_from_spec(spec_bt)
assert spec_bt.loader
spec_bt.loader.exec_module(bt)


def load_state() -> dict:
    if STATE.exists():
        return json.loads(STATE.read_text(encoding="utf-8"))
    return {"collected": 0, "sites_done": [], "trained": False, "started": time.time()}


def save_state(state: dict) -> None:
    STATE.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")


def ask(messages, retries: int = 2) -> str:
    """Profesor local por la API nativa de Ollama con thinking desactivado.

    Medido 2026-12-25: por /v1 con max_tokens=500 el razonamiento (6.416 tokens)
    consumia la respuesta y volvia vacia; con think=false responde en ~1 s.
    """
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
    else:
        payload = {
            "model": model,
            "messages": messages,
            "temperature": 0.0,
            "max_tokens": 900,
        }
        headers = {
            "Content-Type": "application/json",
            "Authorization": "Bearer " + __import__("os").environ.get(key_env, ""),
        }
    CALLS["n"] += 1
    for attempt in range(retries + 1):
        request = urllib.request.Request(
            url,
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=300) as response:
                data = json.loads(response.read().decode("utf-8"))
            if PROVIDER == "ollama":
                return ((data.get("message") or {}).get("content") or "").strip()
            choices = data.get("choices") or []
            return ((choices[0].get("message") or {}).get("content") or "").strip() if choices else ""
        except (urllib.error.URLError, TimeoutError, KeyError, IndexError):
            if attempt == retries:
                return ""
            time.sleep(3)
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


def collect(deadline: float, state: dict) -> dict:
    work = Path(tempfile.mkdtemp(prefix="t1a_"))
    bt.copy_subset(work)
    try:
        for module_rel, fn_name, test_rel in bt.TARGETS:
            module_path = work / module_rel
            original = module_path.read_text(encoding="utf-8")
            if bt.run_test(work, test_rel) != 0:
                continue
            fn_src = bt.function_text(original, fn_name)
            for site_index, site in enumerate(bt.candidates(fn_src)):
                key = f"{module_rel}::{fn_name}::{site_index}"
                if key in state["sites_done"] or time.time() > deadline:
                    continue
                mutant = bt.apply_mutations(fn_src, [site])
                try:
                    ast.parse(mutant)
                except SyntaxError:
                    state["sites_done"].append(key)
                    continue
                module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
                detected = bt.run_test(work, test_rel) != 0
                if not detected:
                    module_path.write_text(original, encoding="utf-8")
                    state["sites_done"].append(key)
                    continue
                tail = bt.test_output(work, test_rel)
                messages = [
                    {
                        "role": "system",
                        "content": (
                            "Eres un ingeniero de Python. Devuelve SOLO JSON con "
                            '"old" (líneas exactas a sustituir, copiadas del bloque) '
                            'y "new" (su reemplazo). Una sola corrección por respuesta.'
                        ),
                    },
                    {
                        "role": "user",
                        "content": (
                            f"ARCHIVO: {module_rel}\nFUNCIÓN: {fn_name}\n\n"
                            f"ESTADO ACTUAL (roto):\n```python\n{mutant}\n```\n\n"
                            f"El test público falla con:\n{tail[-600:]}"
                        ),
                    },
                ]
                current = mutant
                solved = False
                for turn in range(4):
                    if time.time() > deadline:
                        break
                    answer = ask(messages)
                    edit = parse_edit(answer)
                    messages.append({"role": "assistant", "content": answer[:1200]})
                    if not edit:
                        messages.append(
                            {"role": "tool", "content": "FORMATO_INVALIDO: devuelve JSON {old,new}"}
                        )
                        continue
                    rebuilt = apply_edit(current, fn_name, *edit)
                    if rebuilt is None:
                        messages.append(
                            {"role": "tool", "content": "EDICION_INVALIDA: 'old' debe aparecer una vez y compilar"}
                        )
                        continue
                    module_path.write_text(rebuilt, encoding="utf-8")
                    ok = bt.run_test(work, test_rel) == 0
                    messages.append(
                        {
                            "role": "tool",
                            "content": "TEST_OK" if ok else "TEST_FAIL\n" + bt.test_output(work, test_rel)[-500:],
                        }
                    )
                    current = rebuilt
                    if ok:
                        solved = True
                        break
                module_path.write_text(original, encoding="utf-8")
                state["sites_done"].append(key)
                if solved:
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
                    state["collected"] = state.get("collected", 0) + 1
                save_state(state)
                print(f"[collect] {key} solved={solved} total={state['collected']}", flush=True)
    finally:
        shutil.rmtree(work, ignore_errors=True)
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
        "1792",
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=float, default=8.0)
    parser.add_argument("--min-trajectories", type=int, default=10)
    parser.add_argument("--teacher", default="ollama", choices=sorted(PROVIDERS))
    args = parser.parse_args()

    global PROVIDER
    PROVIDER = args.teacher
    (HERE / "t1a_provider.txt").write_text(
        f"teacher={args.teacher} model={PROVIDERS[args.teacher][1]} started={time.strftime('%Y-%m-%dT%H:%M:%S')}\n",
        encoding="utf-8",
    )
    deadline = time.time() + args.hours * 3600
    state = load_state()
    TRAJ.touch(exist_ok=True)
    print(f"[t1a] inicio; ya recogidas={state.get('collected', 0)}", flush=True)

    if not ADAPTER.exists():
        collect(deadline, state)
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
        handle.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} teacher={PROVIDER} calls={CALLS['n']}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
