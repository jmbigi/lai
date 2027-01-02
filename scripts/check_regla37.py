#!/usr/bin/env python3
"""Checker determinista de la Regla 37 (modelos locales para desarrollo de LAI).

No sustituye a los checkers existentes: audita los cinco procesos del numeral 2
de la Regla 37 con sus artefactos y evidencia local reciente.

Estados:
- CUMPLE: artefacto + evidencia local verificable y fresca.
- PARCIAL: artefacto/evidencia presente, pero falta integración o ejecución real.
- BLOQUEADO: proceso no ejecutable en este host por limitación declarada y
  documentada (p. ej. sin PEFT/GPU/servicio Linux). No se inventan KPIs.
- OBSOLETO: la evidencia supera la ventana de frescura.
- SIN_EVIDENCIA: falta un artefacto crítico.

Códigos de salida:
- 0: evidencia presente (aunque el veredicto sea PARCIAL/BLOQUEADO).
- 1: --require-cumple y el veredicto no es CUMPLE.
- 2: falta evidencia crítica o hay JSON inválido.
"""
from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MAX_AGE_DAYS = 30
FIVE_PROCESSES = ["a_servicio_kpis", "b_evaluacion_real", "c_routing_medido", "d_herramientas", "e_revision"]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def load_json(path: Path) -> tuple[dict[str, Any] | None, str | None]:
    try:
        return json.loads(path.read_text(encoding="utf-8")), None
    except Exception as exc:  # noqa: BLE001
        return None, f"{type(exc).__name__}: {exc}"


def file_age_days(path: Path, now: dt.datetime | None = None) -> float:
    now = now or dt.datetime.now(dt.timezone.utc)
    mtime = dt.datetime.fromtimestamp(path.stat().st_mtime, tz=dt.timezone.utc)
    return max(0.0, (now - mtime).total_seconds() / 86400.0)


def _fresh(path: Path, max_age_days: int, now: dt.datetime | None = None) -> bool:
    return path.is_file() and file_age_days(path, now=now) <= max_age_days


def _p(state: str, artifacts: list[str], evidence: list[str], notes: list[str]) -> dict[str, Any]:
    return {"status": state, "artifacts": artifacts, "evidence": evidence, "notes": notes}


def _process_a(root: Path, exp: Path, max_age_days: int, now: dt.datetime | None) -> dict[str, Any]:
    script = root / "scripts" / "training_service.py"
    if not script.is_file():
        return _p("SIN_EVIDENCIA", [], [], ["falta scripts/training_service.py"])
    text = script.read_text(encoding="utf-8", errors="replace")
    required = ["def run_cycle(", "def evaluate_pair(", "def decide(", "def promote(", "def collect_only_payload("]
    missing = [name for name in required if name not in text]
    artifacts = ["scripts/training_service.py"]
    notes: list[str] = []
    if missing:
        notes.append(f"training_service.py no define: {', '.join(missing)}")
    f3 = exp / "runs" / "F3_collect_only.json"
    if not f3.is_file():
        return _p("SIN_EVIDENCIA", artifacts, [], notes + ["falta experiments/regla37/runs/F3_collect_only.json"])
    artifacts.append("experiments/regla37/runs/F3_collect_only.json")
    payload, err = load_json(f3)
    if err or payload is None:
        return _p("SIN_EVIDENCIA", artifacts, [], notes + [f"F3_collect_only.json invalido: {err}"])
    service_files = payload.get("service_files", {})
    has_kpis = bool(service_files.get("kpis.json")) and bool(service_files.get("registry.jsonl"))
    fresh = _fresh(f3, max_age_days, now)
    if payload.get("decision") == "blocked_env":
        notes.append("entrenamiento/promocion bloqueados en este host; no se inventan KPIs ni ciclos")
        if not has_kpis:
            notes.append("sin registry.jsonl ni kpis.json en el host (Regla 24/30)")
        return _p("BLOQUEADO" if fresh else "OBSOLETO", artifacts, ["experiments/regla37/runs/F3_collect_only.json"], notes)
    if has_kpis and fresh and not missing:
        notes.append("servicio con KPIs presentes y evidencia fresca")
        return _p("CUMPLE", artifacts, ["experiments/regla37/runs/F3_collect_only.json"], notes)
    notes.append("servicio sin evidencia completa de KPIs/promocion")
    return _p("PARCIAL", artifacts, ["experiments/regla37/runs/F3_collect_only.json"], notes)


