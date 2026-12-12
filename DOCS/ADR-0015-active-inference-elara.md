# ADR-0015: Adopción de `elara-active-inference` como núcleo VFE/EFE/EIG (Regla 20)

**Fecha:** 2026-12-11
**Estado:** Aprobado para implementación inmediata
**Autor:** Operador LAI
**Reglas aplicables:** 0, 16, 17, 18, 20

---

## Contexto y problema

**Regla 20 (2026-12-11, inviolable):** *LAI no debe confundir predicción de siguiente token (inferencia amortizada pasiva) con inferencia activa bajo el Principio de Energía Libre (FEP). El núcleo de inferencia activa (VFE/EFE/EIG) es obligatorio para agencia autónoma real.*

**Estado actual en LAI (`active_inference.rs`):**
- Solo existe un **stub del test T-maze** (EIG=1 → 100% éxito vs EIG=0 → 50%).
- **Faltan**: matrices generativas A (likelihood), B (transiciones), C (preferencias), D (prior); bucle VFE (percepción), EFE (planificación con EIG exacta), aprendizaje Dirichlet conjugado.
- Sin núcleo real, el router de reparación, el planner jerárquico y los subagentes operan con heurísticas (entropía, AUROC 0.53–0.57) en lugar de **ganancia de información esperada (EIG)**.

**Consecuencia:** El pilar 3 de la hipótesis central ("orquestación determinista con agencia epistémica") está en **incubación**. No hay causalidad epistémica verificable (Regla 18).

---

## Decisión

**Adoptar `elara-active-inference` (v0.1.0) como dependencia de `lai_rust` para implementar el núcleo VFE/EFE/EIG, y promover el test T-maze a gate obligatorio en `make check`.**

### Justificación técnica (Regla 17: investigación externa verificable)

| Crate | Versión | Capacidad verificada | Fuente |
|-------|---------|---------------------|--------|
| **`elara-active-inference`** | 0.1.0 (2026) | **Puro Rust, cero dependencias**. Implementa: variational free-energy state inference + expected-free-energy action selection over discrete POMDPs. Ejemplos "end-to-end en ~50 líneas" con POMDPs pequeños. | crates.io, `elara-org/elara-active-inference` |
| `pymdp` | 0.7.0 (2022) | Python reference implementation (JOSS DOI 10.21105/joss.04098). Usado para validar arquitectura. | PyPI/GitHub |

**Evidencia clave de `elara-active-inference`:**
- **VFE (Variational Free Energy)**: minimización de $F[q] = \mathbb{E}_{q(s)}[\log q(s) - \log p(o,s)]$ respecto a $q(s)$ — percepción bayesiana exacta o mean-field.
- **EFE (Expected Free Energy)**: evaluación de políticas $\pi$ via $G(\pi) = \text{Riesgo}(\pi) - \text{EIG}(\pi)$ con:
  - **EIG exacta**: $I(S;O|\pi) = H(q(o|\pi)) - \mathbb{E}_{q(s|\pi)}[H(p(o|s))]$ — ganancia de información esperada.
  - **Riesgo**: $D_{\mathrm{KL}}(q(o|\pi)\Vert \tilde{p}(o))$ — divergencia KL vs preferencias C.
- **Aprendizaje de parámetros**: actualización Dirichlet conjugada sobre A, B, D con pseudo-conteos ponderados por $q(s)$.
- **Modelo generativo explícito**: matrices **A, B, C, D** accesibles y auditables (no caja negra) — cumple criterio Regla 20 §7.3.

**Referencias primarias verificadas (ya en `ROADMAP_GAMA_BAJA` §11 y `ARQUITECTURA_SLM_JERARQUICA.md`):**
- Friston et al. (2017) *Active Inference: A Process Theory*. Neural Computation 29(1). DOI: 10.1162/NECO_a_00912
- Da Costa et al. (2020) *Active inference on discrete state-spaces*. J. Math. Psych. 99. DOI: 10.1016/j.jmp.2020.102447
- Parr, Pezzulo, Friston (2022) *Active Inference: The Free Energy Principle in Mind, Brain, and Behavior*. MIT Press.
- Champion et al. (2025) *A concise mathematical description of active inference in discrete time*. J. Math. Psych. / arXiv.
- Friston et al. (2025/26) *Active inference and artificial reasoning*. arXiv:2512.21129 / Nature Communications.

---

## Plan de implementación

