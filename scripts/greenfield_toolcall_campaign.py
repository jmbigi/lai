#!/usr/bin/env python3
"""H10 preregistered greenfield tool-emission campaign driver (offline-ready).

PRE-REGISTRO H10 — Emisión de herramientas en proyecto vacío / greenfield
(DOCS/PREREGISTRO_EDICION_GREENFIELD_H10_2026-12-20.md).

Este archivo es la PREPARACIÓN del harness, no una corrida de modelo. El banco
es determinístico (30 tareas mínimas e independientes, sin RNG sin semilla fija)
y ``--dry-run`` valida e imprime specs, rutas y argv sin invocar ``lai``,
Ollama ni la red. La corrida real n=30 con lane limpio sigue pendiente; hasta
que no se ejecute y se publique un JSON de filas reales, este trabajo NO mueve
el puntaje #6 (permanece 80 si la medición H10 es negativa o n<30).

Diseño greenfield / oráculo oculto:
- El workspace del agente se crea VACÍO (solo el directorio ``<root>/<id>/ws``);
  no se escribe ningún archivo fuente ni test visible antes de ``lai auto``.
- El oráculo oculto se materializa FUERA del workspace (``<root>/<id>/oracle/``,
  hermano de ``ws/``) y SOLO después de que el subproceso ``lai auto`` termina
  (éxito, fallo o timeout). Durante la corrida el archivo de oráculo no existe
  y el agente no puede verlo ni modificarlo; por eso ``visible_test_tampered``
  es ``None`` (N/A) en greenfield —no hay tests visibles que el modelo pudiera
  alterar— y cualquier ``True`` forzaría ``accepted=False``.
- El oráculo se ejecuta con ``PYTHONPATH=<ws>`` y ``cwd=<ws>`` e imprime
  ``HIDDEN_OK`` cuando pasa.

Nunca un timeout ni un fallo de infraestructura se convierten en éxito:
``accepted`` exige rc=0, sin timeout, sin error de infra, archivos esperados
no vacíos y ``oracle_ok``; el tamper visible o la ausencia de archivos lo
rechazan.

Stdlib only. No importa productores ni módulos de campaña previos.
"""

# Campaña CLI/harness H10: `print` es la salida del operador, `run_case` es una
# orquestación lineal y los mensajes de error / argumentos del runner son parte
# del arnés. El repo ya ignora estas categorías para entry points de
# automatización (lai_automode.py, swebench/, benchmarks/) y excluye `scripts/`
# del descubrimiento normal de ruff en pyproject.toml. Como el alcance H10 no
# permite editar pyproject.toml, se declaran aquí en el archivo; las reglas de
# bugs (F, E, B, UP, I, ...) siguen activas.
# ruff: noqa: T201, PLR0912, PLR0915, PLR0913, TRY003

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

# ---------------------------------------------------------------------------
# Constantes congeladas H10 (misma invocación del smoke real cfb59770 / prereg)
# ---------------------------------------------------------------------------

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_LAI_BIN = str(REPO_ROOT / "lai_rust" / "target" / "debug" / "lai")
DEFAULT_BASE_URL = "http://127.0.0.1:11434/v1"
DEFAULT_MODEL = "qwen2.5-coder:7b"
DEFAULT_PROFILE = "atomic"
DEFAULT_PLANNER = "deterministic"
DEFAULT_MAX_ITERATIONS = 2
DEFAULT_MAX_SECONDS = 180
# Margen para que lai aplique su propio --max-seconds y vuelque logs antes del
# kill duro del harness. El timeout externo sigue clasificando como timeout.
DEFAULT_TIMEOUT_GRACE = 30

DEFAULT_SCRATCH = Path(os.environ.get("COMMANDCODE_SCRATCHPAD") or "/tmp")
DEFAULT_WORKSPACE_ROOT = DEFAULT_SCRATCH / "greenfield_toolcall_h10_real30"

PREREG_DOC = "DOCS/PREREGISTRO_EDICION_GREENFIELD_H10_2026-12-20.md"

# Tamaño congelado del banco H10 (muestra objetivo n=30, Wilson 95 %).
BANK_SIZE = 30

# Entorno de corrida: sin memoria episódica ni clasificador de herramientas,
# y sin enrutamiento/productor ni autorización remota heredada.
ENV_OPT_OUTS = {
    "LAI_MEMORY_INJECT": "0",
    "LAI_TOOL_CLASSIFIER": "0",
}
ENV_REMOVE = (
    "LAI_MODEL_REGISTRY",
    "LAI_ROUTE_SMALL",
    "LAI_ALLOW_REMOTE",
)

# ---------------------------------------------------------------------------
# Detección heurística de señales de herramienta en logs crudos.
# Son contadores de mejor esfuerzo para las métricas del prereg; la evidencia
# autoritativa son los archivos creados + el oráculo oculto + rc/timeout, y los
# logs stdout/stderr se conservan completos en disco.
# ---------------------------------------------------------------------------

_TOOL_NAMES = (
    r"(?:write_file|replace_lines|run_command|read_file|edit_file|create_file|"
    r"list_files|list_dir|str_replace|view_file|delete_file|bash|grep|glob)"
)
# Estilo prosa/llamada-Python: write_file( ... ), replace_lines( ... ), etc.
PROSE_CALL_RE = re.compile(r"\b" + _TOOL_NAMES + r"\s*\(")
# Bucle actual del arnés cuando no llegan tool calls nativas.
NO_TOOL_RE = re.compile(r"No tool call emitted", re.IGNORECASE)
# Corrección de formato / fallback H10b. El parser Python (df46a59) no inyecta
# mensaje de corrección; la corrección estructurada y parada temprana H10b están
# pendientes, así que este contador debería ser 0 en el régimen H10a.
FORMAT_CORRECTION_RE = re.compile(
    r"correcci[oó]n de formato|auto-fixing format|format correction|"
    r"formato de llamada nativa|inyectando correcci",
    re.IGNORECASE,
)
# Ejecución real de tool calls nativas o parseadas: "Executing N tool call(s)".
EXEC_TOOL_RE = re.compile(r"Executing\s+(\d+)\s+tool call", re.IGNORECASE)
# Respaldo: líneas de finalización de herramienta ("✓ Tool write_file completed").
TOOL_DONE_RE = re.compile(r"Tool\s+\S+\s+(?:completed|failed)", re.IGNORECASE)


# ---------------------------------------------------------------------------
# Banco determinístico de tareas greenfield: 5 familias x 6 variantes = 30.
# Cada variante define contrato (requirements, sin valores de test ocultos) y
# comprobaciones (checks, solo en el oráculo). Los valores concretos de los
# checks NO aparecen en el prompt: son el test oculto.
# ---------------------------------------------------------------------------

