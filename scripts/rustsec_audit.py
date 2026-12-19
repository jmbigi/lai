#!/usr/bin/env python3
"""Auditoría local de dependencias Rust contra RustSec advisory-db.

Diseño (Reglas 15/17/24):
- Cobertura completa: todas las dependencias de `cargo metadata`, no una
  lista de "crates de alto perfil".
- Formato real de RustSec: Markdown con bloque ```toml ([advisory]/[versions]).
- Semver real: patched/unaffected, comparadores compuestos (,), operadores
  >= > < <= = ^ ~, versiones parciales/wildcard y reglas de pre-release.
- Honestidad: si la base no está disponible o hay errores de parseo, se
  devuelve estado incompleto (el CLI sale con código 2); nunca se escribe un
  «sin hallazgos» falso.
"""
from __future__ import annotations

import json
import os
import pathlib
import re
import shutil
import subprocess
from dataclasses import dataclass
from typing import Any, Iterable

RUSTSEC_REPO = "https://github.com/RustSec/advisory-db.git"
DEFAULT_DB_SUBDIR = pathlib.Path(".lai") / "rustsec-advisory-db"

_NUM_RE = re.compile(r"^[0-9]+$")
_COMP_RE = re.compile(r"^(>=|<=|>|<|=|\^|~)?\s*(.+)$")
_TOML_BLOCK_RE = re.compile(r"```toml\s*\n(.*?)\n```", re.S)


def parse_version(raw: str) -> tuple[int, int, int, tuple[str, ...]]:
    """Parse semver de Cargo: mayor.menor.parche[-pre][+build]."""
    s = raw.strip()
    if "+" in s:
        s = s.split("+", 1)[0]
    pre: tuple[str, ...] = ()
    if "-" in s:
        s, pre_raw = s.split("-", 1)
        pre = tuple(pre_raw.split("."))
    parts = s.split(".")
    if len(parts) > 3:
        raise ValueError(f"versión semver inválida: {raw!r}")
    while len(parts) < 3:
        parts.append("0")
    nums = []
    for part in parts:
        if not _NUM_RE.match(part):
            raise ValueError(f"componente numérico inválido en {raw!r}")
        nums.append(int(part))
    return (nums[0], nums[1], nums[2], pre)


def _cmp_pre(a: tuple[str, ...], b: tuple[str, ...]) -> int:
    if not a and not b:
        return 0
    if not a:
        return 1  # release > pre-release
    if not b:
        return -1
    for x, y in zip(a, b):
        if x == y:
            continue
        xn, yn = x.isdigit(), y.isdigit()
        if xn and yn:
            return -1 if int(x) < int(y) else 1
        if xn != yn:
            return -1 if xn else 1  # numérico < alfanumérico
        return -1 if x < y else 1
    if len(a) == len(b):
        return 0
    return -1 if len(a) < len(b) else 1


def cmp_version(a: tuple[int, int, int, tuple[str, ...]], b: tuple[int, int, int, tuple[str, ...]]) -> int:
    for i in range(3):
        if a[i] != b[i]:
            return -1 if a[i] < b[i] else 1
    return _cmp_pre(a[3], b[3])


def parse_comparator(raw: str) -> tuple[str, Any, int, bool]:
    """Devuelve (op, versión|None, componentes_especificados, wildcard)."""
    s = raw.strip()
    m = _COMP_RE.match(s)
    if not m:
        raise ValueError(f"comparador inválido: {raw!r}")
    op = m.group(1) or ""
    body = m.group(2).strip()
    if body in ("*", "x", "X"):
        return (op, None, 0, True)
    parts = body.split(".")
    kept: list[str] = []
    wildcard = False
    for part in parts:
        if part in ("*", "x", "X"):
            wildcard = True
            break
        kept.append(part)
    if not kept:
        return (op, None, 0, True)
    specified = len(kept)
    body = ".".join(kept)
    pre: tuple[str, ...] = ()
    if "-" in body:
        body, pre_raw = body.split("-", 1)
        pre = tuple(pre_raw.split("."))
    nums = []
    for part in body.split("."):
        if not _NUM_RE.match(part):
            raise ValueError(f"componente inválido en comparador {raw!r}")
        nums.append(int(part))
    while len(nums) < 3:
        nums.append(0)
    return (op, (nums[0], nums[1], nums[2], pre), specified, wildcard)


