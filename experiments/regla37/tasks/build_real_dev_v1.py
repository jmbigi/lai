"""Construye real_dev_v1.jsonl (Regla 37, F1).

Cada tarea parte de un artefacto verificado del repositorio LAI o de un
fragmento real de su código. El oraculo es determinista y local: no usa un
juez LLM. Ejecutar desde la raiz del repo:

    python experiments/regla37/tasks/build_real_dev_v1.py
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / "real_dev_v1.jsonl"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


PARSE_FRONTMATTER_SNIPPET = '''def parse_frontmatter(text: str) -> tuple[dict[str, Any], str]:
    match = re.match(r"\\A---\\s*\\n(.*?)\\n---\\s*\\n(.*)\\Z", text, re.DOTALL)
    if not match:
        return {}, text
    raw, body = match.group(1), match.group(2)
    try:
        import yaml
        data = yaml.safe_load(raw)
        return (data if isinstance(data, dict) else {}), body
    except Exception:
        return _parse_frontmatter_fallback(raw), body'''

WILSON_SNIPPET = '''def wilson_interval(successes: int, total: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if total <= 0:
        return (0.0, 0.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    margin = (z / denom) * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total))
    return (max(0.0, centre - margin), min(1.0, centre + margin))'''

DERIVE_SNIPPET = '''def derive_task_target(task: str, default_file: str = "hola.py") -> tuple[str, str | None]:
    files = re.findall(r"[A-Za-z0-9_\\-]+\\.py", task)
    file_name = files[0] if files else default_file
    lower = task.lower()
    expected: str | None = None
    for marker in OUTPUT_MARKERS:
        pos = lower.find(marker)
        if pos != -1:
            raw = task[pos + len(marker):].splitlines()[0].strip()
            raw = raw.rstrip(".;").strip()
            if raw:
                expected = raw
            break
    return file_name, expected'''

TOOLS_SOURCE = "lai_rust/src/tools.rs"
for i, name in enumerate(
    [
        "read_file", "write_file", "edit", "replace_lines", "list_dir",
        "run_command", "bash", "grep", "find_files", "repo_map", "run_python",
        "todo", "apply_patch", "git_add", "git_commit", "git_status", "git_diff",
        "git_rollback", "git_undo", "git_worktree_add", "git_worktree_list",
        "git_worktree_remove", "git_blame", "session_fork", "web_search",
        "web_fetch", "load_tools",
    ],
    1,
):
    pass
TOOLS_TEXT = (ROOT / TOOLS_SOURCE).read_text(encoding="utf-8")
for expected_tool in [
    "write_file", "replace_lines", "grep", "list_dir", "run_command",
    "git_status", "git_worktree_add", "repo_map",
]:
    if f'name: "{expected_tool}".into()' not in TOOLS_TEXT:
        raise SystemExit(f"herramienta no verificada en tools.rs: {expected_tool}")

DOC = "DOCUMENTACION_REGLAS.md"
DOC_TEXT = (ROOT / DOC).read_text(encoding="utf-8")
for needle in ("Regla 38", "Regla 39", "Regla 29", "Regla 0", "Regla 37"):
    if needle not in DOC_TEXT:
        raise SystemExit(f"regla no verificada en DOCUMENTACION_REGLAS.md: {needle}")

ANCHOR = "DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md"
ANCHOR_TEXT = (ROOT / ANCHOR).read_text(encoding="utf-8")
for needle in ("deepseek-v4.1-flash-fast", "opencode"):
    if needle not in ANCHOR_TEXT:
        raise SystemExit(f"ancla no verificada: {needle}")

TASKS = [
    # --- tool_routing (8) ---
    {"id": "tr01", "category": "tool_routing", "split": "dev",
     "prompt": "En LAI necesito crear un archivo nuevo con el contenido completo de notas.md. Que herramienta del catalogo debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["write_file"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "write_file".into()'},
    {"id": "tr02", "category": "tool_routing", "split": "holdout",
     "prompt": "Ya leí un archivo y quiero reemplazar un rango exacto de líneas por contenido nuevo. ¿Qué herramienta del catálogo de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["replace_lines"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "replace_lines".into()'},
    {"id": "tr03", "category": "tool_routing", "split": "dev",
     "prompt": "Necesito buscar el patrón Regla 37 en todos los archivos del repositorio. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["grep"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "grep".into()'},
    {"id": "tr04", "category": "tool_routing", "split": "holdout",
     "prompt": "Quiero listar los archivos y carpetas de un directorio del proyecto. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["list_dir"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "list_dir".into()'},
    {"id": "tr05", "category": "tool_routing", "split": "dev",
     "prompt": "Necesito ejecutar el comando local python -m pytest para observar una falla de tests. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["run_command"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "run_command".into()'},
    {"id": "tr06", "category": "tool_routing", "split": "holdout",
     "prompt": "Quiero inspeccionar el estado actual de Git y los cambios sin preparar. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["git_status"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "git_status".into()'},
    {"id": "tr07", "category": "tool_routing", "split": "dev",
     "prompt": "Necesito crear un worktree aislado para trabajar una rama sin tocar el árbol principal. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["git_worktree_add"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "git_worktree_add".into()'},
    {"id": "tr08", "category": "tool_routing", "split": "holdout",
     "prompt": "Quiero consultar el mapa de símbolos y archivos del repositorio para orientar una edición. ¿Qué herramienta de LAI debo usar? Responde con el nombre exacto de la herramienta.",
     "expected": ["repo_map"], "source": TOOLS_SOURCE,
     "source_quote": 'name: "repo_map".into()'},

    # --- doc_fact (8) ---
    {"id": "df01", "category": "doc_fact", "split": "dev",
     "prompt": "¿Qué script de LAI verifica el tablero de 20 categorías de programación autónoma? Responde con el nombre exacto del archivo.",
     "expected": ["check_autonomy_scores.py"], "source": "AGENTS.md",
     "source_quote": "scripts/check_autonomy_scores.py"},
    {"id": "df02", "category": "doc_fact", "split": "holdout",
     "prompt": "¿Qué script implementa el servicio local de especialización por entrenamiento de la Regla 30? Responde con el nombre exacto del archivo.",
     "expected": ["training_service.py"], "source": "AGENTS.md",
     "source_quote": "scripts/training_service.py"},
    {"id": "df03", "category": "doc_fact", "split": "dev",
     "prompt": "¿Qué script ejecuta la verificación E2E de creación y edición de hola.py de la Regla 39? Responde con el nombre exacto del archivo.",
     "expected": ["check_regla39_hola.py"], "source": "DOCS/GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md",
     "source_quote": "scripts/check_regla39_hola.py"},
    {"id": "df04", "category": "doc_fact", "split": "holdout",
     "prompt": "¿Qué regla de LAI exige una verificación permanente anti-regresión que falle antes de la corrección y pase después? Responde en la forma Regla N.",
     "expected": ["regla 38"], "source": DOC,
     "source_quote": "Regla 38"},
    {"id": "df05", "category": "doc_fact", "split": "dev",
     "prompt": "¿Qué regla de LAI exige capacidad mínima verificable para crear y editar archivos de código, como hola.py? Responde en la forma Regla N.",
     "expected": ["regla 39"], "source": DOC,
     "source_quote": "Regla 39"},
    {"id": "df06", "category": "doc_fact", "split": "holdout",
     "prompt": "¿Qué regla de LAI permite usar un profesor cloud solo de forma acotada, sin código ni rutas del proyecto, y nunca como dependencia? Responde en la forma Regla N.",
     "expected": ["regla 29"], "source": DOC,
     "source_quote": "Regla 29"},
    {"id": "df07", "category": "doc_fact", "split": "dev",
     "prompt": "¿Qué regla de LAI prohíbe depender de cloud obligatorio, API keys o cuentas externas? Responde en la forma Regla N.",
     "expected": ["regla 0"], "source": DOC,
     "source_quote": "Regla 0"},
    {"id": "df08", "category": "doc_fact", "split": "holdout",
     "prompt": "¿Qué modelo es el ancla de calidad fijada por la Regla 35 en la ficha vigente al 2026-12-24? Responde con el identificador exacto del modelo.",
     "expected": ["deepseek-v4.1-flash-fast"], "source": ANCHOR,
     "source_quote": "deepseek-v4.1-flash-fast"},

    # --- localization (8) ---
    {"id": "lo01", "category": "localization", "split": "dev",
     "prompt": "En scripts/check_metarules.py, ¿qué función extrae el frontmatter YAML simple de un Markdown? Responde con el identificador exacto.",
     "expected": ["parse_frontmatter"], "source": "scripts/check_metarules.py",
     "source_quote": "def parse_frontmatter"},
    {"id": "lo02", "category": "localization", "split": "holdout",
     "prompt": "En scripts/check_metarules.py, ¿qué función devuelve los archivos modificados, preparados o nuevos respecto de HEAD? Responde con el identificador exacto.",
     "expected": ["changed_files"], "source": "scripts/check_metarules.py",
     "source_quote": "def changed_files"},
    {"id": "lo03", "category": "localization", "split": "dev",
     "prompt": "En scripts/check_metarules.py, ¿qué función valida la Regla 35 sobre texto ya leído y devuelve una lista de problemas? Responde con el identificador exacto.",
     "expected": ["reference_threshold_errors"], "source": "scripts/check_metarules.py",
     "source_quote": "def reference_threshold_errors"},
    {"id": "lo04", "category": "localization", "split": "holdout",
     "prompt": "En scripts/progress_review.py, ¿qué función audita subidas sin evidencia reciente como violación y bajadas como aviso? Responde con el identificador exacto.",
     "expected": ["audit_deltas"], "source": "scripts/progress_review.py",
     "source_quote": "def audit_deltas"},
    {"id": "lo05", "category": "localization", "split": "dev",
     "prompt": "En scripts/progress_review.py, ¿qué función calcula los KPIs del servicio de la Regla 30 desde registry.jsonl y kpis.json? Responde con el identificador exacto.",
     "expected": ["service_kpis"], "source": "scripts/progress_review.py",
     "source_quote": "def service_kpis"},
    {"id": "lo06", "category": "localization", "split": "holdout",
     "prompt": "En scripts/check_regla39_hola.py, ¿qué función deriva el archivo .py y la salida esperada de una tarea? Responde con el identificador exacto.",
     "expected": ["derive_task_target"], "source": "scripts/check_regla39_hola.py",
     "source_quote": "def derive_task_target"},
    {"id": "lo07", "category": "localization", "split": "dev",
     "prompt": "En scripts/evaluate_prompt_tokens.py, ¿qué función calcula el intervalo de confianza de Wilson? Responde con el identificador exacto.",
     "expected": ["wilson_interval"], "source": "scripts/evaluate_prompt_tokens.py",
     "source_quote": "def wilson_interval"},
    {"id": "lo08", "category": "localization", "split": "holdout",
     "prompt": "En scripts/training_service.py, ¿qué función decide si se acepta un candidato solo con mejora estricta y sin regresión en los guardianes? Responde con el identificador exacto.",
     "expected": ["decide"], "source": "scripts/training_service.py",
     "source_quote": "def decide"},

    # --- code_review (6) ---
    {"id": "cr01", "category": "code_review", "split": "dev",
     "prompt": "Revisa este fragmento real de scripts/check_metarules.py:\n```python\n" + PARSE_FRONTMATTER_SNIPPET + "\n```\nPropiedad: si el texto no tiene frontmatter, la función devuelve ({}, text). ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["ok"], "source": "scripts/check_metarules.py",
     "source_quote": "if not match: return {}, text"},
    {"id": "cr02", "category": "code_review", "split": "holdout",
     "prompt": "Revisa este fragmento real de scripts/check_metarules.py:\n```python\n" + PARSE_FRONTMATTER_SNIPPET + "\n```\nPropiedad: la función falla necesariamente si PyYAML no está instalado. ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["bug"], "source": "scripts/check_metarules.py",
     "source_quote": "except Exception: return _parse_frontmatter_fallback(raw), body"},
    {"id": "cr03", "category": "code_review", "split": "dev",
     "prompt": "Revisa este fragmento real de scripts/evaluate_prompt_tokens.py:\n```python\n" + WILSON_SNIPPET + "\n```\nPropiedad: si total es cero o negativo, la función devuelve (0.0, 0.0). ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["ok"], "source": "scripts/evaluate_prompt_tokens.py",
     "source_quote": "if total <= 0: return (0.0, 0.0)"},
    {"id": "cr04", "category": "code_review", "split": "holdout",
     "prompt": "Revisa este fragmento real de scripts/evaluate_prompt_tokens.py:\n```python\n" + WILSON_SNIPPET + "\n```\nPropiedad: la función puede devolver valores fuera del intervalo [0,1]. ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["bug"], "source": "scripts/evaluate_prompt_tokens.py",
     "source_quote": "return (max(0.0, centre - margin), min(1.0, centre + margin))"},
    {"id": "cr05", "category": "code_review", "split": "dev",
     "prompt": "Revisa este fragmento real de scripts/check_regla39_hola.py:\n```python\n" + DERIVE_SNIPPET + "\n```\nPropiedad: si no hay marcador de salida, el segundo elemento devuelto es None. ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["ok"], "source": "scripts/check_regla39_hola.py",
     "source_quote": "expected: str | None = None"},
    {"id": "cr06", "category": "code_review", "split": "holdout",
     "prompt": "Revisa este fragmento real de scripts/check_regla39_hola.py:\n```python\n" + DERIVE_SNIPPET + "\n```\nPropiedad: la función devuelve siempre el archivo hola.py, incluso si la tarea menciona otro .py. ¿La propiedad se cumple? Responde OK si se cumple o BUG si no se cumple.",
     "expected": ["bug"], "source": "scripts/check_regla39_hola.py",
     "source_quote": "file_name = files[0] if files else default_file"},
]

if len(TASKS) != 30:
    raise SystemExit(f"se esperaban 30 tareas y hay {len(TASKS)}")
for t in TASKS:
    src = ROOT / t["source"]
    if not src.is_file():
        raise SystemExit(f"falta fuente: {t['source']}")
    t["source_sha256"] = sha256_file(src)
    t["oracle"] = "exact_normalized_expected"

OUT.parent.mkdir(parents=True, exist_ok=True)
with OUT.open("w", encoding="utf-8", newline="\n") as fh:
    for t in TASKS:
        fh.write(json.dumps(t, ensure_ascii=False) + "\n")
print(f"escritas {len(TASKS)} tareas en {OUT}")
print("sha256", sha256_file(OUT))
