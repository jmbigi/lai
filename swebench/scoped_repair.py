#!/usr/bin/env python3
"""Reparación con alcance AST y búsqueda guiada por tests (Regla 26).

Núcleo determinista reutilizable por el arnés SWE y por los experimentos:

- `target_name`: extrae del issue la función a corregir.
- `function_span` / `replace_function`: editan solo ese rango con `ast`, así que
  el modelo nunca puede romper el resto del archivo ni fallar por "hunk".
- `run_tests`: oráculo real (`pytest -q`) con recuento de tests.
- `run_task`: bucle de N candidatos + feedback de fallos (FLAMES,
  arXiv:2410.16655) reutilizando el mejor parche parcial (PSearch,
  arXiv:2507.01827).

El modelo es un parámetro (`propose`) para poder usar cualquier 3B local.
"""

from __future__ import annotations

import ast
import json
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

SYSTEM = (
    "Eres un experto en Python. Corriges una función para que pasen los tests. "
    "Devuelves SOLO la definición completa de la función corregida dentro de un "
    "bloque ```python, sin explicaciones."
)

Propose = Callable[[str, int, bool], list[str]]


def target_name(task: dict) -> str:
    match = re.search(r"`([A-Za-z_][A-Za-z0-9_]*)`", task["prompt"])
    if not match:
        raise ValueError(f"sin nombre de función en el issue: {task['id']}")
    return match.group(1)


def function_span(code: str, name: str) -> tuple[int, int]:
    """Devuelve (inicio, fin) 1-based inclusivo de la función, con decoradores."""
    tree = ast.parse(code)
    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
            start = min([node.lineno] + [d.lineno for d in node.decorator_list])
            return start, node.end_lineno or node.lineno
    raise ValueError(f"función {name} no encontrada")


def structured_feedback(output: str, max_cases: int = 3, max_chars: int = 1100) -> str:
    """Resume un fallo de pytest: tests fallidos, aserción y esperado/obtenido."""
    lines = output.splitlines()
    failed: list[str] = []
    for raw in lines:
        s = raw.strip()
        if s.startswith("FAILED "):
            name = s[len("FAILED ") :].split(" - ", 1)[0].strip()
            if name and name not in failed:
                failed.append(name)

    cases: list[tuple[str, list[str]]] = []
    current: str | None = None
    body: list[str] = []

    def flush() -> None:
        if current and body:
            cases.append((current, body[:6]))

    for raw in lines:
        s = raw.strip()
        header = re.match(r"^_{2,}\s*(.*?)\s*_{2,}$", s)
        if header:
            flush()
            current = header.group(1).strip()
            body = []
            continue
        if "short test summary info" in s and s.startswith("="):
            flush()
            current = None
            body = []
            continue
        if current is None:
            continue
        if s.startswith(">") or s.startswith("E "):
            body.append(s[:240])
        elif re.match(r"^[A-Za-z0-9_./-]+\.py:\d+:\s*\w+", s):
            body.append(s[:240])
    flush()

    parts: list[str] = []
    if failed:
        parts.append(f"Tests fallidos ({len(failed)}):")
        parts.extend(f"- {name}" for name in failed[:max_cases])
    if cases:
        parts.append("Detalle de fallos:")
        for name, case_lines in cases[:max_cases]:
            parts.append(f"[{name}]")
            parts.extend(case_lines)
    if not parts:
        fallback = " ".join(line.strip() for line in lines if line.strip())
        parts.append(fallback[:max_chars] if fallback else "test falló sin salida")
    return "\n".join(parts)[:max_chars].rstrip()


def module_header(code: str) -> str:
    """Imports y constantes de nivel superior (contexto mínimo, sin el resto del archivo)."""
    tree = ast.parse(code)
    parts: list[str] = []
    for node in tree.body:
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            seg = ast.get_source_segment(code, node)
            if seg:
                parts.append(seg)
        elif isinstance(node, (ast.Assign, ast.AnnAssign)):
            seg = ast.get_source_segment(code, node)
            if seg and len(seg.splitlines()) <= 20:
                parts.append(seg)
    return "\n".join(parts)


