"""Tests de la Regla 35: umbral anclado al modelo de referencia.

Comprueban que la verificación puede fallar (Regla 15): si desaparece la cota
`T ≤ R`, si el ancla cambia de modelo/proveedor o si no se declara la
re-medición, la función debe devolver errores.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check_metarules.py"


def _load():
    spec = importlib.util.spec_from_file_location("check_metarules", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _anchor(**overrides: str) -> str:
    base = {
        "provider": "provider/refuseless",
        "model": "deepseek-v4.1-flash-fast",
        "date": "2026-12-24",
    }
    base.update(overrides)
    return (
        "# Umbral\n\n"
        f"| Proveedor | `{base['provider']}` |\n"
        f"| Modelo | `{base['model']}` |\n"
        f"| Fecha de anclaje | **{base['date']}** |\n\n"
        "Si cambia el ancla hay que re-medir y actualizar la ficha.\n"
        "Estado del umbral: descalibrado hasta medir R.\n"
    )


REGLAS_OK = "## Regla 35: umbral anclado\n\n**Regla: `T(P) ≤ R(P)`.**\n"


def test_regla_completa_no_reporta_errores() -> None:
    module = _load()
    assert module.reference_threshold_errors(REGLAS_OK, _anchor()) == []


def test_falta_la_cota() -> None:
    module = _load()
    problems = module.reference_threshold_errors("## Regla 35\n", _anchor())
    assert any("T ≤ R" in problem for problem in problems)


def test_falta_la_regla() -> None:
    module = _load()
    problems = module.reference_threshold_errors("texto sin regla", _anchor())
    assert any("no contiene la Regla 35" in problem for problem in problems)


def test_ancla_con_otro_modelo() -> None:
    module = _load()
    problems = module.reference_threshold_errors(
        REGLAS_OK, _anchor(model="otro-modelo")
    )
    assert any("modelo del ancla" in problem for problem in problems)


def test_ancla_sin_proveedor() -> None:
    module = _load()
    problems = module.reference_threshold_errors(
        REGLAS_OK, _anchor(provider="provider/generico")
    )
    assert any("proveedor del ancla" in problem for problem in problems)


def test_ancla_sin_fecha() -> None:
    module = _load()
    problems = module.reference_threshold_errors(
        REGLAS_OK, _anchor(date="2026-01-01")
    )
    assert any("fecha de anclaje" in problem for problem in problems)


def test_sin_remedicion() -> None:
    module = _load()
    anchor = _anchor().replace("re-medir", "revisar")
    problems = module.reference_threshold_errors(REGLAS_OK, anchor)
    assert any("re-medición" in problem for problem in problems)


def test_repositorio_real_cumple() -> None:
    module = _load()
    reglas = (ROOT / "DOCUMENTACION_REGLAS.md").read_text(encoding="utf-8")
    anchor = (ROOT / module.REFERENCE_ANCHOR_DOC).read_text(encoding="utf-8")
    assert module.reference_threshold_errors(reglas, anchor) == []
