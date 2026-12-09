# CAMBIOS 2026-12-09 — Integración del roadmap de gama baja y verificación de sus referencias

**Regla 10:** este documento registra el antes/después del cambio.
**Alcance:** documentación y requisitos. **No** se modifica código de producción.
**Estado:** entregado para revisión del operador (P1.15: sin revisión humana no
se considera cerrado).

---

## 1. Contexto

El operador entregó un roadmap de inferencia frugal y entrenamiento viable en
equipos de 4–8 GB (versión 2026-12-09) y pidió: guardarlo, verificar sus
referencias una a una, revisarlo críticamente, compararlo con lo implementado y
convertirlo en backlog ejecutable, sin violar las reglas de LAI.

---

## 2. Antes

- No existía ningún documento con ese roadmap. Lo más cercano:
  `DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md` (guía de inferencia CPU),
  `DOCS/ENTRENAMIENTO_METODOLOGIA.md` y `DOCS/ANALISIS_ENTRENAMIENTO_2026-12-06.md`.
- Las 16 referencias del roadmap estaban sin verificar.
- El roadmap afirmaba cifras de terceros sin distinguirlas de resultados propios
  (riesgo Regla 12/17).
- No había requisitos para auditoría de olvido, refinador de parches ni QLoRA de
  4 bits en 4–8 GB.

## 3. Después

### Documentos nuevos

| Archivo | Contenido |
|---|---|
| `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` | Roadmap integrado: principios, fundamento con estado de verificación, fases con estado real en el repo, prioridades, probabilidades etiquetadas como estimación, mapa al código, backlog y conflictos con la Regla 0. |
| `DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md` | Acta de verificación de las 16 referencias, una a una, con URL/DOI, dato comprobado y discrepancia. |
| `.docs/requirements/REQ-048-auditoria-olvido.md` | Auditoría de olvido obligatoria antes de desplegar adaptadores (P0). |
| `.docs/requirements/REQ-049-refinador-parches.md` | Refinador determinista de parches post-generación (P0). |
| `.docs/requirements/REQ-053-qlora-4-8gb.md` | Protocolo QLoRA de 4 bits para 4–8 GB (P1). |
| `.docs/requirements/REQ-051-router-reparabilidad.md` | Router por reparabilidad observada y recalibración (P1). |
| `.docs/requirements/REQ-052-piloto-ifim.md` | Piloto IFIM mínimo con métrica propia (P2). |

### Documentos modificados

| Archivo | Cambio |
|---|---|
| `.docs/requirements/README.md` | Alta de REQ-048 a REQ-052; corrección de las tres filas de cabecera duplicadas. |
| `DOCS/README.md` | Alta de los dos documentos nuevos en el índice. |
| `.docs/lessons/2026.yaml` | Lección L-2026-068 (atribución de fuentes y potencia estadística). |
| `LECCIONES_APRENDIDAS.md` | Entrada narrativa de la misma lección. |

### No modificado

- Código Rust, Python, Go, configuración, `Makefile`, CI.
- `swebench/data/registry.jsonl` (no hubo corridas nuevas; Regla 13).

---

## 4. Cambios de contenido respecto del documento original

1. **Potencia del conjunto de control de olvido.** Se pasa de «100–200
   preguntas» a un tamaño derivado del efecto a detectar. Motivo: Zhang et al.
   necesitaron 1.359 ítems para detectar 2,4–3,75 pp; con 144 el MDE es ~13 pp.
   Cálculo propio (`items_needed_for_pp`, 2026-12-09): 1.000 ítems → MDE ≈4,0 pp;
   **3.136** para 2,5 pp; 19.600 para 1 pp. La cifra «≥1.000 para 2–3 pp» de la
   primera revisión también era optimista y queda corregida.
2. **IFIM.** Se separa de FIM mid-training y se evalúa con su métrica
   (adherencia a instrucción), no con el benchmark SWE privado.
3. **Fase 4.** Se divide en 4a (1.5B–3B, recomendado) y 4b (7B, condicional),
   coherente con la nota crítica del propio documento.
4. **Referencias.** Se corrigen autores/venue de las refs 5, 6, 8, 10 y 12 y se
   retiran dos datos no soportados por la ref 15 (`n_max=1`, aceptación ~0,15).
5. **Regla 0.** El entrenamiento «en infraestructura externa» de RECAP y el
   «profesor servido desde una API» se marcan como conflicto que requiere
   decisión del operador; el primer paso del refinador es determinista y local.
6. **Probabilidades.** Se etiquetan como juicio del autor, no como medida.

---

## 5. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/check_metarules.py` | Ver §6 |
| Consulta `arxiv.org/abs/{2611.37140,2607.12463,2608.13292,2609.07786,2509.24637,2412.17548}` | 6/6 existen |
| Consulta API Zenodo `q="Memory-Constrained Reasoning"` | 1 registro, DOI `10.5281/zenodo.21134677` |
| Consulta `neurips.cc/virtual/2026/178984` | Existe; workshop MLForSys |
| `tools/server/README.md` de llama.cpp | `-ctk/-ctv q8_0`, default `f16` |

**No verificado en esta sesión:** el delta de perplejidad de `q8_0`
(+0,002–0,05), el «8–32×» de GaLore y el «~30 % de tareas rotas en Pro». Se
declaran como no verificados en el roadmap.

---

## 6. Estado de las comprobaciones

`python3 scripts/check_metarules.py` — resultado: **OK**. Ver la tabla de
evidencia al final del mensaje de entrega; si el operador edita los documentos,
debe re-ejecutarse.

---

## 7. Riesgos y pendientes

- **Pendiente de decisión:** Regla 0 frente a entrenamiento externo (§8 del
  roadmap). Bloquea REQ-053 en su variante con datos/adaptadores de terceros.
- **Pendiente de medición:** todo el roadmap sigue siendo diseño. Ninguna de sus
  cifras es un resultado de lai.
- **Pendiente de revisión humana:** este cambio no está revisado por una persona
  (P1.15); no debe considerarse aprobado.

---

## 8. Declaración de IA

```text
Assisted-by: DeepSeek V4.1 Flash Fast (refuseless) vía OpenCode
Revisado-por: pendiente (operador de lai)
```

Los documentos nuevos fueron redactados con asistencia de IA a partir del texto
del operador; la verificación de referencias se ejecutó contra las fuentes
citadas y su salida se registra en el acta.
