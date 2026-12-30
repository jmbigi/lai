#!/usr/bin/env python3
"""Etapa 3 — Ejecutar lai dentro del contenedor y capturar el parche.

Para cada instancia preparada:
  1. arranca su imagen oficial (la que indica el dataset),
  2. ejecuta `lai auto "<problem_statement>"` dentro de /testbed,
  3. captura `git diff` como predicción.

Es incremental: las instancias que ya tienen predicción se saltan salvo --force.
Los errores de infraestructura (Docker/imagen/binario) NO se escriben como
predicciones vacías: se marcan en el sidecar `.meta.json` para no contaminar la
tasa de resolución. Un timeout del agente sí se registra como parche vacío,
porque es un fallo del agente dentro de su presupuesto.

Uso:
    python3 swebench/run_eval.py --limit 1
    python3 swebench/run_eval.py --instance astropy__astropy-12907 --max-iterations 8
    python3 swebench/run_eval.py --limit 5 --model qwen3-coder-opt:latest
    python3 swebench/run_eval.py --skip-preflight --platform linux/amd64

Salida:
    swebench/data/predictions/<modelo>.jsonl       formato oficial de SWE-bench
    swebench/data/predictions/<modelo>.meta.json   estado/duración por instancia
    swebench/data/logs/<modelo>/<instance>.log     salida completa del agente
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATA_DIR = ROOT / "data"
INSTANCES = DATA_DIR / "instances.jsonl"
STATE = DATA_DIR / "state.json"
LOGS = DATA_DIR / "logs"
PREDICTIONS = DATA_DIR / "predictions"
# Binario que se ejecuta dentro del contenedor. `LAI_SWEBENCH_BIN` permite medir
# un build concreto sin sobrescribir `swebench/bin/lai` (que puede pertenecer a
# otro usuario). Medido 2026-12-21: el piloto estaba midiendo un binario de un día
# antes y atribuyendo al modelo fallos ya corregidos.
LAI_BIN = Path(
    os.environ.get("LAI_SWEBENCH_BIN") or (ROOT / "bin" / "lai")
)

# Cuando la salida va a un archivo (job en segundo plano) Python la bufferiza por
# bloques y el proceso parece colgado hasta que termina. Medido el 2026-11-26:
# un piloto de 22 minutos no mostró ni una línea de progreso.
try:
    sys.stdout.reconfigure(line_buffering=True)
except (AttributeError, ValueError):  # pragma: no cover - stdout no reconfigurable
    pass

DIFF_BEGIN = "LAI_DIFF_BEGIN_MARKER"
DIFF_END = "LAI_DIFF_END_MARKER"
PATCH_BASE_VAR = "LAI_PATCH_BASE"


def base_commit_command() -> str:
    """Captura el commit base antes de que el agente pueda hacer `git commit`."""
    return f'{PATCH_BASE_VAR}=$(git rev-parse HEAD) || exit 89'


def patch_diff_command() -> str:
    """Diff contra el commit base: incluye commits internos de `lai auto`."""
    return f'git diff --cached "${PATCH_BASE_VAR}"'
AGENT_RC = "LAI_AGENT_EXIT_CODE"

LOCAL_HOSTS = {"127.0.0.1", "localhost", "::1", "host.docker.internal"}


def image_name(instance: dict) -> str:
    """Imagen oficial del dataset; fallback para datos antiguos."""
    return instance.get("image") or (
        f'swebench/sweb.eval.x86_64.{instance["instance_id"].replace("__", "_1776_")}'.lower()
    )


def load_jsonl(path: Path) -> list[dict]:
    rows = []
    with path.open("r", encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def load_state() -> dict:
    if STATE.exists():
        try:
            return json.loads(STATE.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            pass
    return {"instances": {}}


def save_state(state: dict) -> None:
    state["updated_at"] = datetime.now(timezone.utc).isoformat()
    # Nombre único: varias corridas en paralelo no deben chocar en el temporal.
    tmp = STATE.with_suffix(f".{os.getpid()}.{uuid.uuid4().hex[:6]}.tmp")
    tmp.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")
    try:
        tmp.replace(STATE)
    finally:
        if tmp.exists():
            tmp.unlink(missing_ok=True)


def save_meta(path: Path, meta: dict) -> None:
    tmp = path.with_suffix(f"{path.suffix}.{os.getpid()}.{uuid.uuid4().hex[:6]}.tmp")
    tmp.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    try:
        tmp.replace(path)
    finally:
        if tmp.exists():
            tmp.unlink(missing_ok=True)


def slug(model: str) -> str:
    value = re.sub(r"[^a-zA-Z0-9._-]+", "_", model)
    return value.strip("._-") or "model"


def artifact_slug(model: str, run_name: str | None) -> str:
    """Prefijo de artefactos por brazo/corrida; evita que dos brazos se pisen."""
    if run_name is not None:
        if not run_name.strip():
            raise ValueError("run_name no puede estar vacío")
        return slug(run_name)
    return slug(model)


def file_sha256(path: Path) -> str:
    import hashlib

    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_task(
    instance: dict,
    profile: str = "full",
    edit_hint: bool = False,
    line_edit: bool = False,
    include_test_hint: bool = True,
) -> str:
    """Enmarca el issue como tarea de ingeniería, igual que hacen los agentes SWE-bench.

    Sin este encuadre los modelos pequeños responden con un análisis en prosa en
    lugar de modificar el repositorio. El texto de edición depende del perfil:
    en `bash` la única herramienta es `bash`, así que pedir `edit`/`write_file`
    deja al modelo sin forma de aplicar el cambio.
    """
    if profile == "bash":
        edit_rules = (
            "- You only have the `bash` tool. To edit, use a one-line `sed -i`, "
            "a Python heredoc (`python3 - <<'PY' ... PY`), or an `apply_patch` "
            "heredoc. Do not try to call `edit`, `write_file` or `replace_lines`.\n"
            "- Search only inside the repository: use `.` or a subdirectory, "
            "never `..` (it scans the whole container and hangs).\n"
            "- After editing, run the failing test(s) to verify.\n"
        )
    else:
        edit_rules = (
            "- Use `edit` (exact fragment, old_string/new_string) to change an "
            "existing file; `write_file` only for new files or full rewrites.\n"
            "- For large repositories, use grep to locate the relevant symbols and "
            "read_file with start_line/end_line instead of reading whole files.\n"
        )
        if edit_hint:
            edit_rules += (
                "- If `edit` fails because the fragment is not found, read_file the "
                "target and then use `replace_lines` with a line range or `write_file` "
                "with the complete corrected content. Never repeat the same failing edit.\n"
                "- For files under ~120 lines, prefer `write_file` with the full "
                "corrected content after reading them.\n"
            )
        if line_edit:
            edit_rules = (
                "- Prefer `replace_lines` with start_line/end_line (1-based) and "
                "new_content. Read the exact target lines first and preserve their "
                "leading indentation in new_content.\n"
                "- Use `edit` only when you can copy the exact old_string, including "
                "indentation; if `edit` fails, do not retry it, switch to replace_lines.\n"
                "- For large repositories, use grep to locate symbols and read_file "
                "with start_line/end_line.\n"
            )
    return (
        "You are an expert software engineer working inside the repository at /testbed "
        "(your current working directory).\n\n"
        "Fix the issue described below by editing the project's source files.\n"
        "Rules:\n"
        "- Use the tools to inspect the code and write the corrected versions.\n"
        "- Change only what is necessary to fix the issue.\n"
        "- Do not remove or replace existing public APIs; keep their signatures "
        "unless the issue explicitly requires a change.\n"
        "- Do not modify test files.\n"
        f"{edit_rules}"
        "- When you are done, reply with a short summary of the change.\n\n"
        + (test_hint(instance) if include_test_hint else "")
        + "ISSUE:\n"
        f'{instance["problem_statement"]}\n'
    )


def test_hint(instance: dict) -> str:
    """Nombres de los tests que deben pasar, para que el agente pueda verificar.

    No revela el arreglo: son los tests del issue, que en un flujo real el
    desarrollador también ejecutaría. Sin esta pista un modelo pequeño se limita
    a leer archivos y nunca comprueba nada (medido el 2026-11-27).
    """
    failing = instance.get("FAIL_TO_PASS") or []
    if isinstance(failing, str):
        try:
            failing = json.loads(failing)
        except json.JSONDecodeError:
            failing = []
    failing = [str(name) for name in failing][:8]
    if not failing:
        return ""
    listing = "\n".join(f"- {name}" for name in failing)
    return (
        "These tests currently fail and must pass after your change "
        "(do not modify them):\n"
        f"{listing}\n"
        "You can run one of them from /testbed with: "
        "python -m pytest -q <file>::<test>\n\n"
    )


def scoped_test_command(instance: dict) -> str | None:
    """Comando pytest acotado a los FAIL_TO_PASS del issue, si son ejecutables.

    Da señal real al agente sin correr la suite completa (que puede exceder
    el timeout): solo los nodos del issue, con timeout acotado. Devuelve
    None si no hay nodos utilizables.
    """
    failing = instance.get("FAIL_TO_PASS") or []
    if isinstance(failing, str):
        try:
            failing = json.loads(failing)
        except json.JSONDecodeError:
            failing = []
    nodes = [str(name).strip() for name in failing if str(name).strip()][:8]
    # Solo nodos que pytest acepta sin ambigüedad (sin espacios).
    nodes = [n for n in nodes if " " not in n]
    if not nodes:
        return None
    quoted = " ".join(shlex.quote(n) for n in nodes)
    return f"python -m pytest -q {quoted}"


def oracle_test_command(instance: dict, include_test_hint: bool = True) -> str | None:
    """Comando de tests del oráculo; None si el protocolo no expone pistas."""
    if not include_test_hint:
        return None
    return scoped_test_command(instance)


# ---------------------------------------------------------------------------
# Preflight: Docker, Ollama, modelo y contexto
# ---------------------------------------------------------------------------


def run(cmd: list[str], timeout: int = 60) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def docker_available() -> bool:
    import docker_env

    return docker_env.check()


def image_present(image: str) -> bool:
    try:
        return run(["docker", "image", "inspect", image]).returncode == 0
    except (FileNotFoundError, subprocess.TimeoutExpired):
        return False


def ollama_root(base_url: str) -> str:
    parsed = urllib.parse.urlparse(base_url)
    path = parsed.path.rstrip("/")
    if path.endswith("/v1"):
        path = path[:-3]
    return urllib.parse.urlunparse((parsed.scheme, parsed.netloc, path, "", "", "")).rstrip("/")


def http_json(url: str, payload: dict | None = None, timeout: int = 5) -> dict | None:
    data = None
    headers = {}
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        headers["Content-Type"] = "application/json"
    request = urllib.request.Request(url, data=data, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return json.loads(response.read().decode("utf-8", errors="replace"))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError):
        return None


LOOPBACK_HOSTS = {"127.0.0.1", "localhost", "::1", "0.0.0.0"}


def uses_host_network(network: str) -> bool:
    """¿El contenedor comparte la red del host?

    En Linux, `--network host` significa que `127.0.0.1` dentro del contenedor
    **es** el loopback del host. En Docker Desktop (Windows/macOS) la red host
    es emulada y el loopback no llega al host, así que allí hay que traducir.
    """
    return network == "host" and sys.platform.startswith("linux")


def container_base_url_warning(base_url: str, network: str = "host") -> str | None:
    """Aviso informativo si el base-url se va a traducir para el contenedor.

    Medido el 2026-11-26 en Docker Desktop (Windows): con `--network host` el
    contenedor NO ve el loopback del host, así que `127.0.0.1:11434` falla.
    `host.docker.internal` sí resuelve en ambos modos de red. La traducción es
    automática; el aviso solo deja constancia para que el log sea interpretable.
    """
    host = (urllib.parse.urlparse(base_url).hostname or "").lower()
    if host in LOOPBACK_HOSTS and not uses_host_network(network):
        return (
            f"ℹ base-url {host}: con red '{network}' dentro del contenedor es el "
            "propio contenedor, así que se traduce automáticamente a host.docker.internal."
        )
    return None


def container_base_url(base_url: str, network: str = "host") -> str:
    """Traduce el base-url para usarlo DENTRO del contenedor.

    Medido el 2026-11-26 en Docker Desktop (Windows): con `--network host` el
    contenedor no ve el loopback del host, así que `127.0.0.1:11434` no llega a
    Ollama; `host.docker.internal` sí resuelve en red host y en bridge.

    Medido el 2026-11-27 en Linux nativo: con `--network host` el loopback SÍ
    se comparte, y traducir a `host.docker.internal` rompe la conexión porque
    el nombre no resuelve sin `--add-host`. Por eso la traducción depende de la
    plataforma y del modo de red.
    """
    parsed = urllib.parse.urlparse(base_url)
    host = (parsed.hostname or "").lower()
    if host not in LOOPBACK_HOSTS:
        return base_url
    # En Linux con --network host el loopback es el del host: traducir a
    # host.docker.internal rompería la conexión (ese nombre no resuelve sin
    # --add-host, y el gateway no acepta tráfico desde la IP del host si el
    # servidor escucha solo en 127.0.0.1).
    if uses_host_network(network):
        return base_url
    netloc = "host.docker.internal"
    if parsed.port:
        netloc += f":{parsed.port}"
    return urllib.parse.urlunparse(parsed._replace(netloc=netloc))


def read_context(model: str, base_url: str) -> int | None:
    """Longitud de contexto REAL del modelo, o None si no se puede saber.

    `/api/ps` solo informa de los modelos cargados; `/api/show` puede declarar
    `num_ctx`. No se asume ningún valor por defecto: es preferible un None
    honesto a un 4096 inventado.
    """
    root = ollama_root(base_url)
    ps = http_json(root + "/api/ps") or {}
    for item in ps.get("models", []):
        names = {item.get("name"), item.get("model")}
        if model in names or any(
            name and name.split(":", maxsplit=1)[0] == model.split(":", maxsplit=1)[0]
            for name in names
        ):
            value = item.get("context_length") or item.get("context")
            if value:
                return int(value)
    show = http_json(root + "/api/show", {"model": model}) or {}
    match = re.search(r"num_ctx\s+(\d+)", show.get("parameters") or "")
    if match:
        return int(match.group(1))
    return None


def preflight_ollama(base_url: str, model: str, network: str = "host") -> bool:
    host = (urllib.parse.urlparse(base_url).hostname or "").lower()
    if host not in LOCAL_HOSTS:
        print(
            f"⚠ base-url no es loopback ({host}). Regla 0: la inferencia debe ser local; "
            "continúa bajo tu responsabilidad.",
            file=sys.stderr,
        )
    container_warning = container_base_url_warning(base_url, network)
    if container_warning:
        print(container_warning, file=sys.stderr)

    models = http_json(base_url.rstrip("/") + "/models")
    if models is None:
        print(f"❌ No se pudo consultar Ollama en {base_url}.", file=sys.stderr)
        print("   Arranca Ollama y comprueba --base-url.", file=sys.stderr)
        return False
    ids = [item.get("id") for item in models.get("data", []) if isinstance(item, dict)]
    if model not in ids:
        print(f"❌ El modelo '{model}' no está disponible en Ollama.", file=sys.stderr)
        if ids:
            print("   Modelos disponibles: " + ", ".join(ids[:20]), file=sys.stderr)
        print(f"   Prueba: ollama pull {model}", file=sys.stderr)
        return False

    # Contexto: si el modelo no está cargado no se puede leer de /api/ps, así
    # que se consulta /api/show. No se asume ningún valor por defecto.
    context = read_context(model, base_url)

    if context is None:
        print(
            "ℹ No se pudo determinar el contexto de Ollama (el modelo no está cargado y "
            "/api/show no lo declara).\n"
            "   No se asume ningún valor: compruébalo con `ollama ps` durante una corrida.",
            file=sys.stderr,
        )
    elif context < 8192:
        print(
            f"⚠ Contexto de Ollama: {context} tokens (< 8192). El agente probablemente pierda "
            "el hilo en repos grandes.\n"
            "   Recomendado: OLLAMA_CONTEXT_LENGTH=16384 y reiniciar Ollama.",
            file=sys.stderr,
        )
    return True


def preflight(instances: list[dict], base_url: str, model: str, network: str = "host") -> bool:
    if not docker_available():
        return False
    if not preflight_ollama(base_url, model, network):
        return False
    missing = [inst for inst in instances if not image_present(image_name(inst))]
    if missing:
        print("❌ Faltan imágenes Docker. Prepáralas con:", file=sys.stderr)
        for inst in missing[:10]:
            print(
                f'  python3 swebench/prepare.py --instance {inst["instance_id"]}', file=sys.stderr
            )
        if len(missing) > 10:
            print(f"  ... y {len(missing) - 10} más", file=sys.stderr)
        return False
    return True


# ---------------------------------------------------------------------------
# Ejecución
# ---------------------------------------------------------------------------


def strip_lai_artifacts(patch: str) -> str:
    """Quita del diff los archivos de estado de lai (`.lai/`).

    lai guarda sesiones y memorias dentro del proyecto; si el agente corre en
    `/testbed`, esos archivos aparecen como no rastreados y `git add -A` los
    mete en el parche. No son parte del arreglo y contaminan la predicción.
    """
    if not patch.strip():
        return patch
    sections: list[str] = []
    current: list[str] = []
    for line in patch.splitlines(keepends=True):
        if line.startswith("diff --git ") and current:
            sections.append("".join(current))
            current = [line]
        else:
            current.append(line)
    if current:
        sections.append("".join(current))
    kept = []
    for section in sections:
        first = section.splitlines()[0] if section.splitlines() else ""
        if first.startswith("diff --git ") and " b/.lai/" in first:
            continue
        kept.append(section)
    return "".join(kept).strip("\r\n")


def extract_patch(stdout: str) -> str:
    """Devuelve el diff capturado entre los marcadores ("" si no hay marcadores).

    Se usa el primer par de marcadores: si el agente (o un test) imprime los
    marcadores otra vez, no se arrastra contenido de más.
    """
    start = stdout.find(DIFF_BEGIN)
    if start == -1:
        return ""
    start += len(DIFF_BEGIN)
    end = stdout.find(DIFF_END, start)
    if end == -1:
        return ""
    # Solo se quitan los saltos de línea que separan el diff de los marcadores.
    # `.strip()` completo borraba el espacio de una línea de contexto vacía
    # (" ") al final del hunk y git rechazaba el parche con
    # "corrupt patch at line N" (medido el 2026-11-27 en astropy-13236).
    return strip_lai_artifacts(stdout[start:end].strip("\r\n"))


def classify_result(stdout: str, stderr: str, rc: int) -> tuple[str, str]:
    """Clasifica el resultado de una ejecución Docker.

    Devuelve ``(estado, motivo)``. Un error de Docker/entorno NO debe convertirse
    en un parche vacío: eso falsearía la tasa de resolución. Por eso se distingue
    ``infra_error`` de ``no_patch`` y de ``timeout``.

    Es una función pura para poder probarla sin Docker.
    """
    combined = (stdout + stderr).lower()
    markers_present = DIFF_BEGIN in stdout and DIFF_END in stdout

    if rc == 124:
        return "timeout", ""
    if rc == 91:
        return "infra_error", "no se pudo copiar el binario lai dentro del contenedor"
    if rc == 90:
        return "infra_error", "/testbed no existe en la imagen"
    # La guarda de la Regla 4 aborta antes de generar ningún parche. Si aparece
    # aquí es que el binario no acepta el endpoint del contenedor: error de
    # configuración, no del modelo.
    if "regla 4" in combined and "no es local" in combined:
        return "infra_error", "el binario lai rechazó el endpoint por la guarda de la Regla 4"
    # Los fallos de enlazado dinámico suelen salir con 127, así que se comprueban
    # antes que el mensaje genérico de rc.
    if not markers_present and (
        "error while loading shared libraries" in combined
        or ("glibc" in combined and ("not found" in combined or "version" in combined))
    ):
        return "infra_error", "el binario lai requiere una glibc más nueva que la de la imagen"
    if "lai: command not found" in (stdout + stderr) or "exec format error" in combined:
        return "infra_error", "el binario lai no se pudo ejecutar dentro del contenedor"
    if rc in (125, 126, 127) and not markers_present:
        return "infra_error", f"docker/entorno devolvió rc={rc}"
    if not markers_present:
        return (
            "infra_error",
            "no aparecieron los marcadores de diff; el contenedor no completó el guion",
        )
    if not extract_patch(stdout):
        return "no_patch", ""
    return "patched", ""


# Firmas de fallo que explican por qué el agente terminó sin parche. El orden
# importa: la primera que coincida gana. Sirven para clasificar sin abrir logs a
# mano (Regla 13: registrar toda la información de la corrida).
EMPTY_REASONS: list[tuple[str, str]] = [
    ("tool_repeat_identical", "edit: 'old_string' y 'new_string' son idénticos"),
    ("tool_already_applied", "YA contiene exactamente ese texto"),
    ("tool_edit_not_found", "el texto no aparece en"),
    ("tool_patch_rejected", "Patch did NOT apply"),
    ("tool_manifest_guard", "es un manifiesto del proyecto"),
    ("tool_path_missing", "no existe. Usa una ruta real"),
    ("loop_stopped", "repite la misma llamada sin avanzar"),
    ("truncated_output", "se truncó al agotar max_tokens"),
    ("finished_without_edit", "Task completed (no tool calls requested)"),
    # Escaladas del bucle `auto`: el modelo leyó pero no aplicó ningún cambio.
    ("explored_without_edit", "Sin cambios tras"),
    ("explored_without_edit", "FINAL WARNING"),
    # Verificación final tras agotar iteraciones sin un parche real.
    ("no_source_change", "Tests failed. Consider running with --verify"),
]


def classify_empty_reason(stdout: str) -> str:
    """Devuelve una etiqueta estable con el motivo dominante de un parche vacío.

    Función pura: recibe la salida del agente y devuelve una de las claves de
    ``EMPTY_REASONS``, ``"no_tool_calls"`` si no hubo ninguna llamada, o
    ``"unclassified"``. No inventa: si no reconoce el patrón lo dice.
    """
    for label, marker in EMPTY_REASONS:
        if marker in stdout:
            return label
    if "Iteration" in stdout and "→" not in stdout:
        return "no_tool_calls"
    return "unclassified"


def validate_env_item(item: str) -> str:
    """Valida `KEY=VALUE` para `docker -e`; evita inyectar opciones sueltas."""
    key, sep, _ = item.partition("=")
    if not sep or not key or not key.replace("_", "").isalnum():
        raise ValueError(f"--env espera KEY=VALUE con clave alfanumérica: {item!r}")
    return item


STOPWORDS = {
    "this", "that", "with", "from", "when", "what", "which", "should", "issue",
    "error", "using", "there", "their", "would", "could", "because", "instead",
    "after", "before", "https", "about", "into", "than", "then",
}

# Ruido típico de stack traces y rutas de entorno. Sin esto, un traceback de
# Windows/Anaconda domina el ranking y el agente edita un fichero genérico
# (medido 2026-12-23 en django-15814). No son términos del contrato del issue.
TRACEBACK_NOISE = {
    "django", "models", "model", "self", "init", "__init__", "line", "file",
    "site", "packages", "envs", "anaconda3", "lib", "py", "manage", "project",
    "users", "management", "commands", "argv", "sys", "study", "django_college",
    "anothermodel", "test_proxy", "true", "false", "none", "_meta",
}


def extract_keywords(problem_statement: str, limit: int = 14) -> list[str]:
    """Términos clave deterministas del issue para la pista de localización.

    Da más peso al título y a identificadores (CamelCase/underscore) y descarta
    ruido de tracebacks/rutas. El objetivo es que `select_related`, `queryset` o
    `proxy` ganen a `self`, `django` o `site-packages`.
    """
    text = problem_statement or ""
    title = text.split("Description", 1)[0]
    title_words = {w.lower() for w in re.findall(r"[A-Za-z_][A-Za-z0-9_]{3,}", title)}
    counts: dict[str, int] = {}
    # Rutas .py explícitas en el issue: señal de localización más fuerte que
    # cualquier palabra suelta. Se ignoran rutas absolutas de site-packages.
    for path in re.findall(r"(?:[A-Za-z0-9_.-]+/)+[A-Za-z0-9_.-]+\.py", text):
        lowered = path.lower()
        if "site-packages" in lowered or lowered.startswith("/"):
            continue
        counts[lowered] = counts.get(lowered, 0) + 20
    tokens = re.findall(r"[A-Za-z_][A-Za-z0-9_]{3,}", text)
    for raw in tokens:
        word = raw.lower()
        if word in STOPWORDS or word in TRACEBACK_NOISE or word.isdigit():
            continue
        weight = 3 if ("_" in raw or any(c.isupper() for c in raw[1:])) else 1
        if word in title_words:
            weight += 5
        counts[word] = counts.get(word, 0) + weight
    ranked = sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))
    return [word for word, _ in ranked[:limit]]


def run_instance(
    instance: dict,
    model: str,
    base_url: str,
    max_iter: int,
    timeout: int,
    platform: str | None,
    network: str,
    profile: str = "full",
    context_window: int | None = None,
    tool_rag: bool = False,
    extra_env: list[str] | None = None,
    edit_hint: bool = False,
    locate_hint: bool = False,
    line_edit: bool = False,
    agentless: bool = False,
    agentless_mode: str = "block",
    planner: str = "hybrid",
    run_name: str | None = None,
    include_test_hint: bool = True,
) -> dict:
    iid = instance["instance_id"]
    image = image_name(instance)
    problem = build_task(
        instance, profile, edit_hint, line_edit, include_test_hint=include_test_hint
    )
    artifact_prefix = artifact_slug(model, run_name)

    # Archivo único por ejecución: evita colisiones entre corridas paralelas.
    problem_dir = LOGS / "problems"
    problem_dir.mkdir(parents=True, exist_ok=True)
    problem_file = problem_dir / f"{artifact_prefix}__{slug(iid)}__{uuid.uuid4().hex[:8]}.txt"
    problem_file.write_text(problem, encoding="utf-8", newline="\n")
    keywords_file = problem_dir / f"{artifact_prefix}__{slug(iid)}__{uuid.uuid4().hex[:8]}.kw.txt"
    if locate_hint or agentless:
        keywords_file.write_text(
            "\n".join(extract_keywords(instance.get("problem_statement", ""))) + "\n",
            encoding="utf-8",
        )

    if agentless:
        runner = (
            "$HARNESS_PY /tmp/lai_agentless.py /testbed /tmp/lai_problem.txt "
            f"/tmp/lai_keywords.txt {shlex.quote(model)} "
            f"{shlex.quote(container_base_url(base_url, network))} "
            f"{shlex.quote(agentless_mode)} 2>&1; "
        )
    else:
        prompt_path = "/tmp/lai_prompt.txt" if locate_hint else "/tmp/lai_problem.txt"
        runner = (
            f"lai --model {shlex.quote(model)} "
            f"--base-url {shlex.quote(container_base_url(base_url, network))} "
            f'auto "$(cat {prompt_path})" --max-iterations {int(max_iter)} '
            f"--profile {shlex.quote(profile)} "
            f"--planner {shlex.quote(planner)} "
            f"{'--tool-rag' if tool_rag else ''} 2>&1; "
        )
    # `bubblewrap` no viene en las imagenes oficiales de SWE-bench. Sin el, el
    # agente que pide `sandbox: true` en run_command recibe un error y pierde
    # iteraciones (medido 2026-12-21: "sandbox solicitado pero no disponible").
    # Se instala al arrancar si el usuario lo pide; requiere red.
    install_bwrap = os.environ.get("LAI_SWEBENCH_INSTALL_BWRAP", "1") not in (
        "0",
        "false",
        "no",
        "off",
    )
    bwrap_step = (
        "command -v bwrap >/dev/null 2>&1 || "
        "(apt-get update -qq >/dev/null 2>&1 && "
        "apt-get install -y -qq bubblewrap >/dev/null 2>&1) || true; "
        if install_bwrap
        else ""
    )
    inner = (
        "set -uo pipefail; "
        + bwrap_step
        + "cp /tmp/lai_bin/lai /usr/local/bin/lai && chmod +x /usr/local/bin/lai || exit 91; "
        "cd /testbed || exit 90; "
        "git checkout -- . 2>/dev/null || true; git clean -fdq 2>/dev/null || true; "
        + base_commit_command()
        + "; "
        # El arnés (agentless_repair/t5_locator) usa f-strings: requieren >=3.6.
        # En imagenes de proyectos antiguos `python3` del login shell resuelve al
        # entorno del proyecto (medido 2026-12-30: django-10097 -> Python 3.5.6
        # conda/testbed) y el import revienta con SyntaxError, dejando la instancia
        # sin parche. Se elige el primer interprete >=3.6 disponible; si no lo hay,
        # se deja constancia en el log en vez de fallar en silencio.
        + (
            "HARNESS_PY=''; for p in python3 /usr/bin/python3 /usr/local/bin/python3; do "
            "if command -v \"$p\" >/dev/null 2>&1 && "
            "\"$p\" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 6) else 1)' 2>/dev/null; then "
            "HARNESS_PY=$(command -v \"$p\"); break; fi; done; "
            "if [ -z \"$HARNESS_PY\" ]; then HARNESS_PY=python3; echo HARNESS_PY_FALLBACK_TO_PROJECT_ENV; fi; "
        )
        + (
            "cp /tmp/lai_problem.txt /tmp/lai_prompt.txt; "
            "$HARNESS_PY /tmp/locate_hint.py /testbed /tmp/lai_keywords.txt >> /tmp/lai_prompt.txt "
            "2>/dev/null || true; "
            if locate_hint
            else ""
        )
        + runner
        + "LAI_RC=$?; "
        "mkdir -p .git/info 2>/dev/null || true; "
        "grep -qxF '.lai/' .git/info/exclude 2>/dev/null || echo '.lai/' >> .git/info/exclude; "
        "echo LAI_GIT_STATUS_BEGIN; git status --short 2>&1 | head -20; echo LAI_GIT_STATUS_END; "
        "git add -A 2>/dev/null || true; "
        f"echo {DIFF_BEGIN}; {patch_diff_command()}; echo {DIFF_END}; "
        f'echo "{AGENT_RC}=$LAI_RC"; exit 0'
    )
    container = f"lai-run-{slug(model)[:20]}-{slug(iid)[:28]}-{uuid.uuid4().hex[:6]}"
    cmd = ["docker", "run", "--rm", "--name", container]
    if platform:
        cmd += ["--platform", platform]
    cmd += [
        "--network",
        network,
    ]
    if not uses_host_network(network):
        # Docker >= 20.10 resuelve este alias en Linux; en Docker Desktop ya
        # existe de serie. Declararlo explícitamente no rompe ninguno de los dos.
        cmd += ["--add-host", "host.docker.internal:host-gateway"]
    if context_window:
        # Presupuesto de contexto del agente dentro del contenedor.
        cmd += ["-e", f"LAI_CONTEXT_WINDOW={int(context_window)}"]
    # En SWE la verificación oficial la hace `evaluate.py` con el script del
    # dataset. El bucle de tests de `auto` correría la suite completa del repo
    # (matplotlib/django: minutos) y puede agotar el timeout del agente.
    cmd += ["-e", "LAI_AUTO_TESTS=0"]
    # Variables extra declaradas por el llamador (p. ej. read-before-edit).
    for item in extra_env or []:
        cmd += ["-e", validate_env_item(item)]
    scoped = oracle_test_command(instance, include_test_hint)
    if scoped:
        # Señal acotada: el agente puede comprobar SOLO los tests del issue.
        # Solo se inyecta si el protocolo permite la pista; en P3 válido los
        # nombres FAIL_TO_PASS/PASS_TO_PASS son oráculo oculto y no se exponen.
        cmd += ["-e", f"LAI_TEST_CMD={scoped}"]
    cmd += [
        "--mount",
        # as_posix(): Docker Desktop no acepta bien las barras invertidas en
        # --mount type=bind,source=...
        # El destino es un ARCHIVO dentro de /tmp: si se monta sobre el
        # directorio, `cp` falla con "Not a directory".
        f"type=bind,source={LAI_BIN.resolve().as_posix()},target=/tmp/lai_bin/lai,readonly",
        "--mount",
        f"type=bind,source={problem_file.resolve().as_posix()},target=/tmp/lai_problem.txt,readonly",
        *(
            [
                "--mount",
                f"type=bind,source={(Path(__file__).resolve().parent / 'locate_hint.py').as_posix()},"
                "target=/tmp/locate_hint.py,readonly",
                "--mount",
                f"type=bind,source={(Path(__file__).resolve().parent / 'agentless_repair.py').as_posix()},"
                "target=/tmp/lai_agentless.py,readonly",
                "--mount",
                f"type=bind,source={(Path(__file__).resolve().parent / 't5_locator.py').as_posix()},"
                "target=/tmp/t5_locator.py,readonly",
                "--mount",
                f"type=bind,source={keywords_file.resolve().as_posix()},"
                "target=/tmp/lai_keywords.txt,readonly",
            ]
            if (locate_hint or agentless)
            else []
        ),
        image,
        "bash",
        "-lc",
        inner,
    ]

    started = time.time()
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
        )
        stdout, stderr, rc = proc.stdout or "", proc.stderr or "", proc.returncode
    except subprocess.TimeoutExpired as exc:
        stdout = exc.stdout or ""
        stderr = exc.stderr or ""
        if isinstance(stdout, bytes):
            stdout = stdout.decode("utf-8", errors="replace")
        if isinstance(stderr, bytes):
            stderr = stderr.decode("utf-8", errors="replace")
        stderr += f"\nTIMEOUT after {timeout}s"
        rc = 124
        try:
            run(["docker", "rm", "-f", container], timeout=30)
        except (FileNotFoundError, subprocess.TimeoutExpired):
            pass
    except FileNotFoundError:
        stdout, stderr, rc = "", "docker no encontrado", 127
    duration = time.time() - started

    patch = extract_patch(stdout)

    agent_rc = None
    match = re.search(rf"^{re.escape(AGENT_RC)}=(-?\d+)$", stdout, re.M)
    if match:
        agent_rc = int(match.group(1))

    log_dir = LOGS / artifact_prefix
    log_dir.mkdir(parents=True, exist_ok=True)
    log_path = log_dir / f"{slug(iid)}.log"
    log_path.write_text(
        f"# instance: {iid}\n# model: {model}\n# image: {image}\n# rc: {rc}\n"
        f"# agent_rc: {agent_rc}\n# duration_s: {duration:.1f}\n"
        f"\n===== STDOUT =====\n{stdout}\n\n===== STDERR =====\n{stderr}\n",
        encoding="utf-8",
    )

    # Clasificación. Un error de Docker/entorno no debe convertirse en un
    # parche vacío: eso falsearía la tasa de resolución.
    status, infra_error = classify_result(stdout, stderr, rc)

    # Contexto REAL usado. Se consulta después de la corrida porque /api/ps solo
    # informa de modelos ya cargados. Regla 11: sin este dato la medición no es
    # reproducible.
    context = read_context(model, base_url)

    return {
        "instance_id": iid,
        "status": status,
        "rc": rc,
        "agent_rc": agent_rc,
        "duration_s": round(duration, 1),
        "patch": patch,
        "patch_bytes": len(patch),
        "infra_error": infra_error,
        "context_length": context,
        "log": str(log_path.relative_to(DATA_DIR)),
        # Salida completa del agente: permite clasificar el motivo del parche
        # vacío sin releer el log desde disco.
        "stdout": stdout,
    }


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def backfill_empty_reasons(model: str) -> dict[str, int]:
    """Rellena `empty_reason` en el meta leyendo los logs ya guardados.

    Las corridas anteriores a la clasificación automática no tienen el campo.
    Como el log completo está en disco, se puede reconstruir sin volver a
    ejecutar el agente. Devuelve el conteo por motivo.
    """
    model_slug = slug(model)
    meta_path = PREDICTIONS / f"{model_slug}.meta.json"
    if not meta_path.exists():
        print(f"No existe {meta_path}", file=sys.stderr)
        return {}
    meta = json.loads(meta_path.read_text(encoding="utf-8"))
    counts: dict[str, int] = {}
    updated = 0
    for row in meta.values():
        if not isinstance(row, dict):
            continue
        if row.get("status") not in ("no_patch", "timeout"):
            continue
        if row.get("empty_reason"):
            counts[row["empty_reason"]] = counts.get(row["empty_reason"], 0) + 1
            continue
        log = DATA_DIR / (row.get("log") or "")
        if not log.exists():
            continue
        reason = classify_empty_reason(log.read_text(encoding="utf-8", errors="replace"))
        row["empty_reason"] = reason
        counts[reason] = counts.get(reason, 0) + 1
        updated += 1
    meta_path.write_text(json.dumps(meta, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"empty_reason rellenado en {updated} instancias de {model}")
    for reason, count in sorted(counts.items(), key=lambda item: -item[1]):
        print(f"  {count:>3}  {reason}")
    return counts


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--limit", type=int, default=0, help="Máximo de instancias nuevas")
    parser.add_argument(
        "--instance", action="append", default=None, help="Solo esta instancia (repetible)"
    )
    parser.add_argument("--model", default="qwen3-coder-opt:latest", help="Modelo local (ollama)")
    parser.add_argument(
        "--run-name",
        default=None,
        help="Nombre aislado de corrida/brazo para predicciones, meta y logs (evita colisiones)",
    )
    parser.add_argument(
        "--no-oracle-hints",
        action="store_true",
        help="No exponer nombres FAIL_TO_PASS ni inyectar LAI_TEST_CMD (protocolo SWE válido)",
    )
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--max-iterations", type=int, default=10)
    parser.add_argument("--timeout", type=int, default=1800, help="Timeout por instancia (s)")
    parser.add_argument(
        "--profile",
        default="full",
        choices=["full", "bash"],
        help="Perfil de herramientas del agente (bash = una sola herramienta)",
    )
    parser.add_argument("--scaffolding-version", help="Versión del andamiaje del agente (ej: 'lai-auto-v1.2')")
    parser.add_argument("--edit-hint", action="store_true",
                        help="Scaffold v2: guía para recuperarse de edit_not_found (replace_lines/write_file)")
    parser.add_argument("--locate-hint", action="store_true",
                        help="Pista determinista de localización (archivos candidatos por palabras clave del issue)")
    parser.add_argument("--line-edit", action="store_true",
                        help="Preferir replace_lines con números de línea (modelos pequeños que fallan edit exacto)")
    parser.add_argument(
        "--planner",
        choices=["deterministic", "hybrid", "llm"],
        default="hybrid",
        help="Planner de `lai auto`: deterministic evita la fase de planificación LLM",
    )
    parser.add_argument("--agentless", action="store_true",
                        help="Modo Agentless: localizar bloque y pedir bloque corregido completo (sin tool calls)")
    parser.add_argument("--agentless-mode", choices=["block", "diff", "lines", "edits", "edits_multi", "bash_agent", "hint_search", "t5_focus"], default="block",
                        help="Agentless: bloque completo o diff unificado")
    parser.add_argument(
        "--context-window",
        type=int,
        default=0,
        help="Ventana de contexto del modelo en tokens (0 = la del binario)",
    )
    parser.add_argument(
        "--tool-rag",
        action="store_true",
        help="Enable Tool RAG + Active Inference for tool selection (REQ-051, REQ-054, REQ-055)"
    )
    parser.add_argument("--platform", default=None, help="Plataforma Docker, p. ej. linux/amd64")
    parser.add_argument("--network", default="host", help="Red del contenedor (host para Ollama)")
    parser.add_argument(
        "--skip-preflight", action="store_true", help="No comprobar Docker/Ollama/imágenes"
    )
    parser.add_argument(
        "--keep-going", action="store_true", help="Continuar tras un error de infraestructura"
    )
    parser.add_argument(
        "--env",
        action="append",
        default=[],
        metavar="KEY=VALUE",
        help="Variable de entorno extra para el agente dentro del contenedor (repetible)",
    )
    parser.add_argument("--force", action="store_true", help="Repetir aunque ya haya predicción")
    parser.add_argument(
        "--backfill-reasons",
        action="store_true",
        help="Solo rellenar empty_reason en el meta desde los logs ya guardados",
    )
    args = parser.parse_args()

    if not LAI_BIN.exists():
        print(f"Falta {LAI_BIN}. Ejecuta antes build_lai_for_swebench.sh", file=sys.stderr)
        return 2
    if args.backfill_reasons:
        backfill_empty_reasons(args.model)
        return 0

    if not INSTANCES.exists():
        print(f"Falta {INSTANCES}. Ejecuta antes fetch_dataset.py --force", file=sys.stderr)
        return 2

    LOGS.mkdir(parents=True, exist_ok=True)
    PREDICTIONS.mkdir(parents=True, exist_ok=True)
    model_slug = slug(args.model)
    artifact_prefix = artifact_slug(args.model, args.run_name)
    pred_path = PREDICTIONS / f"{artifact_prefix}.jsonl"
    meta_path = PREDICTIONS / f"{artifact_prefix}.meta.json"
    config_path = PREDICTIONS / f"{artifact_prefix}.config.json"
    include_test_hint = not args.no_oracle_hints
    run_config = {
        "model": args.model,
        "run_name": args.run_name or model_slug,
        "artifact_prefix": artifact_prefix,
        "binary": str(LAI_BIN.resolve()),
        "binary_sha256": file_sha256(LAI_BIN),
        "oracle_hints": include_test_hint,
        "base_url": args.base_url,
        "max_iterations": args.max_iterations,
        "timeout": args.timeout,
        "profile": args.profile,
        "planner": args.planner,
        "agentless": args.agentless,
        "agentless_mode": args.agentless_mode if args.agentless else None,
        "edit_hint": args.edit_hint,
        "locate_hint": args.locate_hint,
        "line_edit": args.line_edit,
        "tool_rag": args.tool_rag,
        "context_window": args.context_window or None,
        "platform": args.platform,
        "network": args.network,
        "scaffolding_version": args.scaffolding_version,
        "extra_env": list(args.env),
        "created_at": datetime.now(timezone.utc).isoformat(),
    }
    config_path.write_text(
        json.dumps(run_config, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    done: dict[str, dict] = {}
    if pred_path.exists():
        for row in load_jsonl(pred_path):
            if row.get("instance_id"):
                done[row["instance_id"]] = row

    meta: dict[str, dict] = {}
    if meta_path.exists():
        try:
            meta = json.loads(meta_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            meta = {}

    instances = load_jsonl(INSTANCES)
    state = load_state()
    entries = state.setdefault("instances", {})

    if args.instance:
        wanted = []
        for value in args.instance:
            wanted.extend(part.strip() for part in value.split(",") if part.strip())
        by_id = {inst["instance_id"]: inst for inst in instances}
        missing = [iid for iid in wanted if iid not in by_id]
        if missing:
            print(f'Instancia no encontrada: {", ".join(missing)}', file=sys.stderr)
            return 2
        instances = [by_id[iid] for iid in wanted]

    pending: list[dict] = []
    for instance in instances:
        iid = instance["instance_id"]
        if iid in done and not args.force:
            continue
        if args.limit and len(pending) >= args.limit:
            break
        pending.append(instance)

    if not pending:
        print("No hay instancias pendientes para este modelo.")
    elif not args.skip_preflight:
        # Solo comprobamos las imágenes que realmente se van a usar.
        if not preflight(pending, args.base_url, args.model, args.network):
            print("Usa --skip-preflight para saltarte estas comprobaciones.", file=sys.stderr)
            return 2

    # Copia de seguridad antes de reescribir: un relanzamiento con --force puede
    # producir un parche vacío (servidor caído, timeout) y borrar el anterior.
    # Sin esto se pierde trabajo ya medido y el archivo deja de ser reproducible.
    if pending and pred_path.exists():
        archive = DATA_DIR / "archive"
        archive.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        backup = archive / f"{artifact_prefix}-{stamp}.jsonl"
        backup.write_bytes(pred_path.read_bytes())
        print(f"   copia previa: {backup.relative_to(ROOT)}")

    ran = 0
    infra_failed = False
    for instance in pending:
        iid = instance["instance_id"]
        print(f"🤖 {iid}  ({args.model})")
        previous = done.get(iid)
        if args.force:
            done.pop(iid, None)

        result = run_instance(
            instance,
            args.model,
            args.base_url,
            args.max_iterations,
            args.timeout,
            args.platform,
            args.network,
            args.profile,
            args.context_window or None,
            args.tool_rag,
            args.env,
            edit_hint=args.edit_hint,
            locate_hint=args.locate_hint,
            line_edit=args.line_edit,
            agentless=args.agentless,
            agentless_mode=args.agentless_mode,
            planner=args.planner,
            run_name=args.run_name,
            include_test_hint=include_test_hint,
        )
        ran += 1

        print(
            f'   {result["status"]:11s} rc={result["rc"]:<4d} agent_rc={str(result["agent_rc"]):<4s} '
            f'{result["duration_s"]:7.1f}s  patch={result["patch_bytes"]}B'
        )
        if result["infra_error"]:
            print(f'   ⚠ {result["infra_error"]}')

        if result["status"] == "infra_error":
            infra_failed = True
            meta[iid] = {
                "status": result["status"],
                "rc": result["rc"],
                "agent_rc": result["agent_rc"],
                "duration_s": result["duration_s"],
                "patch_bytes": 0,
                "error": result["infra_error"],
                "model": args.model,
                "context_length": result.get("context_length"),
                "at": datetime.now(timezone.utc).isoformat(),
                "log": result["log"],
            }
        else:
            # timeout, no_patch y patched producen una predicción (posiblemente vacía).
            done[iid] = {
                "instance_id": iid,
                "model_name_or_path": args.model,
                "model_patch": result["patch"],
            }
            meta[iid] = {
                "status": result["status"],
                "rc": result["rc"],
                "agent_rc": result["agent_rc"],
                "duration_s": result["duration_s"],
                "patch_bytes": result["patch_bytes"],
                "model": args.model,
                "context_length": result.get("context_length"),
                "at": datetime.now(timezone.utc).isoformat(),
                "log": result["log"],
            }
            # Motivo del parche vacío, clasificado de la salida del agente.
            if result["status"] in ("no_patch", "timeout"):
                meta[iid]["empty_reason"] = classify_empty_reason(result.get("stdout", ""))

        # Aviso explícito si se pierde un parche que antes existía.
        if (
            previous
            and (previous.get("model_patch") or "").strip()
            and not (result["patch"] or "").strip()
        ):
            print(
                "   ⚠ esta corrida no produjo parche y la anterior sí; "
                "el anterior queda en la copia de seguridad de data/archive/",
                file=sys.stderr,
            )

        with pred_path.open("w", encoding="utf-8", newline="\n") as fh:
            for row in done.values():
                fh.write(json.dumps(row, ensure_ascii=False) + "\n")
        save_meta(meta_path, meta)

        entry = entries.setdefault(iid, {})
        entry["eval"] = meta[iid]
        save_state(state)

        if infra_failed and not args.keep_going:
            print(
                "❌ Error de infraestructura; deteniendo. Usa --keep-going para continuar.",
                file=sys.stderr,
            )
            break

    # Resumen acotado a ESTA corrida: solo las instancias ejecutadas ahora.
    # Antes recorría todo `meta`, así que una corrida de 8 podía imprimir
    # "patched 15 / no_patch 20" de corridas anteriores (medido 2026-12-18 con
    # qwen3:1.7b), lo que confunde el reporte y la lectura del resultado.
    run_ids = {inst["instance_id"] for inst in pending}
    counts: dict[str, int] = {}
    for iid in run_ids:
        row = meta.get(iid, {})
        if row.get("model") == args.model:
            status = row.get("status", "unknown")
            counts[status] = counts.get(status, 0) + 1

    print()
    print("Resumen de esta corrida:")
    for status, count in sorted(counts.items()):
        print(f"  {status:11s} {count}")
    print(f"  metadatos: {meta_path}")

    written = sum(count for status, count in counts.items() if status != "infra_error")
    if written:
        print(f"  predicciones escritas: {written}  ({pred_path})")
        print()
        print("Siguiente etapa: python3 swebench/evaluate.py --predictions", pred_path)
    else:
        print()
        print(
            "No se escribió ninguna predicción: todos los intentos fallaron por "
            "infraestructura. Revisa los logs antes de gastar otra corrida.",
            file=sys.stderr,
        )
    return 1 if infra_failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
