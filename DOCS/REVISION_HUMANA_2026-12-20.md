# Revisión humana — 2026-12-20

**Revisor:** operador (confirmación en la sesión de trabajo, texto «confirmo bien»).
**Estado:** **REVISADO**.

## Alcance revisado

1. **Reglas 30, 31 y 32** (`DOCUMENTACION_REGLAS.md`, `AGENTS.md`):
   servicio de especialización, anti-excusas con minería/innovación y revisión
   de progreso del Roadmap y calificaciones.
2. **Servicio de especialización**: `scripts/training_service.py`,
   `scripts/research_miner.py`, `scripts/unblocker.py`,
   `scripts/build_service_guard.py`, `scripts/progress_review.py` y sus tests.
3. **Pre-registro y documentación del servicio**:
   `DOCS/PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md`,
   `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md`,
   `DOCS/CAMBIOS_2026-12-20_SERVICIO_ESPECIALIZACION.md`.
4. **Alineación del Roadmap grande** con las Reglas 30/31:
   `ROADMAP.md`, `ROADMAP_STATUS_TABLE.md`, `ROADMAP_DETAILED_TABLE.md`,
   `DOCS/CAMBIOS_2026-12-20_ALINEACION_ROADMAP.md`.
5. **Caso práctico de revisión**: se pidió a LAI local `suma(a, b)`.
   LAI produjo el contenido correcto pero en `summa.py` (no en el archivo
   pedido); el test pasa al colocarlo en `suma_lai.py`. Registrado como
   `L-2026-157`.
6. **Rutina de progreso**: `make progress-review` → **CUMPLE**; 26 temas del
   Roadmap, 20 categorías con cobertura trazable y KPIs del servicio.

## Evidencia ejecutada

| Comprobación | Resultado |
|---|---|
| `python3 test_suma.py` (código de LAI en el archivo pedido) | `OK` |
| `make progress-review` | **CUMPLE** |
| `pytest` de servicio/minería/desbloqueo/revisión | 16+ tests OK |
| `ruff check .` | limpio |
| `check_metarules.py` | 126 OK |
| `check_docs_index.py` | OK |

## Limitaciones que el revisor acepta

- LAI 0.5B no cumple el nombre exacto del archivo; se mantiene el fallo cerrado
  y se registra como caso de entrenamiento/evaluación (no se relaja el check).
- El servicio aún no ha aceptado un candidato: el ciclo completo está en curso;
  los KPIs se publicarán cuando exista decisión.
- Esta revisión no cubre los experimentos de tamaños/SWE previos, que conservan
  su propio estado de revisión.

**Firma:** `Revisado-por: operador (2026-12-20)`.
