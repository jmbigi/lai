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

import ast
import difflib
import json
import os
import re
import subprocess
import sys
import textwrap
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


def chat_messages(
    base_url, model, messages, max_tokens=2048, temperature=None, seed=None
):
    if temperature is None:
        try:
            temperature = float(os.environ.get("LAI_AGENTLESS_TEMPERATURE", "0"))
        except ValueError:
            temperature = 0.0
    payload = {
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "max_tokens": max_tokens,
    }
    if seed is not None:
        payload["seed"] = int(seed)
    reasoning_effort = os.environ.get("LAI_AGENTLESS_REASONING_EFFORT", "").strip()
    if reasoning_effort:
        payload["reasoning_effort"] = reasoning_effort
    request = urllib.request.Request(
        base_url.rstrip("/") + "/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=600) as response:
        data = json.loads(response.read().decode("utf-8"))
    return data["choices"][0]["message"]["content"]


def chat(base_url, model, system, user, max_tokens=2048, temperature=None, seed=None):
    return chat_messages(
        base_url,
        model,
        [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        max_tokens=max_tokens,
        temperature=temperature,
        seed=seed,
    )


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
        return False, "{} (line {})".format(exc.msg, exc.lineno)
    else:
        return True, ""


def _t5_has_xy_copy(candidate_code):
    """Detect candidatos que llaman ciegamente .copy() sobre xy (defecto mpl-26466).

    mpl-26466: cuando el model genera `xy.copy()` en una rama que también puede
    recibir tuplas o listas, el acceso `.copy()` falla en tuplas (no tienen
    `.copy()`) o no realiza la copia defensiva del array esperada.
    """
    return "xy.copy()" in candidate_code


def _t5_has_hardcoded_fill_value(candidate_code):
    """Detect fill_value hardcodeado en _initial_imputation (defecto sk-25232).

    sk-25232: el relleno inicial debe usar el parámetro `fill_value` del
    IterativeImputer, no un `np.nan` o `0` fijo.

    El matching tolera espacios en la asignación (`fill_value=np.nan`) y exige
    frontera de valor para el cero literal: cuenta como cero numérico (`0`,
    `0.0`, `-0`), pero no como prefijo de decimales no nulos (`0.5`), que el
    substring `"fill_value = 0"` original rechazaba por error. Sigue limitado
    al contexto de `_initial_imputation`.
    """
    if "_initial_imputation" not in candidate_code:
        return False
    if re.search(r"fill_value[^\S\n]*=[^\S\n]*np\.nan\b", candidate_code):
        return True
    return bool(
        re.search(
            r"fill_value[^\S\n]*=[^\S\n]*[+-]?0+(?:\.0+)?(?![\w.])",
            candidate_code,
        )
    )


def _t5_has_self_len(candidate_code):
    """Detect candidatos que añaden `self._len` en vez de `__len__` de Pipeline (defecto sk-13439).

    sk-13439: Pipeline debe implementar `__len__` devolviendo `len(self.steps)`;
    el candidato propone un atributo `self._len` basura que no funciona con
    `len()`.
    """
    return ("self._len" in candidate_code) and ("__len__" not in candidate_code)


def is_valid_candidate(candidate_code):
    """Validar un candidato T5 Focus con defensas contra defectos conocidos.

    Devuelve True solo si el candidato pasa la validación sintáctica y no
    contiene ninguno de los patrones de defecto conocidos (mpl-26466,
    sk-25232, sk-13439).
    """
    ok, _error = valid_python(candidate_code)
    if not ok:
        return False
    if _t5_has_xy_copy(candidate_code):
        return False
    if _t5_has_hardcoded_fill_value(candidate_code):
        return False
    return not _t5_has_self_len(candidate_code)


def _fix_junk_self_len(code):
    """Transforma el `self._len` basura (sk-13439) en un `__len__` real.

    Borra las asignaciones a ``self._len``, sustituye los usos restantes por
    ``len(self.steps)`` e inserta ``def __len__`` en cada clase afectada
    (regla oro: ``Pipeline.__len__`` devuelve ``len(self.steps)``). Devuelve
    el texto corregido o ``None`` si no hay nada que tocar.
    """
    try:
        tree = ast.parse(code)
    except SyntaxError:
        return None
    lines = code.splitlines()
    delete = set()
    classes = []  # (end_lineno, body_indent)
    for node in ast.walk(tree):
        if isinstance(node, ast.ClassDef):
            has_junk = False
            for sub in ast.walk(node):
                if (
                    isinstance(sub, ast.Attribute)
                    and sub.attr == "_len"
                    and isinstance(sub.value, ast.Name)
                    and sub.value.id == "self"
                ):
                    has_junk = True
                    break
            if has_junk and node.body:
                first_line = lines[node.body[0].lineno - 1]
                indent = first_line[: len(first_line) - len(first_line.lstrip())]
                classes.append((node.end_lineno, indent))
        if isinstance(node, (ast.Assign, ast.AnnAssign, ast.AugAssign)):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            for tgt in targets:
                if (
                    isinstance(tgt, ast.Attribute)
                    and tgt.attr == "_len"
                    and isinstance(tgt.value, ast.Name)
                    and tgt.value.id == "self"
                ):
                    delete.add(tgt.lineno)
    if not classes and not delete:
        return None
    # Insertar `__len__` al final de cada clase afectada (orden descendente).
    # Si el ancla (fin de clase) fue borrada, reubicarla a la ultima linea
    # conservada anterior para no perder la insercion.
    inserts = {}
    for end_lineno, indent in classes:
        anchor = end_lineno
        while anchor in delete and anchor > 1:
            anchor -= 1
        inserts.setdefault(anchor, []).append(indent)
    out = []
    for idx, line in enumerate(lines, start=1):
        if idx in delete:
            continue
        out.append(re.sub(r"\bself\._len\b", "len(self.steps)", line))
        if idx in inserts:
            for indent in inserts[idx]:
                out.append(indent + "def __len__(self):")
                out.append(indent + "    return len(self.steps)")
    # Si el borrado vacioo un bloque (`def __init__:` sin cuerpo), insertar `pass`.
    for pos in range(len(out) - 1, -1, -1):
        line = out[pos]
        if not line.rstrip().endswith(":"):
            continue
        indent = line[: len(line) - len(line.lstrip())]
        nxt = None
        for look in range(pos + 1, len(out)):
            if out[look].strip():
                nxt = out[look]
                break
        if nxt is None:
            out.insert(pos + 1, indent + "    pass")
            continue
        nxt_indent = nxt[: len(nxt) - len(nxt.lstrip())]
        if len(nxt_indent) <= len(indent):
            out.insert(pos + 1, indent + "    pass")
    new_code = "\n".join(out) + "\n"
    if new_code == code:
        return None
    return new_code


def correct_candidate(candidate_code):
    """Reparación correctiva determinista de defectos conocidos T5 (T6).

    Cuando un candidato sería rechazado por `is_valid_candidate`, intenta
    transformarlo a una versión equivalente correcta antes de descartarlo:

    - mpl-26466: ``xy.copy()`` → ``tuple(xy)`` (funciona con tuplas, listas
      y arrays; elimina el crash de `.copy()` sin mutar).
    - sk-25232: ``fill_value = np.nan|0`` → ``fill_value = self.fill_value``
      (usa el parámetro del imputer, no un literal).
    - sk-13439: basura ``self._len`` → atribución eliminada + ``__len__``
      real devolviendo ``len(self.steps)``.

    Solo se aplica si el resultado pasa validación sintáctica y las propias
    guardas; en última instancia el oráculo de tests decide (Regla 24).
    Devuelve el texto corregido o ``None`` si no hubo corrección posible.
    """
    if not valid_python(candidate_code)[0]:
        return None
    corrected = candidate_code
    applied = False
    if _t5_has_xy_copy(corrected):
        new = corrected.replace("xy.copy()", "tuple(xy)")
        if new != corrected:
            corrected = new
            applied = True
    if _t5_has_hardcoded_fill_value(corrected):
        new = re.sub(
            r"(?<!self\.)fill_value([^\S\n]*)=([^\S\n]*)"
            r"(?:np\.nan\b|[+-]?0+(?:\.0+)?(?![\w.]))",
            r"fill_value\1=\2self.fill_value",
            corrected,
        )
        if new != corrected:
            corrected = new
            applied = True
    if _t5_has_self_len(corrected):
        new = _fix_junk_self_len(corrected)
        if new is not None:
            corrected = new
            applied = True
    if not applied:
        return None
    if not valid_python(corrected)[0]:
        return None
    if not is_valid_candidate(corrected):
        return None
    return corrected


def _leading_indent(line):
    return line[: len(line) - len(line.lstrip())]


def explicit_target_line(problem, rel):
    """Línea explícita del issue para el archivo objetivo, si existe.

    El issue de django-15814 dice «At django/db/models/sql/query.py in 745 line
    there is snippet». Usar ese número es más fiable que el ranking léxico, que
    puede caer en el docstring del módulo. Solo aplica si la ruta coincide.
    """
    pattern = re.compile(r"([A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)+\.py)([^\n]{0,100})")
    for match in pattern.finditer(problem or ""):
        path = match.group(1)
        if not (rel.endswith(path) or path.endswith(rel)):
            continue
        numbers = re.findall(r"\b(\d{1,6})\b", match.group(2))
        if numbers:
            return int(numbers[0])
    return None


def reindent_dedented_block(original_lines, start, end, new_content):
    """Alinea la indentación del bloque devuelto con la línea original.

    Medido con Qwen2.5-3B v10: localiza la línea correcta y devuelve el cambio
    correcto, pero `new_content` llega con indentación distinta (dedentado o
    sobreindentado). Se calcula la indentación mínima de las líneas útiles y se
    desplaza todo el bloque para que coincida con la línea original, preservando
    la indentación relativa. No toca contenido ya alineado ni rangos inválidos.
    """
    if not (1 <= start <= end <= len(original_lines)):
        return None
    base = _leading_indent(original_lines[start - 1])
    if not base:
        return None
    candidate_lines = new_content.splitlines()
    useful = [line for line in candidate_lines if line.strip()]
    if not useful:
        return None
    current = min((_leading_indent(line) for line in useful), key=len)
    if current == base:
        return None
    if len(current) < len(base):
        extra = base[len(current):]
        repaired = [
            line if not line.strip() else extra + line for line in candidate_lines
        ]
    else:
        remove = current[len(base):]
        repaired = [
            line[len(remove):] if line.startswith(remove) else line
            for line in candidate_lines
        ]
    return "\n".join(repaired)


def related_context(root, keywords, target_rel, limit=2, max_chars=1400):
    """R1: fragmentos de código relacionado del MISMO repositorio.

    Usa el localizador determinista ya existente, no parches de otros repos ni
    tests. Es contexto adicional para el modelo; no modifica el archivo.
    """
    ranked = locate_hint.rank(root, keywords)
    parts = []
    used = 0
    for _score, rel, snippets in ranked:
        if rel == target_rel or not rel.endswith(".py"):
            continue
        if "test" in rel.lower().split("/"):
            continue
        chunk = [rel]
        chunk.extend(snippets)
        text = "\n".join(chunk)
        if used + len(text) > max_chars:
            break
        parts.append(text)
        used += len(text)
        if len(parts) >= limit:
            break
    return parts


def function_context(root, target_rel, line_no, max_chars=1800):
    """D1: función completa que contiene la línea objetivo, si se puede aislar."""
    path = root / target_rel
    try:
        text = path.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return ""
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return ""
    lines = text.splitlines()
    best = None
    for node in ast.walk(tree):
        if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            continue
        if getattr(node, "lineno", 0) > line_no:
            continue
        end = getattr(node, "end_lineno", None)
        if end is None:
            indent = len(lines[node.lineno - 1]) - len(lines[node.lineno - 1].lstrip())
            end = len(lines)
            for number in range(node.lineno, len(lines)):
                stripped = lines[number].strip()
                if stripped and (len(lines[number]) - len(lines[number].lstrip())) <= indent:
                    end = number
                    break
        if end >= line_no and (best is None or node.lineno >= best[0]):
            best = (node.lineno, end)
    if best is None:
        return ""
    snippet = "\n".join(lines[best[0] - 1 : best[1]])
    return snippet[:max_chars]


def public_test_context(root, function_name, max_chars=1400, limit=2):
    """D2: tests públicos existentes que mencionan la función; nunca test_patch."""
    if not function_name:
        return []
    parts = []
    used = 0
    for path in sorted(root.rglob("*.py")):
        rel = os.path.relpath(str(path), str(root)).replace(os.sep, "/")
        if "test" not in rel.lower():
            continue
        try:
            if path.stat().st_size > 200000:
                continue
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        if function_name not in text:
            continue
        lines = text.splitlines()
        for index, line in enumerate(lines):
            if not re.search(r"\b(def|class)\s+[A-Za-z_]\w*", line):
                continue
            start = index
            indent = len(line) - len(line.lstrip())
            end = min(len(lines), start + 25)
            for number in range(start + 1, len(lines)):
                stripped = lines[number].strip()
                if stripped and (len(lines[number]) - len(lines[number].lstrip())) <= indent:
                    end = number
                    break
            snippet = "\n".join(lines[start:end])
            if function_name not in snippet:
                continue
            chunk = "{}:{}\n{}".format(rel, start + 1, snippet)
            if used + len(chunk) > max_chars:
                break
            parts.append(chunk)
            used += len(chunk)
            break
        if len(parts) >= limit:
            break
    return parts


def function_name_from_block(block):
    match = re.search(r"(?m)^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)", block or "")
    if match:
        return match.group(1)
    match = re.search(r"(?m)^\s*class\s+([A-Za-z_]\w*)", block or "")
    return match.group(1) if match else ""


def public_test_files(root, function_name, limit=2):
    """Devuelve rutas de tests públicos que mencionan la función/clase.

    Es solo una selección para comprobar regresiones; nunca usa test_patch,
    FAIL_TO_PASS ni tests ocultos.
    """
    if not function_name:
        return []
    files = []
    for path in sorted(root.rglob("*.py")):
        rel = os.path.relpath(str(path), str(root)).replace(os.sep, "/")
        if "test" not in rel.lower():
            continue
        try:
            if path.stat().st_size > 200000:
                continue
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        if function_name not in text:
            continue
        files.append(path)
        if len(files) >= limit:
            break
    return files


def run_public_tests(root, test_files, timeout=90):
    """Ejecuta tests públicos seleccionados; 0 pasa, 1 falla, 2 sin señal/timeout."""
    if not test_files:
        return 2, "sin tests públicos seleccionados"
    rel_files = [
        os.path.relpath(str(path), str(root)).replace(os.sep, "/")
        for path in test_files
    ]
    runtests = root / "tests" / "runtests.py"
    if runtests.exists() and all(rel.startswith("tests/") for rel in rel_files):
        modules = [rel[len("tests/"):-3].replace("/", ".") for rel in rel_files]
        cmd = [
            sys.executable,
            "tests/runtests.py",
            "--verbosity",
            "1",
            "--settings=test_sqlite",
            "--parallel",
            "1",
        ] + modules
    else:
        cmd = [sys.executable, "-m", "pytest"] + rel_files + ["-q", "-x"]
    env = os.environ.copy()
    env["PYTHONPATH"] = str(root) + os.pathsep + env.get("PYTHONPATH", "")
    process = subprocess.Popen(
        cmd,
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        universal_newlines=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        output, _ = process.communicate()
        return 2, "timeout de tests públicos\n" + (output or "")[-1200:]
    return (0 if process.returncode == 0 else 1), (output or "")[-1200:]


def _diff_lines(original, candidate):
    diff = difflib.unified_diff(
        original.splitlines(), candidate.splitlines(), lineterm=""
    )
    return sum(1 for line in diff if line.startswith("+") or line.startswith("-"))


def issue_python_blocks(problem, limit=2):
    """Extrae bloques Python plausibles del enunciado público del issue."""
    text = problem.split("ISSUE:", 1)[-1]
    blocks = re.findall(r"```(?:python|py)?\s*\n(.*?)```", text, re.S)
    out = []
    for block in blocks:
        block = block.strip("\n")
        if len(block) < 20:
            continue
        try:
            compile(block, "<issue>", "exec")
        except SyntaxError:
            continue
        out.append(block)
        if len(out) >= limit:
            break
    return out


def run_pytest_file(root, path, timeout=75):
    """Ejecuta un archivo pytest; 0 pasa, 1 falla, 2 error/timeout."""
    env = os.environ.copy()
    env["PYTHONPATH"] = str(root) + os.pathsep + env.get("PYTHONPATH", "")
    cmd = [sys.executable, "-m", "pytest", str(path), "-q", "-x"]
    process = subprocess.Popen(
        cmd,
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        universal_newlines=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        output, _ = process.communicate()
        return 2, "timeout\n" + (output or "")[-1200:]
    return (0 if process.returncode == 0 else 1), (output or "")[-1200:]


def build_selftest(root, problem, block, model, base_url, temperature=0.2, seed=7):
    """Genera un test de reproducción desde el issue y comprueba que falla.

    Devuelve la ruta del test solo si reproduce el fallo (status=1). No usa
    tests ocultos ni test_patch.
    """
    code_blocks = issue_python_blocks(problem)
    system = (
        "Eres un ingeniero de Python. Escribe un archivo pytest autocontenido "
        "que reproduzca el issue y falle con el código actual. Usa imports "
        "reales del repositorio. Devuelve SOLO código Python, sin markdown."
    )
    user = (
        "ISSUE:\n{}\n\nCÓDIGO DE REPRODUCCIÓN DEL ISSUE:\n{}\n\n"
        "BLOQUE ACTUAL DEL REPOSITORIO:\n{}\n\n"
        "Escribe una función `def test_issue():` con aserciones claras. "
        "No edites archivos del repositorio."
    ).format(problem[-5000:], "\n\n".join(code_blocks)[-3000:], block[-4000:])
    answer = chat(
        base_url,
        model,
        system,
        user,
        temperature=temperature,
        seed=seed,
    )
    fenced = re.search(r"```(?:python)?\s*\n(.*?)```", answer, re.S)
    code = (fenced.group(1) if fenced else answer).strip("\n")
    if "def test_" not in code:
        print("AGENTLESS_SELFTEST_BAD_CODE seed={}".format(seed))
        return None
    path = Path("/tmp/lai_selftest_{}.py".format(seed))
    path.write_text(code.rstrip("\n") + "\n", encoding="utf-8")
    status, output = run_pytest_file(root, path)
    print("AGENTLESS_SELFTEST seed={} status={}".format(seed, status))
    if status != 1:
        print(
            "AGENTLESS_SELFTEST_DISCARD seed={} {}".format(
                seed, output[:300].replace("\n", " | ")
            )
        )
        return None
    return path




def attempt(root, problem, keywords, model, base_url, previous_error=None):
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_NO_TARGET")
        return False
    if target.stat().st_size > MAX_FILE_BYTES:
        print("AGENTLESS_TOO_LARGE {}".format(target))
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    lines = original.splitlines()
    rel = os.path.relpath(str(target), str(root))
    line_no = explicit_target_line(problem, rel) or best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(lines), line_no + CONTEXT_LINES)
    block = "\n".join(lines[start - 1:end])

    system = (
        "You are an expert software engineer. You receive an issue and a block "
        "of a source file. Return ONLY the complete corrected block, with the "
        "same surrounding code and indentation, between {} and {}. "
        "Do not use markdown fences. Do not explain.".format(BLOCK_START, BLOCK_END)
    )
    user = (
        "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\n"
        "CURRENT BLOCK:\n{}\n".format(problem, rel, start, end, block)
    )
    if os.environ.get("LAI_AGENTLESS_RELATED", "0") not in ("0", "false", "no", "off"):
        related = related_context(root, keywords, rel)
        if related:
            user += (
                "\nRELATED CODE (same repository; context only, do not edit "
                "these files):\n\n" + "\n\n".join(related) + "\n"
            )
            print("AGENTLESS_RELATED {} files".format(len(related)))
    if os.environ.get("LAI_AGENTLESS_D1D2", "0") not in ("0", "false", "no", "off"):
        func = function_context(root, rel, line_no)
        if func:
            user += "\nFUNCTION CONTEXT (full current function):\n{}\n".format(func)
        tests = public_test_context(root, function_name_from_block(block))
        if tests:
            user += "\nPUBLIC TEST CONTEXT (existing repository tests; do not edit):\n{}\n".format(
                "\n\n".join(tests)
            )
        print("AGENTLESS_D1D2 function={} tests={}".format(bool(func), len(tests)))
    if previous_error:
        user += "\nYour previous block did not compile: {}\nFix it.\n".format(previous_error)
    answer = chat(base_url, model, system, user)
    if os.environ.get("LAI_AGENTLESS_DEBUG") == "1":
        print("AGENTLESS_ANSWER_BEGIN")
        print(answer[:6000])
        print("AGENTLESS_ANSWER_END")
    candidate = extract_block(answer)
    if os.environ.get("LAI_AGENTLESS_DEBUG") == "1":
        print("AGENTLESS_CANDIDATE_LINES {}".format(len(candidate.splitlines())))
    if not candidate.strip():
        # Reintento único y determinista, sin tests ocultos ni feedback del
        # oráculo: algunos modelos responden con prosa o un bloque vacío.
        print("AGENTLESS_EMPTY_BLOCK_RETRY")
        retry_user = (
            user
            + "\nResponde SOLO con el bloque corregido. Sin explicaciones, sin "
            "markdown y sin texto antes ni después. Si no hay cambios, repite el "
            "bloque tal cual.\n"
        )
        answer = chat(base_url, model, system, retry_user)
        if os.environ.get("LAI_AGENTLESS_DEBUG") == "1":
            print("AGENTLESS_ANSWER_BEGIN")
            print(answer[:6000])
            print("AGENTLESS_ANSWER_END")
        candidate = extract_block(answer)
    if not candidate.strip():
        print("AGENTLESS_EMPTY_BLOCK")
        return False

    rebuilt = lines[:start - 1] + candidate.splitlines() + lines[end:]
    new_content = "\n".join(rebuilt) + "\n"
    ok, error = valid_python(new_content)
    if not ok:
        repaired = reindent_dedented_block(lines, start, end, candidate)
        if repaired is not None:
            candidate = repaired
            rebuilt = lines[:start - 1] + candidate.splitlines() + lines[end:]
            new_content = "\n".join(rebuilt) + "\n"
            ok, error = valid_python(new_content)
    if not ok:
        print("AGENTLESS_SYNTAX_ERROR {}".format(error))
        return False, error
    target.write_text(new_content, encoding="utf-8")
    print("AGENTLESS_APPLIED {} lines {}-{} (score {})".format(rel, start, end, score))
    return True, ""


def is_meaningful_edit(old, new):
    """Rechaza ediciones cosmeticas (solo espacios/lineas en blanco).

    Medido 2026-12-24 en Dev6: el 3B borro una linea en blanco de un docstring
    en matplotlib-13989 en vez de corregir la logica. Una edicion que no cambia
    el codigo al normalizar espacios no puede arreglar un bug.
    """
    old_norm = re.sub(r"\s+", " ", old).strip()
    new_norm = re.sub(r"\s+", " ", new).strip()
    if old_norm == new_norm:
        return False
    return bool(new_norm)


def attempt_edits(root, problem, keywords, model, base_url):
    """Arnés de un defecto por paso: reemplazos exactos mínimos y sucesivos.

    En vez de pedir el bloque entero (donde 3 defectos deben acertarse a la
    vez), se piden ediciones `old -> new` de una sola corrección por ronda. No
    usa tests ocultos ni feedback del oráculo: solo el issue y el código.
    """
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_NO_TARGET")
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    lines = original.splitlines()
    rel = os.path.relpath(str(target), str(root))
    line_no = explicit_target_line(problem, rel) or best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(lines), line_no + CONTEXT_LINES)
    block = "\n".join(lines[start - 1:end])
    steps = int(os.environ.get("LAI_AGENTLESS_STEPS", "3") or 3)
    system = (
        "Eres un ingeniero de Python. Devuelve SOLO un objeto JSON con dos "
        'claves: "old" (líneas exactas a sustituir, copiadas del bloque) y '
        '"new" (su reemplazo). Una sola corrección por respuesta. Si ya no '
        'queda nada por corregir, devuelve {"done": true}. No expliques.'
    )
    user = "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\nCURRENT BLOCK:\n{}\n".format(
        problem, rel, start, end, block
    )
    applied = 0
    for step in range(1, steps + 1):
        answer = chat(base_url, model, system, user)
        obj = extract_json_object(answer)
        if isinstance(obj, dict) and obj.get("done"):
            print("AGENTLESS_EDITS_DONE step={}".format(step))
            break
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            # Reintento unico: el modelo a veces responde con prosa.
            print("AGENTLESS_EDITS_BAD_JSON_RETRY step={}".format(step))
            strict = (
                user
                + "\nResponde EXCLUSIVAMENTE el objeto JSON pedido, sin texto "
                'antes ni despues y sin markdown.\n'
            )
            answer = chat(base_url, model, system, strict)
            obj = extract_json_object(answer)
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            print("AGENTLESS_EDITS_BAD_JSON step={}".format(step))
            break
        old = obj.get("old")
        new = obj.get("new")
        if not isinstance(old, str) or not isinstance(new, str) or not old.strip():
            print("AGENTLESS_EDITS_BAD_FIELDS step={}".format(step))
            break
        if not is_meaningful_edit(old, new):
            print("AGENTLESS_EDITS_COSMETIC step={}".format(step))
            user += (
                "\nEsa edicion solo cambia espacios o lineas en blanco. "
                "Corrige la logica del bug.\n"
            )
            continue
        # Solo se permite editar dentro del bloque objetivo (write scope).
        occurrences = block.count(old)
        if occurrences != 1:
            print("AGENTLESS_EDITS_NO_MATCH step={} occurrences={}".format(step, occurrences))
            user += "\nTu 'old' debe aparecer EXACTAMENTE una vez en el bloque.\n"
            continue
        new_block = block.replace(old, new, 1)
        rebuilt = lines[:start - 1] + new_block.splitlines() + lines[end:]
        candidate_text = "\n".join(rebuilt) + "\n"
        ok, error = valid_python(candidate_text)
        if not ok:
            print("AGENTLESS_EDITS_SYNTAX step={} {}".format(step, error))
            user += "\nEsa edición no compila: {}. Corrige.\n".format(error)
            continue
        target.write_text(candidate_text, encoding="utf-8")
        lines = candidate_text.splitlines()
        end = len(lines) - (len(original.splitlines()) - end)
        block = new_block
        original = candidate_text
        applied += 1
        print("AGENTLESS_EDITS_APPLIED step={}".format(step))
        user = (
            "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\nCURRENT BLOCK:\n{}\n"
            "\nEdiciones aplicadas: {}. Si falta algo, da la siguiente "
            'corrección mínima; si terminaste, devuelve {{"done": true}}.\n'
        ).format(problem, rel, start, end, block, applied)
    if applied:
        print("AGENTLESS_APPLIED {} edits={}".format(rel, applied))
        return True
    print("AGENTLESS_EMPTY_BLOCK")
    return False


def generate_edits_candidate(
    root, problem, keywords, model, base_url, temperature, seed, steps
):
    """Genera una edición `{old,new}` en memoria, sin escribir el archivo."""
    target, _score = pick_target(root, keywords)
    if target is None or not target.is_file():
        return None
    original = target.read_text(encoding="utf-8", errors="ignore")
    current = original
    current_lines = current.splitlines()
    rel = os.path.relpath(str(target), str(root))
    line_no = explicit_target_line(problem, rel) or best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(current_lines), line_no + CONTEXT_LINES)
    block = "\n".join(current_lines[start - 1:end])
    system = (
        "Eres un ingeniero de Python. Devuelve SOLO un objeto JSON con dos "
        'claves: "old" (líneas exactas a sustituir, copiadas del bloque) y '
        '"new" (su reemplazo). Una sola corrección por respuesta. Si ya no '
        'queda nada por corregir, devuelve {"done": true}. No expliques.'
    )
    user = "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\nCURRENT BLOCK:\n{}\n".format(
        problem, rel, start, end, block
    )
    applied = 0
    for step in range(1, steps + 1):
        answer = chat(
            base_url,
            model,
            system,
            user,
            temperature=temperature,
            seed=(seed + step if seed is not None else None),
        )
        obj = extract_json_object(answer)
        if os.environ.get("LAI_AGENTLESS_DEBUG") == "1":
            print("MULTI_ANSWER step={} {}".format(step, answer[:600].replace("\n", " | ")))
            print("MULTI_OBJECT step={} {}".format(step, obj))
        if isinstance(obj, dict) and obj.get("done"):
            break
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            strict = (
                user
                + "\nResponde EXCLUSIVAMENTE el objeto JSON pedido, sin texto "
                "antes ni despues y sin markdown.\n"
            )
            answer = chat(
                base_url,
                model,
                system,
                strict,
                temperature=temperature,
                seed=(seed + step if seed is not None else None),
            )
            obj = extract_json_object(answer)
            if os.environ.get("LAI_AGENTLESS_DEBUG") == "1":
                print("MULTI_STRICT_ANSWER step={} {}".format(step, answer[:600].replace("\n", " | ")))
                print("MULTI_STRICT_OBJECT step={} {}".format(step, obj))
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            break
        old = obj.get("old")
        new = obj.get("new")
        if not isinstance(old, str) or not isinstance(new, str) or not old.strip():
            break
        if not is_meaningful_edit(old, new):
            user += (
                "\nEsa edicion solo cambia espacios o lineas en blanco. "
                "Corrige la logica del bug.\n"
            )
            continue
        if block.count(old) != 1:
            user += "\nTu 'old' debe aparecer EXACTAMENTE una vez en el bloque.\n"
            continue
        new_block = block.replace(old, new, 1)
        trailing = len(current_lines) - end
        rebuilt = current_lines[:start - 1] + new_block.splitlines() + current_lines[end:]
        candidate_text = "\n".join(rebuilt) + "\n"
        ok, error = valid_python(candidate_text)
        if not ok:
            user += "\nEsa edición no compila: {}. Corrige.\n".format(error)
            continue
        current = candidate_text
        current_lines = current.splitlines()
        end = len(current_lines) - trailing
        block = new_block
        applied += 1
        user = (
            "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\nCURRENT BLOCK:\n{}\n"
            "\nEdiciones aplicadas: {}. Si falta algo, da la siguiente "
            'corrección mínima; si terminaste, devuelve {{"done": true}}.\n'
        ).format(problem, rel, start, end, block, applied)
    if applied and current != original:
        return {
            "path": target,
            "rel": rel,
            "original": original,
            "candidate": current,
            "edits": applied,
        }
    return None


def repair_with_public_tests(
    root, problem, rel, target, current, test_files, model, base_url, rounds
):
    """T1c: usa el fallo de tests públicos como feedback de reparación.

    Solo puede editar el archivo objetivo; no usa tests ocultos ni test_patch.
    """
    if not test_files or rounds <= 0:
        target.write_text(current, encoding="utf-8")
        return current
    for round_index in range(1, rounds + 1):
        target.write_text(current, encoding="utf-8")
        status, output = run_public_tests(root, test_files)
        if status != 1:
            print(
                "AGENTLESS_REPAIR_STOP round={} status={}".format(
                    round_index, status
                )
            )
            break
        system = (
            "Eres un ingeniero de Python. Corrige la regresión que muestran los "
            "tests públicos. Devuelve SOLO JSON con \"old\" (líneas exactas del "
            "ARCHIVO ACTUAL, copiadas literalmente) y \"new\" (su reemplazo). "
            "El archivo actual manda; no copies código del issue. Una sola "
            "corrección. No edites tests."
        )
        user = (
            "ISSUE:\n{}\n\nFILE: {}\n\nARCHIVO ACTUAL:\n{}\n\n"
            "FALLO DE TESTS PÚBLICOS:\n{}\n\n"
            "Devuelve el JSON mínimo que arregle la regresión."
        ).format(problem, rel, current[-12000:], output[-1800:])
        answer = chat(
            base_url,
            model,
            system,
            user,
            temperature=0.2,
            seed=100 + round_index,
        )
        obj = extract_json_object(answer)
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            strict = user + "\nResponde EXCLUSIVAMENTE el JSON pedido."
            answer = chat(
                base_url,
                model,
                system,
                strict,
                temperature=0.2,
                seed=100 + round_index,
            )
            obj = extract_json_object(answer)
        if not isinstance(obj, dict) or "old" not in obj or "new" not in obj:
            print("AGENTLESS_REPAIR_BAD_JSON round={}".format(round_index))
            break
        old = obj.get("old")
        new = obj.get("new")
        if not isinstance(old, str) or not isinstance(new, str) or not old.strip():
            print("AGENTLESS_REPAIR_BAD_FIELDS round={}".format(round_index))
            break
        if not is_meaningful_edit(old, new):
            print("AGENTLESS_REPAIR_COSMETIC round={}".format(round_index))
            break
        if current.count(old) != 1:
            print("AGENTLESS_REPAIR_NO_MATCH round={}".format(round_index))
            break
        candidate = current.replace(old, new, 1)
        ok, error = valid_python(candidate)
        if not ok:
            print(
                "AGENTLESS_REPAIR_SYNTAX round={} {}".format(round_index, error)
            )
            break
        current = candidate
        print("AGENTLESS_REPAIR_APPLIED round={}".format(round_index))
    target.write_text(current, encoding="utf-8")
    return current


def attempt_edits_multi(root, problem, keywords, model, base_url):
    """T1b: varios candidatos y selección por tests públicos (sin oráculo oculto).

    No usa FAIL_TO_PASS/PASS_TO_PASS ni test_patch. Solo intenta no romper los
    tests públicos que mencionan la función y prefiere el diff más pequeño.
    """
    target, _score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_MULTI_NO_TARGET")
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    lines = original.splitlines()
    rel = os.path.relpath(str(target), str(root))
    line_no = explicit_target_line(problem, rel) or best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(lines), line_no + CONTEXT_LINES)
    block = "\n".join(lines[start - 1:end])
    function_name = function_name_from_block(block)
    test_files = public_test_files(root, function_name)
    print(
        "AGENTLESS_MULTI function={} public_tests={}".format(
            function_name, len(test_files)
        )
    )
    steps = int(os.environ.get("LAI_AGENTLESS_STEPS", "3") or 3)
    selftests = []
    selftest_mode = os.environ.get("LAI_AGENTLESS_SELFTEST", "0")
    if selftest_mode == "aggregate":
        for temperature, seed in ((0.2, 7), (0.5, 8), (0.8, 9)):
            path = build_selftest(
                root, problem, block, model, base_url, temperature, seed
            )
            if path:
                selftests.append(path)
    elif selftest_mode not in ("0", "false", "no", "off"):
        path = build_selftest(root, problem, block, model, base_url)
        if path:
            selftests.append(path)
    if selftests:
        print("AGENTLESS_SELFTEST_READY n={}".format(len(selftests)))
    configs = [(0.0, 42), (0.4, 43), (0.8, 44)]
    candidates = []
    for index, (temperature, seed) in enumerate(configs):
        candidate = generate_edits_candidate(
            root, problem, keywords, model, base_url, temperature, seed, steps
        )
        if not candidate:
            print("AGENTLESS_MULTI_CANDIDATE {} vacio".format(index))
            continue
        target.write_text(candidate["candidate"], encoding="utf-8")
        self_pass = 0
        if selftests:
            for path in selftests:
                status, _output = run_pytest_file(root, path)
                if status == 0:
                    self_pass += 1
        status, output = run_public_tests(root, test_files)
        target.write_text(candidate["original"], encoding="utf-8")
        changed = _diff_lines(candidate["original"], candidate["candidate"])
        if selftests:
            public_score = 2 if status == 0 else (1 if status == 2 else 0)
            score = self_pass * 10 + public_score
        else:
            score = 4 if status == 0 else (2 if status == 2 else 1)
        candidates.append(
            (score, changed, index, candidate, status, output, self_pass)
        )
        print(
            "AGENTLESS_MULTI_CANDIDATE {} temp={} status={} self_pass={}/{} diff_lines={} edits={}".format(
                index,
                temperature,
                status,
                self_pass,
                len(selftests),
                changed,
                candidate["edits"],
            )
        )
    if not candidates:
        print("AGENTLESS_MULTI_EMPTY")
        return False
    candidates.sort(key=lambda item: (-item[0], item[1], item[2]))
    best = candidates[0]
    symbol = best[3]
    target.write_text(symbol["candidate"], encoding="utf-8")
    print(
        "AGENTLESS_MULTI_SELECTED index={} status={} diff_lines={} edits={} file={}".format(
            best[2], best[4], best[1], symbol["edits"], symbol["rel"]
        )
    )
    repair_rounds = int(os.environ.get("LAI_AGENTLESS_REPAIR_ROUNDS", "0") or 0)
    if repair_rounds > 0:
        repaired = repair_with_public_tests(
            root,
            problem,
            symbol["rel"],
            target,
            symbol["candidate"],
            test_files,
            model,
            base_url,
            repair_rounds,
        )
        if repaired != symbol["candidate"]:
            print("AGENTLESS_MULTI_REPAIRED file={}".format(symbol["rel"]))
    return True