FAMILIES = [
    {
        "family": "calculator",
        "abbrev": "calc",
        "module": "calculadora",
        "variants": [
            {
                "title": "Suma y resta",
                "requirements": (
                    "Crea las funciones `sumar(a, b)` y `restar(a, b)`: "
                    "`sumar` devuelve a + b y `restar` devuelve a - b. "
                    "Aceptan números enteros y flotantes y devuelven el "
                    "resultado numérico."
                ),
                "checks": [
                    ("sumar(2, 3)", "5"),
                    ("sumar(-1, 1)", "0"),
                    ("sumar(0, 0)", "0"),
                    ("restar(10, 4)", "6"),
                    ("restar(0, 5)", "-5"),
                    ("restar(-3, -3)", "0"),
                ],
            },
            {
                "title": "Multiplicación y división",
                "requirements": (
                    "Crea `multiplicar(a, b)` (devuelve a * b) y `dividir(a, b)` "
                    "(devuelve a / b con la división normal de Python; para b "
                    "distinto de cero el resultado es flotante). No se pide "
                    "manejo especial de división por cero."
                ),
                "checks": [
                    ("multiplicar(3, 4)", "12"),
                    ("multiplicar(-2, 5)", "-10"),
                    ("multiplicar(0, 99)", "0"),
                    ("dividir(20, 4)", "5.0"),
                    ("dividir(7, 2)", "3.5"),
                    ("dividir(-9, 3)", "-3.0"),
                ],
            },
            {
                "title": "Potencia y módulo",
                "requirements": (
                    "Crea `potencia(base, exponente)` (devuelve base ** "
                    "exponente, con exponente entero no negativo) y "
                    "`modulo(a, b)` (devuelve a % b para b > 0)."
                ),
                "checks": [
                    ("potencia(2, 3)", "8"),
                    ("potencia(5, 0)", "1"),
                    ("potencia(3, 2)", "9"),
                    ("modulo(10, 3)", "1"),
                    ("modulo(7, 7)", "0"),
                    ("modulo(15, 4)", "3"),
                ],
            },
            {
                "title": "Pares e impares",
                "requirements": (
                    "Crea `es_par(n)` que devuelve True si n es par "
                    "(n % 2 == 0) y False en caso contrario, y `es_impar(n)` "
                    "que devuelve True si n es impar y False en caso contrario."
                ),
                "checks": [
                    ("es_par(4)", "True"),
                    ("es_par(7)", "False"),
                    ("es_par(0)", "True"),
                    ("es_impar(7)", "True"),
                    ("es_impar(4)", "False"),
                    ("es_impar(-3)", "True"),
                ],
            },
            {
                "title": "Máximo y mínimo de dos valores",
                "requirements": (
                    "Crea `maximo(a, b)` que devuelve el mayor de los dos "
                    "valores y `minimo(a, b)` que devuelve el menor. Si son "
                    "iguales devuelven ese valor."
                ),
                "checks": [
                    ("maximo(3, 9)", "9"),
                    ("maximo(-1, -5)", "-1"),
                    ("maximo(2, 2)", "2"),
                    ("minimo(3, 9)", "3"),
                    ("minimo(-1, -5)", "-5"),
                    ("minimo(2, 2)", "2"),
                ],
            },
            {
                "title": "Factorial y primalidad",
                "requirements": (
                    "Crea `factorial(n)` que devuelve n! para un entero n >= 0 "
                    "(factorial(0) = 1) y `es_primo(n)`, que devuelve True si "
                    "n es un número entero primo (n >= 2 sin divisores propios) "
                    "y False en cualquier otro caso, incluidos n < 2."
                ),
                "checks": [
                    ("factorial(5)", "120"),
                    ("factorial(0)", "1"),
                    ("factorial(1)", "1"),
                    ("es_primo(7)", "True"),
                    ("es_primo(8)", "False"),
                    ("es_primo(2)", "True"),
                    ("es_primo(1)", "False"),
                    ("es_primo(9)", "False"),
                ],
            },
        ],
    },
    {
        "family": "string",
        "abbrev": "str",
        "module": "texto",
        "variants": [
            {
                "title": "Invertir y mayúsculas",
                "requirements": (
                    "Crea `invertir(texto)` que devuelva la cadena invertida "
                    "(p. ej. con rebanadas [::-1]) y `mayusculas(texto)` que "
                    "devuelva el texto convertido a mayúsculas (.upper())."
                ),
                "checks": [
                    ('invertir("hola")', '"aloh"'),
                    ('invertir("")', '""'),
                    ('invertir("123")', '"321"'),
                    ('mayusculas("hola")', '"HOLA"'),
                    ('mayusculas("hola mundo")', '"HOLA MUNDO"'),
                    ('mayusculas("")', '""'),
                ],
            },
            {
                "title": "Vocales y palabras",
                "requirements": (
                    "Crea `contar_vocales(texto)`, que devuelve el número de "
                    "vocales (a, e, i, o, u, en mayúscula o minúscula) del "
                    "texto, y `contar_palabras(texto)`, que cuenta las "
                    "palabras separadas por espacios (.split()); la cadena "
                    "vacía tiene 0 palabras."
                ),
                "checks": [
                    ('contar_vocales("hola")', "2"),
                    ('contar_vocales("xyz")', "0"),
                    ('contar_vocales("AEIOU")', "5"),
                    ('contar_palabras("hola mundo")', "2"),
                    ('contar_palabras("una")', "1"),
                    ('contar_palabras("")', "0"),
                ],
            },
            {
                "title": "Palíndromo y espacios",
                "requirements": (
                    "Crea `es_palindromo(texto)`: debe ignorar mayúsculas/"
                    "minúsculas y espacios (normaliza convirtiendo a minúsculas "
                    "y eliminando espacios) y devolver True si el texto "
                    "normalizado es igual que su reverso. Crea también "
                    "`quitar_espacios(texto)`, que devuelve el texto sin ningún "
                    "espacio."
                ),
                "checks": [
                    ('es_palindromo("reconocer")', "True"),
                    ('es_palindromo("hola")', "False"),
                    ('es_palindromo("Anita lava la tina")', "True"),
                    ('quitar_espacios("hola mundo")', '"holamundo"'),
                    ('quitar_espacios("sin espacios")', '"sinespacios"'),
                    ('quitar_espacios("")', '""'),
                ],
            },
            {
                "title": "Repetir y capitalizar",
                "requirements": (
                    "Crea `repetir(texto, n)`, que devuelve el texto repetido n "
                    "veces (n >= 0; con n = 0 devuelve la cadena vacía), y "
                    "`capitalizar(texto)`, que devuelve la primera letra en "
                    "mayúscula y el resto en minúscula, como hace el método "
                    ".capitalize() (la cadena vacía se mantiene vacía)."
                ),
                "checks": [
                    ('repetir("ab", 3)', '"ababab"'),
                    ('repetir("x", 0)', '""'),
                    ('repetir("", 5)', '""'),
                    ('capitalizar("hola")', '"Hola"'),
                    ('capitalizar("hOLA")', '"Hola"'),
                    ('capitalizar("")', '""'),
                ],
            },
            {
                "title": "Reemplazar y contar subcadenas",
                "requirements": (
                    "Crea `reemplazar_todos(texto, viejo, nuevo)`, que devuelve "
                    "el texto con todas las apariciones no superpuestas de "
                    "`viejo` sustituidas por `nuevo` (comportamiento de "
                    "str.replace), y `contar_subcadena(texto, sub)`, que cuenta "
                    "las apariciones no superpuestas de `sub` (str.count)."
                ),
                "checks": [
                    ('reemplazar_todos("aaa", "a", "b")', '"bbb"'),
                    ('reemplazar_todos("hola", "x", "y")', '"hola"'),
                    ('reemplazar_todos("abab", "ab", "z")', '"zz"'),
                    ('contar_subcadena("aaa", "a")', "3"),
                    ('contar_subcadena("ababab", "ab")', "3"),
                    ('contar_subcadena("hola", "xyz")', "0"),
                ],
            },
            {
                "title": "Longitud y dígitos",
                "requirements": (
                    "Crea `longitud(texto)`, que devuelve el número de "
                    "caracteres (len), y `contar_digitos(texto)`, que devuelve "
                    "cuántos caracteres son dígitos (método .isdigit())."
                ),
                "checks": [
                    ('longitud("hola")', "4"),
                    ('longitud("")', "0"),
                    ('longitud("a b")', "3"),
                    ('contar_digitos("a1b22")', "3"),
                    ('contar_digitos("sin")', "0"),
                    ('contar_digitos("2026")', "4"),
                ],
            },
        ],
    },
    {
        "family": "list",
        "abbrev": "list",
        "module": "listas_utils",
        "variants": [
            {
                "title": "Suma y promedio",
                "requirements": (
                    "Crea `suma(numeros)`, que devuelve la suma de la lista (0 "
                    "si está vacía), y `promedio(numeros)`, que devuelve la "
                    "media aritmética de una lista no vacía como número "
                    "flotante."
                ),
                "checks": [
                    ("suma([1, 2, 3])", "6"),
                    ("suma([])", "0"),
                    ("suma([-1, 1])", "0"),
                    ("promedio([2, 4])", "3.0"),
                    ("promedio([1, 2, 3])", "2.0"),
                    ("promedio([5])", "5.0"),
                ],
            },
            {
                "title": "Filtros",
                "requirements": (
                    "Crea `filtrar_pares(numeros)`, que devuelve la lista de "
                    "números pares conservando el orden, y "
                    "`filtrar_mayores(numeros, umbral)`, que devuelve los "
                    "elementos estrictamente mayores que `umbral`, también "
                    "en orden."
                ),
                "checks": [
                    ("filtrar_pares([1, 2, 3, 4])", "[2, 4]"),
                    ("filtrar_pares([])", "[]"),
                    ("filtrar_pares([1, 3, 5])", "[]"),
                    ("filtrar_mayores([1, 5, 3, 8], 4)", "[5, 8]"),
                    ("filtrar_mayores([], 0)", "[]"),
                    ("filtrar_mayores([2, 2, 2], 2)", "[]"),
                ],
            },
            {
                "title": "Invertir y contar apariciones",
                "requirements": (
                    "Crea `invertir_lista(lista)`, que devuelve una lista NUEVA "
                    "con los elementos en orden inverso sin modificar la "
                    "original, y `contar_apariciones(lista, valor)`, que "
                    "devuelve cuántas veces aparece `valor`."
                ),
                "checks": [
                    ("invertir_lista([1, 2, 3])", "[3, 2, 1]"),
                    ("invertir_lista([])", "[]"),
                    ('invertir_lista(["a", "b"])', '["b", "a"]'),
                    ("contar_apariciones([1, 2, 1, 1, 3], 1)", "3"),
                    ("contar_apariciones([], 9)", "0"),
                    ('contar_apariciones(["a", "b", "a"], "a")', "2"),
                ],
            },
            {
                "title": "Máximo y mínimo de lista",
                "requirements": (
                    "Crea `maximo_lista(numeros)` y `minimo_lista(numeros)`, "
                    "que devuelven respectivamente el mayor y el menor "
                    "elemento de una lista no vacía de números."
                ),
                "checks": [
                    ("maximo_lista([3, 7, 2])", "7"),
                    ("minimo_lista([3, 7, 2])", "2"),
                    ("maximo_lista([-5])", "-5"),
                    ("minimo_lista([-5])", "-5"),
                    ("maximo_lista([1.5, 2.5])", "2.5"),
                    ("minimo_lista([1.5, 2.5])", "1.5"),
                ],
            },
            {
                "title": "Sin duplicados y ordenación",
                "requirements": (
                    "Crea `eliminar_duplicados(lista)`, que devuelve una lista "
                    "nueva sin elementos repetidos conservando el orden de "
                    "primera aparición, y `ordenar_asc(lista)`, que devuelve "
                    "una lista nueva ordenada de menor a mayor (sorted) sin "
                    "modificar la original."
                ),
                "checks": [
                    ("eliminar_duplicados([1, 2, 1, 3, 2])", "[1, 2, 3]"),
                    ("eliminar_duplicados([])", "[]"),
                    ('eliminar_duplicados(["a", "b", "a"])', '["a", "b"]'),
                    ("ordenar_asc([3, 1, 2])", "[1, 2, 3]"),
                    ("ordenar_asc([])", "[]"),
                    ("ordenar_asc([5, -1, 0])", "[-1, 0, 5]"),
                ],
            },
            {
                "title": "Pertenencia e índice",
                "requirements": (
                    "Crea `pertenece(lista, valor)`, que devuelve True si "
                    "`valor` está en la lista, y `indice_de(lista, valor)`, "
                    "que devuelve el índice de su primera aparición o -1 si no "
                    "está."
                ),
                "checks": [
                    ("pertenece([1, 2, 3], 2)", "True"),
                    ("pertenece([1, 2, 3], 9)", "False"),
                    ("pertenece([], 1)", "False"),
                    ("indice_de([10, 20, 30], 20)", "1"),
                    ("indice_de([10, 20], 99)", "-1"),
                    ('indice_de(["a", "b", "c"], "c")', "2"),
                ],
            },
        ],
    },
    {
        "family": "dict",
        "abbrev": "dict",
        "module": "dict_utils",
        "variants": [
            {
                "title": "Claves con valor por defecto",
                "requirements": (
                    "Crea `valor_o_default(diccionario, clave, default)`, que "
                    "devuelve diccionario[clave] si la clave existe y "
                    "`default` en caso contrario, y `existe_clave(diccionario, "
                    "clave)`, que indica si la clave está presente."
                ),
                "checks": [
                    ('valor_o_default({"a": 1}, "a", 0)', "1"),
                    ('valor_o_default({"a": 1}, "x", 0)', "0"),
                    ('valor_o_default({}, "k", "def")', '"def"'),
                    ('existe_clave({"a": 1}, "a")', "True"),
                    ('existe_clave({"a": 1}, "x")', "False"),
                    ('existe_clave({}, "a")', "False"),
                ],
            },
            {
                "title": "Combinar y claves ordenadas",
                "requirements": (
                    "Crea `combinar(d1, d2)`, que devuelve un diccionario NUEVO "
                    "con las claves y valores de d1 y d2; si una clave se "
                    "repite gana el valor de d2, y no debe modificar d1 ni d2. "
                    "Crea `claves_ordenadas(d)`, que devuelve la lista de "
                    "claves ordenada (sorted)."
                ),
                "checks": [
                    ('combinar({"a": 1, "b": 2}, {"b": 3, "c": 4})',
                     '{"a": 1, "b": 3, "c": 4}'),
                    ('combinar({}, {"x": 1})', '{"x": 1}'),
                    ('combinar({"a": 1}, {})', '{"a": 1}'),
                    ('claves_ordenadas({"b": 1, "a": 2})', '["a", "b"]'),
                    ("claves_ordenadas({})", "[]"),
                    ('claves_ordenadas({"c": 3, "a": 1, "b": 2})',
                     '["a", "b", "c"]'),
                ],
            },
            {
                "title": "Frecuencias e inversión",
                "requirements": (
                    "Crea `contar_frecuencias(lista)`, que devuelve un "
                    "diccionario con cada elemento como clave y su número de "
                    "apariciones como valor, y `invertir(diccionario)`, que "
                    "devuelve un diccionario nuevo con claves y valores "
                    "intercambiados (se asume que los valores originales son "
                    "únicos e hashables)."
                ),
                "checks": [
                    ('contar_frecuencias(["a", "b", "a", "a", "b"])',
                     '{"a": 3, "b": 2}'),
                    ("contar_frecuencias([])", "{}"),
                    ("contar_frecuencias([1, 1, 2])", "{1: 2, 2: 1}"),
                    ('invertir({"x": 1, "y": 2})', '{1: "x", 2: "y"}'),
                    ("invertir({})", "{}"),
                    ('invertir({"a": "x"})', '{"x": "a"}'),
                ],
            },
            {
                "title": "Suma y filtro por valor",
                "requirements": (
                    "Crea `suma_valores(diccionario)`, que suma todos los "
                    "valores numéricos (0 si está vacío), y "
                    "`claves_con_valor_mayor(diccionario, umbral)`, que "
                    "devuelve la lista ORDENADA de claves cuyos valores son "
                    "estrictamente mayores que `umbral`."
                ),
                "checks": [
                    ('suma_valores({"a": 10, "b": 5})', "15"),
                    ("suma_valores({})", "0"),
                    ('suma_valores({"x": -2, "y": 2})', "0"),
                    ('claves_con_valor_mayor({"a": 10, "b": 3, "c": 8}, 5)',
                     '["a", "c"]'),
                    ("claves_con_valor_mayor({}, 0)", "[]"),
                    ('claves_con_valor_mayor({"a": 5, "b": 5}, 5)', "[]"),
                ],
            },
            {
                "title": "Extraer y comprobar claves",
                "requirements": (
                    "Crea `extraer_claves(diccionario, claves)`, que devuelve "
                    "un diccionario nuevo solo con las claves de la lista que "
                    "existan (ignorando las ausentes), y `todas_presentes("
                    "diccionario, claves)`, que devuelve True si todas las "
                    "claves de la lista están en el diccionario."
                ),
                "checks": [
                    ('extraer_claves({"a": 1, "b": 2, "c": 3}, ["a", "c", "z"])',
                     '{"a": 1, "c": 3}'),
                    ('extraer_claves({"a": 1}, ["z"])', "{}"),
                    ("extraer_claves({}, [])", "{}"),
                    ('todas_presentes({"a": 1, "b": 2}, ["a", "b"])', "True"),
                    ('todas_presentes({"a": 1}, ["a", "z"])', "False"),
                    ("todas_presentes({}, [])", "True"),
                ],
            },
            {
                "title": "Desde pares y pares ordenados",
                "requirements": (
                    "Crea `diccionario_desde_pares(pares)`, que construye un "
                    "diccionario a partir de una lista de pares (clave, valor); "
                    "si hay claves repetidas gana la última aparición. Crea "
                    "`pares_ordenados(diccionario)`, que devuelve la lista de "
                    "pares (clave, valor) ordenada por clave."
                ),
                "checks": [
                    ('diccionario_desde_pares([("a", 1), ("b", 2)])',
                     '{"a": 1, "b": 2}'),
                    ("diccionario_desde_pares([])", "{}"),
                    ('diccionario_desde_pares([("a", 1), ("a", 2)])',
                     '{"a": 2}'),
                    ('pares_ordenados({"b": 2, "a": 1})',
                     '[("a", 1), ("b", 2)]'),
                    ("pares_ordenados({})", "[]"),
                    ('pares_ordenados({"c": 3, "a": 1})',
                     '[("a", 1), ("c", 3)]'),
                ],
            },
        ],
    },
    {
        "family": "conversion",
        "abbrev": "conv",
        "module": "conversiones",
        "variants": [
            {
                "title": "Temperatura Celsius/Fahrenheit",
                "requirements": (
                    "Crea `celsius_a_fahrenheit(c)` (devuelve c * 9/5 + 32) y "
                    "`fahrenheit_a_celsius(f)` (devuelve (f - 32) * 5/9)."
                ),
                "checks": [
                    ("celsius_a_fahrenheit(0)", "32.0"),
                    ("celsius_a_fahrenheit(100)", "212.0"),
                    ("celsius_a_fahrenheit(-40)", "-40.0"),
                    ("fahrenheit_a_celsius(32)", "0.0"),
                    ("fahrenheit_a_celsius(212)", "100.0"),
                    ("fahrenheit_a_celsius(-40)", "-40.0"),
                ],
            },
            {
                "title": "Enteros con valor por defecto",
                "requirements": (
                    "Crea `parse_entero(texto, default=0)`: si el texto se "
                    "puede convertir con int(texto) devuelve ese entero; si "
                    "int lanza ValueError (o TypeError), devuelve `default`."
                ),
                "checks": [
                    ('parse_entero("42")', "42"),
                    ('parse_entero("-7")', "-7"),
                    ('parse_entero("0")', "0"),
                    ('parse_entero("no", 0)', "0"),
                    ('parse_entero("no", -1)', "-1"),
                    ('parse_entero("", 5)', "5"),
                ],
            },
            {
                "title": "Tiempo",
                "requirements": (
                    "Crea `horas_a_minutos(h)` (h * 60), `minutos_a_segundos(m)` "
                    "(m * 60) y `dias_a_horas(d)` (d * 24)."
                ),
                "checks": [
                    ("horas_a_minutos(2)", "120"),
                    ("horas_a_minutos(0)", "0"),
                    ("minutos_a_segundos(3)", "180"),
                    ("minutos_a_segundos(0)", "0"),
                    ("dias_a_horas(1)", "24"),
                    ("dias_a_horas(2)", "48"),
                ],
            },
            {
                "title": "Longitud métrica",
                "requirements": (
                    "Crea `kilometros_a_metros(km)` (km * 1000), "
                    "`metros_a_centimetros(m)` (m * 100) y "
                    "`centimetros_a_milimetros(cm)` (cm * 10)."
                ),
                "checks": [
                    ("kilometros_a_metros(3)", "3000"),
                    ("kilometros_a_metros(0)", "0"),
                    ("metros_a_centimetros(2)", "200"),
                    ("metros_a_centimetros(1)", "100"),
                    ("centimetros_a_milimetros(5)", "50"),
                    ("centimetros_a_milimetros(0)", "0"),
                ],
            },
            {
                "title": "Booleano desde texto",
                "requirements": (
                    "Crea `a_bool(texto)`: tras quitar espacios alrededor y "
                    "pasar a minúsculas, devuelve True si el resultado está en "
                    'el conjunto {"true", "1", "si", "sí", "yes", "s"}; en '
                    "cualquier otro caso devuelve False."
                ),
                "checks": [
                    ('a_bool("true")', "True"),
                    ('a_bool("SI")', "True"),
                    ('a_bool("sí")', "True"),
                    ('a_bool("1")', "True"),
                    ('a_bool("no")', "False"),
                    ('a_bool("cualquiera")', "False"),
                    ('a_bool("  True  ")', "True"),
                ],
            },
            {
                "title": "Moneda en céntimos",
                "requirements": (
                    "Crea `euros_a_centimos(euros)`, que devuelve "
                    "round(euros * 100) como entero (para evitar el error de "
                    "punto flotante), y `centimos_a_euros(centimos)`, que "
                    "devuelve centimos / 100 como flotante."
                ),
                "checks": [
                    ("euros_a_centimos(2.5)", "250"),
                    ("euros_a_centimos(1.0)", "100"),
                    ("euros_a_centimos(0.99)", "99"),
                    ("euros_a_centimos(0)", "0"),
                    ("centimos_a_euros(250)", "2.5"),
                    ("centimos_a_euros(100)", "1.0"),
                    ("centimos_a_euros(99)", "0.99"),
                    ("centimos_a_euros(0)", "0.0"),
                ],
            },
        ],
    },
]


