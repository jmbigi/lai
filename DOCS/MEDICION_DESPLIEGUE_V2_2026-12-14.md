# Medición: despliegue medido del especialista v2 (2026-12-14)

**Pre-registro:** `DOCS/PREREGISTRO_DESPLIEGUE_V2_2026-12-14.md`.
**Reglas:** 6, 12, 17, 18, 19 · REQ-007, REQ-013, REQ-048.

---

## 1. Batería agéntica ampliada (n=20, mismo arnés)

Base 0.5B vs v2 (`--lora`), 20 tareas acotadas, perfil full:

| Brazo | Aceptadas+artefacto | Artefactos | Falsos + | Tokens |
|---|---:|---:|---:|---:|
| Base | 15/20 [0,53–0,89] | 15 | 1 (t10) | 634 928 |
| **v2** | **15/20 [0,53–0,89]** | **15** | 2 (t09*, t12) | 625 162 |

McNemar pareado: base_solo=2, v2_solo=2, p=1,0. **Empate**: H1 no se
falsifica (v2 ≥ base−1) y tampoco hay superioridad demostrable.

\* Matiz de medición: t09 el v2 creó `double.py` (nombre en inglés)
donde se pedía `doble.py`: artefacto presente, nombre incorrecto —
contado como fallo por la batería, correctamente. t12 creó
`print('hola')` sin la función pedida y el gate lo aceptó: falso
positivo residual del gate para `.py` sin tests (la expectativa exacta
solo cubre contenido literal completo, no firmas de función).

## 2. Decisión de despliegue (condicionada, cumplida)

Perfil `peft-agentic-0.5b-v2` declarado `measured:true` en
`lai_models.json` (endpoint llama.cpp local `:18081` con el adaptador),
elegible solo con `LAI_ROUTE_SMALL=1` en tareas acotadas no-bug.
Verificado en vivo desde un cwd ajeno al repo:
«Routing: qwen3:8b -> adapted-0.5b (0.5B, medido)» + aceptación con
contenido verificado.

Bug corregido en la verificación: el registro solo se buscaba en el cwd;
desde `/tmp` el sustituto no se elegía en silencio. Ahora también se
busca junto al ejecutable ascendente hasta la raíz del repo.

**Sigue sin tocarse:** default global `--model qwen3-8b`, ningún
`measured:true` fuera de este perfil, ninguna afirmación más allá de
n=20 PRELIMINAR. Requiere servidor llama.cpp con `--lora` en :18081.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