def function_text(code: str, name: str) -> str:
    start, end = function_span(code, name)
    return "".join(code.splitlines(keepends=True)[start - 1 : end]).rstrip("\n")


def build_prompt(task: dict, code: str, name: str, feedback: str, context: str = "full") -> str:
    if context == "compact":
        header = module_header(code)
        func = function_text(code, name)
        parts = [
            f"Repositorio: {task['file']}",
            f"Issue: corrige la función `{name}`; el test `{task['test_file']}` falla.",
            "",
            "Contexto (imports y constantes del módulo):",
            "```python",
            header.rstrip("\n"),
            "```",
            "",
            "Función actual:",
            "```python",
            func,
            "```",
        ]
    else:
        parts = [
            f"Repositorio: {task['file']}",
            f"Issue: corrige la función `{name}`; el test `{task['test_file']}` falla.",
            "",
            "Código actual del archivo:",
            "```python",
            code.rstrip("\n"),
            "```",
        ]
    if feedback.strip():
        parts += ["", "Salida de los tests (recortada):", "```text", feedback.strip()[-1200:], "```"]
    parts += [
        "",
        f"Devuelve SOLO la definición completa de `{name}` (con su cuerpo) en un "
        "bloque ```python. No incluyas el resto del archivo ni expliques nada.",
    ]
    return "\n".join(parts)


def original_signature(code: str, name: str) -> str | None:
    """Reconstruye la cabecera `def name(...)` del archivo original, si existe."""
    tree = ast.parse(code)
    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
            lines = code.splitlines()
            start = min([node.lineno] + [d.lineno for d in node.decorator_list])
            sig: list[str] = []
            for line in lines[start - 1 : node.end_lineno or node.lineno]:
                sig.append(line)
                if line.rstrip().endswith(":"):
                    break
            return "\n".join(sig) if sig else None
    return None


def extract_function(text: str, name: str, fallback_signature: str | None = None) -> str | None:
    """Extrae la función del bloque de código; opcionalmente envuelve un cuerpo suelto."""
    blocks = re.findall(r"```(?:python|py)?\s*\n(.*?)```", text, re.S)
    candidates = blocks if blocks else [text]
    for block in candidates:
        block = block.strip("\n")
        if f"def {name}" not in block:
            continue
        start = block.find(f"def {name}")
        deco = None
        for line in reversed(block[:start].splitlines()):
            if line.strip().startswith("@"):
                deco = line
            elif line.strip():
                break
        snippet = (deco + "\n" if deco else "") + block[start:]
        snippet = snippet.strip("\n") + "\n"
        try:
            tree = ast.parse(snippet)
        except SyntaxError:
            continue
        for node in tree.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
                segment = ast.get_source_segment(snippet, node)
                if segment:
                    return segment.rstrip("\n") + "\n"
    if fallback_signature is None or not blocks:
        return None
    # Parser tolerante: el modelo devolvió solo el cuerpo de la función.
    import textwrap

    for block in blocks:
        body = textwrap.dedent(block).strip("\n")
        if not body.strip() or f"def {name}" in body:
            continue
        try:
            body_tree = ast.parse(body)
        except SyntaxError:
            continue
        if any(isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) for n in body_tree.body):
            continue
        wrapped = fallback_signature.rstrip() + "\n" + textwrap.indent(body, "    ") + "\n"
        try:
            compile(wrapped, "<lenient>", "exec")
        except SyntaxError:
            continue
        return wrapped
    return None


def replace_function(code: str, name: str, new_src: str) -> str:
    """Sustituye la función por `new_src`, preservando el resto del archivo."""
    start, end = function_span(code, name)
    lines = code.splitlines(keepends=True)
    patch = new_src if new_src.endswith("\n") else new_src + "\n"
    return "".join(lines[: start - 1] + [patch] + lines[end:])


