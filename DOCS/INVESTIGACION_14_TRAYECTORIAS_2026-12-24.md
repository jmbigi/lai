# Investigación 14: el camino es entrenar trayectorias, no parches (2026-12-24)

**Reglas:** 0, 12, 17, 18, 22, 24, 25, 26, 28.
**No sube la nota.** Orienta la siguiente campaña.

## 1. Qué dice la evidencia externa

| Fuente | Hallazgo | Implicación |
|---|---|---|
| **MenteE Code 3B v1** (informe técnico, 2026) | 3B entrenado con **53.567 trayectorias de agente** (coste reportado 0,13 USD) "se comporta como un modelo 10× mayor en coding agéntico" | La receta para un 3B es **trayectorias**, no parches aislados |
| **SWE-smith** (`arXiv:2504.21798`) | Datos a escala para agentes SE; 32B alcanza 25–32 % | Con 3B hace falta **mucho** dato verificado |
| **SWE-Lego** (`arXiv:2601.01426`) | SFT llevado al límite con Qwen3-8B | El techo sube con datos + SFT bien hechos |
| **Scale-SWE-Agent** (`arXiv:2602.09892`) | 22 % → 60 % escalando datos y agente | La ganancia es de **datos + bucle**, no de prompt |
| **¿Qué datos entrenan agentes?** (`arXiv:2611.30207`) | La calidad y dificultad emparejada del dato valen +2,4/+2,7 pp | Filtrar por éxito verificado, no acumular |
| `arXiv:2610.33958` | Herramientas de grafo ayudan sobre todo 1,7–4B | Localización primero en ≤3B |

## 2. Por qué nuestras tres campañas fallaron (y no es mala suerte)

| Campaña | Dato | Resultado |
|---|---|---|
| P4 | 328 **parches** gold | 0/29 |
| P5 | 716 ejemplos, 8 repos | 0/29 (ck16) |
| D1+D2 | 98 ejemplos (función + tests) | 0/29; holdout 2/7 = base |

Las tres entrenaron **el resultado** (parche) y no **el proceso** (leer, localizar,
editar, verificar). MenteE/SWE-smith entrenan el proceso.

## 3. Campaña propuesta (local, sin cloud)

| # | Paso | Criterio de éxito | Coste |
|---|---|---|---|
| T1 | Generar trayectorias con **profesor local** (Qwen3-8B, ya medido en 12,9 %) sobre repos de entrenamiento | ≥50 trayectorias **verificadas** con tests públicos | 2–3 h GPU |
| T2 | Filtrar: solo trayectorias que resuelven y no tocan tests | test público verde + `protect_tests` | 10 min |
| T3 | LoRA del 3B sobre trayectorias (no sobre parches) | pérdida de validación estable | 1–2 h |
| T4 | Medir en **Dev6** con `lai auto` | **≥2/6** | 10 min |
| T5 | Solo si T4 pasa: 29 pareadas | ≥6/29, 0 regresiones, p<0,05 | 45–55 min |

**Puerta de parada:** si T4 < 2/6, se declara negativo y 14 sigue en 45.

## 4. Riesgos declarados

- El profesor local es 8B: si genera trayectorias malas, el alumno aprende ruido.
  Por eso **solo se usan trayectorias con test público verde**.
- 50–200 trayectorias es mucho menos que las 53.567 de MenteE; el resultado
  puede ser negativo. Se publicará igual.
- El coste es GPU local; no hay cloud ni API keys (Regla 0).

## 5. Fuentes y cobertura (Regla 25)

Fuentes primarias/secundarias de EE. UU., Europa y China (Qwen/Alibaba,
OpenBMB). Preprints sin revisar declarados como tales; ninguna cifra externa se
presenta como medición de lai. Catálogo: `DOCS/FUENTES_GLOBALES_2026-12-17.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
