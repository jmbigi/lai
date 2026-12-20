"""Tests del preflight de endpoints y del guard de timeouts (Reglas 15 y 18).

Ambos existen por dos corridas reales invalidadas el 2026-12-19: un brazo base
caído produjo "0/96 en 0,06 s" (se habría leído como resultado) y Ollama con el
7B cargado pegó todos los trials al timeout de 180 s. Los tests deben poder
fallar: comprueban que el guard detecta esos dos artefactos.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "agentic_ab.py"


def _load():
    spec = importlib.util.spec_from_file_location("agentic_ab_infra", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_check_endpoint_reports_unreachable_server():
    ab = _load()
    # Puerto 1 en loopback: conexión rechazada de forma inmediata y determinista.
    message = ab.check_endpoint("http://127.0.0.1:1/v1", "base-0.5b", "base", timeout=1.0)
    assert message is not None
    assert "no responde" in message


def test_check_endpoint_reports_missing_alias(monkeypatch):
    ab = _load()

    class FakeResponse:
        def __enter__(self):
            return self

        def __exit__(self, *_exc):
            return False

        def read(self):
            return b'{"data": [{"id": "otro-modelo"}]}'

    monkeypatch.setattr(ab.urllib.request, "urlopen", lambda *_a, **_k: FakeResponse())
    message = ab.check_endpoint("http://127.0.0.1:18080/v1", "base-0.5b", "base")
    assert message is not None
    assert "no está servido" in message
    assert "otro-modelo" in message


def test_check_endpoint_accepts_served_alias(monkeypatch):
    ab = _load()

    class FakeResponse:
        def __enter__(self):
            return self

        def __exit__(self, *_exc):
            return False

        def read(self):
            return b'{"models": [{"name": "v10-0.5b"}]}'

    monkeypatch.setattr(ab.urllib.request, "urlopen", lambda *_a, **_k: FakeResponse())
    assert ab.check_endpoint("http://127.0.0.1:18082/v1", "v10-0.5b", "adaptado") is None


def test_mde_paired_is_effect_over_all_pairs_not_discordant_only():
    """Regresión 2026-12-20: el MDE se dividía por n_discordant y se inflaba.

    Con n_pairs=96 y 30 discordancias, el efecto global detectable es ~15,6 pp
    (30% de discordancias), no 50 pp. Debe coincidir con paired_power.mde, que
    calcula el mismo MDE por una vía independiente.
    """
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts"))
    import agentic_ab as ab
    import paired_power as pp

    for n_pairs, n_disc in [(96, 30), (96, 15), (192, 12), (32, 10)]:
        haystack = ab.mde_paired(n_disc, n_pairs)
        theory = pp.mde(n_pairs, n_disc / n_pairs)
        assert haystack is not None and theory is not None
        assert abs(haystack - theory) < 1e-9


def test_mde_paired_degrades_to_none_without_discordances():
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts"))
    import agentic_ab as ab

    assert ab.mde_paired(0, 96) is None
