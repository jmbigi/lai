#!/usr/bin/env python3
"""Banco de micro-familias para flywheel (profesor 7b) y canario de transferencia.

Cada familia es una operación Python distinta con enunciado y firma variados.
Se reparten en dos conjuntos **disjuntos por operación**:
- FLYWHEEL (50 familias): entrenamiento del alumno 0,5B vía rejection sampling.
- CANARY (32 familias × 2 variantes = 64 tareas): medición de transferencia,
  nunca usadas en entrenamiento.

Formato de entrada: (op, descripcion, expr(x), muestra)
`expr(x)` es la referencia en Python; el verificador compara la salida del
modelo con `eval(expr)` sobre la muestra (sin depender de la implementación).
"""

from __future__ import annotations

# (op, descripción para la tarea, expresión de referencia sobre x, muestra)
FLYWHEEL = [
    # listas
    ("suma_lista", "la suma de los elementos", "sum(x)", "[1, 2, 3]"),
    ("mayor_lista", "el elemento mayor", "max(x)", "[4, 9, 2]"),
    ("menor_lista", "el elemento menor", "min(x)", "[4, 9, 2]"),
    ("largo_lista", "cuántos elementos tiene", "len(x)", "[1, 2]"),
    ("doble_lista", "cada elemento multiplicado por 2", "[n * 2 for n in x]", "[1, 3]"),
    ("cuadrados_lista", "cada elemento al cuadrado", "[n * n for n in x]", "[2, 3]"),
    ("positivos_lista", "solo los elementos mayores que 0", "[n for n in x if n > 0]", "[-1, 2, 0, 3]"),
    ("pares_lista", "solo los elementos pares", "[n for n in x if n % 2 == 0]", "[1, 2, 4, 5]"),
    ("invertir_lista", "los elementos en orden inverso", "list(reversed(x))", "[1, 2, 3]"),
    ("ordenar_lista", "los elementos ordenados", "sorted(x)", "[3, 1, 2]"),
    ("primer_lista", "el primer elemento", "x[0]", "[7, 8]"),
    ("ultimo_lista", "el último elemento", "x[-1]", "[7, 8]"),
    ("promedio_lista", "el promedio de los elementos", "sum(x) / len(x)", "[2, 4]"),
    ("unica_lista", "los elementos sin repetir en orden", "list(dict.fromkeys(x))", "[1, 2, 1, 3]"),
    ("conteo_lista", "cuántas veces aparece 2", "x.count(2)", "[1, 2, 2, 3]"),
    # cadenas
    ("mayusculas", "el texto en mayúsculas", "x.upper()", "'abc'"),
    ("minusculas", "el texto en minúsculas", "x.lower()", "'ABC'"),
    ("invertir_texto", "el texto al revés", "x[::-1]", "'hola'"),
    ("largo_texto", "cuántos caracteres tiene", "len(x)", "'hola'"),
    ("sin_espacios", "el texto sin espacios al inicio ni al final", "x.strip()", "'  hola  '"),
    ("primera_letra", "el primer carácter", "x[0]", "'hola'"),
    ("ultima_letra", "el último carácter", "x[-1]", "'hola'"),
    ("reemplazar_guion", "el texto cambiando guiones por espacios", "x.replace('-', ' ')", "'a-b'"),
    ("capitalizar", "el texto con la primera letra en mayúscula", "x.capitalize()", "'hola'"),
    ("titulo_texto", "el texto con cada palabra capitalizada", "x.title()", "'hola mundo'"),
    ("contar_a", "cuántas veces aparece la letra a", "x.count('a')", "'banana'"),
    ("es_palindromo", "True si se lee igual al revés", "x == x[::-1]", "'ana'"),
    ("termina_punto", "True si el texto acaba en punto", "x.endswith('.')", "'fin.'"),
    ("empieza_h", "True si el texto empieza por h", "x.startswith('h')", "'hola'"),
    ("dividir_espacios", "la lista de palabras separadas por espacios", "x.split()", "'a b c'"),
    # diccionarios
    ("claves_dict", "la lista de claves", "list(x.keys())", "{'a': 1, 'b': 2}"),
    ("valores_dict", "la lista de valores", "list(x.values())", "{'a': 1, 'b': 2}"),
    ("largo_dict", "cuántas claves tiene", "len(x)", "{'a': 1}"),
    ("tiene_clave", "True si existe la clave a", "'a' in x", "{'a': 1}"),
    ("valor_o_cero", "el valor de la clave a o 0 si no existe", "x.get('a', 0)", "{'b': 2}"),
    ("items_dict", "la lista de pares clave y valor", "list(x.items())", "{'a': 1}"),
    ("suma_valores", "la suma de los valores", "sum(x.values())", "{'a': 2, 'b': 3}"),
    # números
    ("doble_num", "el número multiplicado por 2", "x * 2", "7"),
    ("cuadrado_num", "el número al cuadrado", "x * x", "5"),
    ("absoluto_num", "el valor absoluto", "abs(x)", "-4"),
    ("es_par_num", "True si el número es par", "x % 2 == 0", "6"),
    ("negativo_num", "el número con signo cambiado", "-x", "3"),
    ("mitad_num", "la mitad del número", "x / 2", "8"),
    ("incremento_num", "el número más 1", "x + 1", "9"),
    ("resta_num", "el número menos 3", "x - 3", "10"),
    ("signo_num", "1 si es positivo, -1 si es negativo y 0 si es cero", "1 if x > 0 else (-1 if x < 0 else 0)", "-5"),
    ("doble_o_cero", "el doble si es positivo o 0 en otro caso", "x * 2 if x > 0 else 0", "-2"),
    ("cubo_num", "el número al cubo", "x ** 3", "3"),
    ("triple_num", "el número multiplicado por 3", "x * 3", "4"),
    ("resto_dos", "el resto de dividir el número entre 2", "x % 2", "7"),
]

