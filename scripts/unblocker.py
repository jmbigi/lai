#!/usr/bin/env python3
"""Desbloqueador anti-excusas (Regla 31) para los agentes de desarrollo de lai.

Objetivo: impedir que un LLM/agente declare «no se puede» sin evidencia. Ante un
bloqueo debe (1) diagnosticarlo, (2) intentar alternativas locales seguras y
acotadas, (3) registrar cada intento con su resultado y (4) solo entonces
escalar con una petición concreta. Las alternativas nunca pueden violar las P0
(nada de sudo, cloud obligatorio, destrucción o secretos).

Uso CLI:
    python3 scripts/unblocker.py --error "CUDA out of memory"
    python3 scripts/unblocker.py --claim "no se puede entrenar el 3B" \
        --attempts "probé fp16 (OOM)" --attempts "probé QLoRA (funciona)"
    python3 scripts/unblocker.py --kpis experiments/especializacion/service
"""

from __future__ import annotations

import argparse
import json
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
from pathlib import Path

QUALITY_MARKERS = ("minería", "mineria", "investigación", "investigacion", "innovación",
                   "innovacion", "hipótesis", "hipotesis", "experimento", "arxiv", "doi",
                   "lecciones", "medición", "medicion", "variante")

EXCUSE_MARKERS = (
    "no se puede",
    "no puedo",
    "imposible",
    "no hay forma",
    "no es posible",
    "no hay manera",
    "bloqueado",
)


@dataclass(frozen=True)
class Diagnosis:
    code: str
    action: str
    can_retry: bool
    detail: str
    alternatives: tuple[str, ...]


ALTERNATIVES = {
    "oom": (
        "reintentar con QLoRA 4-bit",
        "reducir max-seq-len o batch",
        "usar un modelo local menor",
        "entrenar en CPU si el tiempo lo permite",
    ),
    "missing_asset": (
        "buscar en la caché local (HF/Ollama/gguf)",
        "restaurar desde best/history",
        "regenerar con el pipeline local",
        "usar otro artefacto equivalente ya presente",
    ),
    "timeout": (
        "reducir paralelismo o n",
        "esperar a que baje la contención",
        "mover la inferencia a GPU/Ollama",
        "acotar la tarea o el contexto",
    ),
    "endpoint_down": (
        "arrancar el servidor local",
        "cambiar a otro puerto/modelo local",
        "esperar y reintentar",
        "usar llama.cpp en CPU",
    ),
    "stagnation": (
        "recolectar datos nuevos verificados",
        "cambiar la receta (estilos/recuperación)",
        "revisar el guardián y la potencia",
        "escalar a revisión humana con el informe",
    ),
    "truncated_row": (
        "omitir la fila truncada y contarla en metrics",
        "reducir max_seq_len o el prompt de la fila",
        "regenerar datos mas cortos",
        "reintentar el entrenamiento",
    ),
    "subprocess_failed": (
        "leer el log completo",
        "reproducir el fallo en pequeño",
        "corregir la causa concreta",
        "reintentar una vez",
    ),
    "no_gpu": (
        "usar CPU con un modelo menor",
        "usar Ollama/llama.cpp (GPU si está disponible)",
        "reducir el alcance del experimento",
        "esperar a que la GPU se libere",
    ),
    "license": (
        "medir con licencia research sin desplegar",
        "usar un modelo Apache-2.0 equivalente",
        "documentar la restricción y no distribuirlo",
    ),
    "unknown": (
        "leer el log completo",
        "reproducir el problema aislado",
        "buscar una utilidad existente en el repo",
        "escalar con evidencia y una petición concreta",
    ),
}


def _diag(code: str, action: str, can_retry: bool, detail: str) -> Diagnosis:
    return Diagnosis(code, action, can_retry, detail, ALTERNATIVES.get(code, ALTERNATIVES["unknown"]))


