#!/usr/bin/env python3
"""Verificador determinista de las metarreglas de lai.

# REQ-003: comprueba que cada requisito aprobado tenga una referencia real en
#           código, configuración o agentes, y que no se cite un REQ deprecado.
# REQ-006: verifica los artefactos de gobernanza, el ruleset P0/P1, los
#           guardarraíles de OpenCode, las lecciones, el ADR y el checklist.

Uso:
    python scripts/check_metarules.py
    python3 scripts/check_metarules.py

Sale con código 1 si falta un artefacto, una regla, una referencia o si
encuentra un secreto de alta señal, un placeholder o un error silencioso en
código de producción. No modifica nada.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent

P0_COUNT = 20
P1_COUNT = 38
CHECKLIST_ITEMS = 17
MIN_LESSONS = 3

# Regla 35: ancla de referencia para calibrar umbrales de exigencia.
REFERENCE_ANCHOR_DOC = "DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md"
REFERENCE_PROVIDER = "provider/refuseless"
REFERENCE_MODEL = "deepseek-v4.1-flash-fast"
REFERENCE_ANCHOR_DATE = "2026-12-24"

REQUIRED_FILES = [
    "DOCS/REGLAS_METAPROYECTOS.md",
    "CHECKLIST_ENTREGA.md",
    "opencode.json",
    ".opencode/agents/security-auditor.md",
    ".opencode/agents/code-reviewer.md",
    ".docs/requirements/README.md",
    ".docs/requirements/PLANTILLA.md",
    ".docs/requirements/REQ-001-soberania-local.md",
    ".docs/requirements/REQ-002-auto-tool-calling.md",
    ".docs/requirements/REQ-003-trazabilidad-requisitos.md",
    ".docs/requirements/REQ-004-guardarrailes-deterministas.md",
    ".docs/requirements/REQ-005-revision-solo-lectura.md",
    ".docs/requirements/REQ-006-verificacion-metarreglas.md",
    ".docs/knowledge/README.md",
    ".docs/knowledge/arquitectura.md",
    ".docs/knowledge/reglas.md",
    ".docs/lessons/2026.yaml",
    ".docs/requirements/REQ-054-tablero-autonomia.md",
    "DOCS/decisions/README.md",
    "DOCS/decisions/ADR-0002-adopcion-metarreglas.md",
    "DOCS/CAMBIOS_2026-12-03_METARREGLAS.md",
    "DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md",
    "DOCS/AVANCES.md",
    "DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md",
    "DOCS/CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md",
    "scripts/check_autonomy_scores.py",
    REFERENCE_ANCHOR_DOC,
]

ALLOWED_ACTIONS = {
    "read",
    "edit",
    "glob",
    "grep",
    "shell",
    "subagent",
    "skill",
    "question",
    "webfetch",
    "websearch",
    "generate_image",
    "external_directory",
    "execute",
}

ALLOWED_EFFECTS = {"allow", "deny", "ask"}

REQ_STATES = {"Borrador", "Aprobado", "Implementado", "Deprecado"}
REQ_PRIORITIES = {"P0", "P1", "P2"}

SECRET_PATTERNS = [
    re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----"),
    re.compile(r"\bAKIA[0-9A-Z]{16}\b"),
    re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b"),
    re.compile(r"\bsk-[A-Za-z0-9]{32,}\b"),
    re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b"),
    re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b"),
]

SKIP_DIRS = {
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".mypy_cache",
    ".pytest_cache",
    ".docs/.storage",
    "benchmarks/harness_compare/runs",
}

TEXT_SUFFIXES = {
    ".py",
    ".rs",
    ".go",
    ".md",
    ".json",
    ".jsonc",
    ".yaml",
    ".yml",
    ".toml",
    ".txt",
    ".sh",
    ".ps1",
    ".cfg",
    ".ini",
    ".env",
    "Makefile",
    ".gitignore",
    ".pre-commit-config.yaml",
}

errors: list[str] = []
checks = 0


def configure_stdout() -> None:
    """Evita UnicodeEncodeError en consolas Windows antiguas."""
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, OSError):
        # reconfigure no existe en Python <3.7 o falla en consolas antiguas
        pass


def ok(message: str) -> None:
    global checks
    checks += 1
    print(f"[OK]   {message}")


def fail(message: str) -> None:
    global checks
    checks += 1
    errors.append(message)
    print(f"[FAIL] {message}")


def warn(message: str) -> None:
    print(f"[WARN] {message}")


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def relative(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def require_file(rel: str) -> Path | None:
    path = ROOT / rel
    if not path.is_file():
        fail(f"Falta el artefacto obligatorio: {rel}")
        return None
    ok(f"Existe {rel}")
    return path


def parse_frontmatter(text: str) -> tuple[dict[str, Any], str]:
    """Extrae el frontmatter YAML simple de un Markdown.

    Usa PyYAML si está disponible; si no, un parser mínimo para los campos
    planos y listas de mapas que usan los agentes y los REQ.
    """
    match = re.match(r"\A---\s*\n(.*?)\n---\s*\n(.*)\Z", text, re.DOTALL)
    if not match:
        return {}, text
    raw, body = match.group(1), match.group(2)
    try:
        import yaml  # type: ignore

        data = yaml.safe_load(raw)
        return (data if isinstance(data, dict) else {}), body
    except Exception:
        return _parse_frontmatter_fallback(raw), body


def _parse_frontmatter_fallback(raw: str) -> dict[str, Any]:
    data: dict[str, Any] = {}
    current_list: list[dict[str, str]] | None = None
    current_item: dict[str, str] | None = None

    for line in raw.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        stripped = line.strip()
        if stripped.startswith("- "):
            if current_list is None:
                current_list = []
            current_item = {}
            current_list.append(current_item)
            stripped = stripped[2:].strip()
        if ":" not in stripped:
            continue
        key, value = stripped.split(":", 1)
        key = key.strip()
        value = value.strip().strip("\"'")
        if current_item is not None and key not in {"action"}:
            current_item[key] = value
        elif current_item is not None and key == "action":
            current_item[key] = value
        elif value:
            data[key] = value
            current_list = None
            current_item = None
        else:
            data[key] = []
            current_list = data[key]
            current_item = None
    return data


def load_lessons(path: Path) -> list[dict[str, Any]]:
    text = read_text(path)
    try:
        import yaml  # type: ignore

        data = yaml.safe_load(text)
        return data if isinstance(data, list) else []
    except Exception:
        # Fallback mínimo para el esquema de lecciones de lai.
        lessons: list[dict[str, Any]] = []
        current: dict[str, Any] | None = None
        pending_key: str | None = None
        for line in text.splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            if line.startswith("- id:"):
                current = {"id": line.split(":", 1)[1].strip()}
                lessons.append(current)
                pending_key = None
                continue
            if current is None:
                continue
            if line.startswith("  ") and not line.startswith("    "):
                key, _, value = line.strip().partition(":")
                value = value.strip()
                if value in {">-", ">", "|", "|-"}:
                    pending_key = key
                    current[key] = ""
                elif value:
                    current[key] = value
                    pending_key = None
            elif line.startswith("    ") and pending_key:
                current[pending_key] = (current[pending_key] + " " + line.strip()).strip()
        return lessons


def _git_names(args: list[str]) -> set[Path]:
    try:
        result = subprocess.run(
            ["git", "--no-optional-locks", *args],
            cwd=ROOT,
            capture_output=True,
            check=False,
        )
        if result.returncode == 0:
            names = [n for n in result.stdout.decode("utf-8", "replace").split("\0") if n]
            return {(ROOT / n).resolve() for n in names}
    except (OSError, subprocess.SubprocessError):
        # git no disponible o error de subprocess
        pass
    return set()


def git_files() -> list[Path]:
    tracked = _git_names(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
    if tracked:
        return [path for path in tracked if path.is_file()]
    return [p for p in ROOT.rglob("*") if p.is_file()]


def changed_files() -> set[Path]:
    """Archivos modificados, preparados o nuevos respecto de HEAD."""
    changed = _git_names(["diff", "--name-only", "-z", "HEAD"])
    changed |= _git_names(["ls-files", "-z", "--others", "--exclude-standard"])
    return changed


def production_targets(only_changed: bool = False) -> list[Path]:
    # Rust es la implementación principal. El CLI Python (lai.py, lai_tools.py,
    # lai_automode.py) está en modo mantenimiento y tiene deuda preexistente.
    # Solo escaneamos código nuevo/primario: Rust + scripts de verificación nuevos.
    targets = list((ROOT / "lai_rust" / "src").rglob("*.rs"))
    targets += [
        ROOT / "scripts" / "check_metarules.py",
        ROOT / "scripts" / "check_autonomy_scores.py",
    ]
    targets = [path for path in targets if path.is_file()]
    if only_changed:
        changed = changed_files()
        targets = [path for path in targets if path.resolve() in changed]
    return targets


def is_skipped(path: Path) -> bool:
    rel = relative(path)
    return any(rel == skip or rel.startswith(skip + "/") for skip in SKIP_DIRS)


def is_text(path: Path) -> bool:
    if path.suffix.lower() in TEXT_SUFFIXES or path.name in TEXT_SUFFIXES:
        return True
    return False


def scan_secrets(files: list[Path]) -> None:
    hits: list[str] = []
    for path in files:
        if is_skipped(path) or not is_text(path):
            continue
        try:
            if path.stat().st_size > 1_000_000:
                continue
            text = read_text(path)
        except OSError:
            continue
        if "\x00" in text:
            continue
        for pattern in SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(f"{relative(path)} ({pattern.pattern})")
                break
    if hits:
        for hit in hits:
            fail(f"Posible secreto de alta señal: {hit}")
    else:
        ok("Sin secretos de alta señal en archivos versionados/no ignorados")


def scan_placeholders() -> None:
    targets = production_targets(only_changed=True)
    hits: list[str] = []
    for path in targets:
        for number, line in enumerate(read_text(path).splitlines(), 1):
            if re.search(r"\b(?:TODO|FIXME):", line):
                hits.append(f"{relative(path)}:{number}")
    if hits:
        for hit in hits:
            fail(f"Placeholder TODO/FIXME en producción cambiada: {hit}")
    else:
        ok("Sin placeholders TODO/FIXME en código de producción cambiado")


def scan_silent_errors() -> None:
    patterns = [
        re.compile(r"except\s*:\s*pass"),
        re.compile(r"except\s+Exception\s*:\s*pass"),
        re.compile(r"catch\s*\{\s*\}"),
    ]
    hits: list[str] = []
    for path in production_targets(only_changed=True):
        text = read_text(path)
        for pattern in patterns:
            for match in pattern.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                hits.append(f"{relative(path)}:{line}")
    if hits:
        for hit in hits:
            fail(f"Posible error silencioso en producción cambiada: {hit}")
    else:
        ok("Sin errores silenciosos evidentes en producción cambiada")

    # Los archivos legacy no se tocan en esta auditoría, pero se reportan para
    # no ocultar deuda preexistente (P0.1/P1.6).
    legacy: list[str] = []
    for path in production_targets(only_changed=False):
        if path.resolve() in changed_files():
            continue
        text = read_text(path)
        for pattern in patterns:
            for match in pattern.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                legacy.append(f"{relative(path)}:{line}")
    if legacy:
        warn(f"Deuda legacy preexistente (no introducida aquí): {', '.join(legacy)}")


def check_rules_doc(path: Path) -> None:
    text = read_text(path)
    p0 = re.findall(r"(?m)^### P0\.\d+\b", text)
    p1 = re.findall(r"(?m)^### P1\.\d+[a-z]?\b", text)
    if len(p0) == P0_COUNT:
        ok(f"{P0_COUNT} reglas P0 presentes")
    else:
        fail(f"Se esperaban {P0_COUNT} reglas P0 y hay {len(p0)}")
    if len(p1) == P1_COUNT:
        ok(f"{P1_COUNT} reglas P1 presentes")
    else:
        fail(f"Se esperaban {P1_COUNT} reglas P1 y hay {len(p1)}")
    for needle in ("P0.18", "P0.19", "P0.20", "P1.21b", "CC BY-SA 4.0"):
        if needle in text:
            ok(f"Reglas contienen {needle}")
        else:
            fail(f"Falta {needle} en DOCS/REGLAS_METAPROYECTOS.md")


def check_checklist(path: Path) -> None:
    text = read_text(path)
    sections = re.findall(r"(?m)^## (\d+)\.", text)
    if len(sections) == CHECKLIST_ITEMS:
        ok(f"Checklist con {CHECKLIST_ITEMS} secciones")
    else:
        fail(f"Se esperaban {CHECKLIST_ITEMS} secciones y hay {len(sections)}")
    for needle in ("P0.1", "P0.18", "P1.33", "Assisted-by"):
        if needle in text:
            ok(f"Checklist contiene {needle}")
        else:
            fail(f"Falta {needle} en CHECKLIST_ENTREGA.md")


def check_opencode(path: Path) -> None:
    try:
        data = json.loads(read_text(path))
    except json.JSONDecodeError as exc:
        fail(f"opencode.json no es JSON válido: {exc}")
        return
    if data.get("$schema") == "https://opencode.ai/config.json":
        ok("opencode.json declara el schema V2")
    else:
        fail("opencode.json no declara $schema de OpenCode V2")
    instructions = data.get("instructions")
    if isinstance(instructions, list) and "DOCS/REGLAS_METAPROYECTOS.md" in instructions and "CHECKLIST_ENTREGA.md" in instructions:
        ok("opencode.json carga reglas y checklist como instructions")
    else:
        fail("opencode.json no carga DOCS/REGLAS_METAPROYECTOS.md y CHECKLIST_ENTREGA.md")
    permissions = data.get("permissions")
    if not isinstance(permissions, list) or not permissions:
        fail("opencode.json no tiene un array permissions no vacío")
        return
    valid = True
    for index, rule in enumerate(permissions):
        if not isinstance(rule, dict):
            fail(f"permissions[{index}] no es un objeto")
            valid = False
            continue
        if set(rule) != {"action", "resource", "effect"}:
            fail(f"permissions[{index}] debe tener action/resource/effect")
            valid = False
        if rule.get("action") not in ALLOWED_ACTIONS:
            fail(f"permissions[{index}] action inválida: {rule.get('action')}")
            valid = False
        if rule.get("effect") not in ALLOWED_EFFECTS:
            fail(f"permissions[{index}] effect inválido: {rule.get('effect')}")
            valid = False
    if valid:
        ok(f"{len(permissions)} reglas de permisos con forma V2 válida")

    def has(action: str, effect: str, resource: str) -> bool:
        return any(
            r.get("action") == action
            and r.get("effect") == effect
            and r.get("resource") == resource
            for r in permissions
        )

    for action, effect, resource in (
        ("shell", "ask", "*"),
        ("shell", "deny", "rm *"),
        ("shell", "deny", "git reset --hard*"),
        ("shell", "deny", "sudo *"),
        ("external_directory", "ask", "*"),
        ("webfetch", "ask", "*"),
        ("websearch", "ask", "*"),
    ):
        if has(action, effect, resource):
            ok(f"Permiso {action} {resource} -> {effect}")
        else:
            fail(f"Falta permiso {action} {resource} -> {effect}")

    def has_deny_containing(action: str, fragment: str) -> bool:
        return any(
            r.get("action") == action
            and r.get("effect") == "deny"
            and fragment in str(r.get("resource", ""))
            for r in permissions
        )

    for fragment in (".env", ".ssh", "id_rsa", ".pem"):
        if has_deny_containing("read", fragment):
            ok(f"Lectura denegada para {fragment}")
        else:
            fail(f"Falta deny de lectura para {fragment}")


def check_agent(path: Path) -> None:
    text = read_text(path)
    front, body = parse_frontmatter(text)
    if front.get("mode") == "subagent":
        ok(f"{relative(path)} es subagent")
    else:
        fail(f"{relative(path)} no declara mode: subagent")
    permissions = front.get("permissions")
    if not isinstance(permissions, list):
        fail(f"{relative(path)} no declara permissions como lista")
        return
    required = [
        ("edit", "*", "deny"),
        ("shell", "*", "deny"),
        ("subagent", "*", "deny"),
    ]
    for action, resource, effect in required:
        if any(
            isinstance(rule, dict)
            and rule.get("action") == action
            and rule.get("resource") == resource
            and rule.get("effect") == effect
            for rule in permissions
        ):
            ok(f"{relative(path)}: {action} {resource} -> {effect}")
        else:
            fail(f"{relative(path)}: falta {action} {resource} -> {effect}")
    if "REQ-005" in body:
        ok(f"{relative(path)} referencia REQ-005")
    else:
        fail(f"{relative(path)} no referencia REQ-005")


def check_requirements() -> None:
    req_dir = ROOT / ".docs" / "requirements"
    reqs: dict[str, dict[str, Any]] = {}
    for path in sorted(req_dir.glob("REQ-*.md")):
        front, _ = parse_frontmatter(read_text(path))
        rel = relative(path)
        missing = [key for key in ("id", "titulo", "estado", "prioridad", "version", "fecha_creacion") if not front.get(key)]
        if missing:
            fail(f"{rel}: faltan campos {', '.join(missing)}")
            continue
        req_id = str(front["id"])
        if not re.fullmatch(r"REQ-\d{3}", req_id):
            fail(f"{rel}: id inválido {req_id}")
        if req_id in reqs:
            fail(f"ID de requisito duplicado: {req_id}")
        reqs[req_id] = front
        if front.get("estado") not in REQ_STATES:
            fail(f"{rel}: estado inválido {front.get('estado')}")
        if front.get("prioridad") not in REQ_PRIORITIES:
            fail(f"{rel}: prioridad inválida {front.get('prioridad')}")
    if len(reqs) >= 6:
        ok(f"{len(reqs)} requisitos con frontmatter válido")
    else:
        fail(f"Se esperaban al menos 6 requisitos y hay {len(reqs)}")

    deprecated = {rid for rid, front in reqs.items() if front.get("estado") == "Deprecado"}
    files = [p for p in git_files() if p.is_file() and not is_skipped(p)]
    implementation_suffixes = {".rs", ".py", ".json", ".yaml", ".yml", ".toml"}
    for req_id, front in reqs.items():
        estado = front.get("estado")
        if estado not in {"Aprobado", "Implementado"}:
            continue
        found = False
        for path in files:
            if path.suffix.lower() not in implementation_suffixes and path.name not in {"Makefile", ".pre-commit-config.yaml"}:
                if not (".opencode/agents" in relative(path) and path.suffix == ".md"):
                    continue
            if req_dir in path.parents:
                continue
            try:
                if req_id in read_text(path):
                    found = True
                    break
            except OSError:
                continue
        if found:
            ok(f"{req_id} tiene referencia en código/configuración/agentes")
        elif estado == "Implementado":
            fail(f"{req_id} está implementado pero no tiene referencia de implementación")
        else:
            warn(f"{req_id} está aprobado y aún no tiene referencia de implementación")
    for path in files:
        if path.suffix.lower() not in {".md", ".py", ".rs", ".json", ".yaml", ".yml", ".toml"}:
            continue
        # No revisar archivos de requisitos (.docs/requirements/REQ-*.md) contra deprecated:
        # ellos mismos contienen su propio id: REQ-XXX en el frontmatter
        if req_dir in path.parents:
            continue
        try:
            text = read_text(path)
        except OSError:
            continue
        for match in re.finditer(r"\bREQ-\d{3}\b", text):
            if match.group(0) in deprecated:
                fail(f"{relative(path)} referencia el requisito deprecado {match.group(0)}")


def check_lessons(path: Path) -> None:
    lessons = load_lessons(path)
    if len(lessons) < MIN_LESSONS:
        fail(f"Se esperaban al menos {MIN_LESSONS} lecciones y hay {len(lessons)}")
        return
    ok(f"{len(lessons)} lecciones cargadas")
    required = ("id", "proyecto", "fase", "categoria", "problema", "recomendacion", "estado", "fecha")
    seen: set[str] = set()
    for index, lesson in enumerate(lessons):
        if not isinstance(lesson, dict):
            fail(f"Lección {index} no es un objeto")
            continue
        missing = [key for key in required if not lesson.get(key)]
        if missing:
            fail(f"Lección {index} ({lesson.get('id', 'sin id')}): faltan {', '.join(missing)}")
        lesson_id = str(lesson.get("id", ""))
        if lesson_id in seen:
            fail(f"ID de lección duplicado: {lesson_id}")
        seen.add(lesson_id)
    if not any(error.startswith("Lección") for error in errors):
        ok("Todas las lecciones tienen el esquema mínimo")


def check_adr(path: Path) -> None:
    text = read_text(path)
    for section in ("Contexto", "Decisión", "Consecuencias"):
        if re.search(rf"(?mi)^##\s+{re.escape(section)}\b", text):
            ok(f"ADR contiene sección {section}")
        else:
            fail(f"ADR no contiene sección {section}")


def check_text_artifacts() -> None:
    checks_map = [
        ("AGENTS.md", ("REGLAS_METAPROYECTOS", "P0", "P1", "CHECKLIST_ENTREGA", "PUNTAJES_PROGRAMACION_AUTONOMA", "Regla Primera", "Regla 23", "Regla 24", "Regla 25", "Regla 29", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39")),
        ("DOCUMENTACION_REGLAS.md", ("REGLAS_METAPROYECTOS", "metarules", "Regla Primera", "Regla 21", "Regla 23", "Regla 24", "Regla 25", "Regla 29", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39")),
        (".docs/knowledge/reglas.md", ("Regla Primera", "agentes", "arneses", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39")),
        ("CHECKLIST.md", ("CHECKLIST_ENTREGA.md",)),
        ("CHECKLIST_ENTREGA.md", ("Regla 21", "Regla 23", "Regla 24", "Regla 25", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39", "check_autonomy_scores.py")),
        ("README.md", ("REGLAS_METAPROYECTOS", "CHECKLIST_ENTREGA", "PUNTAJES_PROGRAMACION_AUTONOMA", "Regla 23", "Regla 24", "Regla 25", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39")),
        ("DOCS/FUENTES_GLOBALES_2026-12-17.md", ("Asia", "India", "Japón", "Oriente Medio", "África", "Latinoamérica", "Europa", "EE. UU.")),
        ("DOCS/README.md", ("REGLAS_METAPROYECTOS", "CAMBIOS_2026-12-03_METARREGLAS", "ADR-0002", "PUNTAJES_PROGRAMACION_AUTONOMA", "AVANCES")),
        ("DOCS/AVANCES.md", ("Fecha", "Roadmap", "Investigación", "Evidencia")),
        ("CHANGELOG.md", ("metarreglas", "Regla 21", "Regla 34", "Regla 35", "Regla 36", "Regla 37", "Regla 38", "Regla 39")),
        (".gitignore", (".docs/.storage/",)),
    ]
    for rel, needles in checks_map:
        path = ROOT / rel
        if not path.is_file():
            fail(f"Falta {rel}")
            continue
        text = read_text(path)
        missing = [needle for needle in needles if needle not in text]
        if missing:
            fail(f"{rel} no contiene: {', '.join(missing)}")
        else:
            ok(f"{rel} actualizado")

    # Anclado a la frase de numeración: un patrón suelto `1-\d+` casaba con
    # fechas como `2026-11-21` y el check aprobaba sin verificar nada
    # (comprobado: con la numeración borrada seguía pasando).
    reglas_doc = read_text(ROOT / "DOCUMENTACION_REGLAS.md")
    rango = re.search(r"(?i)numeraci[oó]n\s+1\s*[–-]\s*(\d+)", reglas_doc)
    if rango and int(rango.group(1)) >= 13:
        ok(f"DOCUMENTACION_REGLAS.md declara la numeración 1–{rango.group(1)}")
    else:
        fail("DOCUMENTACION_REGLAS.md no declara una numeración 1–N con N >= 13")

    makefile = read_text(ROOT / "Makefile")
    if re.search(r"(?m)^metarules\s*:", makefile) and re.search(r"(?m)^check\s*:.*\bmetarules\b", makefile):
        ok("Makefile define metarules y lo incluye en check")
    else:
        fail("Makefile no define metarules o no lo incluye en check")
    if re.search(r"(?m)^autonomy-scores\s*:", makefile) and re.search(r"(?m)^check\s*:.*\bautonomy-scores\b", makefile):
        ok("Makefile define autonomy-scores y lo incluye en check")
    else:
        fail("Makefile no define autonomy-scores o no lo incluye en check")

    precommit = read_text(ROOT / ".pre-commit-config.yaml")
    if "check-metarules" in precommit:
        ok(".pre-commit-config.yaml incluye check-metarules")
    else:
        fail(".pre-commit-config.yaml no incluye check-metarules")
    if "check-autonomy-scores" in precommit:
        ok(".pre-commit-config.yaml incluye check-autonomy-scores")
    else:
        fail(".pre-commit-config.yaml no incluye check-autonomy-scores")

    for change_rel in (
        "DOCS/CAMBIOS_2026-12-03_METARREGLAS.md",
        "DOCS/CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md",
    ):
        change = read_text(ROOT / change_rel)
        for needle in ("Antes", "Después", "Assisted-by"):
            if needle.lower() in change.lower():
                ok(f"{change_rel} contiene {needle}")
            else:
                fail(f"{change_rel} no contiene {needle}")


def reference_threshold_errors(reglas_text: str, anchor_text: str) -> list[str]:
    """Valida la Regla 35 sobre texto ya leído (testable sin disco, Regla 15)."""
    problems: list[str] = []
    if "Regla 35" not in reglas_text:
        problems.append("DOCUMENTACION_REGLAS.md no contiene la Regla 35")
    if "T(P) ≤ R(P)" not in reglas_text and "T <= R" not in reglas_text:
        problems.append("Regla 35 no declara la cota T ≤ R")
    for needle, label in (
        (REFERENCE_PROVIDER, "el proveedor del ancla"),
        (REFERENCE_MODEL, "el modelo del ancla"),
        (REFERENCE_ANCHOR_DATE, "la fecha de anclaje"),
    ):
        if needle not in anchor_text:
            problems.append(f"{REFERENCE_ANCHOR_DOC} no fija {label} ({needle})")
    lowered = anchor_text.lower()
    if "re-medir" not in lowered and "recalibr" not in lowered:
        problems.append(f"{REFERENCE_ANCHOR_DOC} no declara re-medición al cambiar el ancla")
    if "descalibrado" not in lowered:
        problems.append(f"{REFERENCE_ANCHOR_DOC} no declara el estado de calibración")
    return problems


def check_reference_threshold() -> None:
    reglas = ROOT / "DOCUMENTACION_REGLAS.md"
    anchor = ROOT / REFERENCE_ANCHOR_DOC
    if not reglas.is_file() or not anchor.is_file():
        fail("Falta DOCUMENTACION_REGLAS.md o la ficha del ancla (Regla 35)")
        return
    problems = reference_threshold_errors(read_text(reglas), read_text(anchor))
    for problem in problems:
        fail(problem)
    if not problems:
        ok("Regla 35: ancla fijada y umbral T ≤ R declarado")


def main() -> int:
    configure_stdout()
    print("Verificador de metarreglas de lai")
    print(f"Raíz: {ROOT}")
    print()

    for rel in REQUIRED_FILES:
        require_file(rel)

    rules = ROOT / "DOCS/REGLAS_METAPROYECTOS.md"
    if rules.is_file():
        check_rules_doc(rules)
    checklist = ROOT / "CHECKLIST_ENTREGA.md"
    if checklist.is_file():
        check_checklist(checklist)
    opencode = ROOT / "opencode.json"
    if opencode.is_file():
        check_opencode(opencode)
    for rel in (".opencode/agents/security-auditor.md", ".opencode/agents/code-reviewer.md"):
        path = ROOT / rel
        if path.is_file():
            check_agent(path)
    check_requirements()
    lessons = ROOT / ".docs/lessons/2026.yaml"
    if lessons.is_file():
        check_lessons(lessons)
    adr = ROOT / "DOCS/decisions/ADR-0002-adopcion-metarreglas.md"
    if adr.is_file():
        check_adr(adr)
    check_text_artifacts()
    check_reference_threshold()

    files = [p for p in git_files() if p.is_file()]
    scan_secrets(files)
    scan_placeholders()
    scan_silent_errors()

    print()
    if errors:
        print(f"RESULTADO: FALLÓ ({len(errors)} error(es), {checks} comprobaciones)")
        for error in errors:
            print(f"  - {error}")
        return 1
    print(f"RESULTADO: OK ({checks} comprobaciones)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
