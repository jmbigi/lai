# Estrategia rápida para la categoría 14 — decidir y parar a tiempo (2026-12-24)

> **Actualización 2026-12-25:** T1a-E8 pasó el guardián local pero falló Dev6
> (0/6 resueltas, 4/6 parches); no se ejecutó n=29 y 14 sigue en 45. Estado y
> siguiente hipótesis en `DOCS/ESTRATEGIA_14_2026-12-25.md` y
> `DOCS/MEDICION_T1A_E8_2026-12-25.md`.

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26.
**Nota oficial actual: 14 = 45/100.** No hay atajo documental: solo una
medición SWE real pre-registrada y pareada puede subirla.

## 1. Qué se necesita exactamente para subir 14

Con la muestra congelada de **29 S0-válidas** y el oráculo oculto:

- **Puerta única:** al menos **6/29 resueltas netas** frente al baseline
  (20,7 pp), **0 regresiones** y **McNemar exacto bilateral p<0,05**
  (con b=6, c=0 → p=0,03125).
- Mismo presupuesto de información para ambos brazos; prohibido mostrar
  `FAIL_TO_PASS`/`PASS_TO_PASS` o usar tests ocultos como feedback.
- Baseline válido ya medido: **0/29** con `lai-v10-3b-chat` (0 parches
  resueltos; 18 con parche no vacío; 0 infra). Por tanto, la intervención
  debe resolver por sí sola ≥6/29.
- Sin modelos grandes ni cloud: modelos locales **≤3B parámetros totales**
  (Reglas 19/26). Una escalada local mayor exige excepción explícita.

## 2. Objetivos, estado, avance y calificación parcial

La calificación parcial es **por objetivo** (0–100, grado de cumplimiento),
no la nota oficial de la categoría. El peso pondera la preparación de la
ruta hacia la puerta; no es una nota de capacidad.

| # | Objetivo | Qué exige | Estado | Avance | Calificación parcial | Peso |
|---:|---|---|---|---:|---:|---:|
| O1 | Oráculo y muestra válidos | S0 gold/no-op/estabilidad; 29/30 válidas; muestra congelada con SHA-256 | ✅ cerrado | 100 % | **100/100** | 15 % |
| O2 | Baseline real ≤3B n=29 | `lai auto` 5 iteraciones, sin pistas: 0/29 resueltas, 0 infra, cota ≈10,3 % | ✅ cerrado (negativo) | 100 % | **100/100** | 15 % |
| O3 | Candidato local ≤3B que pase cribado dev | MiniCPM5-2B 2,52B probado en Dev6: **0/6** (auto 8 iter y Agentless block); Qwen3.5-2B smoke: bucles sin editar; SWE-ZERO-1.7B sin probar | ❌ negativo (2 modelos) | 60 % | **20/100** | 20 % |
| O4 | Arnés determinista por etapas | Localización determinista + repro/señal de ejecución sin oráculo + edición acotada + validación; hoy solo hay Agentless block de 1 pasada y `auto` libre | 🟡 diseñado / investigación | 20 % | **15/100** | 30 % |
| O5 | Confirmación SWE real n=29 | ≥6/29 netas, 0 regresiones, McNemar p<0,05, registro y evidencia | ⛔ no iniciado (sin candidato que pase O3) | 0 % | **0/100** | 20 % |
| | **Preparación ponderada de la ruta** | | | | **≈39/100** | 100 % |

**Nota oficial 14: 45/100 (sin cambio).** La ruta está preparada en
validez y baseline (O1–O2), pero O3–O5 siguen abiertos: no hay todavía una
intervención con señal que justifique gastar la corrida completa.

## 3. Investigación primaria del 2026-12-24 (por qué no seguir solo con modelos)

1. **Who Should Own the Loop? Harness Decomposition for Small-Model
   Repository Repair** (AgenticDev 2026, DOI 10.1145/3843282.3844442),
   arXiv/ACM. En SWE-bench Verified (subset easy n=180): el arnés
   determinista por etapas (localización → repro → edición → feedback)
   lleva a Gemma 4 E2B de 5,0 % a **27,4–29,4 %** y a Qwen3.5 2B a
   **8,9–13,5 %** auto-proveído; los números 23–28,5 % “delegados” usan
   modelos de 9B/27B (no permitidos). **Lección:** en ≤3B el arnés pesa
   más que cambiar de modelo.
2. **MiniCPM5-2B** (OpenBMB, Apache-2.0, **2,517B totales**): model card
   reporta **46,4 %** en SWE-bench Verified; la evaluación de LFM3 reporta
   **34,8 %** con OpenCode. Son cifras del fabricante, no independientes,
   y usan arneses de hasta 250 turnos/contexto grande. Probado localmente
   en Dev6 con el arnés lai: **0/6 resueltas** (1/6 parche en `auto`,
   2/6 en Agentless block, ambos rompen P2P). **Lección:** el modelo
   instalado no basta con el arnés actual; no se refuta su cifra.
