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

# Segunda tanda de familias OOD (canary_v4 / canary_L2): añadida el 2026-12-19
# porque L1 (96 tareas) no alcanza la potencia para un efecto de ~6 pp
# (Connor: ~214 pares). Disjunta por operación de FLYWHEEL y de CANARY.
CANARY2 = [
    # listas
    ("sin_none_lista", "los elementos que no son None", "[n for n in x if n is not None]", "[1, None, 3]"),
    ("media_entera", "el promedio redondeado hacia abajo", "sum(x) // len(x)", "[1, 2, 4]"),
    ("suma_cuadrados", "la suma de los cuadrados", "sum(n * n for n in x)", "[1, 2, 3]"),
    ("quitar_ceros", "los elementos distintos de 0", "[n for n in x if n != 0]", "[0, 5, 0, 7]"),
    ("todas_positivas", "True si todos son mayores que 0", "all(n > 0 for n in x)", "[1, 2, 3]"),
    ("algun_negativo", "True si alguno es negativo", "any(n < 0 for n in x)", "[1, -2]"),
    ("penultimo_lista", "el penúltimo elemento", "x[-2]", "[1, 2, 3]"),
    ("posiciones_impares", "los elementos en posiciones impares", "x[1::2]", "[1, 2, 3, 4]"),
    ("contar_cero", "cuántas veces aparece 0", "x.count(0)", "[0, 1, 0]"),
    ("suma_uno_a_largo", "la suma de los números del 1 al número de elementos", "sum(range(1, len(x) + 1))", "[5, 6]"),
    # cadenas
    ("invertir_palabras", "las palabras en orden inverso separadas por espacio", "' '.join(reversed(x.split()))", "'a b c'"),
    ("primera_mayuscula", "el texto con la primera letra en mayúscula y el resto igual", "x[:1].upper() + x[1:]", "'hola'"),
    ("quitar_punto", "el texto sin puntos", "x.replace('.', '')", "'a.b.c'"),
    ("contar_espacios", "cuántos espacios hay", "x.count(' ')", "'a b c'"),
    ("ultima_palabra", "la última palabra", "x.split()[-1]", "'hola mundo'"),
    ("es_vocal", "True si el texto es una vocal", "x.lower() in 'aeiou'", "'A'"),
    ("repetir_guion", "el texto con cada carácter separado por guion", "'-'.join(x)", "'abc'"),
    ("largo_sin_espacios", "cuántos caracteres hay sin contar espacios", "len(x.replace(' ', ''))", "'a b'"),
    # diccionarios
    ("mayor_valor_dict", "el mayor de los valores", "max(x.values())", "{'a': 3, 'b': 7}"),
    ("claves_ordenadas", "la lista de claves ordenadas", "sorted(x)", "{'b': 1, 'a': 2}"),
    ("valor_doble_dict", "un diccionario con los valores multiplicados por 2", "{k: v * 2 for k, v in x.items()}", "{'a': 2}"),
    ("claves_largas", "las claves con más de 3 caracteres", "[k for k in x if len(k) > 3]", "{'abcd': 1, 'a': 2}"),
    ("menor_valor_dict", "el menor de los valores", "min(x.values())", "{'a': 3, 'b': 7}"),
    ("pares_clave_valor", "las parejas clave=valor unidas por coma", "','.join(f'{k}={v}' for k, v in x.items())", "{'a': 1, 'b': 2}"),
    # números
    ("doble_mas_uno", "el doble del número más 1", "x * 2 + 1", "4"),
    ("mitad_entera", "la mitad entera del número", "x // 2", "9"),
    ("resto_tres", "el resto de dividir entre 3", "x % 3", "10"),
    ("inverso_num", "1 dividido por el número", "1 / x", "4"),
    ("par_impar_texto", "'par' si es par y 'impar' si no", "'par' if x % 2 == 0 else 'impar'", "7"),
    ("mayor_que_cien", "True si es mayor que 100", "x > 100", "150"),
    ("raiz_truncada", "la raíz cuadrada truncada a entero", "int(x ** 0.5)", "16"),
    ("contar_digitos", "cuántos dígitos tiene el número", "len(str(x))", "1234"),
]

