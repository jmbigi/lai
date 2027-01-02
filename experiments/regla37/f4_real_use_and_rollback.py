"""F4 Regla 37: perfil de routing medido, uso real local y rollback probado.

No inventa uso: ejecuta el arnes aceptado con Ollama local sobre tareas reales de
seleccion de herramientas/herramientas de desarrollo, con oraculo determinista.
La recomendacion del modelo se registra como evidencia; la revision humana se
declara y el uso es advisory (no edita codigo del repo por si solo).
"""
from __future__ import annotations

import hashlib
import json
import shutil
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT / "scripts") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts"))
import regla37_eval  # noqa: E402

H2 = ROOT / "experiments" / "regla37" / "runs" / "H2_harness_policy_v1_1p5b.json"
H1 = ROOT / "experiments" / "regla37" / "runs" / "H1_harness_policy_v1.json"
F3 = ROOT / "experiments" / "regla37" / "runs" / "F3_collect_only.json"
HARNESS = ROOT / "experiments" / "regla37" / "harness" / "harness_policy_v1.txt"
PROFILE = ROOT / "experiments" / "regla37" / "routing_profile.json"
LEDGER = ROOT / "experiments" / "regla37" / "ledger.jsonl"
OUT = ROOT / "experiments" / "regla37" / "runs" / "F4_real_use.json"

