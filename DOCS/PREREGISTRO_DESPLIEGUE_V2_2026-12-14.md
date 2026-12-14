# Pre-registro: despliegue medido del especialista v2 (2026-12-14)

**Regla 18.** Antes de medir. Rama: `DOCS/CAMBIOS_2026-12-14_DESPLIEGUE_V2.md`.
Roadmap grande de referencia: `ROADMAP_STATUS_TABLE.md` (temas 5, 6, 8, 10,
20) + `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Estado que deja el Roadmap (verificado hoy)

| Tema | Estado real hoy (no el de la tabla 12-11) |
|---|---|
| 5 Especialistas | Backend PEFT real operativo (GPU 427 s); v2 registrado |
| 6 Olvido | Control combinado 5224 (MDE 1,94 pp); v1 y v2 Deployable |
| 9 Active Inference | Implementado (elara + EIG exacto + gate en `make check`) |
| 10 SWE | Solo Qwen3-8B medido (8/62 PRELIMINAR); falta n≥30 por config |
| 20 Datos verificados | Trayectorias v2 generadas y verificadas por ejecución |

Brecha para desplegar v2: su evidencia agéntica es n=6 (PRELIMINAR,
Regla 12). Este experimento la amplía; no entrena otro modelo.

## 2. Hipótesis y predicciones

**H1:** en batería agéntica ampliada (n=20 tareas acotadas), el v2
(Servido vía llama.cpp `--lora`) alcanza aceptación+artefacto ≥ base
0.5B − 1 tarea, con tokens ≤ base × 1,2.

| Métrica | Predicción | Falsación |
|---|---|---|
| Aceptación+artefacto (n=20) | v2 ≥ base − 1 | v2 ≤ base − 3 |
| Falsos positivos (aceptado≠artefacto) | 0 en v2 | ≥2 en v2 |
| Tokens totales | v2 ≤ base × 1,2 | v2 > base × 1,2 |

Con n=20 sigue siendo PRELIMINAR para tasas finas; se publican IC de
Wilson 95 % por brazo y McNemar pareado. El despliegue, si procede, es
**opt-in medido** (perfil `measured:true` en registro local + endpoint
llama.cpp con el adaptador), nunca default global silencioso.

## 3. Protocolo (equidad)

- Tareas: las 6 previas + 14 nuevas de la misma familia (crear archivo
  con contenido exacto / función trivial; sin tests de proyecto para
  aislar el gate de contenido ya corregido).
- Brazos: base 0.5B vs v2, mismos flags (`--jinja -c 8192`), único
  cambio `--lora` + `--lora-adapter` al cliente (mecanismo de despliegue
  real). Perfil full, 3 iteraciones, temp por defecto.
- Éxito: aceptación del gate **y** artefacto correcto, reportados
  separados. Se registra vals de tool calls (nativo/fallback/ninguno).

## 4. Decisión condicionada

- H1 no falsada → se declara el perfil v2 `measured:true` **en el
  registro local** con su evidencia enlazada, endpoint llama.cpp +
  adaptador GGUF, y `LAI_ROUTE_SMALL=1` pasa a poder elegirlo (solo
  opt-in, tareas acotadas). Default global intacto.
- H1 falsada → falsación publicada; cero cambios de despliegue.

## 5. Referencias

- llama.cpp `--lora` (verificado local): carga adaptadores GGUF en el
  servidor; conversión `convert_lora_to_gguf.py` (fuente vendored).
- SWE-bench evaluation guide: éxito = tests brillantes, no declaración.
- Wilson (1927) IC para proporciones con n pequeño.
- Biderman et al. 2024 arXiv:2405.09673.