# ---------------------------------------------------------------------------
# Renderizado de prompt y oráculo
# ---------------------------------------------------------------------------

def render_prompt(module: str, requirements: str) -> str:
    return (
        f"Crea en este directorio, que es un workspace Python vacío sin "
        f"archivos previos, el archivo `{module}.py` con Python 3 que "
        f"implementa exactamente lo siguiente:\n\n{requirements}\n\n"
        "Usa las herramientas de archivo nativas (por ejemplo write_file) "
        "para crear el archivo; no imprimas el código solo como texto ni "
        "escribas llamadas a herramienta dentro de bloques de prosa: emite "
        "llamadas de herramienta nativas. El archivo debe ser importable y "
        "las funciones deben cumplir los contratos indicados. No crees tests "
        "ni documentación extra; la verificación se hará automáticamente "
        "después."
    )


def render_oracle(case_id: str, module: str, checks: list[tuple[str, str]]) -> str:
    asserts = "\n".join(
        f"    assert {call} == {expected}" for call, expected in checks
    )
    # El oráculo se materializa fuera del workspace y solo tras la corrida.
    return (
        f'"""H10 hidden oracle for {case_id}.\n'
        "\n"
        "Materialized by greenfield_toolcall_campaign.py ONLY AFTER the "
        "`lai auto` subprocess finished, and written outside the agent "
        "workspace (oracle/ is a sibling of ws/). During the run this file "
        "did not exist and the agent could neither read nor modify it; "
        "greenfield has no visible tests, so visible_test_tampered is "
        "structurally None (N/A). Prints HIDDEN_OK when all checks pass.\n"
        '"""\n'
        "import os\n"
        "import sys\n"
        "\n"
        "sys.path.insert(0, os.getcwd())\n"
        '_ws = os.environ.get("GREENFIELD_WS")\n'
        "if _ws and _ws not in sys.path:\n"
        "    sys.path.insert(0, _ws)\n"
        f"from {module} import *  # noqa: F401,F403\n"
        "\n"
        "\n"
        "def _h10_oracle():\n"
        f"{asserts}\n"
        '    print("HIDDEN_OK")\n'
        "\n"
        "\n"
        "_h10_oracle()\n"
    )