| Paso | Acción | Entregable | Responsable | Tiempo |
|------|--------|------------|-------------|--------|
| 1 | Añadir `elara-active-inference = "0.1"` a `Cargo.toml` | `Cargo.toml` actualizado | Dev | 0.5 día |
| 2 | Crear wrapper `ActiveInferenceEngine` en `active_inference.rs` que exponga: `vfe_step()`, `efe_plan()`, `learn_parameters()`, `get_matrices()` | `active_inference.rs` refactorizado | Dev | 3 días |
| 3 | **Reproducir T-maze** usando el crate: estados={izq,der,centro}, observaciones={pista,no-pista}, acciones={ir-izq,ir-der,esperar}. Verificar: EIG=1 → 100% éxito; EIG=0 → 50% (n≥200, IC Wilson 95%) | Test `t_maze_causalidad_epistemica` | Dev | 2 días |
| 4 | **Promover a gate en `make check`**: test falla si EIG=0 no degrada a ~50% o EIG=1 no alcanza ≥95% | `make check` incluye gate | Dev | 0.5 día |
| 5 | Integrar con `planner.rs`/`hierarchy.rs`: nodos `Required` usan `efe_plan()` para decidir descomposición epistémica | `planner.rs` + `hierarchy.rs` | Dev | 3 días |
| 6 | Integrar con `repair_router.rs`: acciones de diagnóstico que maximizan $I(\text{Causa}; \text{Evidencia}|\pi)$ (REQ-058) | `repair_router.rs` v2 | Dev | 2 días |
| 7 | **Pre-registro obligatorio (Regla 18)**: documentar hipótesis, métrica primaria, criterio de falsación en `DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md` antes de medir | Pre-registro firmado | Dev + Operador | 1 día |

**Total estimado:** 12 días

---

## Criterios de aceptación (Regla 16/18: mejora real + falsación honesta)

1. **Gate T-maze en CI**: `make check` ejecuta `t_maze_causalidad_epistemica` y **falla si**:
   - EIG=1 → éxito < 95% (n≥200, IC Wilson 95%)
   - EIG=0 → éxito > 55% (n≥200, IC Wilson 95%)
   - Diferencia no significativa (p > 0.05, test de proporciones)

2. **Matrices auditables**: `ActiveInferenceEngine::get_matrices()` devuelve A, B, C, D como `Array2<f32>` inspeccionables; serialización JSON para auditoría.

3. **Integración planner**: nodos `Required` en `PLAN_TREE.json` incluyen `efe_score` y `eig_breakdown` por acción candidata.

4. **Router reparación**: `RepairRouter::propose_strategy()` ordena acciones por EIG descendente; log incluye `eig_value` por acción.

5. **Telemetría (REQ-059)**: emisión de `free_energy_trace.jsonl` por sesión (VFE, EFE, EIG por paso).

6. **Pre-registro**: documento firmado **antes** de cualquier medición de rendimiento agéntico; criterio de falsación explícito.

---

## Riesgos y mitigaciones

| Riesgo | Probabilidad | Impacto | Mitigación |
|--------|--------------|---------|------------|
| `elara-active-inference` API inestable (v0.1) | Media | Alto | Pin version exacta; wrapper aisla API; tests de contrato en `active_inference::tests` |
| T-maze no reproduce resultados paper (bug en crate) | Baja | Crítico | Validar contra `pymdp` (reference implementation) en paso 3; si falla, reportar upstream y fallback a implementación propia mínima |
| Integración con planner/router rompe determinismo | Media | Alto | Tests de determinismo existentes en `hierarchy::tests` + `planner::tests` deben seguir pasando |
| Overhead computacional VFE/EFE en CPU | Media | Medio | Medir latencia por paso; objetivo < 50 ms/step en CPU; si excede, cachear `efe_plan()` para nodos idénticos |

---

## Referencias (Regla 17)

1. **`elara-active-inference` v0.1.0** — crates.io, `elara-org/elara-active-inference` (2026). Active inference over discrete POMDPs, VFE/EFE/EIG, pure Rust.
2. **Regla 20** — `DOCUMENTACION_REGLAS.md` §20: inferencia activa como núcleo, separada de predicción next-token.
3. **Friston et al. (2017)** DOI 10.1162/NECO_a_00912 — Teoría base FEP/VFE/EFE.
4. **Da Costa et al. (2020)** DOI 10.1016/j.jmp.2020.102447 — POMDP discreto matemático.
5. **Parr, Pezzulo, Friston (2022)** MIT Press — Libro de referencia Active Inference.
6. **Champion et al. (2025)** — Descripción matemática concisa VFE/EFE.
7. **Wen (2025)** arXiv:2512.21129 — LLM como proponente de modelos mundo (arquitectura híbrida).
8. **Nosek et al. (2018)** PNAS DOI 10.1073/pnas.1708274114 — Preregistration revolution (Regla 18).
9. **Simmons et al. (2011)** Psych. Science DOI 10.1177/0956797611417632 — False-positive psychology.

---

## Estado posterior a implementación

- [ ] Paso 1–2: Wrapper `ActiveInferenceEngine` funcional, `cargo test active_inference::tests` pasa
- [ ] Paso 3: T-maze reproducido con crate (EIG=1 ≥95%, EIG=0 ≤55%, n≥200)
- [ ] Paso 4: Gate en `make check` operativo y pasando
- [ ] Paso 5: Planner usa `efe_plan()` para nodos `Required`
- [ ] Paso 6: Router reparación usa EIG para ordenar acciones diagnóstico
- [ ] Paso 7: Pre-registro firmado en `DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md`

> **Nota:** Este ADR debe cerrarse solo cuando el **gate T-maze en CI pase** y el **pre-registro exista**. Sin gate, no hay causalidad epistémica verificable (Regla 18). Sin pre-registro, no hay falsación honesta (Regla 18).