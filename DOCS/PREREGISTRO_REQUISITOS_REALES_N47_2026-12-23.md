# Pre-registro — Censo de requisitos reales n=47 (2026-12-23)

**Reglas:** 10, 15, 18, 22, 24. **Motivo:** se añadió `REQ-062` (desafíos
ejecutables de IA) para dar trazabilidad a la Regla Primera. El test
pre-registrado del censo (`requirements_real_corpus.rs`) pasa de 46 a 47.

## Corpus

n=47 documentos `REQ-*.md` (46 anteriores + REQ-062). Es un censo interno.

## Predicciones

| # | Métrica | Umbral n=47 | Predicción |
|---|---|---|---|
| H1 | Enunciado no vacío | 47/47 | 47/47 |
| H2 | Criterios detectados | ≥45/47 | 47/47 |
| H3 | Trazabilidad detectada | ≥45/47 | 47/47 |
| H5/H6/H8 | placeholder / vacio-corto / estructural | 0/47 | 0/47 |
| H9/H10 | `vago` / cualquier aviso | ≤5/47 | 5/47 (negativo documentado) |

## Regla de decisión

- Si H2/H3 <45, corregir el documento nuevo (REQ-062), no el umbral.
- Si H9/H10 sube de 5, publicar el negativo; no se sube el umbral.
- No se ajusta nada después de ver el resultado.

## Medición

```bash
cd lai_rust
cargo test --test requirements_real_corpus -- --nocapture
```

## Límites

Corpus interno, heurística léxico-estructural; no generaliza a terceros.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
