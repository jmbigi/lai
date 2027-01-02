"""Construye la evidencia local de herramientas para Regla 37.

Lee la salida real de `lai locate` (redirigida por PowerShell, posible UTF-16),
la normaliza a UTF-8 y registra hash, comando y resumen verificable.
No inventa evidencia de repo-map: deja documentado el negativo observado.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUN = ROOT / "experiments" / "regla37" / "runs"
SRC = RUN / "L1_localizer.json"


def load_text(path: Path) -> str:
    raw = path.read_bytes()
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return raw.decode("utf-16")
    return raw.decode("utf-8-sig")


def main() -> int:
    text = load_text(SRC)
    data = json.loads(text)
    normalized = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    SRC.write_text(normalized, encoding="utf-8")
    sha = hashlib.sha256(normalized.encode("utf-8")).hexdigest()
    candidates = data.get("candidates") or data.get("results") or []
    top = candidates[0] if candidates else {}
    evidence = {
        "schema": "regla37.tools_evidence.v1",
        "created": "2027-01-02",
        "regla37_proceso": "d) herramientas neuronales/locales integradas",
        "local_only": True,
        "tools": [
            {
                "name": "lai locate (BM25 determinista; no neuronal)",
                "command": "lai locate --query-file <tmp>/query37.txt --root . --limit 5 --json",
                "query": "Regla 37 modelos locales desarrollo LAI",
                "raw_output": "experiments/regla37/runs/L1_localizer.json",
                "raw_sha256": sha,
                "complete": data.get("complete"),
                "top": top,
                "limitacion": "Localizador BM25 determinista, no un modelo neuronal; se registra como herramienta local efectiva, no como evidencia de modelo entrenado.",
            }
        ],
        "negative_results": [
            {
                "name": "lai repo-map --file",
                "observed": "RepoMap: no se encontró <archivo> (494 archivos indexados) para archivos nuevos/no indexados probados (lai_rust/src/llm.rs, scripts/regla37_eval.py).",
                "decision": "No se usa como evidencia de esta fase; se mantiene la limitacion.",
            }
        ],
    }
    out = ROOT / "experiments" / "regla37" / "tools_evidence.json"
    out.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("tools_evidence:", out)
    print("L1 sha256:", sha, "complete:", data.get("complete"), "top:", top.get("file") or top.get("path"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
