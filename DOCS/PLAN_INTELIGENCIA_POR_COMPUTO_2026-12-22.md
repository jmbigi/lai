# Plan de inteligencia por cómputo (2026-12-22)

**Estado:** propuesta de planificación. No implementado, no medido y **no**
declara ninguna mejora de capacidad. Es un plan transversal a los Temas 2, 5,
8, 9, 10, 14, 16 y 26; no añade un tema 27 al Roadmap Grande.

## 1. Principio

La hipótesis de la Regla 26 no es «un modelo más pequeño hace lo mismo». Es que
la capacidad efectiva se puede desplazar desde los parámetros hacia el sistema:
herramientas deterministas, router, memoria, verificación, datos y presupuesto.

La función objetivo que se propone medir es:

```text
éxito verificado / (tokens × latencia × energía × intervención humana)
```

No hace falta reducirla a un escalar. Sí hay que reportar sus componentes. La
energía solo se reporta cuando se mide de verdad (RAPL o equivalente); si no,
se declara `null` y no se inventa.

Restricciones: Reglas 0, 4, 12, 14, 17, 18, 19, 21, 22, 26, 27 y 30. Nada de
cloud obligatorio, nada de cifras externas presentadas como resultados de lai y
nada de subir notas del tablero sin medición nueva.

## 2. Qué dice la evidencia local (y qué no)

| Evidencia | Resultado | Lectura |
|---|---|---|
| Especialización v10 | 3/192 → 24/192 OOD, McNemar p=2,0e-05; 3/3 semillas en L2 | La especialización mejora en su régimen, pero no demuestra transferencia universal |
| A/B agéntico n=32 | 3/32 vs 3/32, p=1,0 | Sin potencia; no se puede afirmar que el adaptador ayude o estorbe |
| SWE v10 | 0/5 parches; **pilotos invalidados como medición del modelo** (binario obsoleto y bug de `working_dir`, `DOCS/MEDICION_SWE_SCAFFOLDS_2026-12-21.md`) | Sin medición SWE válida; faltan localización, edición y oráculo |
| Jerarquía A/B n=5 | 4/5 vs 2/5 y 2/5 vs 3/5; p=0,5 y p=1,0 | Mecanismo implementado; contribución e2e no demostrada |
| Active Inference | H1 falsada; H2 cumple criterio marginal pre-registrado (75/80 vs 73/80; sin `b/c` reportados); H3 con EIG activo 27/27 y 108/108 (techo/saturación; sin superioridad demostrada) | El mecanismo epistémico funciona en el régimen probado; falta tool calling real |
| lai vs opencode n=5 | 1/5 vs 2/5; ~88k tokens vs 8k | PRELIMINAR; el coste de contexto es un problema de primera clase |

Conclusión: hay base para investigar una **jerarquía de cómputo**, pero no para
afirmar que más capas, más agentes o más modelos pequeños sean automáticamente
mejores. La mejora debe demostrarse con ablación y coste por éxito.

## 3. Palancas que sí aplican

| Palanca | Implementación local | Efecto esperado | Coste / riesgo | Decisión |
|---|---|---|---|---|
| **Determinista primero** | `localizer.rs`, `repomap.rs`, `grep`, tests, contratos | Evita llamadas al modelo para lo que ya se puede decidir | Requiere buen diseño y cobertura | Aplicar ya |
| **Cascada con compuerta** | `routing.rs`, `adaptive_routing.rs`, `verification_engine.rs` | Usar 0.5B/1.7B y escalar solo si el verificador no acepta | Calibrar la confianza; evitar falsos aceptados | Experimento A |
| **Base compartida + LoRA** | `specialist.rs`, `training_pipeline.rs`, `llm.rs` (`lora_adapter`) | Especialización sin cargar un modelo por rol | Cambio de adaptador, olvido, datos por rol | Experimento B |
| **Test-time compute con verificador** | `best_of_n.rs`, `verification_engine.rs` | Gastar más solo cuando el verificador duda | Multiplica tokens si se usa siempre | Experimento C |
| **Contratos por arista del DAG** | `hierarchy.rs`, `subagent_executor.rs`, `contract.rs` | Validar la unión entre nodos, no solo cada nodo | Diseño de contratos y casos borde | Plan de jerarquía |
| **Checkpoint por subgrafo/hoja** | `checkpoint_store.rs`, `budget_store.rs` | Recuperación acotada sin reejecutar todo | Coste de almacenamiento y consistencia | Plan de jerarquía |
| **Contexto mínimo y memoria** | `token_budget.rs`, `context_budget.rs`, `memory_store.rs`, RRF | Menos tokens por llamada y menos pérdida de tarea | Riesgo de elidir información necesaria | Medir con A/B |
| **Decodificación restringida** | `--grammar`, `--json-schema`, tool calling nativo | Salidas más cortas y parseables | Un esquema malo puede truncar | Aplicar donde aplique |
| **Especulación local** | `--draft`, `draft_model` | Acelerar sin cambiar la distribución | Requiere draft compatible y memoria | Medir en CPU/8 GB |
| **Telemetría de coste** | `measurement.rs`, `telemetry.rs` | Coste real por tarea, no solo tokens | Instrumentación y almacenamiento | Aplicar ya |