def diagnose(error: str, context: dict | None = None) -> Diagnosis:
    text = (error or "").lower()
    context = context or {}
    if "out of memory" in text or "cuda oom" in text:
        return _diag("oom", "retry_qlora", True,
                     "La GPU no cabe: reintentar con QLoRA 4-bit (desviación documentada).")
    if "no usable gpu" in text or "sin gpu" in text or "cuda no disponible" in text:
        return _diag("no_gpu", "use_cpu_or_wait", True,
                     "No hay GPU utilizable: usar CPU/modelo menor o esperar; no es excusa para no medir.")
    if "license" in text or "licencia" in text:
        return _diag("license", "measure_only", False,
                     "Licencia restrictiva: medir sin desplegar o usar un equivalente abierto.")
    if "truncada" in text or "truncated" in text:
        return _diag("truncated_row", "filter_rows", True,
                     "Una fila no cabe en max_seq_len: omitirla y reintentar; no abortar el entrenamiento.")
    if "no such file" in text or "falta" in text or "not found" in text:
        return _diag("missing_asset", "restore_or_escalate", True,
                     "Falta un artefacto: restaurarlo o regenerarlo; si no existe, escalar con la ruta.")
    if "timed out" in text or "timeout" in text:
        return _diag("timeout", "wait_and_retry", True,
                     "Timeout: reducir contención/paralelismo y reintentar una vez.")
    if "connection refused" in text or "no responde" in text or "endpoint" in text:
        return _diag("endpoint_down", "wait_and_retry", True,
                     "Endpoint local caído: arrancarlo o esperar y reintentar.")
    if "12 ciclos" in text or "estanc" in text:
        return _diag("stagnation", "collect_only", False,
                     "Estancamiento: recolectar datos y pedir revisión; no forzar promociones.")
    if "rc=1" in text or "falló" in text or "fallo" in text:
        return _diag("subprocess_failed", "inspect_log", True,
                     "Un subproceso falló: leer el log, corregir y reintentar una vez.")
    return _diag("unknown", "escalate", False,
                 f"Bloqueo no clasificado en fase {context.get('phase', '?')}: escalar con evidencia.")


def knowledge_mining_plan(topic: str, context: dict | None = None) -> dict:
    """Plan obligatorio de minería de conocimiento e innovación ante un bloqueo.

    No es una búsqueda simulada: es la lista de fuentes y pasos que el agente
    debe ejecutar y registrar antes de escalar.
    """
    context = context or {}
    return {
        "topic": topic,
        "local_sources": [
            ".docs/knowledge/ (conocimiento versionado)",
            "DOCS/ (mediciones, cambios, decisiones)",
            ".docs/lessons/2026.yaml (fallos y recomendaciones)",
            "DOCS/decisions/ (ADRs)",
            "experiments/**/runs/*.json (mediciones crudas)",
        ],
        "external_sources": [
            "documentación oficial de la herramienta/modelo",
            "papers primarios con DOI/arXiv (Reglas 17 y 25)",
            "benchmarks reproducibles; nunca cifras de memoria",
        ],
        "steps": [
            "buscar qué se midió antes sobre este problema exacto",
            "identificar el supuesto no probado o la alternativa no intentada",
            "formular una hipótesis falsable y pre-registrar el criterio",
            "ejecutar la variante nueva con evidencia reproducible",
            "publicar el resultado, con o sin acuerdo (Regla 18)",
        ],
        "context": context,
    }


def is_excuse(claim: str) -> bool:
    text = (claim or "").lower()
    return any(marker in text for marker in EXCUSE_MARKERS)


def challenge(claim: str, attempts: list[str]) -> dict:
    """Evalúa si un «no se puede» es una excusa o una escalada válida.

    Se exige evidencia de al menos dos alternativas locales distintas. Sin eso,
    el veredicto es `excusa_rechazada`.
    """
    diag = diagnose(claim, {"phase": "claim"})
    evidence = [item.strip() for item in attempts if item and item.strip()]
    if not is_excuse(claim):
        return {
            "verdict": "no_es_excusa",
            "claim": claim,
            "attempts": evidence,
            "alternatives": list(diag.alternatives),
            "message": "La afirmación no es un «no se puede»; aun así debe llevar evidencia.",
        }
    quality = [
        item for item in evidence
        if any(marker in item.lower() for marker in QUALITY_MARKERS)
    ]
    if len(evidence) < 2 or not quality:
        return {
            "verdict": "excusa_rechazada",
            "claim": claim,
            "attempts": evidence,
            "alternatives": list(diag.alternatives),
            "message": (
                "Excusa rechazada: se exigen al menos dos intentos locales y uno de "
                "minería de conocimiento/innovación (lecciones, mediciones previas, "
                "fuente primaria o variante nueva pre-registrada). Reintentar lo mismo "
                "no cuenta."
            ),
            "knowledge_plan": knowledge_mining_plan(claim),
        }
    return {
        "verdict": "escalada_valida",
        "claim": claim,
        "attempts": evidence,
        "alternatives": list(diag.alternatives),
        "quality_attempts": quality,
        "message": (
            "Se intentaron alternativas con evidencia, incluida una ruta de "
            "conocimiento/innovación; la escalada es aceptable."
        ),
    }


