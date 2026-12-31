#!/usr/bin/env python3
"""Evalúa un modelo Ollama en los sitios de trayectorias T1a (edit-JSON).

Protocolo idéntico al colector (`run_t1a.run_site`), pero con el modelo local:
  - prompt = system + user de la trayectoria (función mutada, test público,
    fallo del test);
  - hasta `--max-turns` turnos con feedback (`TEST_FAIL`, formato inválido);
  - edición `{old,new}` aplicada sobre el módulo completo y verificada con
    `pytest` (el test debe quedar verde).
Solo se lee el prompt inicial: los turnos `assistant` del profesor no se usan.

Reglas: 0 (local), 15 (test con fallo real), 18, 22, 34.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
import shutil
import tempfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("run_t1a", HERE / "run_t1a.py")
t1a = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(t1a)
bt = t1a.bt

OLLAMA_URL = "http://127.0.0.1:11434/api/chat"


def ask_ollama(model: str, messages: list[dict], max_new_tokens: int) -> str:
    payload = {
        "model": model,
        "messages": messages,
        "stream": False,
        "think": False,
        "options": {"num_predict": max_new_tokens, "temperature": 0.0, "seed": 42},
    }
    request = urllib.request.Request(
        OLLAMA_URL,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=300) as response:
        data = json.loads(response.read().decode("utf-8"))
    return ((data.get("message") or {}).get("content") or "").strip()


def mutant_from_prompt(text: str) -> str:
    match = re.search(r"ESTADO ACTUAL \(roto\):\n```python\n(.*?)\n```", text, re.S)
    if not match:
        raise ValueError("no se encontró la función mutada en el prompt")
    return match.group(1)


def test_for(module_rel: str, fn_name: str) -> str:
    matches = [
        test_rel
        for mod, fn, test_rel in bt.TARGETS
        if mod == module_rel and fn == fn_name
    ]
    if not matches:
        raise KeyError(f"sin test público para {module_rel}::{fn_name}")
    return matches[0]


def eval_rows(
    rows: list[dict], model: str, max_turns: int, max_new_tokens: int
) -> list[dict]:
    work = Path(tempfile.mkdtemp(prefix="t1a_eval_"))
    bt.copy_subset(work)
    results: list[dict] = []
    try:
        for index, row in enumerate(rows):
            module_rel, fn_name = row["module"], row["function"]
            test_rel = test_for(module_rel, fn_name)
            user_msg = row["messages"][1]["content"]
            mutant = mutant_from_prompt(user_msg)
            module_path = work / module_rel
            original = module_path.read_text(encoding="utf-8")
            fn_src = bt.function_text(original, fn_name)
            module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
            if bt.run_test(work, test_rel) == 0:
                raise RuntimeError(f"el mutante no falla el test: {module_rel}::{fn_name}")
            messages = [dict(m) for m in row["messages"][:2]]
            current_full = module_path.read_text(encoding="utf-8")
            solved = False
            first_turn_solved = False
            parse_errors = 0
            started = time.time()
            raw_answers: list[str] = []
            for turn in range(max_turns):
                answer = ask_ollama(model, messages, max_new_tokens)
                raw_answers.append(answer[:300])
                messages.append({"role": "assistant", "content": answer[:1200]})
                edit = t1a.parse_edit(answer)
                if not edit:
                    parse_errors += 1
                    messages.append(
                        {"role": "user", "content": "FORMATO_INVALIDO: devuelve JSON {old,new}"}
                    )
                    continue
                rebuilt = t1a.apply_edit(current_full, fn_name, *edit)
                if rebuilt is None:
                    messages.append(
                        {
                            "role": "user",
                            "content": "EDICION_INVALIDA: 'old' debe aparecer una vez y compilar",
                        }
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
                    if turn == 0:
                        first_turn_solved = True
                    break
            module_path.write_text(original, encoding="utf-8")
            result = {
                "index": index,
                "module": module_rel,
                "function": fn_name,
                "split": row.get("split"),
                "model": model,
                "turns": turn + 1,
                "solved": solved,
                "first_turn_solved": first_turn_solved,
                "parse_errors": parse_errors,
                "seconds": round(time.time() - started, 1),
                "last_answer": raw_answers[-1] if raw_answers else "",
            }
            results.append(result)
            print(
                f"[{index + 1}/{len(rows)}] {module_rel}::{fn_name} "
                f"solved={solved} turn1={first_turn_solved} turns={result['turns']} "
                f"parse_err={parse_errors} {result['seconds']}s | {result['last_answer'][:120]!r}",
                flush=True,
            )
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return results


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ollama-model", required=True)
    parser.add_argument("--label", default="")
    parser.add_argument("--split", choices=("holdout", "train", "all"), default="holdout")
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--max-turns", type=int, default=4)
    parser.add_argument("--max-new-tokens", type=int, default=400)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    rows = [
        json.loads(line)
        for line in (HERE / "t1a_trajectories.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    if args.split != "all":
        rows = [row for row in rows if row.get("split") == args.split]
    if args.limit:
        rows = rows[: args.limit]
    results = eval_rows(rows, args.ollama_model, args.max_turns, args.max_new_tokens)
    solved = sum(1 for row in results if row["solved"])
    turn1 = sum(1 for row in results if row["first_turn_solved"])
    summary = {
        "label": args.label or args.ollama_model,
        "ollama_model": args.ollama_model,
        "split": args.split,
        "n": len(results),
        "solved": solved,
        "first_turn_solved": turn1,
        "results": results,
    }
    Path(args.out).write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"RESUMEN {summary['label']}: solved={solved}/{len(results)} turn1={turn1}/{len(results)}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
