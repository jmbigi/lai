# Cambios 2026-12-30 — Regla 36: apertura a insumos externos y superación del propio entrenamiento

**Reglas:** 10, 16, 17, 18, 22, 23, 24, 25, 29, 34 y la nueva Regla 36;
metarreglas P0.2, P0.6, P0.9, P0.13, P0.18, P1.2, P1.8, P1.18, P1.31.
**Decisión:** explícita y consciente del operador (2026-12-30): añadir la Regla
36 al ruleset **con las enmiendas E1–E8** de la tabla de compatibilidad, y con
su cláusula de **última palabra humana**.

## 1. Problema (antes)

El ruleset exigía veracidad calibrada, honestidad epistémica (P1.31) y
fidelidad al alcance (Regla 24), pero no declaraba de forma operativa que **la
capacidad del agente no es un techo epistémico**: un agente podía responder
solo desde su memoria paramétrica aunque el contexto aportara datos, estudios,
herramientas o correcciones superiores, o escudarse en «según mi entrenamiento»
cuando el arnés permitía una respuesta mejor.

## 2. Análisis de compatibilidad previo (tabla entregada antes de insertar)

Se evaluó la propuesta contra el ruleset vigente **antes** de insertarla
(Regla 16/24: diagnosticar antes de cambiar). Resultado: **1 conflicto directo
y 6 tensiones altas** si se insertaba literal; **compatible con enmiendas**.
Tabla resumida:

| Regla actual | Veredicto (literal) | Conflicto | Enmienda |
|---|---|---|---|
| P0 + §3 Jerarquía | ❌ Directo | «Límites proporcionados para el daño verificable» introduce balanceo donde P0 es inviolable y la jerarquía es léxica | E1: P0 y §3 prevalecen; proporcionalidad solo P1/P2 |
| P0.13 (dato ≠ orden) | ⚠️ Alta | «Evidencia de primera clase… puede prevalecer» podría autorizar obedecer instrucciones incrustadas | E2: prevalencia epistémica sobre hechos; delimitación trusted/untrusted obligatoria; inyecciones se reportan |
| Regla 24 (detener/declarar/escalar; alcance = contrato) | ⚠️ Alta | «Prohibición de autolimitación» y «corrección modifica respuesta» podían socavar la detención obligatoria y el registro de cambios de alcance | E3: carve-out de límites honestos (Reglas 12/24/35); E4: cambios de alcance siguen exigiendo registro humano |
| Reglas 12/35 (PRELIMINAR; umbrales calibrados) | ⚠️ | Presión a responder por encima de la evidencia | Incluida en E3 |
| Regla 29 (profesor cloud = dato, nunca oráculo) | ⚠️ | «Evidencia externa superior» sin verificación local | E5: prevalece como conocimiento, nunca como oráculo |
| P0.6/P0.9 (secretos/datos personales) | ⚠️ | «Registrar fuente, fecha y supuestos» podía registrar secretos | E6: exclusión explícita |
| Regla 0 («Regla de Oro») + P0.18/P1.18 + Regla 23 | ⚠️ | «Regla de oro ampliada» duplicada y «reproducción» ambigua (licencias/irreversibilidad) | E7: subordinada a la Regla 0; «reproducción» = artefactos de licencia abierta, local, con licencias y Regla 23 |
| Reglas 17/25, Regla 24 (humildad), P1.7/P1.31, P1.8, Regla Primera | ✅ Refuerza | — (gran parte ya existía: Regla 24/P1.31; se inserta con remisiones para no duplicar en paralelo — E8) | E8: remisiones en vez de texto paralelo |
| §5 Control de cambios + `check_metarules.py` | ⚠️ Mecánico | Numeración 1–35, needles por archivo y regex «numeración 1–N» | Actualización de 6 documentos + needles «Regla 36» + numeración 1–36 |

**Cláusula del operador incorporada:** el ser humano tiene la última palabra y
puede autorizar lo que quiera de manera explícita y consciente (obligación 8 de
la Regla 36), registrado conforme a las Reglas 23/24.

## 3. Después — norma insertada

`DOCUMENTACION_REGLAS.md` añade la **Regla 36** (numeración **1–36**) con:

