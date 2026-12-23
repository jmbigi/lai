#!/usr/bin/env python3
"""Reparación estilo Agentless: localizar un bloque y sustituirlo completo.

Compatible con Python 3.6 (imágenes SWE-bench). No usa tool calls ni el
`edit` exacto (que los modelos pequeños fallan al copiar). Flujo:

1. Localiza el fichero más probable con palabras clave del issue.
2. Extrae un bloque de ~60 líneas alrededor de la línea más relevante.
3. Pide al modelo local el bloque corregido completo entre marcadores.
4. Sustituye el rango de líneas y valida sintaxis; si falla, revierte y hace
   un único reintento con el error.

Uso (dentro del contenedor):
    python3 /tmp/lai_agentless.py /testbed /tmp/lai_problem.txt \
        /tmp/lai_keywords.txt <model> http://127.0.0.1:11434/v1
"""

import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

import locate_hint

CONTEXT_LINES = 30
MAX_FILE_BYTES = 200000
BLOCK_START = "BLOCK_START"
BLOCK_END = "BLOCK_END"


def pick_target(root, keywords):
    ranked = locate_hint.rank(root, keywords)
    if not ranked:
        return None, None
    score, rel, _snippets = ranked[0]
    return root / rel, score


def best_line(text, keywords):
    """Línea candidata con el mismo ranking que `locate_hint`.

    Antes solo contaba keywords: una mención en un comentario podía ganar a la
    definición real. Ahora se reutiliza `line_score`, que premia definiciones
    y clases y penaliza comentarios. El desempate conserva la primera línea.
    """
    best_score = None
    best_number = 1
    for number, line in enumerate(text.splitlines(), 1):
        score = locate_hint.line_score(line, keywords)
        if best_score is None or score > best_score:
            best_score = score
            best_number = number
    return best_number


def chat(base_url, model, system, user, max_tokens=2048):
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "temperature": 0,
        "max_tokens": max_tokens,
    }
    request = urllib.request.Request(
        base_url.rstrip("/") + "/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=600) as response:
        data = json.loads(response.read().decode("utf-8"))
    return data["choices"][0]["message"]["content"]


def extract_block(answer):
    start = answer.find(BLOCK_START)
    end = answer.find(BLOCK_END)
    if start != -1 and end > start:
        return answer[start + len(BLOCK_START):end].strip("\n")
    fenced = re.search(r"```[a-zA-Z0-9_+-]*\n(.*?)```", answer, re.S)
    if fenced:
        return fenced.group(1).rstrip("\n")
    return answer.strip("\n")


def valid_python(text):
    try:
        compile(text, "<block>", "exec")
    except SyntaxError as exc:
        return False, f"{exc.msg} (line {exc.lineno})"
    else:
        return True, ""


def attempt(root, problem, keywords, model, base_url, previous_error=None):
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_NO_TARGET")
        return False
    if target.stat().st_size > MAX_FILE_BYTES:
        print(f"AGENTLESS_TOO_LARGE {target}")
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    lines = original.splitlines()
    line_no = best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(lines), line_no + CONTEXT_LINES)
    block = "\n".join(lines[start - 1:end])
    rel = os.path.relpath(str(target), str(root))

    system = (
        "You are an expert software engineer. You receive an issue and a block "
        "of a source file. Return ONLY the complete corrected block, with the "
        f"same surrounding code and indentation, between {BLOCK_START} and "
        f"{BLOCK_END}. Do not use markdown fences. Do not explain."
    )
    user = (
        f"ISSUE:\n{problem}\n\nFILE: {rel} (lines {start}-{end})\n\n"
        f"CURRENT BLOCK:\n{block}\n"
    )
    if previous_error:
        user += f"\nYour previous block did not compile: {previous_error}\nFix it.\n"
    answer = chat(base_url, model, system, user)
    candidate = extract_block(answer)
    if not candidate.strip():
        print("AGENTLESS_EMPTY_BLOCK")
        return False

    rebuilt = lines[:start - 1] + candidate.splitlines() + lines[end:]
    new_content = "\n".join(rebuilt) + "\n"
    ok, error = valid_python(new_content)
    if not ok:
        print(f"AGENTLESS_SYNTAX_ERROR {error}")
        return False, error
    target.write_text(new_content, encoding="utf-8")
    print(f"AGENTLESS_APPLIED {rel} lines {start}-{end} (score {score})")
    return True, ""


# La imagen SWE-bench usa Python 3.6: `text=`/`capture_output=` no existen.
# subprocess con PIPE + universal_newlines es correcto aquí (noqa UP022/UP021).
DIFF_START = "DIFF_START"
DIFF_END = "DIFF_END"


