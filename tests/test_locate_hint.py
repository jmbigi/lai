"""Tests del localizador determinista de SWE (`swebench/locate_hint.py`).

Regla 15: los tests deben poder fallar. El caso central es el defecto medido el
2026-12-21: el localizador elegía un `.txt` de documentación cuando el issue
mencionaba un término que solo aparecía allí, y el parche se aplicaba al fichero
equivocado.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / "swebench" / "locate_hint.py"

# locate_hint es compatible con Python 3.6: sin anotaciones ni __future__.
spec = importlib.util.spec_from_file_location("locate_hint", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec.loader is not None
sys.modules["locate_hint"] = module
spec.loader.exec_module(module)


def _write(root: Path, rel: str, content: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def test_docs_are_penalized_below_code(tmp_path: Path) -> None:
    """Un .py y un .txt con el mismo término: el código va primero."""
    _write(tmp_path, "docs/notes.txt", "queryset filtering behaviour\n")
    _write(tmp_path, "pkg/models.py", "def queryset_filtering():\n    return None\n")

    ranked = module.rank(tmp_path, ["queryset", "filtering"])
    assert ranked, "debe haber candidatos"
    top = ranked[0][1]
    assert top.endswith(".py"), f"el primero debe ser código, no documentación: {top}"


def test_docs_still_listed_when_no_code_matches(tmp_path: Path) -> None:
    """Sin código que puntúe, la documentación sigue apareciendo (contexto)."""
    _write(tmp_path, "docs/guide.rst", "onlyin documentation here\n")

    ranked = module.rank(tmp_path, ["onlyin", "documentation"])
    assert [r[1] for r in ranked] == ["docs/guide.rst"]


def test_non_source_extensions_are_ignored(tmp_path: Path) -> None:
    """Binarios/config no entran como candidatos."""
    _write(tmp_path, "data/big.yaml", "keyword keyword keyword\n")
    ranked = module.rank(tmp_path, ["keyword"])
    assert ranked == [], f"yaml no debe ser candidato: {ranked}"


def test_results_are_deterministic(tmp_path: Path) -> None:
    """Mismo árbol, mismo resultado (sin aleatoriedad ni orden de FS)."""
    _write(tmp_path, "a/x.py", "term\n")
    _write(tmp_path, "b/y.py", "term\n")
    first = [r[1] for r in module.rank(tmp_path, ["term"])]
    second = [r[1] for r in module.rank(tmp_path, ["term"])]
    assert first == second
    assert first == sorted(first), "desempate por ruta ascendente"


def test_short_keywords_are_filtered_and_list_is_capped(tmp_path: Path) -> None:
    _write(tmp_path, "kw.txt", "\n".join(f"keyword{i}" for i in range(20)))
    keywords = module.load_keywords(tmp_path / "kw.txt")
    assert len(keywords) <= 14, "se recorta la lista de términos"
    assert all(len(k) >= 4 for k in keywords), "se descartan términos cortos"
