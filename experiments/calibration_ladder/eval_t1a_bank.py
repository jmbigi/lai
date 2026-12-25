#!/usr/bin/env python3
"""Guardián T1c: evalúa el banco L1 con el MISMO protocolo edit-JSON de T1a.

Usa las tareas públicas de `tasks.jsonl` (mutante → gold, test público) pero
construye el prompt exactamente como la recolección T1a: system + user con
mutante, test público y cola de fallo; el modelo devuelve `{old,new}` y se
aplica sobre el módulo completo con feedback de test. Así el guardián mide la
capacidad en el protocolo desplegado, no en el de función completa.

Reglas: 0, 12, 15, 18, 22, 24, 34.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import shutil
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent

spec_t1a = importlib.util.spec_from_file_location("run_t1a", HERE / "run_t1a.py")
t1a = importlib.util.module_from_spec(spec_t1a)
assert spec_t1a.loader is not None
spec_t1a.loader.exec_module(t1a)
bt = t1a.bt

spec_eval = importlib.util.spec_from_file_location("eval_t1a", HERE / "eval_t1a.py")
ev = importlib.util.module_from_spec(spec_eval)
assert spec_eval.loader is not None
spec_eval.loader.exec_module(ev)

SYSTEM = (
    "Eres un ingeniero de Python. Se ha introducido UNA mutación en un "
    "operador o constante de la función (no en docstrings, comentarios ni "
    "mensajes). Devuelve SOLO JSON con \"old\" (línea exacta a sustituir, "
    "copiada del bloque) y \"new\" (su corrección mínima). Una sola "
    "corrección por respuesta; no reescribas mensajes ni docstrings."
)


def eval_tasks(tasks: list[dict], model: str, max_turns: int, max_new_tokens: int) -> list[dict]:
    work = Path(tempfile.mkdtemp(prefix="t1a_bank_"))
    bt.copy_subset(work)
    results: list[dict] = []
    try:
        for index, task in enumerate(tasks):
            module_rel, fn_name = task["module"], task["function"]
            test_rel = task["test_file"]
            module_path = work / module_rel
            original = module_path.read_text(encoding="utf-8")
            fn_src = bt.function_text(original, fn_name)
            mutant = task["mutant_function"]
            module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
            if bt.run_test(work, test_rel) == 0:
                raise RuntimeError(f"el mutante no falla el test: {task['id']}")
            messages = [
                {"role": "system", "content": SYSTEM},
                {
                    "role": "user",
                    "content": (
                        f"ARCHIVO: {module_rel}\nFUNCIÓN: {fn_name}\n\n"
                        f"ESTADO ACTUAL (roto):\n```python\n{mutant}\n```\n\n"
                        f"TEST PÚBLICO ({test_rel}):\n```python\n"
                        f"{task['test_source'][:2500]}\n```\n\n"
                        f"El test público falla con:\n{task['failure_tail'][-600:]}"
                    ),
                },
            ]
            current_full = module_path.read_text(encoding="utf-8")
            solved = False
            first_turn_solved = False
            parse_errors = 0
            started = time.time()
            raw_answers: list[str] = []
            for turn in range(max_turns):
                answer = ev.ask_ollama(model, messages, max_new_tokens)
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
                "id": task["id"],
                "level": task["level"],
                "module": module_rel,
                "function": fn_name,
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
                f"[{index + 1}/{len(tasks)}] {task['id']} solved={solved} "
                f"turn1={first_turn_solved} turns={result['turns']} "
                f"parse_err={parse_errors} {result['seconds']}s",
                flush=True,
            )
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return results


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ollama-model", required=True)
    parser.add_argument("--tasks", default=str(HERE / "tasks.jsonl"))
    parser.add_argument("--levels", default="1")
    parser.add_argument("--max-turns", type=int, default=4)
    parser.add_argument("--max-new-tokens", type=int, default=400)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    levels = {int(x) for x in args.levels.split(",") if x.strip()}
    tasks = [
        json.loads(line)
        for line in Path(args.tasks).read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    tasks = [task for task in tasks if task["level"] in levels]
    results = eval_tasks(tasks, args.ollama_model, args.max_turns, args.max_new_tokens)
    solved = sum(1 for row in results if row["solved"])
    turn1 = sum(1 for row in results if row["first_turn_solved"])
    summary = {
        "ollama_model": args.ollama_model,
        "levels": sorted(levels),
        "n": len(results),
        "solved": solved,
        "first_turn_solved": turn1,
        "results": results,
    }
    Path(args.out).write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"RESUMEN {args.ollama_model}: solved={solved}/{len(results)} turn1={turn1}/{len(results)}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