def extract_diff(answer):
    start = answer.find(DIFF_START)
    end = answer.find(DIFF_END)
    if start != -1 and end > start:
        return answer[start + len(DIFF_START):end].strip("\n")
    fenced = re.search(r"```(?:diff|patch)?\n(.*?)```", answer, re.S)
    if fenced:
        return fenced.group(1).rstrip("\n")
    return answer.strip("\n")


def try_apply_diff(root, diff_text):
    if not diff_text.strip():
        return False, "diff vacío"
    patch_file = Path("/tmp/lai_candidate.patch")
    patch_file.write_text(diff_text + "\n", encoding="utf-8")
    check = subprocess.run(  # noqa: UP022
        ["git", "apply", "--recount", "--check", str(patch_file)],
        cwd=str(root), stdout=subprocess.PIPE, stderr=subprocess.PIPE,  # noqa: UP022
        universal_newlines=True,  # noqa: UP021
    )
    if check.returncode != 0:
        return False, (check.stderr or check.stdout).strip()[:600]
    apply = subprocess.run(  # noqa: UP022
        ["git", "apply", "--recount", "--whitespace=nowarn", str(patch_file)],
        cwd=str(root), stdout=subprocess.PIPE, stderr=subprocess.PIPE,  # noqa: UP022
        universal_newlines=True,  # noqa: UP021
    )
    if apply.returncode != 0:
        return False, (apply.stderr or apply.stdout).strip()[:600]
    return True, ""


def attempt_diff(root, problem, keywords, model, base_url, previous_error=None):
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_DIFF_NO_TARGET")
        return False, "sin objetivo"
    rel = os.path.relpath(str(target), str(root))
    try:
        content = target.read_text(encoding="utf-8", errors="ignore")
    except OSError as exc:
        print(f"AGENTLESS_DIFF_READ_ERROR {exc}")
        return False, str(exc)
    if len(content) > MAX_FILE_BYTES:
        print("AGENTLESS_DIFF_TOO_LARGE")
        return False, "archivo grande"
    system = (
        "You are an expert software engineer. Return ONLY a unified diff that "
        f"fixes the issue, between {DIFF_START} and {DIFF_END}. Use paths "
        f"relative to the repository root (a/{rel}, b/{rel}) and enough context "
        "lines. Do not use markdown fences. Do not explain."
    )
    user = (
        f"ISSUE:\n{problem}\n\nFILE: {rel}\n\nCURRENT CONTENT:\n{content}\n"
    )
    if previous_error:
        user += f"\nYour previous diff did not apply: {previous_error}\nFix it.\n"
    answer = chat(base_url, model, system, user, max_tokens=2048)
    diff_text = extract_diff(answer)
    ok, error = try_apply_diff(root, diff_text)
    if ok:
        print(f"AGENTLESS_DIFF_APPLIED {rel} (score {score})")
        return True, ""
    print(f"AGENTLESS_DIFF_FAILED {error}")
    return False, error


def _balanced_object(text, start):
    """Devuelve el objeto JSON balanceado que empieza en `start`, o None.

    Antes se cortaba del primer `{` al ultimo `}`: con dos objetos en la
    respuesta (o JSON anidado con llaves en un string) eso no era JSON valido y
    el reintento se gastaba en vano.
    """
    depth = 0
    in_string = False
    escape = False
    for index in range(start, len(text)):
        char = text[index]
        if in_string:
            if escape:
                escape = False
            elif char == "\\":
                escape = True
            elif char == '"':
                in_string = False
            continue
        if char == '"':
            in_string = True
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[start:index + 1]
    return None


def extract_json_object(answer):
    text = answer.strip()
    fenced = re.search(r"```(?:json)?\n(.*?)```", text, re.S)
    if fenced:
        text = fenced.group(1)
    # Recoger todos los objetos balanceados que parseen y preferir el que tiene
    # las claves que se piden. Antes se devolvia el primero valido, que puede
    # ser un objeto auxiliar del modelo y no la respuesta.
    found = []
    index = text.find("{")
    while index != -1:
        block = _balanced_object(text, index)
        if block is not None:
            try:
                found.append(json.loads(block))
            except ValueError:
                pass
        index = text.find("{", index + 1)
    for wanted in (("start_line", "end_line", "new_content"),):
        for item in found:
            if isinstance(item, dict) and all(key in item for key in wanted):
                return item
    return found[0] if found else None


MAX_NEW_CONTENT_LINES = 400


