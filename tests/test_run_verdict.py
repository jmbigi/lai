"""Tests del veredicto de validez de corridas (L-2026-243).

Un 1/29 con 28 parches vacíos no mide capacidad. El veredicto debe fallar en
ese caso y en presencia de errores de infraestructura.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "experiments" / "cloud_reference" / "run_parallel.py"


def _load():
    spec = importlib.util.spec_from_file_location("run_parallel", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_corrida_con_28_vacias_es_invalida() -> None:
    verdict, reason = _load().run_verdict(scored=1, empty=28, infra=0)
    assert verdict == "NO_VALIDA"
    assert "vacías" in reason


def test_corrida_limpia_es_valida() -> None:
    verdict, _ = _load().run_verdict(scored=18, empty=11, infra=0)
    assert verdict == "VALIDA"


def test_infraestructura_invalida() -> None:
    verdict, reason = _load().run_verdict(scored=10, empty=2, infra=2)
    assert verdict == "NO_VALIDA"
    assert "infraestructura" in reason


def test_sin_instancias_no_es_valida() -> None:
    verdict, _ = _load().run_verdict(scored=0, empty=0, infra=0)
    assert verdict == "NO_VALIDA"


def test_mitad_exacta_de_vacias_es_valida() -> None:
    verdict, _ = _load().run_verdict(scored=10, empty=10, infra=0)
    assert verdict == "VALIDA"
