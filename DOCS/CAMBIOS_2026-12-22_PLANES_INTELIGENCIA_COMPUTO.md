# Cambios 2026-12-22 — Planes de inteligencia por cómputo y coherencia del Roadmap

## 1. Problema (antes)

El Roadmap Grande tenía tres incoherencias de estado y ninguna regla explícita
para decidir qué técnica de eficiencia merece la pena:

- El Tema 2 decía que la Fase 2 estaba pendiente, pero `decomposition.rs` y
  `subagent_executor.rs` ya existen, tienen tests y ejecutan subagentes con
  presupuesto/rollback.
- El Tema 9 decía «no iniciado, ningún código implementado», pero
  `active_inference.rs` implementa POMDP, VFE, EFE, EIG, Dirichlet y T-maze, y
  hay mediciones H2/H3 publicadas.
- El Tema 1 y la tabla detallada decían 41 subcomandos; el binario y
  `check_docs_stats.py` cuentan 42.
- `ARQUITECTURA_SLM_JERARQUICA.md` declaraba pendientes las Fases 2–5 pese a
  que el plan de 2026-12-03 y el código las dan por implementadas.
- No había un plan transversal que tradujera «más inteligencia y menos
  hardware» a una función objetivo, experimentos y criterios de falsación.

## 2. Cambio (después)

### 2.1 Plan nuevo

Se creó `DOCS/PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md`:

- función objetivo: **éxito verificado / (tokens × latencia × energía ×
  intervención humana)**;
- palancas que aplican: determinista primero, cascada con gate, base compartida
  + LoRA, test-time compute con verificador, contratos por arista, checkpoint
  por subgrafo, contexto mínimo, decodificación restringida, especulación local
  y telemetría de coste;
- lo que no aplica: un modelo por nodo, miles de agentes, best-of-N siempre,
  profesor cloud, MoE que no cabe, LangGraph/Redis/Neo4j;
- tres experimentos pre-registrados: cascada 0.5B → 1.7B/3B, base 1.7B + tres
  LoRA por rol, y test-time compute condicionado al verificador;
- criterios de falsación y no-claims.

### 2.2 Correcciones de coherencia

| Archivo | Antes | Después |
|---|---|---|
| `ROADMAP.md` | Estrategia sin plan transversal; «Estado Actual» parecía vigente | Añadido el plan transversal y marcado el estado del commit `0a649b6` como histórico |
| `ROADMAP_STATUS_TABLE.md` | Tema 1=41; Tema 2 Fase 2 pendiente; Tema 9 no iniciado; recuento 12/9/5 | Tema 1=42; Tema 2 Fases 0–2 con e2e parcial; Tema 9 parcial; recuento 12/10/4 |
| `ROADMAP_DETAILED_TABLE.md` | Tema 1=41; Tema 2 Fase 2 pendiente; Tema 9=10/no iniciado; resumen 6/15/5 | Tema 1=42; Tema 2 Fases 0–2 con e2e parcial; Tema 9=55/parcial; resumen 6/16/4; añadido el plan transversal |
| `DOCS/PLAN_MAESTRO_ESTADO.md` | Registro 2026-12-07 con `llama-finetune` y ADR-0011 como bloqueo | Añadida actualización 2026-12-22; corregidos los bloqueos reales (olvido a escala, SWE n≥30, e2e jerárquico) |
| `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` | Fase 2 pendiente; «no hay descomposición»; «no hay subagentes por nodo»; Fases 2–5 pendientes | Fases 0–5 implementadas; límites reescritos como deuda de medición, no de módulos ausentes |

No se añadió un tema 27: el plan es transversal a los Temas 2, 5, 8, 9, 10,
14, 16 y 26. No se modificó el tablero de 20 categorías (Regla 21): la subida
del Tema 9 es una corrección de estado del Roadmap, no una capacidad nueva.

## 3. Evidencia y verificación

- `python scripts/check_docs_index.py` — índice y enlaces.
- `python scripts/check_docs_stats.py` — 42 subcomandos / 27 herramientas.
- `python scripts/check_metarules.py` — reglas, checklist y referencias.
- `git diff --check` — sin errores de whitespace.
- No se ejecutaron tests de código porque este cambio es solo documental; no
  altera binario, API ni comportamiento.

## 4. Fuentes (Regla 17)

- Chen, L., Zaharia, M. & Zou, J. (2023). *FrugalGPT.* arXiv:2305.05176.
  <https://arxiv.org/abs/2305.05176>
- Ong, I. et al. (2024/2025). *RouteLLM.* arXiv:2406.18665.
  <https://arxiv.org/abs/2406.18665>
- Leviathan, Y., Kalman, M. & Matias, Y. (2022/2023). *Speculative Decoding.*
  arXiv:2211.17192. <https://arxiv.org/abs/2211.17192>
- Sheng, Y. et al. (2023/2024). *S-LoRA.* arXiv:2311.03285.
  <https://arxiv.org/abs/2311.03285>
- Xia, C. S. et al. (2024). *Agentless.* arXiv:2407.01489.
  <https://arxiv.org/abs/2407.01489>
- Shinn, N. et al. (2023). *Reflexion.* arXiv:2303.11366.
  <https://arxiv.org/abs/2303.11366>
- Snell, C. et al. (2024). *Scaling LLM Test-Time Compute.* arXiv:2408.03314.
  <https://arxiv.org/abs/2408.03314>
- Evidencia local: `DOCS/MEDICION_EIG_H2_2026-12-17.md`,
  `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md`,
  `DOCS/VARIANZA_ARNES_2026-12-08.md`, `ROADMAP_DETAILED_TABLE.md`.

## 5. Alcance, límites y reversión

- **Alcance:** planificación y coherencia documental. No cambia código, tests,
  dependencias ni configuración.
- **Límites:** el plan no declara que la cascada, los LoRA o el test-time
  compute funcionen en lai; solo define cómo medirlos y cuándo rechazarlos.
- **Reversión:** `git revert` del commit documental; no hay migración ni estado
  persistente que deshacer.

**Fecha:** 2026-12-22.