CANARY = [
    # listas (operaciones no presentes en FLYWHEEL)
    ("compactar", "los elementos distintos de None", "[n for n in x if n is not None]", "[1, None, 2]"),
    ("aplanar", "una sola lista con los elementos de las sublistas", "[n for sub in x for n in sub]", "[[1], [2, 3]]"),
    ("max_longitud", "la palabra más larga", "max(x, key=len)", "['a', 'bbb', 'cc']"),
    ("min_alfabetico", "la palabra menor alfabéticamente", "min(x)", "['b', 'a', 'c']"),
    ("suma_pares", "la suma de los elementos en posiciones pares", "sum(x[::2])", "[1, 2, 3, 4]"),
    ("indice_max", "la posición del elemento mayor", "x.index(max(x))", "[3, 9, 2]"),
    ("sin_duplicados_set", "una lista ordenada con los valores únicos", "sorted(set(x))", "[3, 1, 3, 2]"),
    ("contar_mayores", "cuántos elementos son mayores que 5", "sum(1 for n in x if n > 5)", "[4, 6, 7]"),
    # cadenas
    ("unir_comas", "el texto con las letras separadas por comas", "','.join(x)", "'abc'"),
    ("solo_digitos", "solo los caracteres que son dígitos", "''.join(c for c in x if c.isdigit())", "'a1b2'"),
    ("sin_espacios_internos", "el texto quitando todos los espacios", "x.replace(' ', '')", "'a b c'"),
    ("vocales", "el número de vocales", "sum(1 for c in x.lower() if c in 'aeiou')", "'hola'"),
    ("duplicar_texto", "el texto repetido dos veces", "x * 2", "'ab'"),
    ("longitud_palabras", "la lista con la longitud de cada palabra", "[len(w) for w in x.split()]", "'a bb'"),
    ("iniciales", "las iniciales de cada palabra separadas por punto", "'.'.join(w[0] for w in x.split())", "'ana belen'"),
    ("contar_mayus", "cuántas letras mayúsculas hay", "sum(1 for c in x if c.isupper())", "'AbC'"),
    # diccionarios
    ("claves_mayus", "la lista de claves en mayúsculas", "[k.upper() for k in x]", "{'a': 1, 'b': 2}"),
    ("dict_invertido", "un diccionario con valores y claves intercambiados", "{v: k for k, v in x.items()}", "{'a': 1}"),
    ("solo_positivos", "un diccionario solo con los valores positivos", "{k: v for k, v in x.items() if v > 0}", "{'a': 1, 'b': -2}"),
    ("valor_mas_uno", "un diccionario con todos los valores aumentados en 1", "{k: v + 1 for k, v in x.items()}", "{'a': 1}"),
    # números
    ("factorial_corto", "el factorial del número", "__import__('math').factorial(x)", "5"),
    ("raiz_entera", "la raíz cuadrada entera", "__import__('math').isqrt(x)", "17"),
    ("divisible_3", "True si es divisible por 3", "x % 3 == 0", "9"),
    ("rango_hasta", "la lista del 0 al número inclusive", "list(range(x + 1))", "3"),
    ("potencia_2", "el número elevado a 2", "pow(x, 2)", "6"),
    ("redondear_entero", "el número redondeado al entero más cercano", "round(x)", "2.6"),
    ("mitad_superior", "True si es mayor o igual que 10", "x >= 10", "12"),
    ("par_o_cero", "el número si es par o 0 si no", "x if x % 2 == 0 else 0", "7"),
    ("suma_digitos", "la suma de los dígitos del número", "sum(int(c) for c in str(x))", "123"),
    ("tabla_doble", "la lista con el doble de 1 a x", "[2 * i for i in range(1, x + 1)]", "3"),
    ("longitud_ultima", "la longitud de la última palabra", "len(x.split()[-1])", "'hola mundo'"),
    ("sumar_pares_dict", "la suma de los valores de las claves pares", "sum(v for k, v in x.items() if k % 2 == 0)", "{1: 5, 2: 3}"),
]

assert len(FLYWHEEL) == 50, len(FLYWHEEL)
assert len(CANARY) == 32, len(CANARY)
_fw = {op for op, *_ in FLYWHEEL}
_cy = {op for op, *_ in CANARY}
assert not (_fw & _cy), _fw & _cy
