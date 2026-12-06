# Entrenar modelos pequeños con metodología, no con suerte

**Principio rector:** la calidad del resultado no debe depender del modelo, sino
del método. Un modelo de 1.7B y uno de 30B bajo el mismo pipeline producen datos
de **la misma calidad garantizada**; lo que cambia es *cuántos* datos producen y
a qué coste.

Este documento describe cómo `lai` implementa ese principio para entrenar
especialistas pequeños y eficientes.

---

## 1. El error que hay que evitar

Generar datos con el modelo y entrenar con ellos cierra un bucle de
auto-confirmación: el modelo aprende sus propios errores. Es la causa principal
de que un ajuste fino pequeño empeore el modelo base en vez de mejorarlo.

`scripts/prepare_specialist_datasets.py` hacía exactamente eso: extraía funciones
de repositorios y partía el cuerpo en `prompt` / `completion`. Eso enseña a
**autocompletar**, no a **ser correcto**. No hay ningún punto del proceso que
compruebe que la respuesta es buena.

## 2. La corrección: el oráculo decide qué entra

```text
tarea + contrato ejecutable
          │
          ▼
   N candidatos del modelo  (temperatura alta)
          │
          ▼
   ejecutar el contrato en un sandbox
          │
    ┌─────┴─────┐
    │           │
  falla        pasa
    │           │
    ▼           ▼
 descartar   dedup → decontaminar → split determinista
                │
                ▼
        train.jsonl / val.jsonl + manifest.json
```

El contrato lo escribe el **operador** en la especificación, no el modelo. Por
eso el filtro no depende de qué modelo generó el candidato.

### 2.1. Garantía exacta (sin exagerar)

| Propiedad | ¿Se cumple? |
|---|---|
| **Solidez**: toda muestra del dataset supera su contrato | Sí, por construcción |
| **No completitud**: un modelo débil producirá menos muestras | Sí; es el coste real |
| **La metodología convierte un mal modelo en uno bueno** | **No** — falso, y no se promete |
| **Datos libres de errores del modelo** | Sí: los candidatos que fallan nunca entran |

La diferencia importante: sin contrato, un dataset de 1000 muestras puede tener
400 incorrectas y nada lo detecta. Con contrato, un dataset de 100 muestras tiene
100 correctas, y la tasa de aceptación mide la capacidad real del modelo.

## 3. Uso

```bash
# 1. Declarar tareas con su contrato de aceptación
cat > tasks.jsonl <<'EOF'
{"id":"merge","task":"merge_intervals merges overlapping [start,end] pairs sorted by start.","contract":["merge_intervals([[1,3],[2,6]]) == [[1,6]]","merge_intervals([]) == []"]}
{"id":"duration","task":"parse_duration converts '1h30m' to seconds; '' -> 0; ValueError on bad input.","contract":["parse_duration('1h30m') == 5400","parse_duration('') == 0"]}
EOF

# 2. Sintetizar: solo entran candidatos que pasan el contrato
lai specialist synthesize tasks.jsonl data/verified \
    --model qwen3:1.7b \
    --base-url http://localhost:11434/v1 \
    --candidates 6

# 3. Entrenar sobre datos verificados
lai specialist train --base-model-path ./qwen3-1.7b.gguf \
    --adapter-output adapter.gguf --data-path data/verified/train.jsonl \
    --qlora --rank 16 --alpha 32 --epochs 3
```

Salida de `synthesize`:

```text
Tareas:               N
Candidatos generados: M
Aceptados (contrato): A
Rechazados:           R
Duplicados:           D
Decontaminados:       E
train.jsonl:          A_train
val.jsonl:            A_val
Tasa de aceptación:   A/M
train_sha256:         <hash>
Manifiesto:           data/verified/manifest.json
```

Si **ningún** candidato supera su contrato, no se escribe dataset y el comando
sale con error. Un dataset vacío es preferible a uno con datos incorrectos.

## 4. Controles de calidad del dataset

| Control | Qué evita | Dónde |
|---|---|---|
| Contrato ejecutable | Muestras incorrectas | `contract.rs`, `specialist_data.rs` |
| Dedup por contenido normalizado | Que un mismo acierto domine el dataset | `normalize_completion` |
| Decontaminación de tareas | Fuga de una tarea de evaluación al entrenamiento | `normalize_task` |
| Split determinista por hash | Fugas train/val y resultados no reproducibles | `split_bucket` |
| Tope por tarea | Sesgo hacia tareas fáciles | `max_accepted_per_task` |
| Manifiesto con hash | No saber qué dataset se usó | `manifest.json` |
| Tasa de aceptación publicada | Ocultar que el modelo apenas acierta | `SynthesisReport` |

## 5. Por qué esto hace eficiente a un modelo pequeño

Un modelo pequeño no compite en conocimiento general, pero puede ser **muy
bueno en una clase de tarea acotada** si:

1. El dominio es estrecho (una función, un formato, una convención).
2. Los datos son correctos (contrato).
3. La evaluación es la misma que el filtro (no hay sorpresa en producción).

El coste dominante es la generación: `candidates_per_task × tareas`. La tasa de
aceptación dice cuántos intentos hacen falta por muestra útil, así que se puede
estimar el coste real antes de entrenar:

```text
coste ≈ (tareas × candidatos × tokens_por_candidato) / tasa_aceptación
```

Ese número se mide, no se estima a ojo: está en `manifest.json`.

## 6. Qué falta (declarado)

- Solo `python` está soportado como lenguaje de contrato.
- El contrato es de igualdad de resultados; no cubre propiedades (terminación,
  complejidad, efectos secundarios).
- No hay todavía un selector automático de candidatos entre modelos distintos.
- La campaña de medir "modelo pequeño + metodología vs. modelo grande sin ella"
  no se ha ejecutado; este documento describe el mecanismo, no un resultado.

## 7. Referencias

- Rejection sampling / best-of-N con verificador: práctica estándar en
  generación de código (ver `DOCS/REVISION_2026.md`).
- Regla 12 de `DOCUMENTACION_REGLAS.md`: toda cifra de capacidad debe ser una
  estimación medida con denominador explícito.
- `DOCS/CAMBIOS_2026-12-06_ENTRENAMIENTO_VERIFICADO.md` — registro del cambio.
