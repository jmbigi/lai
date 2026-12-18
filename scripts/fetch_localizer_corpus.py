#!/usr/bin/env python3
"""Descarga snapshots base de SWE-bench para evaluar el localizador offline.

Usa únicamente archivos públicos de GitHub (`/archive/<sha>.tar.gz`), sin API
keys ni servicios de inferencia (Regla 0). El corpus no se versiona: se guarda
en el directorio indicado por `--repos-dir`.

Uso:
    python scripts/fetch_localizer_corpus.py \
        --instances swebench/data/instances.jsonl \
        --repos-dir <directorio-temp> \
        --max-instances 30
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import tarfile
import tempfile
import time
import urllib.request
from pathlib import Path

DEFAULT_REPOS = (
    "pytest-dev/pytest",
    "psf/requests",
    "mwaskom/seaborn",
    "pallets/flask",
)


def select_instances(
    instances_path: Path, repos: tuple[str, ...], max_instances: int
) -> list[dict]:
    selected: list[dict] = []
    seen_ids: set[str] = set()
    for line in instances_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        repo = row.get("repo", "")
        if repo in repos and row.get("instance_id") not in seen_ids:
            selected.append(row)
            seen_ids.add(row.get("instance_id", ""))
            if len(selected) >= max_instances:
                break
    return selected


def safe_extract(archive: Path, dest: Path) -> None:
    """Extrae un tar.gz quitando el directorio de primer nivel (repo-sha/)."""
    dest.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive, "r:gz") as tar:
        members = tar.getmembers()
        if not members:
            raise RuntimeError("archivo tar vacío")
        root = Path(members[0].name.split("/")[0])
        for member in members:
            path = Path(member.name)
            if path.is_absolute() or ".." in path.parts:
                raise RuntimeError(f"ruta insegura en tar: {member.name}")
            if member.isdir() and path == root:
                continue
            if member.name in ("", str(root)):
                continue
            rel = path.relative_to(root)
            target = dest / rel
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            if member.issym() or member.islnk():
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            src = tar.extractfile(member)
            if src is None:
                continue
            with open(target, "wb") as handle:
                shutil.copyfileobj(src, handle)


def download_snapshot(instance: dict, dest: Path, retries: int = 2) -> None:
    repo = instance["repo"]
    sha = instance["base_commit"]
    url = f"https://github.com/{repo}/archive/{sha}.tar.gz"
    last_error: Exception | None = None
    for attempt in range(retries + 1):
        try:
            with tempfile.NamedTemporaryFile(
                suffix=".tar.gz", delete=False
            ) as handle:
                archive = Path(handle.name)
            request = urllib.request.Request(url, headers={"User-Agent": "lai-localizer-eval"})
            with urllib.request.urlopen(request, timeout=120) as response:
                with open(archive, "wb") as out:
                    shutil.copyfileobj(response, out)
            safe_extract(archive, dest)
            archive.unlink(missing_ok=True)
            return
        except Exception as exc:  # noqa: BLE001 - se reporta tras los reintentos
            last_error = exc
            if attempt < retries:
                time.sleep(2 * (attempt + 1))
    raise RuntimeError(f"No se pudo descargar {instance['instance_id']} ({url}): {last_error}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--instances",
        default="swebench/data/instances.jsonl",
        help="JSONL de instancias SWE-bench",
    )
    parser.add_argument(
        "--repos-dir",
        required=True,
        help="Directorio destino con un subdirectorio <instance_id> por snapshot",
    )
    parser.add_argument(
        "--repos",
        nargs="*",
        default=list(DEFAULT_REPOS),
        help="Repos GitHub a incluir",
    )
    parser.add_argument("--max-instances", type=int, default=30)
    parser.add_argument("--manifest-out", help="Escribe el manifiesto JSON de selección")
    args = parser.parse_args(argv)

    instances = select_instances(
        Path(args.instances), tuple(args.repos), args.max_instances
    )
    if not instances:
        sys.stderr.write("No hay instancias para los repos indicados\n")
        return 2

    repos_dir = Path(args.repos_dir)
    repos_dir.mkdir(parents=True, exist_ok=True)
    downloaded = 0
    skipped = 0
    failures: list[str] = []
    for index, instance in enumerate(instances, start=1):
        dest = repos_dir / instance["instance_id"]
        if dest.is_dir() and any(dest.iterdir()):
            skipped += 1
            continue
        try:
            download_snapshot(instance, dest)
            downloaded += 1
            print(f"[{index}/{len(instances)}] {instance['instance_id']} OK")
        except Exception as exc:  # noqa: BLE001
            failures.append(f"{instance['instance_id']}: {exc}")
            print(f"[{index}/{len(instances)}] {instance['instance_id']} FALLO: {exc}")

    if args.manifest_out:
        manifest = {
            "instances": [
                {
                    "instance_id": row["instance_id"],
                    "repo": row["repo"],
                    "base_commit": row["base_commit"],
                    "gold_files": row.get("patch", ""),
                }
                for row in instances
            ],
            "downloaded": downloaded,
            "skipped": skipped,
            "failures": failures,
        }
        Path(args.manifest_out).write_text(
            json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
    print(
        f"Corpus: {len(instances)} seleccionadas, {downloaded} descargadas, "
        f"{skipped} ya presentes, {len(failures)} fallos"
    )
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