def escalation_markdown(diag: Diagnosis, context: dict | None = None) -> str:
    context = context or {}
    stamp = datetime.now(timezone.utc).isoformat()
    alternatives = "\n".join(f"  - {item}" for item in diag.alternatives)
    return (
        f"## Bloqueo no resuelto — {stamp}\n\n"
        f"- Código: `{diag.code}`\n- Acción intentada: `{diag.action}`\n"
        f"- Detalle: {diag.detail}\n- Fase: `{context.get('phase')}` · ciclo {context.get('cycle')}\n\n"
        f"Alternativas que deben constar como intentadas:\n{alternatives}\n\n"
        "**Petición concreta al operador:** revisar el log, la GPU/recursos y los "
        "artefactos; el servicio no fuerza una promoción ni declara éxito sin verificación.\n"
    )


def kpi_snapshot(service_dir: Path) -> dict:
    registry = service_dir / "registry.jsonl"
    rows = []
    if registry.exists():
        rows = [json.loads(line) for line in registry.read_text(encoding="utf-8").splitlines() if line.strip()]
    # Un ciclo cuenta si completó su decisión (accepted True/False); los errores
    # se cuentan aparte para no inflar los ciclos.
    cycles = [
        row for row in rows
        if row.get("type") != "heartbeat" and isinstance(row.get("accepted"), bool)
    ]
    accepted = sum(1 for row in cycles if row.get("accepted") is True)
    rejected = sum(1 for row in cycles if row.get("accepted") is False)
    errors = sum(1 for row in rows if row.get("type") == "error")
    from datetime import datetime, timezone

    cutoff = datetime.now(timezone.utc).timestamp() - 24 * 3600
    errors_24h = 0
    for row in rows:
        if row.get("type") != "error" or not row.get("at"):
            continue
        try:
            stamp = datetime.fromisoformat(row["at"].replace("Z", "+00:00")).timestamp()
        except ValueError:
            continue
        if stamp >= cutoff:
            errors_24h += 1
    dataset = service_dir / "dataset.jsonl"
    rows_dataset = 0
    if dataset.exists():
        rows_dataset = sum(1 for line in dataset.read_text(encoding="utf-8").splitlines() if line.strip())
    prereg = service_dir / "knowledge_preregistry"
    prereg_count = len(list(prereg.glob("*.md"))) if prereg.exists() else 0
    ledger = service_dir / "knowledge.jsonl"
    tried: set[str] = set()
    if ledger.exists():
        for line in ledger.read_text(encoding="utf-8").splitlines():
            if line.strip():
                tried.add(json.loads(line).get("hypothesis_id", ""))
    pending = None
    try:
        import importlib.util
        import sys

        scripts_dir = Path(__file__).resolve().parent
        if str(scripts_dir) not in sys.path:
            sys.path.insert(0, str(scripts_dir))
        spec = importlib.util.spec_from_file_location(
            "research_miner_for_kpis", scripts_dir / "research_miner.py"
        )
        module = importlib.util.module_from_spec(spec)
        assert spec.loader is not None
        sys.modules[spec.name] = module
        spec.loader.exec_module(module)
        pending = len(
            [item for item in module.open_questions(service_dir)
             if item["hypothesis_id"] not in tried]
        )
    except (ImportError, OSError, AssertionError):
        pending = None
    return {
        "cycles": len(cycles),
        "accepted": accepted,
        "rejected": rejected,
        "acceptance_rate": round(accepted / len(cycles), 3) if cycles else None,
        "errors": errors,
        "errors_24h": errors_24h,
        "dataset_rows": rows_dataset,
        "last_accepted_cycle": max(
            (
                row["cycle"]
                for row in cycles
                if row.get("accepted") is True and isinstance(row.get("cycle"), int)
            ),
            default=None,
        ),
        "preregistries": prereg_count,
        "pending_hypotheses": pending,
        "knowledge_entries": len(tried) - (1 if "" in tried else 0),
        "generated_at": datetime.now(timezone.utc).isoformat(),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--error", default="")
    parser.add_argument("--claim", default="")
    parser.add_argument("--attempts", action="append", default=[])
    parser.add_argument("--phase", default="?")
    parser.add_argument("--cycle", type=int, default=0)
    parser.add_argument("--kpis", default=None, help="directorio del servicio")
    args = parser.parse_args(argv)
    if args.kpis:
        print(json.dumps(kpi_snapshot(Path(args.kpis)), indent=2, ensure_ascii=False))
        return 0
    if args.claim:
        print(json.dumps(challenge(args.claim, args.attempts), indent=2, ensure_ascii=False))
        return 0
    diag = diagnose(args.error, {"phase": args.phase, "cycle": args.cycle})
    print(json.dumps(asdict(diag), indent=2, ensure_ascii=False))
    if diag.action == "escalate":
        print(escalation_markdown(diag, {"phase": args.phase, "cycle": args.cycle}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())