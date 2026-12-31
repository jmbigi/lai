#!/usr/bin/env python3
"""Minería de conocimiento e innovación integrada en el servicio (Regla 31).

Cada ciclo de investigación:

1. **Mina** las fuentes locales (lecciones, mediciones, ADRs, registro del
   servicio) para encontrar problemas abiertos y lo ya probado.
2. **Formula** una hipótesis falsable con una única variable a cambiar.
3. **Pre-registra** la predicción y el criterio antes de medir.
4. **Registra** el resultado (a favor o en contra) en un libro de conocimiento
   append-only, junto al ciclo del servicio que lo midió.

No envía nada a la nube. No inventa fuentes. Una hipótesis sin resultado medido
se queda como «pendiente», nunca como «validada».

Uso:
    python3 scripts/research_miner.py --service experiments/especializacion/service
    python3 scripts/research_miner.py --propose
    python3 scripts/research_miner.py --ledger
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LESSONS = ROOT / ".docs" / "lessons" / "2026.yaml"
DOCS = ROOT / "DOCS"

# Recetas candidatas: UNA variable por hipótesis, todas locales y reversibles.
# Se agrupan en olas para que el servicio tenga investigación sostenida: si una
# ola se agota, la siguiente ajusta los mismos ejes con otro régimen.
RECIPES = {
    "more_recovery": {
        "variable": "proporción de datos de recuperación en el dataset del ciclo",
        "knob": {"max_recovery": 24, "max_new": 16},
        "prediction": "más recuperación de fallos reales mejora guard_style sin bajar guard_id",
        "falsation": "cand_style < best_style o cand_id < best_id en el guardián",
        "source": "L-2026-145 (diversidad) + fallo real capturado en recovery_flywheel",
    },
    "more_new": {
        "variable": "proporción de datos nuevos del flywheel",
        "knob": {"max_new": 32, "max_recovery": 8},
        "prediction": "más datos nuevos verificados mejoran guard_id sin bajar guard_style",
        "falsation": "cand_id < best_id o cand_style < best_style",
        "source": "rejection sampling (arXiv:2305.02301)",
    },
    "balanced": {
        "variable": "reparto equilibrado flywheel/recuperación",
        "knob": {"max_new": 16, "max_recovery": 16},
        "prediction": "el reparto equilibrado mejora ambos guardianes",
        "falsation": "cand_id < best_id o cand_style < best_style",
        "source": "L-2026-145 + recuperación real",
    },
    "lower_lr": {
        "variable": "tasa de aprendizaje del candidato",
        "knob": {"lr": "3e-5"},
        "prediction": "una lr menor reduce el sobreajuste al estilo y mejora guard_style",
        "falsation": "cand_style <= best_style con mismo guard_id",
        "source": "Biderman, LoRA Learns Less and Forgets Less (arXiv:2405.09673)",
    },
    "higher_lr": {
        "variable": "tasa de aprendizaje del candidato",
        "knob": {"lr": "8e-5"},
        "prediction": "una lr mayor acelera el ajuste y mejora guard_id",
        "falsation": "cand_id <= best_id o inestabilidad de loss",
        "source": "barrido local; contraste de lower_lr",
    },
    "more_epochs": {
        "variable": "épocas de entrenamiento",
        "knob": {"epochs": 3.0},
        "prediction": "una época más con early stopping reduce eval_loss y mejora guard_id",
        "falsation": "cand_id <= best_id o early stop en la misma época",
        "source": "Hoffmann et al. (arXiv:2203.15556): rendimientos decrecientes",
    },
    "rank32": {
        "variable": "rango LoRA",
        "knob": {"rank": 32},
        "prediction": "más rango captura mejor la recuperación y mejora guard_style",
        "falsation": "cand_style <= best_style sin ganancia en guard_id",
        "source": "Hu et al., LoRA (arXiv:2106.09685)",
    },
    "resume_best": {
        "variable": "inicialización: continuar desde el mejor adaptador vs partir del base",
        "knob": {"resume_best": True},
        "prediction": "continuar desde el mejor adaptador conserva lo aprendido y mejora id/family_b con menos épocas",
        "falsation": "cand_id < best_id o cand_family_b < best_family_b",
        "source": "entrenamiento incremental (continual learning, L-2026-148; Kirkpatrick PNAS 2017)",
    },
    "rank8": {
        "variable": "rango LoRA",
        "knob": {"rank": 8},
        "prediction": "menos rango reduce sobreajuste y mantiene guard_id",
        "falsation": "cand_id < best_id",
        "source": "Hu et al., LoRA (arXiv:2106.09685); ablación de rango",
    },
    "upper_layers": {
        "variable": "capas transformer que reciben LoRA",
        "knob": {"layers_to_transform": "16-23"},
        "prediction": "aplicar LoRA solo a las capas superiores reduce el sobreajuste al estilo y mantiene guard_id",
        "falsation": "cand_id < best_id o cand_style <= best_style",
        "source": "Hu et al., LoRA (arXiv:2106.09685); ablación local de capas (Regla 30)",
    },
    "attn_only": {
        "variable": "módulos lineales que reciben LoRA",
        "knob": {"target_modules": "q_proj,k_proj,v_proj,o_proj"},
        "prediction": "limitar LoRA a atención reduce el sobreajuste y mantiene guard_id con menos parámetros",
        "falsation": "cand_id < best_id o cand_style < best_style",
        "source": "Hu et al., LoRA (arXiv:2106.09685) §7: adaptar más módulos ayuda; contraste local",
    },
}

# Olas: la 1 explora regímenes más agresivos; la 2, ablaciones conservadoras.
WAVES = {
    1: {
        "more_recovery": {"max_recovery": 32, "max_new": 8},
        "more_new": {"max_new": 40, "max_recovery": 0},
        "lower_lr": {"lr": "2e-5"},
        "more_epochs": {"epochs": 4.0},
        "rank32": {"rank": 32, "lr": "4e-5"},
    },
    2: {
        "balanced": {"max_new": 8, "max_recovery": 8},
        "rank8": {"rank": 8, "lr": "3e-5"},
        "higher_lr": {"lr": "1e-4"},
    },
    # Ola 3: ablación de capas/módulos. Una sola variable por hipótesis.
    3: {
        "upper_layers": {"layers_to_transform": "12-23"},
        "attn_only": {"target_modules": "q_proj,k_proj,v_proj,o_proj"},
    },
}


def wave_recipes(wave: int) -> dict[str, dict]:
    """Recetas de una ola; ids únicos por ola (w1, w2...)."""
    base = RECIPES if wave == 0 else {
        name: {**RECIPES[name], "knob": {**RECIPES[name]["knob"], **override}}
        for name, override in WAVES.get(wave, {}).items()
    }
    return {
        (name if wave == 0 else f"{name}_w{wave}"): {**spec, "hypothesis_id": name if wave == 0 else f"{name}_w{wave}", "wave": wave}
        for name, spec in base.items()
    }


def now() -> str:
    return datetime.now(timezone.utc).isoformat()


def digest(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:12]


def mine_lessons() -> list[dict]:
    """Extrae las lecciones del YAML estructurado (fallback regex si no hay PyYAML)."""
    if not LESSONS.exists():
        return []
    text = LESSONS.read_text(encoding="utf-8", errors="replace")
    try:
        import yaml

        parsed = yaml.safe_load(text)
        if isinstance(parsed, list):
            return [entry for entry in parsed if isinstance(entry, dict) and entry.get("id")]
    except (ImportError, ValueError):
        pass
    entries: list[dict] = []
    current: dict[str, str] = {}
    key = None
    for line in text.splitlines():
        match = re.match(r"^- id:\s*(\S+)", line)
        if match:
            if current.get("id"):
                entries.append(current)
            current = {"id": match.group(1)}
            key = None
            continue
        match = re.match(r"^\s{2}(\w+):\s*(.*)$", line)
        if match and current:
            key = match.group(1)
            current[key] = match.group(2).strip()
            continue
        if key and current and line.strip():
            current[key] = (current[key] + " " + line.strip()).strip()
    if current.get("id"):
        entries.append(current)
    return entries


def mine_measurements() -> list[str]:
    if not (DOCS.exists()):
        return []
    return sorted(path.name for path in DOCS.glob("MEDICION_*.md"))


def mine_evidence(limit: int = 6) -> list[str]:
    """Extrae evidencia medible (p, McNemar, IC95) de las mediciones recientes."""
    if not DOCS.exists():
        return []
    files = sorted(DOCS.glob("MEDICION_*.md"), key=lambda p: p.stat().st_mtime, reverse=True)[:3]
    hits: list[str] = []
    for path in files:
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            text = line.strip()
            if not text or len(text) > 240:
                continue
            low = text.lower()
            if "p=" in low or "mcnemar" in low or "ic95" in low:
                hits.append(f"{path.name}: {text}")
                if len(hits) >= limit:
                    return hits
    return hits


def open_questions(service_dir: Path) -> list[dict]:
    """Hipótesis aún no registradas, recorriendo las olas en orden."""
    ledger = service_dir / "knowledge.jsonl"
    tried = set()
    if ledger.exists():
        for line in ledger.read_text(encoding="utf-8").splitlines():
            if line.strip():
                tried.add(json.loads(line)["hypothesis_id"])
    pending: list[dict] = []
    for wave in range(len(WAVES) + 1):
        for key, spec in wave_recipes(wave).items():
            if key not in tried:
                pending.append({"hypothesis_id": key, **spec})
    return pending


def pre_register(service_dir: Path, hypothesis: dict, cycle: int) -> dict:
    registry = service_dir / "knowledge_preregistry"
    registry.mkdir(parents=True, exist_ok=True)
    path = registry / f"{hypothesis['hypothesis_id']}.md"
    if path.exists():
        existing = path.read_text(encoding="utf-8")
        return {
            "path": str(path),
            "sha256": hashlib.sha256(existing.encode()).hexdigest(),
            "already_preregistered": True,
        }
    body = (
        f"# Pre-registro de hipótesis {hypothesis['hypothesis_id']}\n\n"
        f"- Ciclo del servicio: {cycle}\n- Fecha: {now()}\n"
        f"- Variable única: {hypothesis['variable']}\n"
        f"- Cambio: `{json.dumps(hypothesis['knob'])}`\n"
        f"- Predicción: {hypothesis['prediction']}\n"
        f"- Falsación: {hypothesis['falsation']}\n"
        f"- Fuente: {hypothesis['source']}\n\n"
        "Se mide en el guardián congelado del servicio con el criterio de "
        "aceptación ya establecido; L1/L2 no se usan.\n"
    )
    path.write_text(body, encoding="utf-8")
    return {
        "path": str(path),
        "sha256": hashlib.sha256(body.encode()).hexdigest(),
        "already_preregistered": False,
    }


def record_result(service_dir: Path, entry: dict) -> None:
    path = service_dir / "knowledge.jsonl"
    with path.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(entry, ensure_ascii=False) + "\n")


def next_hypothesis(service_dir: Path) -> dict | None:
    pending = open_questions(service_dir)
    if not pending:
        return None
    return pending[0]


def ledger_summary(service_dir: Path) -> dict:
    path = service_dir / "knowledge.jsonl"
    rows = []
    if path.exists():
        rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    by_outcome: dict[str, int] = {}
    for row in rows:
        by_outcome[row.get("outcome", "pendiente")] = by_outcome.get(row.get("outcome", "pendiente"), 0) + 1
    return {"entries": len(rows), "by_outcome": by_outcome, "recent": rows[-3:]}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--service", default=str(ROOT / "experiments" / "especializacion" / "service"))
    parser.add_argument("--propose", action="store_true")
    parser.add_argument("--ledger", action="store_true")
    parser.add_argument("--mine", action="store_true")
    args = parser.parse_args(argv)
    service_dir = Path(args.service)
    if args.mine:
        lessons = mine_lessons()
        print(json.dumps({
            "lessons": len(lessons),
            "last": lessons[-1] if lessons else None,
            "measurements": mine_measurements()[-5:],
            "open_questions": [item["hypothesis_id"] for item in open_questions(service_dir)],
            "evidence": mine_evidence(4),
        }, indent=2, ensure_ascii=False))
        return 0
    if args.ledger:
        print(json.dumps(ledger_summary(service_dir), indent=2, ensure_ascii=False))
        return 0
    hypothesis = next_hypothesis(service_dir)
    if hypothesis is None:
        print(json.dumps({"status": "sin_hipotesis_pendientes"}, indent=2))
        return 0
    print(json.dumps({"hypothesis": hypothesis, "digest": digest(json.dumps(hypothesis))},
                     indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())