def _process_b(root: Path, exp: Path, max_age_days: int, now: dt.datetime | None) -> dict[str, Any]:
    prereg_h1 = exp / "prereg" / "H1_harness_policy_v1.json"
    run_h1 = exp / "runs" / "H1_harness_policy_v1.json"
    prereg_h2 = exp / "prereg" / "H2_harness_policy_v1_1p5b.json"
    run_h2 = exp / "runs" / "H2_harness_policy_v1_1p5b.json"
    artifacts = [
        "experiments/regla37/prereg/H1_harness_policy_v1.json",
        "experiments/regla37/runs/H1_harness_policy_v1.json",
        "experiments/regla37/prereg/H2_harness_policy_v1_1p5b.json",
        "experiments/regla37/runs/H2_harness_policy_v1_1p5b.json",
    ]
    missing = [a for a in artifacts if not (root / a).is_file()]
    if missing:
        return _p("SIN_EVIDENCIA", [a for a in artifacts if a not in missing], [], [f"faltan: {', '.join(missing)}"])
    payload, err = load_json(run_h2)
    if err or payload is None:
        return _p("SIN_EVIDENCIA", artifacts, [], [f"H2 invalido: {err}"])
    summary = payload.get("summary", {})
    strict = summary.get("strict", {})
    base = strict.get("base", {})
    cand = strict.get("candidate", {})
    paired = strict.get("paired", {})
    p_value = paired.get("mcnemar_exact_p_two_sided")
    n = int(paired.get("n") or 0)
    notes: list[str] = []
    fresh = _fresh(run_h2, max_age_days, now) and _fresh(prereg_h2, max_age_days, now)
    if not fresh:
        return _p("OBSOLETO", artifacts, ["experiments/regla37/runs/H2_harness_policy_v1_1p5b.json"], ["evidencia H2 fuera de ventana de frescura"])
    ok = (
        n >= 30
        and p_value is not None
        and float(p_value) < 0.05
        and int(paired.get("discordant_base_only") or 0) == 0
        and float(paired.get("delta") or 0) > 0
    )
    notes.append(
        f"H2 n={n}: base {base.get('successes')}/{base.get('n')} -> candidato {cand.get('successes')}/{cand.get('n')}; "
        f"delta={paired.get('delta_pp')} pp; McNemar p={p_value}"
    )
    # La prueba exploratoria H1 (0.5b) fue negativa y debe conservarse visible.
    h1, h1_err = load_json(run_h1)
    if not h1_err and h1:
        h1_p = h1.get("summary", {}).get("strict", {})
        notes.append(
            "H1 0.5b negativo/no generalizado: "
            f"{h1_p.get('base', {}).get('successes')}/{h1_p.get('base', {}).get('n')} vs "
            f"{h1_p.get('candidate', {}).get('successes')}/{h1_p.get('candidate', {}).get('n')}"
        )
    # Regla 39: el modelo/adaptador promovido debe conservar evidencia E2E.
    model_doc = root / "DOCS" / "MODELOS_LOCALES.md"
    if not model_doc.is_file() or "v15" not in model_doc.read_text(encoding="utf-8", errors="replace") or "CUMPLE" not in model_doc.read_text(encoding="utf-8", errors="replace"):
        notes.append("Regla 39: falta evidencia documentada de adaptador v15 CUMPLE")
        return _p("PARCIAL", artifacts, ["experiments/regla37/runs/H2_harness_policy_v1_1p5b.json"], notes + ["precondicion Regla 39 no verificada en DOCS/MODELOS_LOCALES.md"])
    notes.append("Regla 39: evidencia v15 CUMPLE presente; el candidato H2 es arnes/politica, no pesos nuevos")
    if ok:
        return _p("CUMPLE", artifacts, ["experiments/regla37/runs/H2_harness_policy_v1_1p5b.json"], notes)
    notes.append("H2 no cumple mejora significativa/no regresion")
    return _p("PARCIAL", artifacts, ["experiments/regla37/runs/H2_harness_policy_v1_1p5b.json"], notes)