## 4. Lo que no aplica

- **Un modelo distinto por nodo.** No cabe en 8 GB y multiplica el coste de
  cambio y de coordinación.
- **Miles de agentes.** No es el objetivo del producto y no hay evidencia local
  de que mejore la resolución de código.
- **Best-of-N siempre activo.** Sin verificador barato y fiable, multiplica el
  coste sin garantía de mejora.
- **Profesor cloud como dependencia.** Regla 0. Solo se admite el profesor
  acotado de la Regla 29, con datos sintéticos y verificación local.
- **MoE gigante o modelos que no caben.** Si no cabe o tarda más en CPU, no es
  una mejora local.
- **LangGraph + Redis + Neo4j.** LAI ya tiene Rust, SQLite/JSONL y presupuesto
  propio; añadir servicios externos no es soberanía.
- **Cifras externas como resultados propios.** FrugalGPT, RouteLLM, S-LoRA o
  speculative decoding son contexto, no mediciones de lai.

## 5. Experimentos prioritarios (pre-registro obligatorio)

Cada experimento debe pre-registrar hipótesis, brazos, n, métrica principal,
criterio de falsación y presupuesto antes de ejecutarse (Regla 18). Las cifras
de n son provisionales hasta medir la varianza del arnés; si la varianza es
alta, se deriva n como en `DOCS/VARIANZA_ARNES_2026-12-08.md`.

### A. Cascada 0.5B → 1.7B/3B con verificador

- **Hipótesis:** la cascada reduce tokens y latencia por tarea aceptada sin
  degradar el éxito más de 5 pp frente a usar siempre el modelo mayor.
- **Brazos:** (1) siempre 1.7B/3B; (2) 0.5B con gate de verificador y escalada.
- **n:** ≥30 tareas pareadas si la varianza lo permite; si no, n derivado.
- **Métrica principal:** coste por éxito verificado (tokens, latencia p50/p95 y
  energía si se mide). Secundarias: éxito, escaladas, falsos aceptados.
- **Falsación:** si el éxito baja >5 pp o el coste por éxito no baja, se rechaza.

### B. Base 1.7B + tres adaptadores LoRA por rol

- **Hipótesis:** una base compartida con adaptadores por rol mejora el éxito o
  reduce tokens frente a la base sola, sin olvido >1 pp en el control.
- **Brazos:** base sola; base + adaptador de planificación; base + edición;
  base + reparación. Medir también el coste de cambio de adaptador.
- **n:** ≥30 por brazo; control congelado SHA-256 y auditoría de olvido.
- **Métrica principal:** éxito verificado y coste por éxito; secundarias:
  latencia de cambio, olvido, tamaño de adaptador.
- **Falsación:** si no hay mejora o el olvido supera 1 pp, no se promueve.

### C. Test-time compute controlado por verificador

- **Hipótesis:** best-of-N solo cuando el verificador no acepta la primera
  propuesta mejora el éxito por token frente a una sola pasada y frente a N
  siempre.
- **Brazos:** una pasada; N siempre; N condicionado al verificador.
- **n:** ≥30 tareas; mismo presupuesto total por brazo cuando sea posible.
- **Métrica principal:** éxito por token extra; secundarias: latencia, coste,
  tasa de aceptación del verificador.
