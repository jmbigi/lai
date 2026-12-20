# L3 y L3b: confirmación independiente del candidato del servicio (2026-12-20)

**Reglas:** 12, 18, 22, 24, 30. **Categoría 13.** **Pre-registros:**
`DOCS/PREREGISTRO_L3_2026-12-20.md`, `DOCS/PREREGISTRO_L3B_2026-12-20.md`.
**Crudos:** `experiments/agentic_ab/runs/L3*-v10-vs-svc2*.json`.

---

## 1. L3: doble OOD (familias CANARY4 + estilos L1)

96 tareas de 16 familias nuevas (CANARY4), disjuntas de entrenamiento, L1, L2 y
guardianes (CANARY3), con los 5 estilos de L1. Validado 96/96 referencia y
96/96 rota (SHA `d800e268…`).

| Brazo | Éxito |
|---|---:|
| v10 | **0/96** |
| candidato ciclo 2 | **0/96** |

**Efecto suelo**: el doble OOD es demasiado difícil para el 0,5B; el test no
discrimina. Se declara **no concluyente** (p=1,0). No se usa para confirmar ni
refutar.

## 2. L3b: familia OOD con estilos vistos

Mismas 16 familias CANARY4, **8 estilos de entrenamiento** (familia OOD, estilo
visto). 96 tareas, SHA `ce3e50ca…`, validado 96/96+96/96.

| Brazo | Éxito | Wilson 95 % |
|---|---:|---|
| v10 | **11/96 · 11,5 %** | [6,5 – 19,4] |
| candidato ciclo 2 | **13/96 · 13,5 %** | [8,1 – 21,8] |

- **Δ = +2,1 pp, McNemar p=0,754**, bootstrap por familia IC95 [−3,1, +9,4].
- **1 familia** solo-candidato; 0 falsos positivos.
- **No cumple** el criterio pre-registrado (p<0,05 y Δ≥+5 pp): **no confirmado**.

## 3. Lectura conjunta

| Test | Δ | p | Resultado |
|---|---:|---:|---|
| L1 (familias CANARY + estilos L1) | +2,1 pp | 0,754 | no confirmado |
| L2 (familias CANARY2 + estilos L2) | **+13,5 pp** | **0,0106** | selección: guardián usaba CANARY2 |
| L3 (CANARY4 + estilos L1) | 0,0 pp | 1,0 | suelo, no concluyente |
| **L3b (CANARY4 + estilos vistos)** | **+2,1 pp** | **0,754** | **no confirmado** |

**Conclusión:** el +13,5 pp de L2 era **selección sobre las familias CANARY2**
(usadas por el guardián `family`), no generalización. En tests independientes
(L1 y L3b) el candidato no mejora de forma significativa. **La nota 13 no sube**
y el candidato del ciclo 2 queda como **no confirmado**.

## 4. Consecuencia para el servicio

El guardián `family` (CANARY3) mejoró (+5) pero eso **no transfirió** a CANARY4:
un guardián de una sola familia puede sobreajustarse. El servicio:
- mantiene la política v2 (do no harm) y **devuelve el “mejor” a v10** hasta que
  un candidato se confirme externamente;
- registra la confirmación externa aparte (L1/L3b no se usan para aceptar);
- para el futuro, la aceptación debería exigir evidencia en **más de un banco
  de familias** o una confirmación externa pre-registrada.

## 5. Qué NO se afirma

- No hay mejora general demostrada por el servicio todavía.
- No es capacidad SWE (categoría 14 sigue 45).
- L3 no se reintenta con ajustes post-hoc; L3b queda como test de confirmación.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).