def _use_field(event: dict[str, Any], key: str) -> int:
    """Lee un campo de uso real, anidado en `summary` o plano (Regla 24)."""
    summary = event.get("summary") if isinstance(event.get("summary"), dict) else {}
    return int(summary.get(key, event.get(key)) or 0)


def _integrated_profile(root: Path, accepted: dict[str, Any]) -> tuple[bool, str]:
    """Valida la integracion estructural del perfil medido en `lai_models.json`.

    Antes bastaba la subcadena "regla37" (cualquier id incompleto pasaba);
    hoy exige coherencia real con `routing_profile.json` (Regla 24/38):
    modelo igual, `measured: true`, rate y n identicos a la evidencia,
    endpoint loopback (Regla 4), `task_classes` no vacias y alcance
    declarado del harness aceptado.
    """
    path = root / "lai_models.json"
    if not path.is_file():
        return False, "falta lai_models.json"
    try:
        data = json.loads(path.read_text(encoding="utf-8", errors="replace"))
    except json.JSONDecodeError as exc:
        return False, f"lai_models.json invalido: {exc}"
    profiles = data.get("profiles") if isinstance(data, dict) else data
    if not isinstance(profiles, list):
        return False, "lai_models.json sin lista profiles"
    model = str(accepted.get("model") or "")
    harness = str(accepted.get("harness") or "harness_policy_v1")
    want_rate = (accepted.get("strict_candidate") or {}).get("rate")
    want_n = accepted.get("n")
    for p in profiles:
        if not isinstance(p, dict) or str(p.get("model", "")) != model:
            continue
        ident = str(p.get("id", "?"))
        if p.get("measured") is not True:
            return False, f"perfil {ident}: measured no es true"
        rate = p.get("measured_success_rate")
        if isinstance(rate, bool) or not isinstance(rate, (int, float)):
            return False, f"perfil {ident}: measured_success_rate no numerico"
        if isinstance(want_rate, (int, float)) and abs(float(rate) - float(want_rate)) > 1e-2:
            return False, f"perfil {ident}: rate {rate} no coherente con la evidencia {want_rate}"
        n = p.get("measured_sample_size")
        if isinstance(n, bool) or not isinstance(n, int):
            return False, f"perfil {ident}: measured_sample_size no entero"
        if isinstance(want_n, int) and n != want_n:
            return False, f"perfil {ident}: n={n} no coherente con la evidencia n={want_n}"
        endpoint = str(p.get("endpoint", ""))
        if "127.0.0.1" not in endpoint and "localhost" not in endpoint:
            return False, f"perfil {ident}: endpoint no loopback (Regla 4)"
        tasks = p.get("task_classes")
        if not isinstance(tasks, list) or not tasks:
            return False, f"perfil {ident}: task_classes vacias"
        if harness not in str(p.get("evidence", "")):
            return False, f"perfil {ident}: evidence sin alcance {harness}"
        return True, f"perfil integrado {ident}: rate={rate} n={n} coherente con routing_profile"
    return False, f"sin perfil medido de {model} en lai_models.json"