def materialize(task: dict, code: str) -> Path:
    """Escribe el repo de la tarea en un directorio temporal aislado."""
    root = Path(tempfile.mkdtemp(prefix=f"s6r_{task['id']}_"))
    for name, content in task["repo_files"].items():
        (root / name).write_text(content, encoding="utf-8")
    (root / task["file"]).write_text(code, encoding="utf-8")
    return root


def run_tests(root: Path, test_file: str, timeout: int = 60) -> tuple[bool, int, int, str]:
    """Devuelve (ok, passed, failed, salida). `ok` exige returncode 0."""
    try:
        proc = subprocess.run(
            [sys.executable, "-m", "pytest", "-q", test_file],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        return False, 0, 99, "timeout"
    out = (proc.stdout + proc.stderr)[-6000:]
    passed = sum(int(x) for x in re.findall(r"(\d+) passed", out))
    failed = sum(int(x) for x in re.findall(r"(\d+) (?:failed|error)", out))
    return proc.returncode == 0, passed, failed, out


def score_candidate(code: str, task: dict, name: str, new_src: str) -> dict:
    """Aplica una propuesta y mide con el oráculo real; inválida = 99 fallos."""
    try:
        patched = replace_function(code, name, new_src)
        compile(patched, task["file"], "exec")
    except (SyntaxError, ValueError) as exc:
        return {"ok": False, "passed": 0, "failed": 99, "output": f"edición inválida: {exc}", "code": None}
    root = materialize(task, patched)
    ok, passed, failed, out = run_tests(root, task["test_file"])
    return {"ok": ok, "passed": passed, "failed": failed, "output": out, "code": patched}


def run_task(
    task: dict,
    propose: Propose,
    samples: int = 4,
    rounds: int = 2,
    sample: bool = True,
    lenient: bool = False,
    context: str = "full",
    feedback_mode: str = "raw",
) -> dict:
    """Bucle: propone N candidatos, mide, y refina desde el mejor parcial."""
    if feedback_mode not in ("raw", "structured"):
        raise ValueError(f"feedback_mode inválido: {feedback_mode}")
    name = target_name(task)
    code = task["buggy"]
    fallback = original_signature(code, name) if lenient else None
    feedback = ""
    history = []
    best = None
    best_src = ""
    unparsed = 0
    rounds_used = 0
    for round_index in range(rounds):
        rounds_used = round_index + 1
        prompt = build_prompt(task, code, name, feedback, context=context)
        replies = propose(prompt, samples, sample)
        seen: set[str] = set()
        candidates = []
        for reply in replies:
            src = extract_function(reply, name, fallback_signature=fallback)
            if not src or src in seen:
                unparsed += 1 if not src else 0
                continue
            seen.add(src)
            result = score_candidate(code, task, name, src)
            result["source"] = src
            candidates.append(result)
            history.append(
                {
                    "round": round_index,
                    "ok": result["ok"],
                    "passed": result["passed"],
                    "failed": result["failed"],
                    "source_chars": len(src),
                }
            )
            if result["ok"]:
                break
        if not candidates:
            history.append(
                {"round": round_index, "ok": False, "failed": 99, "note": "sin propuesta parseable"}
            )
            continue
        candidates.sort(key=lambda c: (c["failed"], -c["passed"]))
        best = candidates[0]
        best_src = best.get("source", "")
        if best["ok"]:
            break
        if best["code"]:
            code = best["code"]
            feedback = (
                structured_feedback(best["output"])
                if feedback_mode == "structured"
                else best["output"]
            )
    passed = bool(best and best["ok"])
    return {
        "id": task["id"],
        "family": task["family"],
        "function": name,
        "pass": passed,
        "rounds": rounds_used,
        "feedback_mode": feedback_mode,
        "candidates": len(history),
        "history": history,
        "final_passed": best["passed"] if best else 0,
        "final_failed": best["failed"] if best else 99,
        "final_source": best_src[:2000],
        "unparsed": unparsed,
        "output": "" if passed else (best["output"][-600:] if best else ""),
    }


def load_tasks(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
