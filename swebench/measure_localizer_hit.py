#!/usr/bin/env python3
"""Mide el acierto de localización del arnés contra el parche oficial de SWE-bench.

Para cada instancia con imagen local: arranca el contenedor, extrae los
términos clave del issue, corre `locate_hint.rank` dentro de `/testbed` y
comprueba si el fichero del parche oficial está en el top-k.

Determinista, sin modelo. Sirve para medir el efecto del cambio de
`locate_hint` (penalizar documentación, priorizar `.py`) sobre instancias
reales, no sobre fixtures.

Uso:
    python3 swebench/measure_localizer_hit.py --limit 20 --json-out out.json
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INSTANCES = ROOT / "swebench" / "data" / "instances.jsonl"

# El script que se ejecuta DENTRO del contenedor.
PROBE = r'''
import json, sys, os
sys.path.insert(0, "/tmp")
import locate_hint
from pathlib import Path
keywords = [l.strip() for l in open("/tmp/kw.txt", encoding="utf-8") if l.strip()]
ranked = locate_hint.rank(Path("/testbed"), keywords)
print(json.dumps([r[1] for r in ranked]))
'''

KEYWORD_STOP = {
    "the", "and", "for", "with", "that", "this", "from", "have", "when",
    "what", "which", "there", "their", "would", "should", "could", "about",
    "into", "than", "then", "also", "code", "test", "tests", "issue", "error",
    "using", "used", "use", "但是", "bug", "fix", "fixed", "expected",
    "actual", "behavior", "behaviour", "example", "problem", "please",
}


def keywords_from(text: str, limit: int = 14) -> list[str]:
    words = re.findall(r"[A-Za-z_][A-Za-z0-9_]{3,}", text.lower())
    seen: list[str] = []
    for word in words:
        if word in KEYWORD_STOP or word in seen:
            continue
        seen.append(word)
        if len(seen) >= limit:
            break
    return seen


def patch_files(patch: str) -> list[str]:
    return re.findall(r"^\+\+\+ b/(.+)$", patch, re.MULTILINE)


def image_for(instance_id: str) -> str:
    return "swebench/sweb.eval.x86_64." + instance_id.replace("__", "_1776_") + ":latest"


def hit(k: int, ranked: list[str], targets: list[str]) -> bool:
    """¿Está algún fichero del parche oficial en el top-k del ranking?"""
    return any(t in ranked[:k] for t in targets)


def measure(limit: int) -> list[dict]:
    rows = [json.loads(line) for line in INSTANCES.read_text().splitlines() if line.strip()]
    local = {line.strip() for line in subprocess.run(
        ["docker", "images", "--format", "{{.Repository}}:{{.Tag}}"],
        capture_output=True, text=True, check=False,
    ).stdout.splitlines() if line.strip()}

    results: list[dict] = []
    for row in rows:
        if len(results) >= limit:
            break
        instance_id = row["instance_id"]
        image = image_for(instance_id)
        if image not in local:
            continue
        targets = patch_files(row.get("patch") or "")
        if not targets:
            continue
        keywords = keywords_from(row.get("problem_statement") or "")
        if not keywords:
            continue

        cmd = [
            "docker", "run", "--rm", "--network", "none",
            "--entrypoint", "bash", image, "-lc",
            "cat > /tmp/probe.py <<'PY'\n" + PROBE + "\nPY\n"
            "cat > /tmp/kw.txt <<'KW'\n" + "\n".join(keywords) + "\nKW\n"
            "cp /tmp/locate.py /tmp/locate_hint.py 2>/dev/null; "
            "python3 /tmp/probe.py",
        ]
        # locate_hint se inyecta copiándolo al contenedor en el mismo comando.
        source = (ROOT / "swebench" / "locate_hint.py").read_text(encoding="utf-8")
        cmd = [
            "docker", "run", "--rm", "--network", "none",
            "--entrypoint", "bash", image, "-lc",
            "cat > /tmp/locate_hint.py <<'LH'\n" + source + "\nLH\n"
            "cat > /tmp/probe.py <<'PY'\n" + PROBE + "\nPY\n"
            "cat > /tmp/kw.txt <<'KW'\n" + "\n".join(keywords) + "\nKW\n"
            "python3 /tmp/probe.py",
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        if proc.returncode != 0:
            results.append({
                "instance_id": instance_id,
                "error": (proc.stderr or "")[-200:],
            })
            continue
        try:
            ranked = json.loads(proc.stdout.strip().splitlines()[-1])
        except (ValueError, IndexError):
            results.append({
                "instance_id": instance_id,
                "error": "salida no JSON",
            })
            continue

        results.append({
            "instance_id": instance_id,
            "targets": targets,
            "ranked": ranked,
            "hit1": hit(1, ranked, targets),
            "hit5": hit(5, ranked, targets),
            "hit8": hit(8, ranked, targets),
        })
        print(
            f"{instance_id}: hit1={hit(1, ranked, targets)} "
            f"hit5={hit(5, ranked, targets)} targets={targets[:2]}",
            flush=True,
        )
    return results


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--limit", type=int, default=20)
    parser.add_argument("--json-out", required=True)
    args = parser.parse_args()

    results = measure(args.limit)
    ok = [r for r in results if "error" not in r]
    if ok:
        n = len(ok)
        print(
            f"\nn={n} hit@1={sum(r['hit1'] for r in ok)}/{n} "
            f"hit@5={sum(r['hit5'] for r in ok)}/{n} "
            f"hit@8={sum(r['hit8'] for r in ok)}/{n}"
        )
    Path(args.json_out).write_text(
        json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