assert len(CANARY2) == 32, len(CANARY2)
_c2 = {op for op, *_ in CANARY2}
assert not (_fw & _c2), _fw & _c2
assert not (_cy & _c2), _cy & _c2

# CANARY3: familias NUEVAS para el guardián del servicio (Regla 30). Deben ser
# disjuntas de FLYWHEEL (entrenamiento), CANARY (L1) y CANARY2 (L2): así el
# guardián no selecciona sobre las familias de ningún test externo.
CANARY3 = [
    # listas
    ("sin_duplicados_lista", "la lista sin elementos repetidos, conservando el orden", "list(dict.fromkeys(x))", "[1, 2, 1, 3]"),
    ("descendente_lista", "la lista ordenada de mayor a menor", "sorted(x, reverse=True)", "[3, 1, 2]"),
    ("suma_pares_lista", "la suma de los elementos pares", "sum(n for n in x if n % 2 == 0)", "[1, 2, 4]"),
    ("producto_lista", "el producto de todos los elementos", "__import__('math').prod(x)", "[2, 3, 4]"),
    ("media_lista", "la media aritmética", "sum(x) / len(x)", "[2, 4]"),
    # texto
    ("contar_vocales", "cuántas vocales hay", "sum(1 for c in x.lower() if c in 'aeiou')", "'hola'"),
    ("contar_mayusculas", "cuántas letras mayúsculas hay", "sum(1 for c in x if c.isupper())", "'HolaMundo'"),
    ("quitar_vocales", "el texto sin vocales", "''.join(c for c in x if c.lower() not in 'aeiou')", "'hola'"),
    ("mayusculas_texto", "el texto en mayúsculas", "x.upper()", "'hola'"),
    ("reemplazar_espacios", "el texto con guiones bajos en vez de espacios", "x.replace(' ', '_')", "'a b c'"),
    ("contar_palabras", "cuántas palabras hay", "len(x.split())", "'hola mundo'"),
    ("longitud_texto", "cuántos caracteres tiene", "len(x)", "'hola'"),
    # diccionarios
    ("min_clave_dict", "la clave menor alfabéticamente", "min(x)", "{'b': 1, 'a': 2}"),
    ("suma_valores_dict", "la suma de los valores", "sum(x.values())", "{'a': 1, 'b': 2}"),
    # números
    ("es_negativo", "True si el número es negativo", "x < 0", "-3"),
    ("redondear_num", "el número redondeado al entero más cercano", "round(x)", "2.6"),
]

_c3 = {op for op, *_ in CANARY3}
assert len(CANARY3) == 16, len(CANARY3)
assert not (_fw & _c3), _fw & _c3
assert not (_cy & _c3), _cy & _c3
assert not (_c2 & _c3), _c2 & _c3