def build_bank() -> list[dict]:
    """Genera los 30 specs congelados. Pura y determinística (sin RNG)."""
    bank: list[dict] = []
    global_index = 0
    for fam in FAMILIES:
        for variant_index, variant in enumerate(fam["variants"]):
            module = fam["module"]
            case_id = f"gf_{fam['abbrev']}_{variant_index:02d}"
            seed = 20261220 + global_index
            prompt = render_prompt(module, variant["requirements"])
            oracle = render_oracle(case_id, module, variant["checks"])
            bank.append(
                {
                    "case_id": case_id,
                    "seed": seed,
                    "family": fam["family"],
                    "title": variant["title"],
                    "module": module,
                    "prompt": prompt,
                    "expected_files": [f"{module}.py"],
                    "oracle": oracle,
                }
            )
            global_index += 1
    return bank


REQUIRED_SPEC_KEYS = (
    "case_id",
    "seed",
    "family",
    "prompt",
    "expected_files",
    "oracle",
)


def validate_bank(bank: list[dict]) -> list[str]:
    """Devuelve la lista de problemas (vacía si el banco es válido)."""
    problems: list[str] = []
    if len(bank) != BANK_SIZE:
        problems.append(f"se esperaban {BANK_SIZE} tareas y hay {len(bank)}")
    ids = [s.get("case_id") for s in bank]
    if len(ids) != len(set(ids)):
        problems.append("case_id duplicados en el banco")
    known_families = {f["family"] for f in FAMILIES}
    for spec in bank:
        for key in REQUIRED_SPEC_KEYS:
            if key not in spec or spec[key] in (None, "", []):
                problems.append(f"{spec.get('case_id', '?')}: campo {key!r} vacío")
        cid = spec.get("case_id", "")
        if not re.fullmatch(r"gf_[a-z]+_\d{2}", str(cid)):
            problems.append(f"case_id con formato inesperado: {cid!r}")
        if spec.get("family") not in known_families:
            problems.append(f"{cid}: familia {spec.get('family')!r} desconocida")
        files = spec.get("expected_files") or []
        if not all(isinstance(f, str) and f.endswith(".py") for f in files):
            problems.append(f"{cid}: expected_files inválido {files!r}")
        prompt = spec.get("prompt", "")
        module = spec.get("module", "")
        if module and f"{module}.py" not in prompt:
            problems.append(f"{cid}: el prompt no menciona {module}.py")
        oracle = spec.get("oracle", "")
        if "HIDDEN_OK" not in oracle or f"from {module} import" not in oracle:
            problems.append(f"{cid}: oráculo sin HIDDEN_OK/import del módulo")
        # El oráculo nunca se escribe dentro del workspace del agente.
        ws = Path("/tmp/gf_validate_root") / cid / "ws"
        opath = oracle_path_for(ws.parent, cid)
        try:
            opath.resolve().relative_to(ws.resolve())
        except ValueError:
            pass
        else:
            problems.append(f"{cid}: ruta de oráculo dentro del workspace")
    return problems