def _process_c(root: Path, exp: Path, max_age_days: int, now: dt.datetime | None) -> dict[str, Any]:
    profile = exp / "routing_profile.json"
    f4 = exp / "runs" / "F4_real_use.json"
    ledger = exp / "ledger.jsonl"
    artifacts = ["experiments/regla37/routing_profile.json", "experiments/regla37/runs/F4_real_use.json", "experiments/regla37/ledger.jsonl"]
    missing = [a for a in artifacts if not (root / a).is_file()]
    if missing:
        return _p("SIN_EVIDENCIA", [a for a in artifacts if a not in missing], [], [f"faltan: {', '.join(missing)}"])
    prof, err = load_json(profile)
    f4p, f4err = load_json(f4)
    if err or f4err or prof is None or f4p is None:
        return _p("SIN_EVIDENCIA", artifacts, [], [f"JSON invalido: {err or f4err}"])
    events: list[dict[str, Any]] = []
    for line in ledger.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.strip():
            try:
                events.append(json.loads(line))
            except json.JSONDecodeError:
                pass
    real_use = [e for e in events if e.get("event") == "real_use"]
    rollback = [e for e in events if e.get("event") == "rollback_test"]
    notes: list[str] = []
    if not _fresh(profile, max_age_days, now) or not _fresh(f4, max_age_days, now):
        return _p("OBSOLETO", artifacts, ["experiments/regla37/runs/F4_real_use.json"], ["evidencia de routing/uso fuera de ventana de frescura"])
    accepted = str(prof.get("status", "")).startswith("accepted")
    if not accepted or not real_use:
        return _p("PARCIAL", artifacts, ["experiments/regla37/runs/F4_real_use.json"], ["sin perfil aceptado o sin uso real registrado"])
    n_use = sum(_use_field(e, "n") for e in real_use)
    strict_ok = all(_use_field(e, "strict_successes") >= 1 for e in real_use)
    accepted_obj = prof.get("accepted") if isinstance(prof.get("accepted"), dict) else {}
    model = str(accepted_obj.get("model") or "modelo aceptado")
    harness = str(accepted_obj.get("harness") or "harness_policy_v1")
    notes.append(f"perfil aceptado solo para {model} + {harness}; uso real n={n_use} (PRELIMINAR)")
    notes.append(f"rollback probado: {bool(rollback)}")
    # Integracion estructural: antes bastaba la subcadena "regla37" (cualquier
    # id incompleto pasaba); hoy exige coherencia con routing_profile.json
    # (Regla 24/38): modelo igual, measured true, rate y n identicos a la
    # evidencia, endpoint loopback (Regla 4), task_classes y alcance harness.
    integrated, detail = _integrated_profile(root, accepted_obj)
    notes.append(detail)
    if integrated and strict_ok:
        return _p("CUMPLE", artifacts, ["experiments/regla37/runs/F4_real_use.json", "experiments/regla37/ledger.jsonl"], notes)
    notes.append("PARCIAL: uso advisory/experimental; integracion estructural del perfil en lai_models.json no verificada")
    return _p("PARCIAL", artifacts, ["experiments/regla37/runs/F4_real_use.json", "experiments/regla37/ledger.jsonl"], notes)


def _process_d(root: Path, exp: Path, max_age_days: int, now: dt.datetime | None) -> dict[str, Any]:
    ev = exp / "tools_evidence.json"
    if not ev.is_file():
        return _p("SIN_EVIDENCIA", [], [], ["falta experiments/regla37/tools_evidence.json"])
    payload, err = load_json(ev)
    if err or payload is None:
        return _p("SIN_EVIDENCIA", ["experiments/regla37/tools_evidence.json"], [], [f"tools_evidence.json invalido: {err}"])
    artifacts = ["experiments/regla37/tools_evidence.json", "experiments/regla37/runs/L1_localizer.json"]
    notes: list[str] = []
    fresh = _fresh(ev, max_age_days, now) and _fresh(exp / "runs" / "L1_localizer.json", max_age_days, now)
    if not fresh:
        return _p("OBSOLETO", artifacts, ["experiments/regla37/runs/L1_localizer.json"], ["evidencia de herramientas fuera de ventana de frescura"])
    localizer = payload.get("localizer") or payload.get("tool") or {}
    raw = payload.get("raw_output") or payload.get("evidence", {}).get("raw_output") if isinstance(payload.get("evidence"), dict) else payload.get("raw_output")
    notes.append("evidencia local: lai locate (BM25 determinista, no red neuronal)")
    notes.append("limite declarado: repo-map no encontro archivos nuevos no indexados; no se usa como evidencia")
    # Comprobar que existen los modulos integrados, sin afirmar ejecucion neuronal no verificada.
    neural_paths = [
        "lai_rust/src/tool_classifier.rs",
        "lai_rust/src/tool_rag.rs",
        "lai_rust/src/localizer.rs",
        "lai_rust/src/world_model.rs",
        "lai_rust/src/repomap.rs",
    ]
    present = [p for p in neural_paths if (root / p).is_file()]
    notes.append(f"modulos presentes: {', '.join(present)}")
    if "lai locate" in str(payload).lower() and present:
        # Al no haber ejecutado DeBERTa/embeddings en este host, el estado honesto es PARCIAL.
        notes.append("PARCIAL: solo localizer BM25 ejecutado en este host; clasificador neuronal/embeddings no medidos hoy")
        return _p("PARCIAL", artifacts, ["experiments/regla37/runs/L1_localizer.json"], notes)
    return _p("PARCIAL", artifacts, [], notes + ["sin evidencia local verificable suficiente"])