# CANARY4: familias de CONFIRMACION externa (L3). Disjuntas de FLYWHEEL,
# CANARY (L1), CANARY2 (L2) y CANARY3 (guardianes del servicio): el test no
# guio el entrenamiento ni la seleccion.
CANARY4 = [
    ("ordenar_por_longitud", "la lista ordenada por longitud de cada palabra", "sorted(x, key=len)", "['bb', 'a', 'ccc']"),
    ("unir_con_coma", "las palabras unidas por coma", "','.join(x)", "['a', 'b']"),
    ("contar_menores", "cuántos números son negativos", "sum(1 for n in x if n < 0)", "[-1, 2, -3]"),
    ("primero_y_ultimo", "una tupla con el primero y el último", "(x[0], x[-1])", "[1, 2, 3]"),
    ("sin_ceros", "la lista sin ceros", "[n for n in x if n != 0]", "[0, 2, 0, 3]"),
    ("doblar_texto", "el texto repetido dos veces", "x * 2", "'ab'"),
    ("capitalizar_palabras", "el texto con cada palabra capitalizada", "x.title()", "'hola mundo'"),
    ("quitar_espacios_extremos", "el texto sin espacios al inicio ni al final", "x.strip()", "'  hola  '"),
    ("contar_digitos_texto", "cuántos dígitos hay en el texto", "sum(c.isdigit() for c in x)", "'a1b2'"),
    ("es_entero_texto", "True si el texto son solo dígitos", "x.isdigit()", "'123'"),
    ("valor_por_defecto", "el valor de la clave 'a' o 0 si no está", "x.get('a', 0)", "{'b': 2}"),
    ("dict_claves_mayusculas", "el diccionario con las claves en mayúsculas", "{k.upper(): v for k, v in x.items()}", "{'a': 1}"),
    ("longitud_dict", "cuántas claves tiene el diccionario", "len(x)", "{'a': 1, 'b': 2}"),
    ("cuadrado_menos_uno", "el cuadrado del número menos 1", "x * x - 1", "4"),
    ("tercio_num", "el número dividido entre 3", "x / 3", "9"),
    ("resto_cinco", "el resto de dividir entre 5", "x % 5", "12"),
]

_c4 = {op for op, *_ in CANARY4}
assert len(CANARY4) == 16, len(CANARY4)
assert not (_fw & _c4), _fw & _c4
assert not (_cy & _c4), _cy & _c4
assert not (_c2 & _c4), _c2 & _c4
assert not (_c3 & _c4), _c3 & _c4

# CANARY5: segundo banco de familias para el guardian multi-banco del servicio
# (Regla 30). Disjunto de todos los demas bancos: dos familias de guardian
# distintas reducen el sobreajuste a una sola (leccion L-2026-161).
CANARY5 = [
    ("max_menos_min", "la diferencia entre el mayor y el menor", "max(x) - min(x)", "[3, 9, 1]"),
    ("ordenar_texto", "las letras del texto ordenadas", "''.join(sorted(x))", "'cba'"),
    ("contar_repetidos", "cuántos elementos se repiten", "len(x) - len(set(x))", "[1, 1, 2, 3]"),
    ("suma_rango", "la suma de 1 hasta el número", "sum(range(1, x + 1))", "5"),
    ("es_multiplo_tres", "True si el número es múltiplo de 3", "x % 3 == 0", "9"),
    ("primera_palabra", "la primera palabra", "x.split()[0]", "'hola mundo'"),
    ("quitar_ultimo", "el texto sin su último carácter", "x[:-1]", "'hola'"),
    ("valor_max_dict", "la clave cuyo valor es el mayor", "max(x.items(), key=lambda kv: kv[1])[0]", "{'a': 3, 'b': 7}"),
    ("dict_solo_positivos", "el diccionario con los valores positivos", "dict(filter(lambda kv: kv[1] > 0, x.items()))", "{'a': -1, 'b': 2}"),
    ("contar_minusculas", "cuántas letras minúsculas hay", "sum(map(str.islower, x))", "'HolaMundo'"),
    ("rotar_lista", "la lista rotada un lugar a la izquierda", "x[1:] + x[:1]", "[1, 2, 3]"),
    ("promedio_positivos", "la media de los elementos", "sum(x) / len(x)", "[2, 4]"),
    ("es_creciente", "True si la lista está ordenada de menor a mayor", "x == sorted(x)", "[1, 2, 2, 3]"),
    ("contar_letra_a", "cuántas veces aparece la letra a", "x.lower().count('a')", "'banana'"),
    ("triple_texto", "el texto repetido tres veces", "x * 3", "'ab'"),
    ("resto_siete", "el resto de dividir entre 7", "x % 7", "23"),
]

_c5 = {op for op, *_ in CANARY5}
assert len(CANARY5) == 16, len(CANARY5)
for name, bank in (("fw", _fw), ("cy", _cy), ("c2", _c2), ("c3", _c3), ("c4", _c4)):
    assert not (bank & _c5), (name, bank & _c5)