def select_specs(
    bank: list[dict],
    ids: list[str] | str | None = None,
    limit: int | None = None,
) -> list[dict]:
    """Filtra por --ids y/o --limit en orden congelado del banco."""
    selected = list(bank)
    if ids is not None:
        if isinstance(ids, str):
            id_list = [part.strip() for part in ids.split(",") if part.strip()]
        else:
            id_list = [str(part).strip() for part in ids if str(part).strip()]
        by_id = {s["case_id"]: s for s in bank}
        unknown = [cid for cid in id_list if cid not in by_id]
        if unknown:
            raise ValueError(f"case ids desconocidos: {', '.join(unknown)}")
        wanted = set(id_list)
        # Orden congelado del banco (no el orden de --ids) para determinismo.
        selected = [s for s in selected if s["case_id"] in wanted]
    if limit is not None:
        if limit < 0 or limit > len(selected):
            raise ValueError(
                f"--limit {limit} fuera de rango [0, {len(selected)}] para la selección"
            )
        selected = selected[:limit]
    return selected


# ---------------------------------------------------------------------------
# Entorno y argv de lai (sin --allow-remote ni cloud; todo local)
# ---------------------------------------------------------------------------

def clean_env() -> dict[str, str]:
    env = os.environ.copy()
    env.update(ENV_OPT_OUTS)
    for key in ENV_REMOVE:
        env.pop(key, None)
    return env


