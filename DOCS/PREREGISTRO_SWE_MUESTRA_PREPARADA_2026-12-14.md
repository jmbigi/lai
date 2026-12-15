# Pre-registro: corrida SWE con muestra preparada (2026-12-14)

**Regla 18.** Antes de ejecutar. **Reglas:** 11, 12, 13, 17.

**Autor:** agente. **Revisión humana:** pendiente.

## 1. Contexto

La campaña n=62 sobre `sample62.txt` se bloqueó en preflight: faltan
imágenes Docker de cientos de instancias (no se descargan aquí). En
este equipo hay **104 imágenes SWE ya construidas**; usarlas permite
una corrida con n≥30 sin preparar nada.

## 2. Muestra (declarada ANTES de correr)

Las instancias de SWE-bench Lite (o del dataset cargado) cuya imagen
`docker images` ya existe localmente, intersectadas con
`swebench/data/instances.jsonl`, limitadas a las primeras 30 por orden
de `instance_id` (orden estable, no elegido tras ver resultados). Es
una **muestra por disponibilidad**, no aleatoria: se declara como tal y
no se extrapola como representativa.

## 3. Hipótesis y métricas

**H1:** el régimen nativo (qwen3:1.7b, tool calling verificado) produce
al menos 1 parche evaluable en 30 intentos, con 0 errores de
infraestructura nuevos.

- Se publica `resueltas/intentadas` y `resueltas/evaluables` con IC
  Wilson 95 %, etiqueta PRELIMINAR (n=30 aún en el límite, ±10 pp).
- Falsación: 0 evaluables ⇒ el régimen no convierte a esta escala y se
  documenta igual.
- Errores de Docker/imagen se cuentan aparte (Regla 12), nunca como
  fallo del modelo.

## 4. Protocolo

1. Listar imágenes presentes ∩ instancias; fijar la lista de 30.
2. `run_eval.py` por instancia (o lote) con `--skip-preflight`,
   `qwen3:1.7b`, contexto 16384, perfil full, 10 iteraciones.
3. `evaluate.py` oficial + `estimate.py` + registro Regla 13 con
   contexto completo (muestra por disponibilidad declarada).

## 5. Referencias

- SWE-bench evaluation guide (swebench.com/guides/evaluation): resolved
  = tests requeridos en verde tras el parche.
- Wilson (1927) IC de proporciones; Regla 12 del proyecto.