3. **Qwen3.5-2B** (2B): evaluación independiente ≈**6,8 %** en
   SWE-bench Verified; en smoke local con `lai auto` y Agentless block
   entra en bucles o devuelve bloques inválidos. Se descarta para la
   corrida completa.
4. **LFM3-1.7B** (1,73B, licencia LFM Open, no Apache): reporta 43,4 % en
   OpenCode (250 turnos, fabricante); su propia ficha dice que no se
   recomienda para codificación agéntica por su tamaño. No se adopta.
5. **SWE-ZERO-1M-Qwen3-1.7B-Base** (AlienKevin, Apache-2.0, 1,7B):
   checkpoint SFT en trayectorias SWE-ZERO; reporta **11/100 = 11 %**
   pass@1 en un slice de 100 tareas Verified con mini-swe-agent (50 turnos,
   32k). Es el siguiente candidato ≤3B barato si se construye un arnés
   bash mínimo; no se ha descargado ni medido aún.
6. **Nanbeige4.2/4.3-3B** (3B no-embedding, **4B totales**): reporta
   63,6 %/67,8 % con OpenHands (250 turnos, fabricante), pero supera el
   límite de 3B totales; no se adopta sin excepción explícita del operador
   (Regla 26) y tampoco elimina la necesidad de arnés.

## 4. Decisión rápida

- **No** lanzar la corrida completa n=29 con MiniCPM5-2B, Qwen3.5-2B ni
  `lai-v10-3b` actual: no pasaron el cribado (0/6, bucles, 0/29).
- **No** repetir RAG de contexto ni el mismo QLoRA: ya medidos negativos
  (R1 0/29, P4 0/29).
- **Sí** apostar la siguiente hora a una sola variable: **arnés
  determinista por etapas** sobre MiniCPM5-2B (ya instalado) o, en su
  defecto, SWE-ZERO-1.7B. La señal de parada es Dev6: si no logra ≥2/6
  resueltas, se cierra como negativo y **14 sigue en 45** sin gastar la
  corrida completa.

## 5. Plan más corto (si se continúa)

| Paso | Trabajo | Coste | Puerta / parada |
|---|---|---:|---|
| 1 | Arnés determinista para lai: (a) localización existente, (b) reproducir con tests públicos del repo sin mostrar tests ocultos, (c) edición acotada/JSON con validación AST, (d) feedback de la repro pública | 60–90 min | Tests unitarios verdes |
| 2 | Cribado Dev6 con MiniCPM5-2B (mismo modelo y contexto 16k) | ~10 min | **≥2/6 resueltas** y ≥4/6 con parche no vacío; si no, parar |
| 3 | Si pasa: pre-registrar y correr las 29 S0-válidas (pareado vs 0/29) | ~35–45 min + 10 min eval | ≥6/29 netas, 0 regresiones, p<0,05 → 14 = 50 |
| 4 | Si falla: publicar negativo y evaluar SWE-ZERO-1.7B con arnés bash mínimo | ~1,5–2 h | Misma puerta; sin señal, congelar 14 en 45 |

**Tiempo honesto:** no hay un camino corto comprobado para subir 14. La
apuesta mínima con chance realista es **~2–3 h** (implementar arnés +
Dev6 + n=29). El único intento de ~10 min disponible (probar otro modelo
con el arnés actual) ya se hizo y fue **no-go**. Si no se invierten esas
2–3 h, lo correcto es **mantener 14 en 45** y no declarar mejora.

## 6. Evidencia de esta ronda

- `DOCS/PREREGISTRO_SCREEN_MINICPM5_2026-12-24.md`
- `DOCS/MEDICION_SCREEN_MINICPM5_2026-12-24.md`
- `experiments/swe_next/screen/`
- `swebench/data/evaluation/screen-dev6-minicpm5-*/report.{json,md}`
- `DOCS/MEDICION_R1_SAME_REPO_2026-12-24.md`, `DOCS/MEDICION_SWE_REAL_3B_2026-12-24.md`
- Fuentes: DOI 10.1145/3843282.3844442; Hugging Face
  `openbmb/MiniCPM5-2B`, `AlienKevin/SWE-ZERO-1M-Qwen3-1.7B-Base`,
  `LiquidAI/LFM3-1.7B`, `Nanbeige/Nanbeige4.3-3B`; llmbench /
  open-llm-radar para Qwen3.5-2B.
