---
id: REQ-061
titulo: Campaña SWE local registrada, reproducible y multilingüe para resolución de issues
estado: Borrador
prioridad: P1
version: "0.1"
fecha_creacion: 2026-12-17
responsable: Operador de lai / investigadores-programadores
---

# REQ-061 — Campaña SWE local registrada, reproducible y multilingüe

Categoría de tablero: **14 — Calidad de resolución SWE (45/100)**.
Relacionado con REQ-044, REQ-049, REQ-055, Reglas 12, 13, 17, 18, 21, 24 y 25.

## Problemas encontrados

1. **Rendimiento local bajo y muestras limitadas.** Registro vigente:
   qwen3-8b **8/62 = 12,9 %** [6,7–23,4 IC95] y qwen3:1.7b **1/30 = 3,3 %**
   [0,6–16,7 IC95]; la muestra pequeña impide afirmar capacidad general.
   `n<30` se etiqueta PRELIMINAR; cero resueltas se publica como cota
   superior ≈3/n, nunca como 0 %.
2. **Cuello semántico y de agente.** El localizador BM25 mejora archivos
   candidatos, pero no genera ni refina parches end-to-end; `patch_refiner`
   existe sin medición en campaña SWE; el bucle de herramientas en modelos
   pequeños falla por argumentos, rutas y comillas de test en Windows; la
   planificación jerárquica real con 3b no completó en CPU.
3. **Infraestructura y cómputo.** Docker/imágenes SWE-bench pesadas,
   timeouts, red y CPU sin GPU; los fallos de infraestructura deben separarse
   de los fallos del modelo. No se permite usar cloud ni API keys (Regla 0).
4. **Cobertura casi exclusivamente Python/Occidente.** SWE-bench Verified se
   centra en Python; Multi-SWE-bench cubre Java, TypeScript, JavaScript, Go,
   Rust, C y C++, pero no se ha ejecutado en lai. No hay extrapolación de
   resultados entre ecosistemas.
5. **Riesgo de medición engañosa.** Tests modificados, parches que imprimen
   el valor esperado, contenedores sucios, reintentos no registrados o
   mezclar varias intervenciones impiden atribuir la mejora. Toda cifra debe
   salir de `registry.jsonl` inmutable y `DOCS/REGISTRO_SWE.md` generado.

## Objetivo general

Medir y mejorar de forma honesta la resolución end-to-end de issues con
modelos locales y componentes deterministas de lai, mediante una campaña
registrada n≥30 (o un bloqueo de cómputo/infraestructura documentado con
intento real), evaluación oficial de tests y análisis de causas; sin
inflar la nota 14 sin evidencia.

## Objetivos específicos

- Ejecutar una campaña reproducible SWE-bench Verified o subconjunto
  registrado, con modelo local, commit, contexto, timeout, red y contenedor
  declarados.
- Separar fallos de infraestructura de fallos de modelo/parche y registrar
  todos los intentos en `swebench/data/registry.jsonl` (Regla 13).
- Evaluar una intervención por hipótesis pre-registrada: localización
  BM25/Agentless, refinamiento determinista de parches, perfil de
  herramientas, ruteo por calidad o contexto; sin mezclar cambios sin
  baseline.
- Incorporar una perspectiva multilingüe/global (Multi-SWE-bench u otra
  fuente verificada) como referencia y, si hay recursos, una muestra fuera
  de Python; ver Regla 25 y `DOCS/FUENTES_GLOBALES_2026-12-17.md`.
- Producir parches, logs, tests y análisis de errores que permitan decidir si
  el cuello es localización, edición, contexto, tool calling o capacidad del
  modelo.

## Metodología solicitada a investigadores/programadores

1. **Pre-registro:** conjunto e instancias, n, modelo/base URL, versión de
   lai, prompt/perfil, `LAI_LOCALIZE`, `LAI_TEST_CMD`, timeout, red,
   concurrencia, criterio de resuelto, hipótesis de intervención, baseline,
   métrica y análisis Wilson/McNemar; regla de resultado negativo.