def satisfies(
    ver: tuple[int, int, int, tuple[str, ...]], requirement: str
) -> bool:
    """¿Satisface `ver` el requirement semver de RustSec?"""
    comparators = [
        parse_comparator(p) for p in requirement.split(",") if p.strip()
    ]
    if not comparators:
        raise ValueError(f"requisito vacío: {requirement!r}")
    if ver[3]:
        # Regla semver: un pre-release solo satisface si algún comparador
        # tiene el mismo major.minor.patch y pre-release propio.
        if not any(
            cver is not None and cver[0:3] == ver[0:3] and bool(cver[3])
            for _, cver, _, _ in comparators
        ):
            return False
    for op, cver, specified, wildcard in comparators:
        if cver is None:
            continue
        if op == "=":
            if specified >= 3 and not wildcard:
                if cmp_version(ver, cver) != 0:
                    return False
            else:
                if ver[0] != cver[0]:
                    return False
                if specified >= 2 and ver[1] != cver[1]:
                    return False
        elif op == ">":
            if cmp_version(ver, cver) <= 0:
                return False
        elif op == ">=":
            if cmp_version(ver, cver) < 0:
                return False
        elif op == "<":
            if cmp_version(ver, cver) >= 0:
                return False
        elif op == "<=":
            if cmp_version(ver, cver) > 0:
                return False
        elif op == "~":
            if cmp_version(ver, cver) < 0:
                return False
            upper = (
                (cver[0], cver[1] + 1, 0, ())
                if specified >= 2
                else (cver[0] + 1, 0, 0, ())
            )
            if cmp_version(ver, upper) >= 0:
                return False
        else:  # "" (caret por defecto en semver de Cargo) o "^"
            if cmp_version(ver, cver) < 0:
                return False
            if wildcard:
                upper = (
                    (cver[0] + 1, 0, 0, ())
                    if specified == 1
                    else (cver[0], cver[1] + 1, 0, ())
                )
            elif specified == 1:
                upper = (cver[0] + 1, 0, 0, ())
            elif specified == 2:
                upper = (
                    (cver[0] + 1, 0, 0, ())
                    if cver[0] > 0
                    else (0, cver[1] + 1, 0, ())
                )
            elif cver[0] > 0:
                upper = (cver[0] + 1, 0, 0, ())
            elif cver[1] > 0:
                upper = (0, cver[1] + 1, 0, ())
            else:
                upper = (0, 0, cver[2] + 1, ())
            if cmp_version(ver, upper) >= 0:
                return False
    return True


@dataclass
class Advisory:
    id: str
    package: str
    date: str | None
    title: str | None
    url: str | None
    informational: str | None
    patched: list[str]
    unaffected: list[str]
    expect_deleted: bool = False


def parse_advisory_markdown(text: str) -> dict[str, Any]:
    """Extrae y parsea el bloque ```toml de un advisory RustSec."""
    m = _TOML_BLOCK_RE.search(text)
    if not m:
        raise ValueError("advisory sin bloque ```toml")
    return _toml_loads(m.group(1))


def _toml_loads(raw: str) -> dict[str, Any]:
    import tomllib

    return tomllib.loads(raw)


def load_advisories(
    db_dir: pathlib.Path, packages: Iterable[str] | None = None
) -> tuple[dict[str, list[Advisory]], dict[str, Any]]:
    """Carga advisories de la base local.

    Si `packages` se entrega, solo lee `crates/<pkg>/` (rápido para nuestra
    dependencia). Devuelve (por_paquete, stats).
    """
    crates_dir = db_dir / "crates"
    if not crates_dir.is_dir():
        raise FileNotFoundError(f"no existe {crates_dir}")
    if packages is None:
        dirs = sorted((p for p in crates_dir.iterdir() if p.is_dir()), key=lambda p: p.name)
    else:
        dirs = sorted(
            (crates_dir / name for name in set(packages) if (crates_dir / name).is_dir()),
            key=lambda p: p.name,
        )
    by_pkg: dict[str, list[Advisory]] = {}
    stats: dict[str, Any] = {
        "files": 0,
        "withdrawn": 0,
        "expect_deleted": 0,
        "parse_errors": [],
    }
    for crate_dir in dirs:
        for md in sorted(crate_dir.glob("RUSTSEC-*.md")):
            stats["files"] += 1
            try:
                raw = parse_advisory_markdown(md.read_text(encoding="utf-8", errors="replace"))
            except Exception as exc:  # noqa: BLE001 - se reporta como incompleto
                stats["parse_errors"].append({"file": str(md), "error": str(exc)})
                continue
            adv = raw.get("advisory", {}) or {}
            if adv.get("withdrawn"):
                stats["withdrawn"] += 1
                continue
            expect_deleted = bool(adv.get("expect-deleted"))
            if expect_deleted:
                stats["expect_deleted"] += 1
            versions = raw.get("versions", {}) or {}
            item = Advisory(
                id=str(adv.get("id", md.stem)),
                package=str(adv.get("package", crate_dir.name)),
                date=adv.get("date"),
                title=adv.get("title"),
                url=adv.get("url"),
                informational=adv.get("informational"),
                patched=[str(x) for x in (versions.get("patched") or [])],
                unaffected=[str(x) for x in (versions.get("unaffected") or [])],
                expect_deleted=expect_deleted,
            )
            by_pkg.setdefault(item.package, []).append(item)
    return by_pkg, stats