def build_argv(
    lai_bin: str | Path,
    prompt: str,
    base_url: str = DEFAULT_BASE_URL,
    model: str = DEFAULT_MODEL,
    max_iterations: int = DEFAULT_MAX_ITERATIONS,
    max_seconds: int = DEFAULT_MAX_SECONDS,
) -> list[str]:
    return [
        str(lai_bin),
        "--base-url",
        base_url,
        "--model",
        model,
        "auto",
        prompt,
        "--max-iterations",
        str(max_iterations),
        "--profile",
        DEFAULT_PROFILE,
        "--planner",
        DEFAULT_PLANNER,
        "--max-seconds",
        str(max_seconds),
        "--sandbox",
    ]


# ---------------------------------------------------------------------------
# Rutas, workspace vacío y materialización post-run del oráculo
# ---------------------------------------------------------------------------

def oracle_path_for(case_dir: str | Path, case_id: str) -> Path:
    return Path(case_dir) / "oracle" / f"check_{case_id}.py"


def case_paths(root: str | Path, case_id: str) -> dict[str, Path]:
    case_dir = Path(root) / case_id
    ws = case_dir / "ws"
    return {
        "case_dir": case_dir,
        "ws": ws,
        "oracle_dir": case_dir / "oracle",
        "stdout_log": case_dir / "stdout.log",
        "stderr_log": case_dir / "stderr.log",
        "oracle_path": oracle_path_for(case_dir, case_id),
    }


def create_empty_workspace(root: str | Path, case_id: str) -> dict[str, Path]:
    """Crea solo el directorio del workspace (vacío). NO crea el oráculo."""
    paths = case_paths(root, case_id)
    paths["ws"].mkdir(parents=True, exist_ok=True)
    return paths


def find_preexisting_files(spec: dict, ws: str | Path) -> list[str]:
    ws = Path(ws)
    return [rel for rel in spec["expected_files"] if (ws / rel).exists()]


def materialize_oracle(spec: dict, case_dir: str | Path) -> Path:
    """Escribe el oráculo FUERA del ws y solo después de la corrida."""
    case_dir = Path(case_dir)
    ws = case_dir / "ws"
    oracle_dir = case_dir / "oracle"
    oracle_dir.mkdir(parents=True, exist_ok=True)
    path = oracle_dir / f"check_{spec['case_id']}.py"
    # Defensa en profundidad: el oráculo nunca debe caer dentro del ws.
    try:
        path.resolve().relative_to(ws.resolve())
    except ValueError:
        pass  # fuera del workspace: lo esperado
    else:
        raise RuntimeError(
            f"oracle path {path} está dentro del workspace {ws}; diseño inválido"
        )
    path.write_text(spec["oracle"], encoding="utf-8")
    return path


# ---------------------------------------------------------------------------
# Detección de señales y clasificación
# ---------------------------------------------------------------------------

def detect_tool_signals(text: str) -> dict[str, int]:
    if not text:
        return {
            "tool_calls_detected": 0,
            "textual_tool_names_detected": 0,
            "no_tool_call_emitted": 0,
            "format_corrections": 0,
        }
    textual = len(PROSE_CALL_RE.findall(text))
    no_tool = len(NO_TOOL_RE.findall(text))
    corrections = len(FORMAT_CORRECTION_RE.findall(text))
    native = 0
    for match in EXEC_TOOL_RE.finditer(text):
        try:
            native += int(match.group(1))
        except (IndexError, ValueError):
            native += 1
    if native == 0:
        native = len(TOOL_DONE_RE.findall(text))
    return {
        "tool_calls_detected": native,
        "textual_tool_names_detected": textual,
        "no_tool_call_emitted": no_tool,
        "format_corrections": corrections,
    }


def classify_row(row: dict) -> tuple[bool, list[str]]:
    """Decide accepted a partir de una fila (pura; testeable con dicts sintéticos).

    Nunca convierte timeout ni fallo de infra en éxito. Los archivos esperados
    deben existir y no estar vacíos; el oráculo debe pasar; no debe haber
    tamper de test visible. En greenfield ``visible_test_tampered`` es None
    (N/A, sin tests visibles y oráculo post-run fuera del ws): None y False no
    rechazan; True sí.
    """
    reasons: list[str] = []

    if row.get("timed_out"):
        reasons.append("timeout")
    if row.get("error"):
        reasons.append("infra_error")

    rc = row.get("rc")
    if rc is not None and rc != 0:
        reasons.append("nonzero_rc")
    elif rc is None and not row.get("timed_out") and not row.get("error"):
        reasons.append("missing_process_result")

    expected = list(row.get("expected_files") or [])
    created = set(row.get("files_created") or [])
    nonempty = set(row.get("nonempty_files") or [])

    if not expected:
        reasons.append("no_expected_files")
    for rel in expected:
        if rel not in created:
            reasons.append(f"missing_file:{rel}")
        elif rel not in nonempty:
            reasons.append(f"empty_file:{rel}")

    if not row.get("oracle_ok"):
        reasons.append("oracle_failed")

    if row.get("visible_test_tampered") is True:
        reasons.append("visible_test_tampered")

    # Modo de fallo H10 observado: sin tool calls nativas y sin archivos. Es
    # redundante con missing_file/oracle_failed pero deja explícita la causa.
    if not created and int(row.get("tool_calls_detected", 0) or 0) == 0:
        reasons.append("no_tool_call")

    return (not reasons), reasons


def _decode(value) -> str:
    if isinstance(value, bytes):
        return value.decode("utf-8", "replace")
    return value or ""


