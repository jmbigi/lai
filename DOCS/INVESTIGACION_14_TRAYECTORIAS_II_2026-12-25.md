# Investigación 14 (II): trayectorias sí, pero con *assistant-only loss* (2026-12-25)

**Reglas:** 0, 12, 17, 18, 22, 24, 25, 26, 28.
**No sube la nota.** Corrige el plan T1 con evidencia primaria.

## 1. El dato que obliga a cambiar la receta

**MenteE Code 3B v1** (`MenteEAI/MenteE-Code-3B`, Apache-2.0) es un LoRA **fusionado**
sobre `Qwen2.5-Coder-3B-Instruct` (3,09B) entrenado con **53.567 trayectorias
verificadas** (SWE-agent, OpenHands, R2E-Gym, NVIDIA SWE-Zero). Y publica su
propio retroceso:

| Modelo | HumanEval pass@1 (50 problemas, mismo arnés) |
|---|---:|
| Base `Qwen2.5-Coder-3B-Instruct` | **94,0 %** |
| MenteE Code 3B v1 | **50,0 %** |

Causa declarada por los autores: **la pérdida se aplicó a todos los roles**,
incluidos los *outputs* ruidosos de las herramientas. 24 de 25 fallos son el
mismo artefacto (corchetes de cierre duplicados). Su v2 propone
**assistant-only loss**.

## 2. Qué implica para lai

1. **Más datos no es la variable principal: la señal sí.** Entrenar sobre el
   texto completo (issue + salida de herramientas + parche) mete ruido.
2. Nuestros adaptadores (P4, P5, D1+D2) usaron pares prompt→completión sin
   distinguir roles: mismo defecto de receta.
3. **Guardián obligatorio:** cualquier adaptador nuevo debe conservar la
   capacidad base medida (banco L1: 56 % en `lai-v10-3b-chat`) antes de mirar SWE.
   Si baja, se rechaza aunque el `eval_loss` mejore (Regla 34).

## 3. T1 corregido (local, sin cloud)

| Paso | Cambio respecto al plan anterior | Criterio |
|---|---|---|
| T1a | Generar trayectorias con profesor local 8B **en formato de roles** (system/user/assistant/tool) | ≥50 con test público verde |
| T1b | **Loss solo en turnos `assistant`** (máscara en el resto) | implementado y verificado con un test |
| T1c | **Guardián**: banco L1 del adaptador ≥ base (56 %) | si baja, se rechaza |
| T1d | Dev6 con `lai auto` | ≥2/6 |
| T1e | Solo entonces, 29 pareadas | ≥6/29, 0 regresiones, p<0,05 |

## 4. Alternativa que se mide ahora (sin entrenar)

Probar el **GGUF público de MenteE Code 3B** en Dev6. Es la vía más corta a un 3B
agéntico ya entrenado; su HumanEval sugiere que fallará, pero es una medición de
20 minutos y cierra la pregunta con dato, no con opinión.

## 5. Fuentes (Reglas 17 y 25)

- Model card `MenteEAI/MenteE-Code-3B` (Apache-2.0; base, datos, receta,
  HumanEval 94→50 y causa).
- `arXiv:2612.38031` — *Vary the Statement, Not the Attempt*: RFT (rejection
  sampling) con tests ocultos para conservar solo trayectorias que pasan.
- `arXiv:2608.08570` — *FailForge*: RFT y el valor de los fallos persistentes.
- `arXiv:2610.33958` — localización primero en 1,7–4B.
- Cobertura: Europa/EE. UU. y China (Qwen/Alibaba, OpenBMB). Preprints
  declarados; ninguna cifra externa se presenta como medición de lai.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