def packages_from_metadata(metadata: dict[str, Any]) -> list[tuple[str, str]]:
    """Devuelve pares (nombre, versión) únicos de `cargo metadata`."""
    seen: set[tuple[str, str]] = set()
    for pkg in metadata.get("packages", []) or []:
        name = pkg.get("name")
        version = pkg.get("version")
        if isinstance(name, str) and isinstance(version, str):
            seen.add((name, version))
    return sorted(seen)


def load_metadata(
    path: str | pathlib.Path | None = None,
    manifest_dir: str | pathlib.Path | None = None,
) -> dict[str, Any]:
    """Carga `cargo metadata` del archivo o ejecutando cargo offline."""
    if path is not None:
        return json.loads(pathlib.Path(path).read_text(encoding="utf-8-sig"))
    cwd = str(manifest_dir) if manifest_dir is not None else None
    proc = subprocess.run(
        ["cargo", "metadata", "--offline", "--format-version=1"],
        cwd=cwd,
        capture_output=True,
        text=True,
        timeout=120,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"cargo metadata --offline falló: {(proc.stderr or '').strip()[:500]}"
        )
    return json.loads(proc.stdout)


def audit(
    packages: list[tuple[str, str]], db_dir: pathlib.Path
) -> dict[str, Any]:
    """Audita todas las dependencias (nombre, versión) contra la base RustSec."""
    names = sorted({name for name, _ in packages})
    by_pkg, stats = load_advisories(db_dir, names)
    errors: list[dict[str, Any]] = list(stats.get("parse_errors", []))
    parsed: dict[tuple[str, str], tuple[int, int, int, tuple[str, ...]]] = {}
    for name, version in packages:
        try:
            parsed[(name, version)] = parse_version(version)
        except Exception as exc:  # noqa: BLE001
            errors.append({"package": name, "version": version, "error": str(exc)})
    findings: list[dict[str, Any]] = []
    for name, version in packages:
        ver = parsed.get((name, version))
        if ver is None:
            continue
        for adv in by_pkg.get(name, []):
            try:
                patched = any(satisfies(ver, req) for req in adv.patched)
                unaffected = any(satisfies(ver, req) for req in adv.unaffected)
            except Exception as exc:  # noqa: BLE001
                errors.append(
                    {
                        "advisory": adv.id,
                        "package": name,
                        "requirement_error": str(exc),
                    }
                )
                continue
            if patched or unaffected:
                continue
            findings.append(
                {
                    "advisory_id": adv.id,
                    "package": name,
                    "version": version,
                    "title": adv.title,
                    "date": adv.date,
                    "url": adv.url,
                    "informational": adv.informational,
                    "patched_versions": adv.patched,
                    "unaffected_versions": adv.unaffected,
                    "expect_deleted": adv.expect_deleted,
                }
            )
    findings.sort(
        key=lambda f: (
            bool(f["informational"]),
            f["package"],
            f["version"],
            f["advisory_id"],
        )
    )
    return {
        "findings": findings,
        "errors": errors,
        "stats": stats,
        "db": str(db_dir),
        "packages": len(packages),
    }


def candidate_db_dirs(repo_root: pathlib.Path) -> list[pathlib.Path]:
    return [
        repo_root / DEFAULT_DB_SUBDIR,
        pathlib.Path.home() / ".cache" / "lai" / "rustsec-advisory-db",
    ]


def resolve_db_dir(
    explicit: str | pathlib.Path | None = None,
    repo_root: str | pathlib.Path | None = None,
    allow_clone: bool = True,
) -> tuple[pathlib.Path | None, bool]:
    """Localiza la base RustSec local; si falta y se permite, clona una copia.

    Devuelve (ruta|None, clonada_ahora).
    """
    root = pathlib.Path(repo_root) if repo_root is not None else pathlib.Path(__file__).resolve().parent.parent
    if explicit is not None:
        cand = pathlib.Path(explicit)
        return (cand, False) if (cand / "crates").is_dir() else (None, False)
    candidates: list[pathlib.Path] = []
    env = os.environ.get("LAI_RUSTSEC_DB")
    if env:
        candidates.append(pathlib.Path(env))
    candidates.extend(candidate_db_dirs(root))
    for cand in candidates:
        if (cand / "crates").is_dir():
            return cand, False
    if not allow_clone:
        return None, False
    target = candidate_db_dirs(root)[0]
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.exists():
        shutil.rmtree(target, ignore_errors=True)
    proc = subprocess.run(
        ["git", "clone", "--depth", "1", "--quiet", RUSTSEC_REPO, str(target)],
        capture_output=True,
        text=True,
        timeout=180,
    )
    if proc.returncode == 0 and (target / "crates").is_dir():
        return target, True
    shutil.rmtree(target, ignore_errors=True)
    return None, False