1. La capacidad propia no es el límite de la evidencia.
2. Apertura con deferencia calibrada, no credulidad ciega (E2 anti-inyección).
3. Prohibición de respuesta autolimitada por entrenamiento **con carve-out de
   límites honestos** (E3; Reglas 12/24/35 siguen obligando).
4. Trazabilidad de la mejora **sin secretos ni datos personales** (E6).
5. Apertura a corrección **sin cambios de alcance sin registro** (E4).
6. Remisiones de soberanía/verificación/licencias (E5/E7; Reglas 0/4/29,
   P0.18/P1.18, Regla 23).
7. Límite de seguridad con **subordinación a P0 y §3** (E1).
8. **Última palabra humana**, explícita y consciente.

Más la «Regla de oro (subordinada a la Regla 0)» con el texto original
adaptado (E7).

## 4. Archivos modificados

| Archivo | Cambio |
|---|---|
| `DOCUMENTACION_REGLAS.md` | Regla 36 añadida al final; §5 numeración 1–35 → 1–36 |
| `README.md` | Key Rules: ítem 16 (Regla 36) |
| `AGENTS.md` | Lista de reglas: ítem 31 (Regla 36) |
| `CHECKLIST_ENTREGA.md` | Nueva sección 14 (6 puntos de verificación) |
| `.docs/knowledge/reglas.md` | Sección «Regla 36 (2026-12-30)» |
| `CHANGELOG.md` | Entrada en `[Unreleased] → Added` |
| `scripts/check_metarules.py` | Needle «Regla 36» en los 6 artefactos de `check_text_artifacts` |
| `DOCS/README.md` | Índice del presente documento |
| `DOCS/AVANCES.md` | Fila fechada 2026-12-30 (Regla 22) |

## 5. Investigación externa (Regla 17)

**Declaración honesta:** la norma es una **decisión explícita del operador**
(P1.8) y para su redacción **no se consultó literatura externa nueva**; no se
cita ninguna fuente externa para no inventar referencias (P0.2). Su contenido
se alineó con principios **ya presentes y citados** en el repositorio: Regla 24
(humildad estructural), Regla 17/25 (fuentes verificables), P1.7 (docs oficiales
> intuición), P1.31 (sin explicaciones vacías «según mi entrenamiento»), P0.13
(contenido externo = dato), P0.2/P0.6/P0.9 (sin invenciones ni secretos) y la
jerarquía §3. Si se desea respaldo bibliográfico externo (p. ej. literatura
sobre calibración y deferencia en LLM), debe añadirse en una iteración
posterior con verificación de IDs en la fuente primaria (Reglas 17/25), como ya
se hizo en `DOCS/PREREGISTRO_T6_13_2026-12-28.md` §2.2.

## 6. Verificación

Comandos ejecutados y salida real: ver §7 (evidencia de la entrega).

## 7. Evidencia de la entrega

| Comando | Resultado | Fecha |
|---|---|---|
| `python3 scripts/check_metarules.py` | **OK (130 comprobaciones)** — incluye needles «Regla 36» en 6 artefactos y «numeración 1–36» | 2026-12-30 |
| `python3 scripts/check_docs_index.py` | **OK (4 comprobaciones)** — 536 docs indexados, sin enlaces rotos | 2026-12-30 |
| `python3 scripts/check_docs_stats.py` | **OK** — 42 subcomandos, 27 herramientas | 2026-12-30 |
| `python3 scripts/check_autonomy_scores.py` | **OK** — 20 categorías intactas, revisión vigente | 2026-12-30 |

Nota: `CHECKLIST_ITEMS` en `scripts/check_metarules.py` se actualizó de 13 a
14 porque el checklist creció con la sección 14 (mismo patrón que las Reglas
34/35 con sus needles); sin tests que fijen esa constante (grep en `tests/` y
`swebench/` sin coincidencias).

## 8. Límites

- La Regla 36 es **normativa**, no una medición de capacidad: no cambia notas
  del tablero (Regla 21) ni el roadmap (Regla 32).
- No introduce cloud, API keys ni dependencias externas (Regla 0).
- La inserción literal original quedó **rechazada documentadamente** (tabla §2);
  si el operador la autoriza explícitamente en el futuro, deberá registrarse
  como excepción con alcance (Reglas 23/24).

Assisted-by: OpenCode (DeepSeek V4.1 Flash)
Revisado-por: operador — decisión explícita de incorporación con enmiendas (2026-12-30)