2. **Entorno limpio:** contenedor/worktree por instancia, SHA del repo y del
   dataset, manifiesto de tests FAIL_TO_PASS/PASS_TO_PASS; prohibido modificar
   tests o el oráculo; rollback y limpieza entre corridas; registrar
   imágenes y hashes.
3. **Ejecución local:** `lai auto`/harness SWE con Ollama/llama.cpp; sin
   endpoints remotos salvo excepción explícita `--allow-remote` registrada.
   Si el modelo no cabe o el timeout domina, documentar intento, configuración
   medida y bloqueo; no simular ni extrapolar.
4. **Separación de señales:** clasificar cada corrida como resuelta, fallo de
   modelo/parche, fallo de tests, fallo de infra/Docker/red/timeout; reintentar
   solo infra con registro inmutable; no contar infra como resolución ni
   ocultarla.
5. **Intervención controlada:** una variable por experimento (p. ej.
   localizador on/off, refinador de parches, perfil atómico/bash, compuerta de
   routing); baseline y tratamiento en las mismas instancias cuando sea
   posible; McNemar/Wilson; no ajustar umbrales en el mismo holdout.
6. **Evaluación oficial:** FAIL_TO_PASS y PASS_TO_PASS en entorno limpio;
   `resolved/total`, denominador explícito, IC95 Wilson, tamaño de muestra,
   contexto de corrida; n<30 PRELIMINAR; cero resueltas como cota 3/n.
   Registro inmutable y documento generado, no editado a mano.
7. **Análisis global:** contrastar con SWE-bench (arXiv:2310.06770),
   Multi-SWE-bench (arXiv:2504.02605), Agentless (arXiv:2407.01489),
   SWE-agent/ACI (arXiv:2405.15793) y OpenHands; citar también fuentes
   globales de modelos pequeños y lenguas en
   `DOCS/FUENTES_GLOBALES_2026-12-17.md`; las cifras externas no son resultados
   de lai.
8. **Entrega:** informe de medición, cambio antes/después, logs/parches,
   registry, limitaciones y siguiente mejora; si no hay mejora, publicar
   negativo y mantener la nota sin inflar.

## Entregables

- Pre-registro y comando reproducible de campaña.
- Filas en `swebench/data/registry.jsonl` y `DOCS/REGISTRO_SWE.md` generado.
- `DOCS/MEDICION_SWE_*` y `DOCS/CAMBIOS_*` con antes/después, IC y errores.
- Logs, parches, contenedores/worktrees o documento de bloqueo real.
- Análisis de fallos por etapa y recomendación priorizada (localización,
  tool calling, contexto, modelo o infraestructura).

## Criterios de aceptación de REQ-061

- [ ] Campaña n≥30 registrada o bloqueo de cómputo/infra con intento real y
      evidencia.
- [ ] Evaluación con tests oficiales y entornos limpios; sin modificar tests.
- [ ] Wilson/denominador/contexto; `registry.jsonl` inmutable y documento
      generado.
- [ ] Una intervención medida contra baseline con resultado positivo o
      negativo pre-registrado.
- [ ] Referencias globales y Regla 25; sin cloud/API keys no autorizadas.
- [ ] Nota 14 actualizada solo con evidencia; si sigue bloqueada, permanece
      45 con causa y siguiente mejora.

## Trazabilidad actual

- `DOCS/REGISTRO_SWE.md`, `swebench/data/registry.jsonl`, `swebench/estimate.py`.
- `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` — H1–H4 y límites de modelos locales.
- `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` — arnés A/B y reparaciones
  de tool-calling/Windows que desbloquean corridas locales.
- `DOCS/PREREGISTRO_SWE_MUESTRA_PREPARADA_2026-12-14.md` y docs SWE previos.
- `DOCS/FUENTES_GLOBALES_2026-12-17.md` — Multi-SWE-bench y fuentes globales.
- REQ-044 benchmark SWE local; REQ-049 refinador de parches; REQ-055
  localización offline.
