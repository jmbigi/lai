# ADR-0011: `llama-finetune` es fine-tune completo, no LoRA

- **Estado:** Aceptado
- **Fecha:** 2026-12-09
- **Sustituye a:** —
- **Relacionado:** ADR-0006, ADR-0010, REQ-053, REQ-048

## Contexto

El plan maestro apoya la hipótesis en la **especialización**: modelos pequeños
ajustados a una distribución concreta. El pipeline `lai specialist train` delega
en `llama-finetune` y acepta `--rank`, `--alpha` y `--qlora`, lo que sugiere un
entrenamiento LoRA con el backbone congelado.

Dos mediciones del 2026-12-09 contradicen esa expectativa:

| Corrida | LR | Pérdida en control | McNemar |
|---|---:|---:|---:|
| 1 | 2e-4 | −10,00 pp | p=0,000821 |
| 2 | 1e-5 | −11,50 pp | p=0,000191 |

Bajar el paso 20× no cambió nada: el olvido no depende del LR.

## Evidencia sobre la herramienta

1. El binario **no expone** `--rank`, `--alpha` ni congelado de capas para
   entrenar. `--lora` sirve para **cargar** un adaptador, no para producirlo:
   ```
   $ llama-finetune --help | grep -iE "lora|rank|alpha|freeze" | grep -v yarn
   --lora FNAME   path to LoRA adapter (use comma-separated values to load ...)
   ```
2. La salida pesa **lo mismo que el modelo base** (3.094.291.424 B vs
   3.093.669.376 B) y tiene md5 distinto: se reescriben todos los pesos.
3. El README del upstream lo describe como fine-tuning de modelos FP32, sin
   mencionar LoRA.

## Decisión

1. **`lai specialist train` advierte en cada corrida** que el backend actual hace
   fine-tune completo y que `--rank`/`--alpha` no se aplican. Se aceptan por
   compatibilidad de CLI, pero **no se presentan como si funcionaran** (P1.26).
2. **No se promete LoRA/QLoRA** mientras el backend sea `llama-finetune`: REQ-053
   queda bloqueado por herramienta, no por datos.
3. Cualquier modelo producido por esta vía **debe** pasar por REQ-048 antes de
   usarse.
4. Adoptar un entrenador que sí haga LoRA (PEFT/Unsloth en un venv local, o un
   backend que lo soporte) exige un **ADR nuevo**: no se instala nada global
   (P0.5) y no se usa cloud (Regla 0).

## Consecuencias

- **Positivas:** la superficie deja de mentir; nadie gastará 20 minutos
  esperando un adaptador que en realidad es un modelo completo.
- **Negativas:** la rama de especialización del plan maestro queda detenida
  hasta elegir entrenador. El experimento 0.5B vs 8B no puede producir un brazo
  válido con esta herramienta.
- **Neutras:** el refinador determinista (REQ-049) y la auditoría de olvido
  (REQ-048) no dependen de esto y siguen operativos.

## Alternativas descartadas por ahora

| Alternativa | Por qué no |
|---|---|
| Seguir barriendo LR/épocas | Ya se midió: el LR no explica el daño (dos corridas, −10 y −11,5 pp) |
| Aceptar el olvido y desplegar igual | Contradice REQ-048, que es P0 |
| Usar un adaptador de terceros | Prohibido por ADR-0010 (Regla 0) |
| Instalar PEFT/Unsloth globalmente | P0.5: requiere autorización y un venv aislado |