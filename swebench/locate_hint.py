#!/usr/bin/env python3
"""Pista determinista de localización para el arnés SWE (estilo Agentless).

Compatible con Python 3.6 (imágenes SWE-bench usan 3.6): sin anotaciones
modernas ni `from __future__`.

Uso dentro del contenedor:
    python3 /tmp/lai_locate.py /testbed /tmp/lai_keywords.txt

Lee términos clave del issue (extraídos en el host), puntúa los ficheros del
repositorio por coincidencia en ruta y contenido y escribe una pista corta
(top-8 ficheros con líneas candidatas). No usa red ni modelo: es determinista y
solo orienta la búsqueda; el agente sigue leyendo y decidiendo.
"""

import os
import sys
from pathlib import Path

SKIP_DIRS = {".git", ".venv", "venv", "node_modules", "__pycache__", "build", "dist", ".tox"}
MAX_FILES = 8
# Cuatro lineas por fichero: el modelo pequeno necesita ver la definicion y el
# punto de uso, no solo la primera coincidencia lexica.
MAX_SNIPPETS = 4
SNIPPET_CHARS = 140
DEFINITION_PREFIXES = ("def ", "class ", "async def ")
# Bonus por keyword distintiva (p. ej. URLValidator) o por aparecer en una
# definicion. Sin esto, palabras genericas como "form" o "invalid" dominan el
# ranking y el modelo edita el fichero equivocado.
DEFINITION_MATCH_BONUS = 6
LONG_KEYWORD_MIN = 10
LONG_KEYWORD_WEIGHT = 2

# Extensiones de codigo frente a documentacion. Medido 2026-12-21: incluir
# .md/.rst/.txt hacia que el localizador eligiera un .txt de docs cuando el
# issue mencionaba un termino que solo aparecia alli, y el arreglo se aplicaba
# al fichero equivocado. La documentacion no es parcheable: el agente debe
# editar codigo.
CODE_EXTS = (".py",)
DOC_EXTS = (".md", ".rst", ".txt")
# Penalizacion por documentacion: se siguen listando (pueden dar contexto) pero
# solo si no hay codigo que puntue.
DOC_PENALTY = 0.35
# Bonus por extension de codigo, para que un .py con la misma puntuacion gane.
CODE_BONUS = 1.0


def load_keywords(path):
    if not path.exists():
        return []
    words = [line.strip().lower() for line in path.read_text(encoding="utf-8").splitlines()]
    return [word for word in words if len(word) >= 4][:14]


def iter_source_files(root, limit=6000):
    count = 0
    for dirpath, dirnames, filenames in os.walk(str(root)):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS and not d.startswith("."))
        for name in sorted(filenames):
            if not name.endswith(CODE_EXTS + DOC_EXTS):
                continue
            if (
                name.startswith("test")
                or name.endswith("_test.py")
                or "tests" in Path(dirpath).parts
                or "test" in Path(dirpath).parts
            ):
                continue
            path = Path(dirpath) / name
            try:
                if path.stat().st_size > 400000:
                    continue
            except OSError:
                continue
            yield path
            count += 1
            if count >= limit:
                return


def line_score(line, keywords):
    """Puntua una linea por relevancia para el issue.

    Una definicion (`def`/`class`) que contiene una palabra clave vale mas que
    una mencion en un comentario: el agente debe editar el simbolo, no el texto
    que lo describe. No usa modelos ni red; es determinista.
    """
    stripped = line.strip()
    if not stripped:
        return 0
    lowered = stripped.lower()
    hits = sum(1 for keyword in keywords if keyword in lowered)
    if hits == 0:
        return 0
    score = hits * 2
    if lowered.startswith(DEFINITION_PREFIXES):
        score += 3
    elif lowered.startswith(("#", '"""', "'''")):
        score -= 1
    return score


def best_snippets(text, keywords, limit=MAX_SNIPPETS):
    """Devuelve las lineas con mayor puntuacion, sin repetir texto."""
    scored = []
    for line_no, line in enumerate(text.splitlines(), 1):
        score = line_score(line, keywords)
        if score > 0:
            scored.append((score, line_no, line.strip()))
    scored.sort(key=lambda item: (-item[0], item[1]))
    snippets = []
    seen = set()
    for _score, line_no, line in scored:
        if line in seen:
            continue
        seen.add(line)
        snippets.append("  L{}: {}".format(line_no, line[:SNIPPET_CHARS]))  # noqa: UP032
        if len(snippets) >= limit:
            break
    return snippets


def rank(root, keywords):
    scored = []
    for path in iter_source_files(root):
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        rel = os.path.relpath(str(path), str(root)).replace(os.sep, "/")
        lowered = text.lower()
        rel_lower = rel.lower()
        def_lines = [
            line.lower()
            for line in text.splitlines()
            if line.strip().startswith(DEFINITION_PREFIXES)
        ]
        score = 0
        for keyword in keywords:
            weight = LONG_KEYWORD_WEIGHT if len(keyword) >= LONG_KEYWORD_MIN else 1
            if keyword in rel_lower:
                # Una ruta .py explícita del issue es una señal mucho más
                # fuerte que una palabra: debe ganar al ruido léxico.
                score += 50 if "/" in keyword else 4 * weight
            hits = lowered.count(keyword)
            if hits:
                score += min(hits, 3) * weight
            if any(keyword in line for line in def_lines):
                score += DEFINITION_MATCH_BONUS
        snippets = best_snippets(text, keywords) if score > 0 else []
        if score > 0:
            # La documentacion no se parchea: se penaliza para que el agente
            # no aplique el arreglo a un .txt/.md por coincidencia lexica.
            if rel.lower().endswith(DOC_EXTS):
                score = score * DOC_PENALTY
            elif rel.lower().endswith(CODE_EXTS):
                score = score + CODE_BONUS
            scored.append((score, rel, snippets))
    scored.sort(key=lambda item: (-item[0], item[1]))
    return scored[:MAX_FILES]


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/testbed")
    keywords_path = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/lai_keywords.txt")
    keywords = load_keywords(keywords_path)
    if not keywords or not root.is_dir():
        return 0
    ranked = rank(root, keywords)
    if not ranked:
        return 0
    print("")
    print("LIKELY FILES (deterministic keyword localization; verify by reading):")
    for score, rel, snippets in ranked:
        print("- {} (score {})".format(rel, score))  # noqa: UP032
        for snippet in snippets:
            print(snippet)
    print("")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