def _as_source_text(value):
    """Normaliza `new_content` a texto de codigo, o None si no lo es.

    Medido el 2026-12-21: el 7B devolvio JSON anidado (new_content era otro
    objeto con otro rango). `str(dict)` lo convertia en su repr Python, que no
    es codigo valido, y el error parecia del modelo. Aqui se rechaza con un
    mensaje accionable para que el reintento corrija la forma.
    """
    if isinstance(value, str):
        text = value
    elif isinstance(value, list) and all(isinstance(item, str) for item in value):
        # Algunos modelos devuelven la lista de lineas.
        text = "\n".join(value)
    else:
        return None
    if not text.strip():
        return None
    if len(text.splitlines()) > MAX_NEW_CONTENT_LINES:
        return None
    return text


def attempt_lines(root, problem, keywords, model, base_url, previous_error=None):
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_LINES_NO_TARGET")
        return False, "sin objetivo"
    try:
        original = target.read_text(encoding="utf-8", errors="ignore")
    except OSError as exc:
        print(f"AGENTLESS_LINES_READ_ERROR {exc}")
        return False, str(exc)
    lines = original.splitlines()
    line_no = best_line(original, keywords)
    window_start = max(1, line_no - 40)
    window_end = min(len(lines), line_no + 40)
    window = "\n".join(
        f"{number}: {lines[number - 1]}" for number in range(window_start, window_end + 1)
    )
    rel = os.path.relpath(str(target), str(root))
    system = (
        "You are an expert software engineer. Return ONLY a JSON object with keys "
        "start_line, end_line and new_content. The lines are 1-based and refer to "
        "the numbered window you receive. new_content is the complete corrected "
        "text for that inclusive range. Do not use markdown or explanations."
    )
    user = (
        f"ISSUE:\n{problem}\n\nFILE: {rel}\n\nNUMBERED WINDOW:\n{window}\n"
    )
    if previous_error:
        user += f"\nYour previous JSON did not compile: {previous_error}\nFix it.\n"
    answer = chat(base_url, model, system, user, max_tokens=2048)
    data = extract_json_object(answer)
    if not data:
        preview = " ".join(answer.split())[:400]
        print(f"AGENTLESS_LINES_INVALID_JSON preview={preview!r}")
        return False, "JSON inválido"
    try:
        start = int(data["start_line"])
        end = int(data["end_line"])
        new_content = _as_source_text(data["new_content"])
    except (KeyError, TypeError, ValueError) as exc:
        print(f"AGENTLESS_LINES_BAD_FIELDS {exc}")
        return False, str(exc)
    if new_content is None:
        print("AGENTLESS_LINES_NESTED_CONTENT")
        return False, (
            "new_content debe ser el TEXTO del bloque, no un objeto; "
            "devuelve una cadena con el codigo"
        )
    if not (1 <= start <= end <= len(lines)):
        error = f"rango fuera de límites: {start}-{end} de {len(lines)}"
        print(f"AGENTLESS_LINES_BAD_RANGE {error}")
        return False, error
    rebuilt = lines[:start - 1] + new_content.splitlines() + lines[end:]
    candidate = "\n".join(rebuilt) + "\n"
    ok, error = valid_python(candidate)
    if not ok:
        head = "\\n".join(candidate.splitlines()[:3])[:300]
        print(f"AGENTLESS_LINES_SYNTAX_ERROR {error} first_lines={head!r}")
        return False, error
    target.write_text(candidate, encoding="utf-8")
    print(f"AGENTLESS_LINES_APPLIED {rel} lines {start}-{end} (score {score})")
    return True, ""


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/testbed")
    problem = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/lai_problem.txt").read_text(
        encoding="utf-8", errors="ignore"
    )
    keywords_path = Path(sys.argv[3] if len(sys.argv) > 3 else "/tmp/lai_keywords.txt")
    keywords = locate_hint.load_keywords(keywords_path)
    model = sys.argv[4] if len(sys.argv) > 4 else "qwen2.5-coder:7b"
    base_url = sys.argv[5] if len(sys.argv) > 5 else "http://127.0.0.1:11434/v1"
    mode = sys.argv[6] if len(sys.argv) > 6 else "block"
    if not keywords:
        print("AGENTLESS_NO_KEYWORDS")
        return 0
    if mode == "lines":
        result = attempt_lines(root, problem, keywords, model, base_url)
        if not result[0]:
            attempt_lines(root, problem, keywords, model, base_url, previous_error=result[1])
    elif mode == "diff":
        result = attempt_diff(root, problem, keywords, model, base_url)
        if not result[0]:
            attempt_diff(root, problem, keywords, model, base_url, previous_error=result[1])
    else:
        result = attempt(root, problem, keywords, model, base_url)
        if isinstance(result, tuple) and not result[0]:
            attempt(root, problem, keywords, model, base_url, previous_error=result[1])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