- **Falsación:** si no mejora el éxito por token o el verificador acepta
  propuestas incorrectas, se rechaza.

## 6. Mapa de integración

| Componente | Uso en este plan |
|---|---|
| `routing.rs`, `adaptive_routing.rs` | Cascada y selección por clase/capacidad |
| `llm.rs` | Timeout por petición, `lora_adapter`, `--draft` |
| `specialist.rs`, `training_pipeline.rs` | Entrenamiento y validación de adaptadores |
| `hierarchy.rs`, `subagent_executor.rs` | Niveles, presupuesto por nodo y rollback |
| `contract.rs`, `verification_engine.rs` | Contrato por arista y puerta de aceptación |
| `best_of_n.rs` | Test-time compute con selector determinista |
| `checkpoint_store.rs`, `budget_store.rs` | Checkpoint y presupuesto por subgrafo |
| `token_budget.rs`, `context_budget.rs` | Contexto mínimo y coste fijo |
| `memory_store.rs`, `localizer.rs` | Recuperación y localización baratas |
| `measurement.rs`, `telemetry.rs` | Coste real y trazabilidad |

## 7. Criterios de aceptación y no-claims

- Ningún experimento se declara éxito sin n, IC y criterio de falsación.
- Los resultados negativos se publican igual que los positivos.
- No se suben notas del tablero de 20 categorías sin medición nueva ≤7 días
  (Regla 21); este documento no cambia ninguna nota.
- No se presenta una técnica externa como resultado local.
- La escalada a un modelo local mayor se registra con motivo y coste; nunca es
  silenciosa.
- La nube y las API keys siguen prohibidas por defecto (Regla 0).

## 8. Fuentes (Regla 17)

- Chen, L., Zaharia, M. & Zou, J. (2023). *FrugalGPT: How to Use Large Language
  Models While Reducing Cost and Improving Performance.* arXiv:2305.05176.
  <https://arxiv.org/abs/2305.05176>
- Ong, I. et al. (2024/2025). *RouteLLM: Learning to Route LLMs with Preference
  Data.* arXiv:2406.18665. <https://arxiv.org/abs/2406.18665>
- Leviathan, Y., Kalman, M. & Matias, Y. (2022/2023). *Fast Inference from
  Transformers via Speculative Decoding.* arXiv:2211.17192.
  <https://arxiv.org/abs/2211.17192>
- Sheng, Y. et al. (2023/2024). *S-LoRA: Serving Thousands of Concurrent LoRA
  Adapters.* arXiv:2311.03285. <https://arxiv.org/abs/2311.03285>
- Xia, C. S. et al. (2024). *Agentless: Demystifying LLM-based Software
  Engineering Agents.* arXiv:2407.01489. <https://arxiv.org/abs/2407.01489>
- Shinn, N. et al. (2023). *Reflexion: Language Agents with Verbal Reinforcement
  Learning.* arXiv:2303.11366. <https://arxiv.org/abs/2303.11366>
- Snell, C. et al. (2024). *Scaling LLM Test-Time Compute Optimally can be More
  Effective than Scaling Model Parameters.* arXiv:2408.03314.
  <https://arxiv.org/abs/2408.03314>
- Hu, E. J. et al. (2021). *LoRA: Low-Rank Adaptation of Large Language Models.*
  arXiv:2106.09685. <https://arxiv.org/abs/2106.09685>
- Lewis, P. et al. (2020). *Retrieval-Augmented Generation for
  Knowledge-Intensive NLP Tasks.* arXiv:2005.11401.
  <https://arxiv.org/abs/2005.11401>
- Schick, T. et al. (2023). *Toolformer: Language Models Can Teach Themselves to
  Use Tools.* arXiv:2302.04761. <https://arxiv.org/abs/2302.04761>
- Documentos locales: `DOCS/PLAN_MAESTRO_ESTADO.md`,
  `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`,
  `DOCS/MEDICION_EIG_H2_2026-12-17.md`,
  `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md`,
  `DOCS/VARIANZA_ARNES_2026-12-08.md`.

**Fecha de consulta:** 2026-12-22.
