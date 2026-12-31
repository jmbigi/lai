#!/usr/bin/env python3
"""Auditoría S0 de validez del oráculo SWE-bench (Regla 24).

No mide capacidad del agente: verifica que el banco pueda medirla.

Por instancia:
- el patch gold pasa y se repite con los mismos conjuntos F2P/P2P;
- un parche no-op no resuelve y deja los FAIL_TO_PASS fallando;
- el patch gold y el test_patch no tocan los mismos archivos;
- la imagen Docker queda fijada por ID/digest;
- la muestra está congelada por ID y SHA-256.

Uso:
    python3 swebench/validity_audit.py --instance django__django-15814 \
        --instance sympy__sympy-13877 --instance sphinx-doc__sphinx-7454
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))

import evaluate as ev  # noqa: E402

DEFAULT_SAMPLE = ROOT / "experiments" / "swe_strategy" / "sample_n30.json"
DEFAULT_INSTANCES = HERE / "data" / "instances.jsonl"
DEFAULT_OUT = HERE / "data" / "validity"

NOOP_PATCH = (
    "diff --git a/.lai_validity_noop b/.lai_validity_noop\n"
    "new file mode 100644\n"
    "--- /dev/null\n"
    "+++ b/.lai_validity_noop\n"
    "@@ -0,0 +1 @@\n"
    "+validity noop\n"
)


def canonical_sha256(value: object) -> str:
    payload = json.dumps(
        value, sort_keys=True, ensure_ascii=False, separators=(",", ":")
    ).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def diff_paths(patch: str) -> list[str]:
    """Rutas de archivo declaradas en un diff unified."""
    paths: set[str] = set()
    for line in patch.splitlines():
        match = re.match(r"^diff --git a/(.+?) b/(.+)$", line)
        if match:
            paths.update(match.groups())
            continue
        match = re.match(r"^\+\+\+ b/(.+)$", line)
        if match and match.group(1) != "/dev/null":
            paths.add(match.group(1))
    return sorted(paths)


def gold_stable(first: dict, second: dict) -> bool:
    fields = (
        "status",
        "resolved",
        "resolution",
        "test_exit_code",
        "FAIL_TO_PASS",
        "PASS_TO_PASS",
    )
    if not first.get("resolved") or not second.get("resolved"):
        return False
    return all(first.get(field) == second.get(field) for field in fields)


def noop_is_valid(result: dict) -> bool:
    if result.get("status") != "evaluated" or result.get("scored") is not True:
        return False
    if result.get("resolved") is not False:
        return False
    f2p = result.get("FAIL_TO_PASS") or {}
    p2p = result.get("PASS_TO_PASS") or {}
    return f2p.get("success") == [] and p2p.get("failure") == []


def audit_checks(
    *,
    gold_first: dict,
    gold_second: dict,
    noop: dict,
    patch_paths: list[str],
    test_paths: list[str],
    frozen: bool,
) -> dict[str, bool]:
    return {
        "sample_frozen": frozen,
        "gold_resolved": bool(gold_first.get("resolved") and gold_second.get("resolved")),
        "gold_repeatable": gold_stable(gold_first, gold_second),
        "noop_not_resolved": noop_is_valid(noop),
        "patch_test_disjoint": not (set(patch_paths) & set(test_paths)),
    }


def load_jsonl(path: Path) -> list[dict]:
    return [
        json.loads(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def load_sample(path: Path) -> tuple[dict, list[str]]:
    sample = json.loads(path.read_text(encoding="utf-8"))
    ids = [entry["instance_id"] for entry in sample["instances"]]
    return sample, ids


def image_metadata(image: str) -> dict:
    proc = subprocess.run(
        ["docker", "image", "inspect", image],
        capture_output=True,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"no se pudo inspeccionar la imagen {image}: {proc.stderr.strip()}")
    payload = json.loads(proc.stdout)[0]
    return {
        "id": payload.get("Id"),
        "repo_digests": payload.get("RepoDigests") or [],
        "created": payload.get("Created"),
        "size": payload.get("Size"),
    }


def run_condition(
    instance: dict,
    *,
    patch: str,
    model_name: str,
    condition: str,
    run_id: str,
    run_dir: Path,
    timeout: int,
    platform: str | None,
    network: str,
) -> dict:
    prediction = {
        "instance_id": instance["instance_id"],
        "model_name_or_path": model_name,
        "model_patch": patch,
    }
    return ev.evaluate_instance(
        instance,
        prediction,
        run_id=f"{run_id}-{condition}",
        run_dir=run_dir / condition,
        timeout=timeout,
        platform=platform,
        network=network,
    )


def render_markdown(report: dict) -> str:
    lines = [
        f"# Auditoría de validez S0 — {report['run_id']}",
        "",
        f"- Muestra: `{report['sample']['path']}`",
        f"- SHA-256 de instancias: `{report['sample']['actual_sha256']}` "
        f"({report['sample']['hash_ok'] and 'OK' or 'DIFERENTE'})",
        f"- Instancias auditadas: {len(report['instances'])}",
        f"- Veredicto: **{'VÁLIDA' if report['valid'] else 'NO VÁLIDA'}**",
        "",
        "| Instancia | Gold ×2 | No-op | Separación | Imagen | Duración |",
        "|---|---|---|---|---|---|",
    ]
    for row in report["instances"]:
        checks = row["checks"]
        lines.append(
            f"| `{row['instance_id']}` | "
            f"{'OK' if checks['gold_repeatable'] else 'FALLA'} | "
            f"{'OK' if checks['noop_not_resolved'] else 'FALLA'} | "
            f"{'OK' if checks['patch_test_disjoint'] else 'FALLA'} | "
            f"`{(row['image'].get('id') or '')[:19]}` | "
            f"{row['duration_s']:.1f}s |"
        )
    lines += ["", "## Límites", ""]
    lines.append(
        "Esta auditoría no mide capacidad del modelo ni mueve la categoría 14. "
        "Comprueba integridad, repetibilidad, no-op y separación patch/test; "
        "no sustituye la revisión humana de falsos positivos semánticos."
    )
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sample", default=str(DEFAULT_SAMPLE))
    parser.add_argument("--instances", default=str(DEFAULT_INSTANCES))
    parser.add_argument("--instance", action="append", default=None)
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--run-id", default="")
    parser.add_argument("--out-dir", default=str(DEFAULT_OUT))
    parser.add_argument("--timeout", type=int, default=600)
    parser.add_argument("--platform", default=None)
    parser.add_argument("--network", default="none")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()

    if not ev.docker_available():
        print("Docker no está disponible.", file=sys.stderr)
        return 2

    sample, sample_ids = load_sample(Path(args.sample))
    actual_hash = canonical_sha256(sample["instances"])
    hash_ok = actual_hash == sample["instances_sha256"]
    all_instances = {row["instance_id"]: row for row in load_jsonl(Path(args.instances))}

    wanted = args.instance or sample_ids
    if args.instance:
        wanted = [part.strip() for item in args.instance for part in item.split(",") if part.strip()]
    if args.limit:
        wanted = wanted[: args.limit]
    if not wanted:
        print("No hay instancias que auditar.", file=sys.stderr)
        return 2
    unknown = [iid for iid in wanted if iid not in all_instances]
    if unknown:
        print(f"Instancias desconocidas: {', '.join(unknown)}", file=sys.stderr)
        return 2

    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    run_id = args.run_id or f"s0-validity-{stamp}"
    out_dir = Path(args.out_dir) / run_id
    if out_dir.exists() and not args.force:
        print(f"Ya existe {out_dir}; usa --force o cambia --run-id.", file=sys.stderr)
        return 2
    out_dir.mkdir(parents=True, exist_ok=True)

    rows: list[dict] = []
    for iid in wanted:
        instance = all_instances[iid]
        image = instance["image"]
        if not ev.image_present(image):
            print(f"Falta la imagen {image}; prepara la instancia primero.", file=sys.stderr)
            return 2
        started = datetime.now(timezone.utc)
        meta = image_metadata(image)
        patch_paths = diff_paths(instance.get("patch") or "")
        test_paths = diff_paths(instance.get("test_patch") or "")
        frozen = iid in sample_ids

        gold_first = run_condition(
            instance,
            patch=instance.get("patch") or "",
            model_name="oracle-gold-patch",
            condition="gold_1",
            run_id=run_id,
            run_dir=out_dir / "evaluations" / iid,
            timeout=args.timeout,
            platform=args.platform,
            network=args.network,
        )
        gold_second = run_condition(
            instance,
            patch=instance.get("patch") or "",
            model_name="oracle-gold-patch-repeat",
            condition="gold_2",
            run_id=run_id,
            run_dir=out_dir / "evaluations" / iid,
            timeout=args.timeout,
            platform=args.platform,
            network=args.network,
        )
        noop = run_condition(
            instance,
            patch=NOOP_PATCH,
            model_name="oracle-noop",
            condition="noop",
            run_id=run_id,
            run_dir=out_dir / "evaluations" / iid,
            timeout=args.timeout,
            platform=args.platform,
            network=args.network,
        )
        checks = audit_checks(
            gold_first=gold_first,
            gold_second=gold_second,
            noop=noop,
            patch_paths=patch_paths,
            test_paths=test_paths,
            frozen=frozen,
        )
        duration = (datetime.now(timezone.utc) - started).total_seconds()
        rows.append(
            {
                "instance_id": iid,
                "image": meta,
                "patch_paths": patch_paths,
                "test_paths": test_paths,
                "gold_1": gold_first,
                "gold_2": gold_second,
                "noop": noop,
                "checks": checks,
                "valid": all(checks.values()),
                "duration_s": round(duration, 1),
            }
        )
        print(
            f"{'OK' if all(checks.values()) else 'FALLA'} {iid} "
            f"gold={gold_first.get('resolved')}/{gold_second.get('resolved')} "
            f"noop={noop.get('resolved')} {duration:.1f}s",
            flush=True,
        )

    report = {
        "run_id": run_id,
        "created_at": datetime.now(timezone.utc).isoformat(),
        "sample": {
            "path": str(Path(args.sample)),
            "expected_sha256": sample.get("instances_sha256"),
            "actual_sha256": actual_hash,
            "hash_ok": hash_ok,
        },
        "instances": rows,
        "valid": bool(hash_ok and rows and all(row["valid"] for row in rows)),
    }
    (out_dir / "report.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    (out_dir / "report.md").write_text(render_markdown(report), encoding="utf-8")
    print(f"Informe: {out_dir / 'report.md'}")
    return 0 if report["valid"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