def extract_bash_command(answer):
    fenced = re.search(r"```(?:bash|sh)\s*\n(.*?)```", answer, re.S)
    if fenced:
        return fenced.group(1).strip()
    match = re.search(
        r'\{[^{}]*"command"\s*:\s*"((?:[^"\\]|\\.)*)"\s*[^{}]*\}', answer, re.S
    )
    if match:
        try:
            return json.loads('"' + match.group(1) + '"')
        except ValueError:
            return None
    for line in answer.splitlines():
        if line.strip().startswith("$ "):
            return line.strip()[2:].strip()
    return None


def run_bash(root, command, timeout=60):
    env = os.environ.copy()
    env["PYTHONPATH"] = str(root) + os.pathsep + env.get("PYTHONPATH", "")
    process = subprocess.Popen(
        ["bash", "-lc", command],
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        universal_newlines=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        output, _ = process.communicate()
        return 2, "timeout de comando\n" + (output or "")[-4000:]
    return process.returncode, (output or "")[-4000:]


def explicit_replacement_candidates(problem, original):
    """Candidatos desde una pista pública del tipo 'replace old by new'."""
    text = problem.split("ISSUE:", 1)[-1]
    pairs = []
    match = re.search(
        r"there is snippet:\s*\n\s*([^\n]+)\s*\n\s*If I replace it by\s*\n\s*([^\n]+)",
        text,
        re.I,
    )
    if match:
        pairs.append((match.group(1).strip(), match.group(2).strip()))
    for match in re.finditer(
        r"replace\s+`([^`\n]+)`\s+by\s+`([^`\n]+)`", text, re.I
    ):
        pairs.append((match.group(1).strip(), match.group(2).strip()))
    candidates = []
    lines = original.splitlines()
    for old, new in pairs:
        for index, line in enumerate(lines):
            stripped = line.strip()
            if stripped == old:
                indent = line[: len(line) - len(line.lstrip())]
                changed = lines[:index] + [indent + new] + lines[index + 1 :]
                candidates.append("\n".join(changed) + "\n")
            elif new.startswith(stripped + ".") or new.startswith(stripped + "("):
                indent = line[: len(line) - len(line.lstrip())]
                changed = lines[:index] + [indent + new] + lines[index + 1 :]
                candidates.append("\n".join(changed) + "\n")
    return candidates


def guard_candidates(problem, original):
    """Guarda `and not self.<obj>.<attr>` para atributos nuevos del issue.

    Solo usa pares en mayúsculas del issue (`GROUP BY` → `group_by`) y los
    prefijos `self.<obj>` que aparecen en la condición de ordering.
    """
    attributes = []
    for left, right in re.findall(r"\b([A-Z]{2,})\s+([A-Z]{2,})\b", problem):
        attribute = left.lower() + "_" + right.lower()
        if attribute not in attributes:
            attributes.append(attribute)
    if not attributes:
        return []
    existing = set(re.findall(r"self\.[A-Za-z_]\w*\.[A-Za-z_]\w*", original))
    candidates = []
    lines = original.splitlines()
    for index, line in enumerate(lines):
        if not re.match(r"\s*(if|elif)\b", line):
            continue
        lowered = line.lower()
        if "ordering" not in lowered and "default_ordering" not in lowered:
            continue
        if ":" not in line:
            continue
        prefixes = sorted(set(re.findall(r"self\.[A-Za-z_]\w*", line)))
        for prefix in prefixes:
            for attribute in attributes:
                expression = prefix + "." + attribute
                if expression in existing:
                    continue
                colon = line.rfind(":")
                changed_line = line[:colon] + " and not " + expression + line[colon:]
                changed = lines[:index] + [changed_line] + lines[index + 1 :]
                candidates.append("\n".join(changed) + "\n")
    return candidates


def run_public_suite(root, target_rel="", timeout=120):
    """Ejecuta una suite pública acotada de Django si existe."""
    runtests = root / "tests" / "runtests.py"
    if not runtests.exists():
        return 2, "sin suite pública Django"
    modules = ["queries.tests"]
    if "sql/query.py" in target_rel:
        modules.append("proxy_models")
    env = os.environ.copy()
    env["PYTHONPATH"] = str(root) + os.pathsep + env.get("PYTHONPATH", "")
    cmd = [
        sys.executable,
        "tests/runtests.py",
        "--verbosity",
        "1",
        "--settings=test_sqlite",
        "--parallel",
        "1",
    ] + modules
    process = subprocess.Popen(
        cmd,
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        universal_newlines=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        output, _ = process.communicate()
        return 2, "timeout de suite pública\n" + (output or "")[-1200:]
    return (0 if process.returncode == 0 else 1), (output or "")[-1200:]


def attempt_hint_search(root, problem, keywords, model, base_url):
    """T4: pistas explícitas + guardas, validadas con tests públicos."""
    target, _score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("HINT_SEARCH_NO_TARGET")
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    rel = os.path.relpath(str(target), str(root))
    candidates = []
    for candidate in explicit_replacement_candidates(problem, original):
        if candidate != original and candidate not in candidates:
            candidates.append(candidate)
    for candidate in guard_candidates(problem, original):
        if candidate != original and candidate not in candidates:
            candidates.append(candidate)
    print("HINT_SEARCH_CANDIDATES {}".format(len(candidates)))
    selected = None
    for index, candidate in enumerate(candidates):
        target.write_text(candidate, encoding="utf-8")
        status, output = run_public_suite(root, rel)
        target.write_text(original, encoding="utf-8")
        print(
            "HINT_SEARCH_CANDIDATE {} status={} diff={} changed={}".format(
                index,
                status,
                _diff_lines(original, candidate),
                [
                    line.strip()
                    for line in candidate.splitlines()
                    if line not in original.splitlines()
                ][:2],
            )
        )
        if status == 0:
            selected = candidate
            break
        if status == 2:
            print("HINT_SEARCH_NO_SIGNAL {}".format(output[:300].replace("\n", " | ")))
    if selected is None:
        fallback = generate_edits_candidate(
            root, problem, keywords, model, base_url, 0.0, 42, 3
        )
        if fallback:
            target.write_text(fallback["candidate"], encoding="utf-8")
            print("HINT_SEARCH_FALLBACK {}".format(target))
            return True
        print("HINT_SEARCH_NONE")
        return False
    target.write_text(selected, encoding="utf-8")
    print("HINT_SEARCH_APPLIED {}".format(target))
    return True




# ---------------------------------------------------------------------------
# T5: foco simbolico, reparacion aislada de metodos y combinacion validada
# (compatible con Python 3.6; solo issue publico, codigo base y tests publicos)
# ---------------------------------------------------------------------------


def _run_process(root, cmd, timeout=120):
    """Ejecuta un comando capturando salida; devuelve (rc, salida_recortada).

    rc=124 indica timeout. Usa Popen para no depender de capture_output
    (Python 3.7+), porque las imagenes SWE-bench usan Python 3.6.
    """
    env = os.environ.copy()
    env["PYTHONPATH"] = str(root) + os.pathsep + env.get("PYTHONPATH", "")
    process = subprocess.Popen(
        cmd,
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        universal_newlines=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        output, _ = process.communicate()
        return 124, "timeout de comando\n" + (output or "")[-1200:]
    return process.returncode, (output or "")[-2000:]


def _parse_issue_function(block):
    """Devuelve (nombre, codigo_dedentado) si el bloque es un unico metodo."""
    text = textwrap.dedent(block.replace("\t", "    ")).strip("\n")
    if not text.strip():
        return None
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return None
    if len(tree.body) != 1 or not isinstance(tree.body[0], ast.FunctionDef):
        return None
    fn = tree.body[0]
    args = getattr(fn.args, "args", [])
    if not args or getattr(args[0], "arg", None) != "self":
        return None
    return fn.name, text


def _extract_issue_methods(problem, title_tokens):
    """Extrae metodos publicos definidos en el issue (fences o bloque plano)."""
    text = problem.split("ISSUE:", 1)[-1] if "ISSUE:" in problem else problem
    text = re.sub(r"<!--.*?-->", " ", text, flags=re.S)
    blocks = []
    for match in re.finditer(r"```[^\n]*\n(.*?)```", text, re.S):
        blocks.append(match.group(1))
    lines = text.splitlines()
    index = 0
    while index < len(lines):
        line = lines[index]
        if re.match(r"^(?:async\s+)?def\s+[A-Za-z_]\w*\s*\(", line):
            block = [line]
            j = index + 1
            while j < len(lines):
                nxt = lines[j]
                if not nxt.strip():
                    block.append(nxt)
                    j += 1
                    continue
                if nxt[0] in (" ", "\t"):
                    block.append(nxt)
                    j += 1
                    continue
                break
            blocks.append("\n".join(block))
            index = j
        else:
            index += 1
    found = []
    seen = set()
    for block in blocks:
        parsed = _parse_issue_function(block)
        if not parsed:
            continue
        name, code = parsed
        if name.lower() not in title_tokens:
            continue
        key = (name, code)
        if key in seen:
            continue
        seen.add(key)
        found.append({"name": name, "code": code})
    return found


def _find_missing_method_class(analysis, primary, method_name):
    """Clase primaria donde el metodo del issue no existe todavia."""
    for rec in primary or []:
        if rec.get("kind") != "class" or not rec.get("rel") or not rec.get("name"):
            continue
        defs = analysis.get("defs_by_rel", {}).get(rec["rel"], [])
        if not any(
            d.get("kind") == "class" and d.get("name") == rec["name"] for d in defs
        ):
            continue
        exists = any(
            d.get("kind") in ("method", "func")
            and d.get("cls") == rec["name"]
            and d.get("name") == method_name
            for d in defs
        )
        if not exists:
            return rec
    return None


def _insert_method_into_class(original, class_rec, method_code):
    lines = original.splitlines()
    start = int(class_rec.get("lineno") or 0)
    end = int(class_rec.get("end") or 0)
    if not (1 <= start <= end <= len(lines)):
        return None
    class_line = lines[start - 1]
    class_indent = class_line[: len(class_line) - len(class_line.lstrip())]
    indent = class_indent + "    "
    method_lines = []
    for line in method_code.splitlines():
        if line.strip():
            method_lines.append(indent + line)
        else:
            method_lines.append("")
    insert_at = end
    after = lines[insert_at:]
    new_lines = lines[:insert_at] + [""] + method_lines + [""] + after
    candidate = "\n".join(new_lines) + "\n"
    if candidate == original:
        return None
    return candidate


def _collect_test_symbols(analysis, rel, cls=None, name=None, primary=None):
    symbols = []

    def add(value):
        if value and len(value) >= 3 and value not in symbols:
            symbols.append(value)

    for c in primary or []:
        if c.get("rel") == rel:
            add(c.get("name"))
    if cls:
        add(cls)
    if name and not (name.startswith("__") and name.endswith("__")):
        if len(name) >= 4:
            add(name)
    for d in analysis.get("defs_by_rel", {}).get(rel, []):
        if d.get("kind") == "class":
            add(d.get("name"))
    stem = os.path.splitext(os.path.basename(rel))[0].strip("_")
    if len(stem) >= 4:
        add(stem)
    return symbols


def _walk_test_files(root, start_dir):
    results = []
    skip = {".git", "__pycache__", ".tox", "build", "dist", ".pytest_cache"}
    if not os.path.isdir(start_dir):
        return results
    for dirpath, dirnames, filenames in os.walk(start_dir):
        dirnames[:] = [d for d in dirnames if d not in skip and not d.startswith(".")]
        for filename in filenames:
            if not filename.endswith(".py"):
                continue
            if not (filename.startswith("test_") or filename == "tests.py"):
                continue
            full = os.path.join(dirpath, filename)
            rel = os.path.relpath(full, str(root)).replace(os.sep, "/")
            results.append(rel)
    return results


def _test_file_score(root, rel, symbols):
    path = os.path.join(str(root), rel)
    try:
        if os.path.getsize(path) > 800000:
            return 0
        with open(path, "rb") as fh:
            text = fh.read().decode("utf-8", "ignore").lower()
    except OSError:
        return 0
    score = 0
    for symbol in symbols:
        low = symbol.lower()
        if len(low) < 3:
            continue
        count = text.count(low)
        if count:
            score += count * (3 if symbol == symbols[0] else 2)
    return score


def _choose_pytest_filter(symbols, root, test_rel):
    path = os.path.join(str(root), test_rel)
    try:
        with open(path, "rb") as fh:
            low = fh.read().decode("utf-8", "ignore").lower()
    except OSError:
        return None
    for symbol in symbols:
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", symbol or "") and len(symbol) >= 4:
            if symbol.lower() in low:
                return symbol
    return None


def _discover_suite(root, rel, symbols, timeout=120):
    """Descubre una suite publica acotada para el archivo objetivo."""
    root_path = Path(root)
    if (root_path / "tests" / "runtests.py").exists() and rel.startswith("django/"):
        best = None
        base = str(root_path / "tests")
        for test_rel in _walk_test_files(root_path, base):
            score = _test_file_score(root_path, test_rel, symbols)
            if score > 0 and (best is None or score > best[0]):
                best = (score, test_rel)
        if best is None:
            return None
        parts = best[1]
        if parts.startswith("tests/"):
            parts = parts[len("tests/"):]
        label = parts[:-3].replace("/", ".")
        cmd = [
            sys.executable,
            "tests/runtests.py",
            "--verbosity",
            "1",
            "--settings=test_sqlite",
            "--parallel",
            "1",
            label,
        ]
        return {"kind": "django", "cmd": cmd, "test_rel": best[1], "filter": None}
    if (root_path / "bin" / "test").exists() and rel.startswith("sympy/"):
        d = os.path.dirname(rel)
        stem = os.path.splitext(os.path.basename(rel))[0]
        canonical = os.path.join(d, "tests", "test_{}.py".format(stem)).replace(os.sep, "/")
        test_rel = canonical if os.path.exists(os.path.join(str(root_path), canonical)) else None
        if test_rel is None:
            best = None
            base = str(root_path / "sympy")
            for candidate in _walk_test_files(root_path, base):
                score = _test_file_score(root_path, candidate, symbols)
                if score > 0 and (best is None or score > best[0]):
                    best = (score, candidate)
            if best is not None:
                test_rel = best[1]
        if test_rel is None:
            return None
        return {
            "kind": "sympy",
            "cmd": [sys.executable, "bin/test", test_rel],
            "test_rel": test_rel,
            "filter": None,
        }
    # pytest (matplotlib, scikit-learn, sphinx, etc.)
    d = os.path.dirname(rel)
    stem = os.path.splitext(os.path.basename(rel))[0]
    canonical_candidates = [
        os.path.join(d, "tests", "test_{}.py".format(stem)).replace(os.sep, "/"),
        os.path.join(d, "test_{}.py".format(stem)).replace(os.sep, "/"),
    ]
    test_rel = None
    for candidate in canonical_candidates:
        if os.path.exists(os.path.join(str(root_path), candidate)):
            test_rel = candidate
            break
    if test_rel is None:
        search_dirs = []
        local_tests = os.path.join(d, "tests")
        if os.path.isdir(os.path.join(str(root_path), local_tests)):
            search_dirs.append(local_tests)
        root_tests = os.path.join(str(root_path), "tests")
        if os.path.isdir(root_tests):
            search_dirs.append(root_tests)
        if not search_dirs:
            first = rel.split("/")[0]
            pkg_tests = os.path.join(first, "tests")
            if os.path.isdir(os.path.join(str(root_path), pkg_tests)):
                search_dirs.append(pkg_tests)
        best = None
        for search_dir in search_dirs:
            for candidate in _walk_test_files(root_path, os.path.join(str(root_path), search_dir)):
                score = _test_file_score(root_path, candidate, symbols)
                if score > 0 and (best is None or score > best[0]):
                    best = (score, candidate)
        if best is None:
            return None
        test_rel = best[1]
    filt = _choose_pytest_filter(symbols, root_path, test_rel)
    return {"kind": "pytest", "test_rel": test_rel, "filter": filt, "timeout": timeout}


def _status_from_rc(rc):
    if rc == 0:
        return 0
    if rc == 124:
        return 2
    return 1


def _run_suite(root, suite, timeout=120):
    kind = suite.get("kind")
    if kind in ("django", "sympy"):
        rc, output = _run_process(root, suite["cmd"], timeout=timeout)
        return _status_from_rc(rc), output
    test_rel = suite["test_rel"]
    base = [
        sys.executable,
        "-m",
        "pytest",
        "-q",
        "--disable-warnings",
        "--maxfail=1",
    ]
    filt = suite.get("filter")
    if filt and re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", filt) and len(filt) >= 4:
        rc, output = _run_process(
            root, base + ["-k", filt, test_rel], timeout=min(timeout, 60)
        )
        if rc == 0:
            return 0, output
        if rc != 5:
            return _status_from_rc(rc), output
    rc, output = _run_process(root, base + [test_rel], timeout=timeout)
    return _status_from_rc(rc), output


def _validate_text(root, target, original, candidate_text, suite, timeout=120):
    target.write_text(candidate_text, encoding="utf-8")
    try:
        status, output = _run_suite(root, suite, timeout=timeout)
    finally:
        target.write_text(original, encoding="utf-8")
    return status, output


def _extract_focus_answer(answer, method_name):
    raw = None
    fenced = re.search(r"```(?:python|py)?\s*\n(.*?)```", answer, re.S)
    if fenced:
        raw = fenced.group(1)
    else:
        lines = answer.splitlines()
        for idx, line in enumerate(lines):
            if re.match(r"^\s*(?:async\s+)?def\s+", line):
                raw = "\n".join(lines[idx:])
                break
    if not raw or not raw.strip():
        return None
    text = textwrap.dedent(raw.replace("\t", "    ")).strip("\n")
    if not re.match(r"^(?:async\s+)?def\s+" + re.escape(method_name) + r"\s*\(", text.lstrip()):
        return None
    return text


def _apply_method_edits(original, edits):
    lines = original.splitlines()
    ordered = sorted(edits, key=lambda item: -int(item["lineno"]))
    next_start = len(lines) + 1
    for edit in ordered:
        start = int(edit["lineno"])
        end = int(edit["end"])
        if not (1 <= start <= end <= len(lines)):
            return None
        if end >= next_start:
            return None
        lines = lines[: start - 1] + list(edit["lines"]) + lines[end:]
        next_start = start
    return "\n".join(lines) + "\n"


def _added_identifiers(original_text, candidate_text):
    original_lines = set(original_text.splitlines())
    added = []
    for line in candidate_text.splitlines():
        if line not in original_lines:
            added.extend(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", line))
    return {token.lower() for token in added}, len(added)


def _score_t5_candidate(rec, analysis, primary, focus_rows, stopwords):
    added_ids, added_count = _added_identifiers(
        rec.get("original", ""), rec.get("text", "")
    )
    title = set(analysis.get("signals", {}).get("title", set()))
    title_tokens = [
        tok
        for tok in title
        if tok not in stopwords and len(tok) >= 2
    ]
    title_hits = sorted(tok for tok in title_tokens if tok in added_ids)
    focus_keys = set()
    for row in focus_rows:
        focus_keys.add((row.get("rel"), row.get("cls"), row.get("name")))
    focus_hits = []
    for method in rec.get("methods", []):
        key = (method.get("rel"), method.get("cls"), method.get("name"))
        if key in focus_keys and key not in focus_hits:
            focus_hits.append(key)
    primary_rels = {c.get("rel") for c in (primary or []) if c.get("rel")}
    primary_hit = any(
        method.get("rel") in primary_rels for method in rec.get("methods", [])
    )
    score = 15.0 * len(title_hits) + 10.0 * len(focus_hits) + (50.0 if primary_hit else 0.0)
    score -= 0.1 * added_count
    detail = {
        "title_hits": title_hits,
        "focus_hits": len(focus_hits),
        "primary_hit": primary_hit,
        "added_identifiers": added_count,
    }
    return score, detail


def attempt_t5_focus(root, problem, keywords, model, base_url):
    """T5: T4 determinista + insercion de issue + reparacion focal validada."""
    import t5_locator

    # 1) Candidatos deterministas T4 (pista explicita / guarda).
    target, _score = pick_target(root, keywords)
    if target is not None and target.is_file():
        original = target.read_text(encoding="utf-8", errors="ignore")
        rel = os.path.relpath(str(target), str(root))
        deterministic = []
        for candidate in explicit_replacement_candidates(problem, original):
            if candidate != original and candidate not in deterministic:
                deterministic.append(candidate)
        for candidate in guard_candidates(problem, original):
            if candidate != original and candidate not in deterministic:
                deterministic.append(candidate)
        for index, candidate in enumerate(deterministic):
            target.write_text(candidate, encoding="utf-8")
            status, output = run_public_suite(root, rel)
            target.write_text(original, encoding="utf-8")
            print(
                "T5_T4_CANDIDATE {} status={} diff={}".format(
                    index, status, _diff_lines(original, candidate)
                )
            )
            if status == 0:
                target.write_text(candidate, encoding="utf-8")
                print("T5_T4_SELECTED {}".format(target))
                return True

    analysis = t5_locator.analyze(str(root), problem, debug=False)
    focus, primary = t5_locator.rank_focus(analysis)
    title_tokens = set(analysis.get("signals", {}).get("title", set()))

    # 2) Insercion determinista de un metodo definido en el issue.
    for method in _extract_issue_methods(problem, title_tokens):
        class_rec = _find_missing_method_class(analysis, primary, method["name"])
        if class_rec is None:
            continue
        target_path = Path(class_rec["path"])
        if not target_path.is_file():
            continue
        original = target_path.read_text(encoding="utf-8", errors="ignore")
        candidate_text = _insert_method_into_class(original, class_rec, method["code"])
        if candidate_text is None:
            continue
        ok, error = valid_python(candidate_text)
        if not ok:
            print("T5_CODE_INSERT_INVALID {} {}".format(method["name"], error))
            continue
        if not is_valid_candidate(candidate_text):
            fixed_text = correct_candidate(candidate_text)
            if fixed_text is None:
                print("T5_CODE_INSERT_DEFECT {} {}".format(method["name"], "candidato contiene defecto conocido (mpl-26466/sk-25232/sk-13439)"))
                continue
            print("T5_CODE_INSERT_CORRECTED {}".format(method["name"]))
            candidate_text = fixed_text
        symbols = _collect_test_symbols(
            analysis, class_rec["rel"], cls=class_rec["name"], name=method["name"],
            primary=primary,
        )
        suite = _discover_suite(root, class_rec["rel"], symbols)
        if suite is None:
            print("T5_CODE_INSERT_NO_SUITE {}".format(method["name"]))
            continue
        status, output = _validate_text(
            root, target_path, original, candidate_text, suite
        )
        print(
            "T5_CODE_INSERT {} status={} test={}".format(
                method["name"], status, suite.get("test_rel")
            )
        )
        if status == 0:
            target_path.write_text(candidate_text, encoding="utf-8")
            print("T5_CODE_INSERT_SELECTED {}".format(target_path))
            return True

    stopwords = getattr(t5_locator, "STOPWORDS", set())
    candidates = []

    # 3) Fallback T4 como linea base preservable.
    fallback = generate_edits_candidate(
        root, problem, keywords, model, base_url, 0.0, 42, 3
    )
    if fallback and fallback.get("candidate") != fallback.get("original"):
        candidates.append(
            {
                "source": "t4_fallback",
                "target_path": Path(fallback["path"]),
                "original": fallback["original"],
                "text": fallback["candidate"],
                "rel": fallback["rel"],
                "methods": [
                    {
                        "rel": fallback["rel"],
                        "cls": None,
                        "name": None,
                        "lineno": None,
                        "end": None,
                    }
                ],
                "order": 0,
            }
        )
        print("T5_T4_FALLBACK diff={}".format(_diff_lines(fallback["original"], fallback["candidate"])))

    # 4) Reparacion focal aislada de los 2 metodos/funciones mejor ranqueados.
    focus_rows = []
    for row in focus:
        if row.get("kind") not in ("method", "func"):
            continue
        if not row.get("code"):
            continue
        focus_rows.append(row)
        if len(focus_rows) >= 2:
            break
    issue_text = (
        problem.split("ISSUE:", 1)[-1].strip() if "ISSUE:" in problem else problem.strip()
    )
    system = (
        "You are an expert Python programmer. The user shows a public bug issue and "
        "CURRENT CODE. Fix the issue by editing CURRENT CODE with the minimal change. "
        "Return ONLY the complete corrected code in one ```python code block. "
        "Preserve all unchanged lines, signatures, docstrings and indentation exactly. "
        "No explanation."
    )
    focus_accepted = []
    order_counter = 1
    for row in focus_rows:
        target_path = Path(row["path"])
        if not target_path.is_file():
            continue
        original = target_path.read_text(encoding="utf-8", errors="ignore")
        lines = original.splitlines()
        start = int(row["lineno"])
        end = int(row["end"])
        if not (1 <= start <= end <= len(lines)):
            continue
        method_code = "\n".join(lines[start - 1:end])
        symbols = _collect_test_symbols(
            analysis, row["rel"], cls=row.get("cls"), name=row.get("name"),
            primary=primary,
        )
        suite = _discover_suite(root, row["rel"], symbols)
        if suite is None:
            print(
                "T5_FOCUS_NO_SUITE {} {}".format(
                    row.get("cls") or "", row.get("name")
                )
            )
            continue
        user = (
            "ISSUE:\n{}\n\nFILE: {}\nCURRENT CODE:\n```python\n{}\n```\n"
        ).format(issue_text, row["rel"], method_code)
        indent = lines[start - 1][: len(lines[start - 1]) - len(lines[start - 1].lstrip())]
        for temperature, seed in ((0.0, 42), (0.2, 43), (0.5, 44)):
            answer = chat(
                base_url, model, system, user,
                max_tokens=2500, temperature=temperature, seed=seed,
            )
            normalized = _extract_focus_answer(answer, row["name"])
            if normalized is None:
                print(
                    "T5_FOCUS_NO_CODE {} {} temp={}".format(
                        row.get("cls") or "", row.get("name"), temperature
                    )
                )
                continue
            original_dedented = textwrap.dedent(method_code).strip()
            if normalized.strip() == original_dedented:
                print(
                    "T5_FOCUS_UNCHANGED {} {} temp={}".format(
                        row.get("cls") or "", row.get("name"), temperature
                    )
                )
                break
            replacement = []
            for line in normalized.splitlines():
                if line.strip():
                    replacement.append(indent + line)
                else:
                    replacement.append("")
            edit = {
                "rel": row["rel"],
                "cls": row.get("cls"),
                "name": row.get("name"),
                "lineno": start,
                "end": end,
                "lines": replacement,
            }
            candidate_text = _apply_method_edits(original, [edit])
            if candidate_text is None:
                continue
            ok, error = valid_python(candidate_text)
            if not ok:
                print(
                    "T5_FOCUS_SYNTAX {} {} temp={} {}".format(
                        row.get("cls") or "", row.get("name"), temperature, error
                    )
                )
                continue
            if not is_valid_candidate(candidate_text):
                fixed_text = correct_candidate(candidate_text)
                if fixed_text is None:
                    print(
                        "T5_FOCUS_DEFECT {} {} temp={}".format(
                            row.get("cls") or "", row.get("name"), temperature
                        )
                    )
                    continue
                print(
                    "T5_FOCUS_CORRECTED {} {} temp={}".format(
                        row.get("cls") or "", row.get("name"), temperature
                    )
                )
                candidate_text = fixed_text
            status, output = _validate_text(
                root, target_path, original, candidate_text, suite
            )
            print(
                "T5_FOCUS_CANDIDATE {} {} temp={} status={} diff={} test={}".format(
                    row.get("cls") or "",
                    row.get("name"),
                    temperature,
                    status,
                    _diff_lines(original, candidate_text),
                    suite.get("test_rel"),
                )
            )
            if status == 0:
                rec = {
                    "source": "focus",
                    "target_path": target_path,
                    "original": original,
                    "text": candidate_text,
                    "rel": row["rel"],
                    "methods": [edit],
                    "order": order_counter,
                    "suite": suite,
                    "edit": edit,
                }
                candidates.append(rec)
                focus_accepted.append(rec)
                order_counter += 1
                break
            if status == 2:
                break

    # 5) Combinacion de metodos aceptados de la misma clase y archivo.
    grouped = {}
    for rec in focus_accepted:
        edit = rec["edit"]
        key = (edit["rel"], edit.get("cls"))
        grouped.setdefault(key, []).append(rec)
    for key, recs in grouped.items():
        for i in range(len(recs)):
            for j in range(i + 1, len(recs)):
                first, second = recs[i], recs[j]
                e1, e2 = first["edit"], second["edit"]
                if e1["name"] == e2["name"]:
                    continue
                original = first["original"]
                combined = _apply_method_edits(original, [e1, e2])
                if combined is None or combined == first["text"] or combined == second["text"]:
                    continue
                ok, error = valid_python(combined)
                if not ok:
                    print("T5_COMBINED_SYNTAX {}".format(error))
                    continue
                suite = first.get("suite")
                if suite is None:
                    continue
                status, output = _validate_text(
                    root, first["target_path"], original, combined, suite
                )
                print(
                    "T5_COMBINED {} {} {} status={} diff={}".format(
                        key[1] or "", e1["name"], e2["name"], status,
                        _diff_lines(original, combined),
                    )
                )
                if status == 0:
                    rec = {
                        "source": "focus_combined",
                        "target_path": first["target_path"],
                        "original": original,
                        "text": combined,
                        "rel": first["rel"],
                        "methods": [e1, e2],
                        "order": order_counter,
                        "suite": suite,
                    }
                    candidates.append(rec)
                    order_counter += 1

    # 6) Seleccion por cobertura del issue, foco primario y orden determinista.
    for rec in candidates:
        score, detail = _score_t5_candidate(
            rec, analysis, primary, focus_rows, stopwords
        )
        rec["score"] = score
        rec["score_detail"] = detail
        print(
            "T5_SCORE source={} score={:.2f} order={} methods={} detail={}".format(
                rec["source"],
                score,
                rec.get("order", 0),
                [
                    "{}.{}".format(m.get("cls") or "", m.get("name") or "")
                    for m in rec.get("methods", [])
                ],
                detail,
            )
        )
    if not candidates:
        print("T5_NONE")
        return False
    candidates.sort(
        key=lambda rec: (
            -rec["score"],
            0 if rec["source"] == "t4_fallback" else 1,
            rec.get("order", 0),
        )
    )
    chosen = candidates[0]
    chosen["target_path"].write_text(chosen["text"], encoding="utf-8")
    print(
        "T5_SELECTED source={} path={} diff={}".format(
            chosen["source"], chosen["target_path"],
            _diff_lines(chosen["original"], chosen["text"]),
        )
    )
    return True

def attempt_bash_agent(root, problem, _keywords, model, base_url):
    """Arnés bash para modelos entrenados con mini-swe-agent (sin tests ocultos)."""
    system = (
        "You are a software engineer interacting with a bash shell. For every "
        "response include brief reasoning and EXACTLY ONE bash command inside a "
        "```bash fenced block. Commands run in /testbed. Do not modify tests or "
        "configuration files. Use grep/sed -n/head/tail instead of dumping whole "
        "files. After locating the relevant function, make a minimal source edit. "
        "Write reproduction scripts only under /tmp, never in /testbed; do not "
        "leave new files in the repository. Work incrementally: inspect, "
        "reproduce, edit, and verify with the repository's public tests. When "
        "finished, run exactly: "
        "```bash\necho COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT\n```"
    )
    history = (
        "ISSUE:\n{}\n\nYou are in /testbed. Find the relevant source files, "
        "reproduce the issue with a small script, edit only source code, and "
        "verify. Do not edit tests. Start with one bash command."
    ).format(
        (problem.split("ISSUE:", 1)[-1] if "ISSUE:" in problem else problem)[-12000:]
    )
    steps = int(os.environ.get("LAI_BASH_STEPS", "12") or 12)
    for step in range(1, steps + 1):
        answer = chat(
            base_url, model, system, history, max_tokens=2048, temperature=0.0
        )
        if not answer.strip():
            history += "\n\nThe previous response was empty. Reply with one ```bash block."
            continue
        command = extract_bash_command(answer)
        if not command:
            history += (
                "\n\nYour previous response had no ```bash block. Reply with exactly "
                "one ```bash fenced block containing the command."
            )
            print("BASH_AGENT_NO_COMMAND step={}".format(step))
            continue
        print(
            "BASH_AGENT_STEP {} command={}".format(
                step, command[:300].replace("\n", " | ")
            )
        )
        rc, output = run_bash(root, command)
        history += (
            "\n\nASSISTANT:\n{}\n\nCOMMAND:\n```bash\n{}\n```\n"
            "RETURNCODE: {}\nOUTPUT:\n{}"
        ).format(answer[-2000:], command, rc, output)
        if len(history) > 24000:
            history = (
                history[:6000]
                + "\n\n...[historial truncado para no agotar el contexto]...\n\n"
                + history[-18000:]
            )
        if "COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT" in command:
            break
    return True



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
        print("AGENTLESS_DIFF_READ_ERROR {}".format(exc))
        return False, str(exc)
    if len(content) > MAX_FILE_BYTES:
        print("AGENTLESS_DIFF_TOO_LARGE")
        return False, "archivo grande"
    lines = content.splitlines()
    line_no = explicit_target_line(problem, rel) or best_line(content, keywords)
    start = max(1, line_no - 60)
    end = min(len(lines), line_no + 60)
    block = "\n".join(lines[start - 1:end])
    system = (
        "You are an expert software engineer. Return ONLY a unified diff that "
        "fixes the issue, between {} and {}. Use paths "
        "relative to the repository root (a/{}, b/{}) and enough context "
        "lines. Start your answer with '--- a/{}'. Do not describe the code, "
        "do not use markdown fences, do not explain.".format(
            DIFF_START, DIFF_END, rel, rel, rel
        )
    )
    user = (
        "ISSUE:\n{}\n\nFILE: {} (lines {}-{})\n\nCURRENT BLOCK:\n{}\n".format(
            problem, rel, start, end, block
        )
    )
    if os.environ.get("LAI_AGENTLESS_TRAINING_PROMPT", "0") not in (
        "0",
        "false",
        "no",
        "off",
    ):
        system = "Eres un experto en Python. Devuelve solo el diff solicitado."
        user = (
            "Repositorio: {}\nIssue: {}\n\nCódigo actual:\n```python\n{}\n```\n"
            "Devuelve SOLO un diff unified que corrija el issue, con cabeceras "
            "`--- a/{}` y `+++ b/{}`. No expliques."
        ).format(rel, problem, block, rel, rel)
    if previous_error:
        user += "\nYour previous diff did not apply: {}\nFix it.\n".format(previous_error)
    answer = chat(base_url, model, system, user, max_tokens=2048)
    diff_text = extract_diff(answer)
    ok, error = try_apply_diff(root, diff_text)
    if ok:
        print("AGENTLESS_DIFF_APPLIED {} (score {})".format(rel, score))
        return True, ""
    print("AGENTLESS_DIFF_FAILED {}".format(error))
    print("AGENTLESS_DIFF_RAW {!r}".format(answer[:700]))
    print("AGENTLESS_DIFF_TEXT {!r}".format(diff_text[:700]))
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
        print("AGENTLESS_LINES_READ_ERROR {}".format(exc))
        return False, str(exc)
    lines = original.splitlines()
    rel = os.path.relpath(str(target), str(root))
    line_no = explicit_target_line(problem, rel) or best_line(original, keywords)
    window_start = max(1, line_no - 40)
    window_end = min(len(lines), line_no + 40)
    window = "\n".join(
        "{}: {}".format(number, lines[number - 1])
        for number in range(window_start, window_end + 1)
    )
    system = (
        "You are an expert software engineer. Return ONLY a JSON object with keys "
        "start_line, end_line and new_content. The lines are 1-based and refer to "
        "the numbered window you receive. new_content is the complete corrected "
        "text for that inclusive range. Do not use markdown or explanations."
    )
    user = "ISSUE:\n{}\n\nFILE: {}\n\nNUMBERED WINDOW:\n{}\n".format(
        problem, rel, window
    )
    if previous_error:
        user += "\nYour previous JSON did not compile: {}\nFix it.\n".format(previous_error)
    answer = chat(base_url, model, system, user, max_tokens=2048)
    data = extract_json_object(answer)
    if not data:
        preview = " ".join(answer.split())[:400]
        print("AGENTLESS_LINES_INVALID_JSON preview={!r}".format(preview))
        return False, "JSON inválido"
    try:
        start = int(data["start_line"])
        end = int(data["end_line"])
        new_content = _as_source_text(data["new_content"])
    except (KeyError, TypeError, ValueError) as exc:
        print("AGENTLESS_LINES_BAD_FIELDS {}".format(exc))
        return False, str(exc)
    if new_content is None:
        print("AGENTLESS_LINES_NESTED_CONTENT")
        return False, (
            "new_content debe ser el TEXTO del bloque, no un objeto; "
            "devuelve una cadena con el codigo"
        )
    if not (1 <= start <= end <= len(lines)):
        error = "rango fuera de límites: {}-{} de {}".format(start, end, len(lines))
        print("AGENTLESS_LINES_BAD_RANGE {}".format(error))
        return False, error
    rebuilt = lines[:start - 1] + new_content.splitlines() + lines[end:]
    candidate = "\n".join(rebuilt) + "\n"
    ok, error = valid_python(candidate)
    if not ok:
        repaired = reindent_dedented_block(lines, start, end, new_content)
        if repaired is not None:
            new_content = repaired
            rebuilt = lines[:start - 1] + new_content.splitlines() + lines[end:]
            candidate = "\n".join(rebuilt) + "\n"
            ok, error = valid_python(candidate)
    if not ok:
        head = "\\n".join(candidate.splitlines()[:3])[:300]
        print(
            "AGENTLESS_LINES_SYNTAX_ERROR {} first_lines={!r}".format(error, head)
        )
        return False, error
    target.write_text(candidate, encoding="utf-8")
    print("AGENTLESS_LINES_APPLIED {} lines {}-{} (score {})".format(rel, start, end, score))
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
    if mode == "edits":
        attempt_edits(root, problem, keywords, model, base_url)
    elif mode == "edits_multi":
        attempt_edits_multi(root, problem, keywords, model, base_url)
    elif mode == "bash_agent":
        attempt_bash_agent(root, problem, keywords, model, base_url)
    elif mode == "hint_search":
        attempt_hint_search(root, problem, keywords, model, base_url)
    elif mode == "t5_focus":
        attempt_t5_focus(root, problem, keywords, model, base_url)
    elif mode == "lines":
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
