# CAMBIOS_2026-12-15_LOCALIZADOR_BM25

**Fecha:** 2026-12-15
**Reglas aplicables:** 6, 10, 12, 14, 16, 17, 18
**Estado:** implementado y probado a nivel unitario/CLI; sin medición e2e SWE nueva

---

## Antes

- `auto` inyectaba solo un contexto mínimo del proyecto (README, nombres de
  configuración y directorios) y dejaba toda la localización en manos del
  modelo local. En SWE-bench el cuello medido ya no era la edición sino la
  **semántica/localización**: los modelos pequeños gastan turnos leyendo
  archivos y rutas equivocadas.
- No existía ningún comando determinista para localizar archivos/líneas a
  partir del enunciado de un issue. `lai repo-map` lista símbolos, pero no
  puntúa archivos contra una consulta en lenguaje natural.
- La última medición SWE honesta sigue siendo `qwen3-8b-n62-ctx16384`:
  **8/62 = 12,9 %** (IC95 6,7–23,4 %), sin inflar.

## Después

- Nuevo módulo `lai_rust/src/localizer.rs` con índice BM25 determinista en
  memoria (sin modelo, sin red):
  - tokenización de prosa e identificadores (`snake_case`, `camelCase`,
    acentos españoles, stopwords);
  - ranking Okapi BM25 sobre rutas (`tf` con peso extra) y líneas de código,
    con bonus para definiciones (`def`, `class`, `fn`, `struct`, `impl`, `func`);
  - extracción de las mejores líneas por archivo candidato y render acotado
    (`format_for_prompt`, máximo de caracteres configurable).
- Nuevo subcomando `lai locate --query "<issue>" [--query-file f] [--root .]
  [--limit N] [--json]` (CLI + salida legible/JSON).
- `lai auto` inyecta ahora un bloque compacto `<localizacion_previa>` con hasta
  5 archivos candidatos y sus líneas más relevantes (máximo 3.500 caracteres),
  con opt-out `LAI_LOCALIZE=0`. Es una pista explícitamente no fiable: el
  prompt indica verificar con `read_file`/`grep` antes de editar.
- 4 tests unitarios en `localizer.rs`: tokenización de identificadores y
  stopwords, ranking BM25 con archivo específico primero y líneas reportadas,
  bloque acotado por caracteres, y opt-out por entorno.

## Referencias externas (Regla 17)

- **Agentless** (Xia et al., arXiv:2407.01489): pipeline
  localizar → reparar → validar; la localización determinista de archivos y
  símbolos es una etapa clave y logra 32,00 % en SWE-bench Lite con bajo coste.
- **AutoCodeRover** (Zhang et al., arXiv:2404.05427): búsqueda de código con
  estructura AST/tests y localización de fallos como base para agentes SWE.
- **SWE-agent** (Yang et al., arXiv:2405.15793): la interfaz agente-entorno
  (navegación, herramientas, retroalimentación) cambia el rendimiento más que
  el modelo desnudo.
- **BM25** (Robertson & Zaragoza, 2009): función de ranking léxico usada aquí
  como estimador determinista de relevancia archivo/línea.

## Verificación

- `cargo fmt` aplicado.
- `cargo test --lib localizer`: **4 passed, 0 failed**.
- Comando `lai locate --json` genera candidatos con puntuación y líneas.
- No se declara mejora de tasa SWE e2e: no se ejecutó una campaña nueva con
  `run_eval.py`/`evaluate.py` en esta ronda. Cualquier cifra SWE futura deberá
  registrarse (Regla 13) con denominador, IC Wilson y `PRELIMINAR` si n<30.

Assisted-by: opencode — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
