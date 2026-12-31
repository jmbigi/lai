# Medición — H2 política EIG top-5 por utilidad (holdout n=80) — 2026-12-17

**Reglas:** 12, 16, 17, 18, 22. **Requisito:** REQ-054 / REQ-055 (categoría 15, 78→80).

## Cambio implementado

En `ToolRAGService::select_tools` (rama Active Inference), se sustituye el
umbral `eig > 0.3 || relevancia >= 0.5` por:
- calcular `eig`, `relevancia` y EFE exactos para las 16 herramientas;
- ordenar por utilidad `U = relevancia + 0.25 * EIG` (empate: relevancia,
  nombre) y seleccionar las `min(max_tools, 5)` mejores;
- mantener la unión posterior con las 5 herramientas esenciales y el límite
  `max_tools`.

λ=0.25 se fijó antes de mirar el holdout; el escaneo de desarrollo (λ∈[0.1,2],
mismo top-5) se declara exploratorio en el pre-registro.

## Resultado holdout (comando real)

`cargo test --test active_inference_h2 -- --nocapture`:

```
EIG H2 holdout n=80:
  baseline hit=73/80 (0.912) IC95=[0.830,0.957] mean_size=8.75
  treatment hit=75/80 (0.938) IC95=[0.862,0.973] mean_size=8.43
  mechanism_active=80/80
test result: ok. 1 passed; 0 failed
```

- `hit(tratamiento) >= hit(baseline)`: **cumple** (75 vs 73).
- `tamaño medio` no aumenta: **cumple** (8,43 vs 8,75).
- Mecanismo activo: EIG finito para las 16 herramientas en 80/80 y
  `used_active_inference=true`.
- `cargo test --lib tool_rag`: 4/4 OK.

## Decisión

H1 quedó falsada en desarrollo (`DOCS/MEDICION_EIG_AB_2026-12-17.md`) y se
documentó sin tunear. H2, pre-registrada sobre holdout nuevo, confirma:
se mantiene la nueva política. Categoría 15 sube 78→80 con A/B pre-registrado
n=160 (80 desarrollo + 80 holdout) y mecanismo activo; límite: prompts
sintéticos y selección de 16 herramientas, no tool calling del LLM.

## Límites

- Muestra sintética del autor; el holdout es independiente de la redacción
  de desarrollo pero no es tráfico real.
- No mide calidad de tool calling del modelo (medido aparte n=105).

## Fuentes

Friston et al. 2017 DOI:10.1162/NECO_a_00912; Da Costa et al. 2020
DOI:10.1016/j.jmp.2020.102447; TinyAgent arXiv:2409.00608.

## Nota de rigor estadístico (2026-12-23)

- El pre-registro H2 fijó un criterio **marginal** (`hit(tratamiento) >=
  hit(baseline)`) y ese criterio se cumple (75/80 vs 73/80); no se modifica.
- El test no reporta la tabla 2×2 emparejada ni `b/c`, así que no se pueden
  derivar las discordancias a partir de los marginales 75/80 y 73/80 ni
  auditar un McNemar con los datos publicados. Las cifras de McNemar no forman
  parte del resultado de H2.
- Solo como ejemplo hipotético: si el mínimo de dos pares discordantes fuera
  `b=2, c=0`, el McNemar exacto bilateral daría `p=0,5`. Ese valor **no es un
  dato medido** ni se usa para la decisión.
- Fuente metodológica: McNemar (1947), *Psychometrika* 12(2):153–157,
  DOI:10.1007/BF02295996.