def _process_e(root: Path, exp: Path, max_age_days: int, now: dt.datetime | None) -> dict[str, Any]:
    checker = root / "scripts" / "check_regla37.py"
    tests = root / "scripts" / "test_check_regla37.py"
    progress = root / "scripts" / "progress_review.py"
    missing = []
    if not checker.is_file():
        missing.append("scripts/check_regla37.py")
    if not tests.is_file():
        missing.append("scripts/test_check_regla37.py")
    if not progress.is_file():
        missing.append("scripts/progress_review.py")
    if missing:
        return _p("SIN_EVIDENCIA", [m for m in missing if (root / m).is_file()], [], [f"faltan: {', '.join(missing)}"])
    progress_text = progress.read_text(encoding="utf-8", errors="replace")
    notes: list[str] = []
    if "check_regla37" not in progress_text:
        notes.append("progress_review.py aun no integra check_regla37")
        return _p("PARCIAL", ["scripts/check_regla37.py", "scripts/test_check_regla37.py", "scripts/progress_review.py"], [], notes)
    docs = list((root / "DOCS").glob("*REGLA37*.md")) + list((root / "DOCS").glob("*Regla37*.md"))
    notes.append(f"documentos Regla 37 presentes: {len(docs)}")
    notes.append("revision determinista integrada en progress_review.py; Regla 38 test falla-antes/pasa-despues en scripts/test_check_regla37.py")
    return _p("CUMPLE", ["scripts/check_regla37.py", "scripts/test_check_regla37.py", "scripts/progress_review.py"], [str(d.relative_to(root)).replace("\\", "/") for d in docs], notes)


def evaluate(root: Path = ROOT, max_age_days: int = DEFAULT_MAX_AGE_DAYS, now: dt.datetime | None = None) -> dict[str, Any]:
    root = Path(root)
    exp = root / "experiments" / "regla37"
    processes = {
        "a_servicio_kpis": _process_a(root, exp, max_age_days, now),
        "b_evaluacion_real": _process_b(root, exp, max_age_days, now),
        "c_routing_medido": _process_c(root, exp, max_age_days, now),
        "d_herramientas": _process_d(root, exp, max_age_days, now),
        "e_revision": _process_e(root, exp, max_age_days, now),
    }
    counts = {k: 0 for k in ("CUMPLE", "PARCIAL", "BLOQUEADO", "OBSOLETO", "SIN_EVIDENCIA")}
    for p in processes.values():
        counts[p["status"]] = counts.get(p["status"], 0) + 1
    if counts["SIN_EVIDENCIA"] > 0:
        verdict = "SIN_EVIDENCIA"
    elif counts["CUMPLE"] == len(FIVE_PROCESSES):
        verdict = "CUMPLE"
    else:
        verdict = "PARCIAL"
    return {
        "schema": "regla37_check_v1",
        "fecha": dt.datetime.now(dt.timezone.utc).isoformat(),
        "max_age_days": max_age_days,
        "verdict": verdict,
        "processes_ok": counts["CUMPLE"],
        "total_processes": len(FIVE_PROCESSES),
        "counts": counts,
        "processes": processes,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Checker determinista Regla 37")
    ap.add_argument("--root", type=Path, default=ROOT)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--require-cumple", action="store_true")
    ap.add_argument("--max-age-days", type=int, default=DEFAULT_MAX_AGE_DAYS)
    args = ap.parse_args(argv)
    result = evaluate(args.root, max_age_days=args.max_age_days)
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print(f"Regla 37: {result['verdict']} ({result['processes_ok']}/{result['total_processes']} CUMPLE)")
        for name in FIVE_PROCESSES:
            p = result["processes"][name]
            print(f"- {name}: {p['status']}")
            for note in p["notes"]:
                print(f"    {note}")
        print(f"conteo: {result['counts']}")
    if result["verdict"] == "SIN_EVIDENCIA":
        return 2
    if args.require_cumple and result["verdict"] != "CUMPLE":
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