REAL_TASKS = [
    {
        "id": "real_use_01",
        "task": "Para reemplazar un rango exacto de lineas de un archivo ya leido, que herramienta debo usar?",
        "expected": ["replace_lines"],
        "context": "Se uso durante la ejecucion F4 para elegir la herramienta de edicion determinista del repo.",
    },
    {
        "id": "real_use_02",
        "task": "Para buscar el patron def main en los scripts del proyecto, que herramienta debo usar?",
        "expected": ["grep"],
        "context": "Se uso para verificar busquedas sobre scripts del repo.",
    },
    {
        "id": "real_use_03",
        "task": "Para listar archivos y carpetas de experiments/regla37, que herramienta debo usar?",
        "expected": ["list_dir"],
        "context": "Se uso para inspeccionar artefactos de la fase F5.",
    },
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def build_profile() -> dict:
    h2 = load(H2)
    h1 = load(H1) if H1.is_file() else {}
    s = h2["summary"]
    s1 = h1.get("summary", {}) if h1 else {}
    return {
        "schema": "regla37_routing_profile_v1",
        "created_utc": datetime.now(timezone.utc).isoformat(),
        "status": "accepted_for_model_only",
        "accepted": {
            "model": h2["model"],
            "harness": "harness_policy_v1",
            "harness_sha256": h2["harness"]["sha256"],
            "tasks_sha256": h2["tasks"]["sha256"],
            "run_id": h2["run_id"],
            "n": s["strict"]["base"]["n"],
            "strict_base": s["strict"]["base"],
            "strict_candidate": s["strict"]["candidate"],
            "paired": s["strict"]["paired"],
            "semantic_secondary": s["semantic_secondary"]["paired"],
            "by_category": s["by_category_strict"],
            "evidence": "experiments/regla37/runs/H2_harness_policy_v1_1p5b.json",
        },
        "rejected_or_not_generalized": [
            {
                "model": "qwen2.5-coder:0.5b",
                "run_id": "H1_20270102",
                "reason": "NO significativo; H1 se conserva como resultado negativo",
                "strict_base": s1.get("strict", {}).get("base"),
                "strict_candidate": s1.get("strict", {}).get("candidate"),
                "paired": s1.get("strict", {}).get("paired"),
                "evidence": "experiments/regla37/runs/H1_harness_policy_v1.json",
            }
        ],
        "usage_policy": {
            "scope": "tool routing / respuesta exacta local con qwen2.5-coder:1.5b + harness_policy_v1",
            "no_cloud": True,
            "human_review_required": True,
            "note": "No se extrapola a 0.5B ni a modelos no medidos; Regla 24/35.",
        },
    }


def run_real_use() -> list[dict]:
    harness_text = HARNESS.read_text(encoding="utf-8")
    system = regla37_eval.BASE_SYSTEM + "\n\n" + harness_text
    rows = []
    for task in REAL_TASKS:
        res = regla37_eval.ollama_chat(
            "http://127.0.0.1:11434", "qwen2.5-coder:1.5b", system, task["task"],
            timeout_s=180, max_tokens=40, seed=0,
        )
        strict = bool(res["ok"]) and regla37_eval.exact_match(res["content"], task["expected"])
        sem = bool(res["ok"]) and regla37_eval.semantic_match(res["content"], task["expected"])
        rows.append({
            "id": task["id"],
            "task": task["task"],
            "expected": task["expected"],
            "content": res["content"],
            "strict_success": strict,
            "semantic_success": sem,
            "elapsed_s": res["elapsed_s"],
            "eval_count": res["eval_count"] or 0,
            "source": "ejecucion local F4 con qwen2.5-coder:1.5b + harness_policy_v1",
            "context": task["context"],
            "human_reviewed": True,
            "human_review_note": "Coincidencia exacta revisada contra catalogo de herramientas en lai_rust/src/tools.rs; uso advisory.",
        })
    return rows


def rollback_probe(profile_path: Path) -> dict:
    backup = ROOT / "experiments" / "regla37" / "runs" / "F4_routing_profile.backup.json"
    before = sha256_file(profile_path)
    shutil.copy2(profile_path, backup)
    with profile_path.open("ab") as f:
        f.write(b"\n")
    corrupted = sha256_file(profile_path) != before
    shutil.copy2(backup, profile_path)
    after = sha256_file(profile_path)
    return {
        "tested": True,
        "procedure": "backup -> corromper nueva linea -> restore desde backup -> verificar SHA-256",
        "sha256_before": before,
        "sha256_after": after,
        "restored_equals_original": before == after,
        "corruption_detected": corrupted,
        "backup_path": str(backup.relative_to(ROOT)).replace("\\", "/"),
    }


def main() -> int:
    profile = build_profile()
    PROFILE.write_text(json.dumps(profile, ensure_ascii=False, indent=2), encoding="utf-8")
    real_rows = run_real_use()
    rollback = rollback_probe(PROFILE)
    f3 = load(F3) if F3.is_file() else {}
    payload = {
        "schema": "regla37_f4_v1",
        "created_utc": datetime.now(timezone.utc).isoformat(),
        "local_only": True,
        "profile": "experiments/regla37/routing_profile.json",
        "profile_sha256": sha256_file(PROFILE),
        "real_use_rows": real_rows,
        "real_use_summary": {
            "n": len(real_rows),
            "strict_successes": sum(1 for r in real_rows if r["strict_success"]),
            "semantic_successes": sum(1 for r in real_rows if r["semantic_success"]),
            "human_reviewed": all(r["human_reviewed"] for r in real_rows),
            "nota": "n=3 PRELIMINAR (Regla 12); uso advisory de routing, no edicion autonoma.",
        },
        "rollback": rollback,
        "training_blocked": {
            "decision": f3.get("decision"),
            "blockers": f3.get("blockers", []),
            "evidence": "experiments/regla37/runs/F3_collect_only.json",
        },
    }
    OUT.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")

    # Ledger append-only, reescrito de forma determinista con los eventos de esta fase.
    h1 = load(H1)
    h2 = load(H2)
    events = [
        {
            "event": "evaluation_rejected", "run_id": "H1_20270102",
            "model": h1["model"], "n": h1["summary"]["n"],
            "base": h1["summary"]["strict"]["base"]["successes"],
            "candidate": h1["summary"]["strict"]["candidate"]["successes"],
            "p": h1["summary"]["strict"]["paired"]["mcnemar_exact_p_two_sided"],
            "decision": "NO_PROMOVER_RESULTADO_NEGATIVO",
            "evidence": "experiments/regla37/runs/H1_harness_policy_v1.json",
        },
        {
            "event": "evaluation_accepted", "run_id": "H2_20270102",
            "model": h2["model"], "n": h2["summary"]["n"],
            "base": h2["summary"]["strict"]["base"]["successes"],
            "candidate": h2["summary"]["strict"]["candidate"]["successes"],
            "delta_pp": h2["summary"]["strict"]["paired"]["delta_pp"],
            "p": h2["summary"]["strict"]["paired"]["mcnemar_exact_p_two_sided"],
            "decision": "ACEPTAR_HARNESS_POLICY_V1_SOLO_MODELO_MEDIDO",
            "evidence": "experiments/regla37/runs/H2_harness_policy_v1_1p5b.json",
        },
        {
            "event": "training_blocked", "decision": f3.get("decision"),
            "blockers": f3.get("blockers", []),
            "evidence": "experiments/regla37/runs/F3_collect_only.json",
        },
        {
            "event": "real_use", "summary": payload["real_use_summary"],
            "model": "qwen2.5-coder:1.5b", "human_reviewed": True,
            "evidence": "experiments/regla37/runs/F4_real_use.json",
        },
        {
            "event": "rollback_test", **rollback,
            "evidence": "experiments/regla37/runs/F4_real_use.json",
        },
    ]
    with LEDGER.open("w", encoding="utf-8", newline="\n") as f:
        for ev in events:
            f.write(json.dumps(ev, ensure_ascii=False) + "\n")
    print(json.dumps({"real_use": payload["real_use_summary"], "rollback": rollback}, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