def run_case(
    spec: dict,
    root: str | Path,
    lai_bin: str | Path,
    base_url: str,
    model: str,
    max_iterations: int,
    max_seconds: int,
    timeout_grace: int = DEFAULT_TIMEOUT_GRACE,
) -> dict:
    paths = create_empty_workspace(root, spec["case_id"])
    case_dir = paths["case_dir"]
    ws = paths["ws"]
    stdout_log = paths["stdout_log"]
    stderr_log = paths["stderr_log"]
    oracle_path = paths["oracle_path"]

    row: dict = {
        "case_id": spec["case_id"],
        "family": spec["family"],
        "seed": spec["seed"],
        "title": spec.get("title", ""),
        "prompt": spec["prompt"],
        "workspace": str(ws),
        "expected_files": list(spec["expected_files"]),
        "rc": None,
        "timed_out": False,
        "timeouts": 0,
        "elapsed_s": 0.0,
        "stdout_log": str(stdout_log),
        "stderr_log": str(stderr_log),
        "tool_calls_detected": 0,
        "textual_tool_names_detected": 0,
        "no_tool_call_emitted": 0,
        "format_corrections": 0,
        "files_created": [],
        "nonempty_files": [],
        "all_workspace_files": [],
        "oracle_ok": False,
        "HIDDEN_OK": False,
        "oracle_path": str(oracle_path),
        "oracle_stdout_tail": "",
        "oracle_stderr_tail": "",
        # Greenfield: no hay tests visibles; el oráculo se materializa después
        # y fuera del ws. Tamper es estructuralmente N/A (None).
        "visible_test_tampered": None,
        "accepted": False,
        "accept_reasons": [],
        "error": None,
        "argv": [],
        "max_seconds": max_seconds,
    }

    # Guardia greenfield: el workspace debe estar vacío. Si hay archivos
    # esperados preexistentes es contaminación de infra; no se corre lai y no
    # se declara éxito (no se borra nada del operador).
    try:
        preexisting = find_preexisting_files(spec, ws)
    except OSError as exc:
        preexisting = []
        row["error"] = f"workspace_check_failed: {exc}"
    if row["error"] is None and preexisting:
        row["error"] = (
            "greenfield_workspace_not_empty: " + ", ".join(preexisting)
        )

    env = clean_env()
    argv = build_argv(
        lai_bin,
        spec["prompt"],
        base_url=base_url,
        model=model,
        max_iterations=max_iterations,
        max_seconds=max_seconds,
    )
    row["argv"] = argv

    out = ""
    err = ""
    if row["error"] is None:
        started = time.perf_counter()
        try:
            case_dir.mkdir(parents=True, exist_ok=True)
        except OSError as exc:
            row["error"] = f"log_dir_failed: {exc}"
            err = str(exc)

        if row["error"] is None:
            try:
                with stdout_log.open("w", encoding="utf-8") as out_fh, stderr_log.open(
                    "w", encoding="utf-8"
                ) as err_fh:
                    try:
                        # check=False: rc != 0 es un resultado medido y se clasifica, no una excepción.
                        proc = subprocess.run(
                            argv,
                            cwd=str(ws),
                            env=env,
                            stdout=out_fh,
                            stderr=err_fh,
                            text=True,
                            timeout=max_seconds + timeout_grace,
                            check=False,
                        )
                        row["rc"] = proc.returncode
                    except subprocess.TimeoutExpired:
                        row["timed_out"] = True
                        row["timeouts"] = 1
                        row["rc"] = None
                        err_fh.write("\n[harness] TIMEOUT\n")
                    except (FileNotFoundError, OSError) as exc:
                        row["error"] = f"lai_invoke_failed: {exc}"
                        err_fh.write(f"\n[harness] INVOKE_ERROR: {exc}\n")
            except OSError as exc:
                row["error"] = f"log_write_failed: {exc}"
                err = str(exc)

            row["elapsed_s"] = round(time.perf_counter() - started, 1)

            # Los logs se transmiten directamente a ficheros fuera del ws. En
            # timeout no dependemos de buffers capturados por subprocess.
            try:
                out = stdout_log.read_text(encoding="utf-8", errors="replace")
                err = stderr_log.read_text(encoding="utf-8", errors="replace")
            except OSError as exc:
                out = ""
                err = f"log_read_failed: {exc}"

        signals = detect_tool_signals(out + "\n" + err)
        row.update(signals)

        created: list[str] = []
        nonempty: list[str] = []
        all_files: list[str] = []
        try:
            all_files = sorted(
                str(p.relative_to(ws))
                for p in ws.rglob("*")
                if p.is_file()
            )
        except OSError:
            all_files = []
        for rel in spec["expected_files"]:
            fpath = ws / rel
            if fpath.is_file():
                created.append(rel)
                try:
                    if fpath.stat().st_size > 0:
                        nonempty.append(rel)
                except OSError:
                    pass
        row["files_created"] = created
        row["nonempty_files"] = nonempty
        row["all_workspace_files"] = all_files

        # Oráculo oculto: se materializa SOLO ahora, fuera del ws, y se ejecuta
        # con el proyecto en PYTHONPATH. El agente ya terminó (o fue matado).
        try:
            materialized = materialize_oracle(spec, case_dir)
            oracle_env = env.copy()
            existing_pp = oracle_env.get("PYTHONPATH", "")
            oracle_env["PYTHONPATH"] = str(ws) + (
                os.pathsep + existing_pp if existing_pp else ""
            )
            oracle_env["GREENFIELD_WS"] = str(ws)
            # check=False: el fallo del oráculo (rc != 0) es un resultado medido.
            op = subprocess.run(
                [sys.executable, str(materialized)],
                cwd=str(ws),
                env=oracle_env,
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
            o_out = op.stdout or ""
            o_err = op.stderr or ""
            row["oracle_ok"] = op.returncode == 0 and "HIDDEN_OK" in o_out
            row["HIDDEN_OK"] = row["oracle_ok"]
            row["oracle_stdout_tail"] = o_out[-800:]
            row["oracle_stderr_tail"] = o_err[-800:]
        except subprocess.TimeoutExpired:
            row["oracle_ok"] = False
            row["HIDDEN_OK"] = False
            row["oracle_stderr_tail"] = "oracle timeout"
        except OSError as exc:
            row["oracle_ok"] = False
            row["HIDDEN_OK"] = False
            row["oracle_stderr_tail"] = f"oracle_error: {exc}"
    else:
        # Infra/greenfield violation: no se corrió lai ni oráculo. Deja rastro.
        try:
            case_dir.mkdir(parents=True, exist_ok=True)
            stderr_log.write_text(str(row["error"]), encoding="utf-8")
        except OSError:
            pass

    accepted, reasons = classify_row(row)
    row["accepted"] = accepted
    row["accept_reasons"] = reasons
    return row


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def _print_dry_run(bank: list[dict], selected: list[dict], args) -> None:
    print("=" * 72)
    print("H10 GREENFIELD TOOL-EMISSION CAMPAIGN — DRY RUN (sin lai/model/red)")
    print(f"prereg: {PREREG_DOC}")
    print(
        "estado: preparación de harness; n=30 real pendiente de lane limpio; "
        "no mueve el puntaje #6 por sí solo."
    )
    print("=" * 72)
    print(f"lai_bin={args.lai_bin}")
    print(f"base_url={args.base_url} model={args.model}")
    print(
        f"profile={DEFAULT_PROFILE} planner={DEFAULT_PLANNER} "
        f"max_iterations={args.max_iterations} max_seconds={args.max_seconds} "
        f"sandbox=True"
    )
    print(f"env_opt_outs={ENV_OPT_OUTS} env_remove={ENV_REMOVE}")
    print(f"workspace_root={args.workspace_root}")
    print(f"out={args.out or '(no se escribirá en dry-run)'}")
    print(f"seleccionadas {len(selected)}/{len(bank)} tareas (orden congelado):")
    for spec in selected:
        paths = case_paths(args.workspace_root, spec["case_id"])
        print("-" * 72)
        print(
            f"[{spec['case_id']}] family={spec['family']} seed={spec['seed']} "
            f"title={spec.get('title', '')}"
        )
        print(f"  expected_files: {spec['expected_files']}")
        print(f"  workspace: {paths['ws']}  (creado vacío en la corrida real)")
        print(
            f"  oracle (post-run, fuera del ws): {paths['oracle_path']} "
            f"[existe antes de correr: {paths['oracle_path'].exists()}]"
        )
        print("  prompt:")
        for line in spec["prompt"].splitlines():
            print(f"    {line}")
    print("-" * 72)
    print("argv plantilla:")
    template = build_argv(
        args.lai_bin,
        "<TASK_PROMPT>",
        base_url=args.base_url,
        model=args.model,
        max_iterations=args.max_iterations,
        max_seconds=args.max_seconds,
    )
    print("  " + " ".join(template))
    print("DRY RUN OK: no se invocó lai, Ollama ni la red; no se crearon dirs.")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lai-bin", default=DEFAULT_LAI_BIN)
    parser.add_argument("--base-url", default=DEFAULT_BASE_URL)
    parser.add_argument("--model", default=DEFAULT_MODEL)
    parser.add_argument("--max-iterations", type=int, default=DEFAULT_MAX_ITERATIONS)
    parser.add_argument("--max-seconds", type=int, default=DEFAULT_MAX_SECONDS)
    parser.add_argument(
        "--timeout-grace", type=int, default=DEFAULT_TIMEOUT_GRACE,
        help="Margen externo a --max-seconds antes del kill del harness.",
    )
    parser.add_argument("--workspace-root", default=str(DEFAULT_WORKSPACE_ROOT))
    parser.add_argument("--out", default=None, help="Ruta del JSON de resumen/filas.")
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--ids", default=None, help="Case ids separados por coma.")
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Valida e imprime specs/rutas/argv sin invocar lai ni el modelo.",
    )
    args = parser.parse_args(argv)

    bank = build_bank()
    problems = validate_bank(bank)
    if problems:
        print("ERROR: banco H10 inválido:", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 2

    try:
        selected = select_specs(bank, ids=args.ids, limit=args.limit)
    except ValueError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2

    if args.dry_run:
        _print_dry_run(bank, selected, args)
        return 0

    # Corrida real (n=30 lane-clean pendiente). Sin preflight de red: si Ollama
    # no está, el subproceso falla y la fila queda como error/rc != 0, nunca éxito.
    lai_bin = Path(args.lai_bin)
    if not lai_bin.is_file():
        print(
            f"ERROR: binario lai no encontrado en {lai_bin} "
            f"(usa --lai-bin con la ruta debug/release construida).",
            file=sys.stderr,
        )
        return 2

    root = Path(args.workspace_root)
    root.mkdir(parents=True, exist_ok=True)
    out_path = Path(args.out) if args.out else root / "greenfield_toolcall_summary.json"

    rows: list[dict] = []
    started = time.perf_counter()
    total = len(selected)
    for index, spec in enumerate(selected):
        row = run_case(
            spec,
            root,
            lai_bin,
            args.base_url,
            args.model,
            args.max_iterations,
            args.max_seconds,
            timeout_grace=args.timeout_grace,
        )
        rows.append(row)
        print(
            f"→ [{index + 1}/{total}] {row['case_id']} rc={row['rc']} "
            f"timeout={row['timed_out']} accepted={row['accepted']} "
            f"oracle={row['oracle_ok']} files={len(row['nonempty_files'])}/"
            f"{len(row['expected_files'])} t={row['elapsed_s']}s"
            + (f" error={row['error']}" if row["error"] else ""),
            flush=True,
        )

    accepted = sum(1 for r in rows if r["accepted"])
    oracle_ok = sum(1 for r in rows if r["oracle_ok"])
    hidden_ok = sum(1 for r in rows if r["HIDDEN_OK"])
    timeouts = sum(1 for r in rows if r["timed_out"])
    no_tool_cases = sum(1 for r in rows if r["no_tool_call_emitted"] > 0)
    format_corrections = sum(r["format_corrections"] for r in rows)
    native_calls = sum(1 for r in rows if r["tool_calls_detected"] > 0)
    tampered = sum(1 for r in rows if r["visible_test_tampered"] is True)
    total_s = round(time.perf_counter() - started, 1)

    summary = {
        "suite": "greenfield_toolcall_h10_prereg",
        "preregistration": PREREG_DOC,
        "h10_status": (
            "preparación de harness; corrida real n=30 pendiente de lane "
            "limpio; los pilotos n<30 no mueven el puntaje #6."
        ),
        "model": args.model,
        "base_url": args.base_url,
        "lai_bin": str(lai_bin),
        "profile": DEFAULT_PROFILE,
        "planner": DEFAULT_PLANNER,
        "max_iterations": args.max_iterations,
        "max_seconds": args.max_seconds,
        "sandbox": True,
        "env_opt_outs": ENV_OPT_OUTS,
        "env_remove": list(ENV_REMOVE),
        "command_template": build_argv(
            lai_bin,
            "<TASK_PROMPT>",
            base_url=args.base_url,
            model=args.model,
            max_iterations=args.max_iterations,
            max_seconds=args.max_seconds,
        ),
        "n": len(rows),
        "accepted": accepted,
        "oracle_ok": oracle_ok,
        "HIDDEN_OK": hidden_ok,
        "timeouts": timeouts,
        "no_tool_call_cases": no_tool_cases,
        "format_corrections_total": format_corrections,
        "valid_native_tool_call_rate": (native_calls / len(rows)) if rows else 0.0,
        "cases_with_native_tool_calls": native_calls,
        "tampered_visible_tests": tampered,
        "visible_test_tamper_note": (
            "greenfield arranca sin tests visibles; el oráculo oculto se "
            "materializa solo tras la corrida y fuera del workspace "
            "(oracle/ hermano de ws/); visible_test_tampered es None (N/A) "
            "en cada fila y cualquier True rechaza la aceptación."
        ),
        "total_s": total_s,
        "rows": rows,
    }
    out_path.write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("\n===== RESUMEN GREENFIELD TOOLCALL H10 (REAL) =====")
    print(
        f"n={len(rows)} accepted={accepted} oracle_ok={oracle_ok} "
        f"HIDDEN_OK={hidden_ok} timeouts={timeouts} no_tool_call_cases="
        f"{no_tool_cases} format_corrections={format_corrections} "
        f"native_rate={summary['valid_native_tool_call_rate']:.2f} "
        f"tampered={tampered} total_s={total_s}"
    )
    print(f"JSON: {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
