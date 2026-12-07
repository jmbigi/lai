"""Regresión: una dependencia opcional que falla al importar no debe tumbar `lai`.

El 2026-12-07, `import lai` (y por tanto toda la suite Python) reventaba con
`ValueError: Your currently installed version of Keras is Keras 3...`:
`sentence_transformers` -> `transformers` lanzaba `ValueError`, pero el guard de
`scripts/rag_local.py` solo capturaba `ImportError`. El backend RAG es opcional
y el módulo ya prevé degradar (`_HAS_ST = False`), así que la captura debe
cubrir ese fallo y el error debe aparecer al **usar** el RAG, no al importar.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest

RAG = Path(__file__).resolve().parent.parent / "scripts" / "rag_local.py"


def load_with_broken_sentence_transformers(tmp_path, monkeypatch):
    """Carga `rag_local` con un `sentence_transformers` que lanza ValueError."""
    fake = tmp_path / "sentence_transformers.py"
    fake.write_text(
        'raise ValueError("Your currently installed version of Keras is Keras 3")\n',
        encoding="utf-8",
    )
    monkeypatch.syspath_prepend(str(tmp_path))
    monkeypatch.delitem(sys.modules, "sentence_transformers", raising=False)
    monkeypatch.delitem(sys.modules, "rag_local", raising=False)

    spec = importlib.util.spec_from_file_location("rag_local_broken", RAG)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_module_imports_when_optional_backend_raises_value_error(tmp_path, monkeypatch):
    mod = load_with_broken_sentence_transformers(tmp_path, monkeypatch)
    assert mod._HAS_ST is False
    assert "Keras 3" in (mod._ST_IMPORT_ERROR or "")


def test_using_rag_fails_loudly_with_the_reason(tmp_path, monkeypatch):
    mod = load_with_broken_sentence_transformers(tmp_path, monkeypatch)
    with pytest.raises(ImportError) as excinfo:
        mod.LocalRAG(storage_dir=tmp_path / "store")
    message = str(excinfo.value)
    assert "install sentence-transformers" in message
    assert "Keras 3" in message, "el error debe incluir la causa real del entorno"


def test_real_environment_imports_lai():
    """Si `import lai` funciona, la suite puede recolectarse."""
    import lai  # noqa: F401  (el import es la aserción)
