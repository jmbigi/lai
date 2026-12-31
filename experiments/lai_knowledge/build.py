#!/usr/bin/env python3
"""Base de conocimiento Q&A de LAI para entrenar/probar modelos locales.

Las respuestas se derivan de `DOCUMENTACION_REGLAS.md`, `AGENTS.md`, `README.md`,
`DOCS/ARQUITECTURA_TECNICA_LAI.md` y los ADR; las referencias externas están en
`experiments/lai_knowledge/README.md`. Train y test son disjuntos.
"""

from __future__ import annotations

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent

TRAIN = [
    ("¿Cuál es la Regla 0 de lai?",
     "La soberanía local: ningún feature, arquitectura o dependencia puede introducir cloud obligatorio, API keys, cuentas externas o software propietario."),
    ("¿Qué prioridad establece la Regla Primera?",
     "lai debe saber, investigar y entrenar sobre IA, agentes y arneses antes que cualquier otra actividad; no deroga la Regla 0."),
    ("¿Qué exige la Regla 4?",
     "La salida de lai (code, project, auto, fix, review, serve) debe generarse con un modelo local; ningún modelo cloud puede sustituirla."),
    ("¿Qué hace is_local_url?",
     "Valida que el endpoint del modelo sea local (loopback) antes de generar y bloquea cloud salvo una excepción explícita --allow-remote."),
    ("¿Cómo usa lai el tool calling?",
     "Con function calling nativo de llama.cpp/Ollama y esquemas JSON; no con heurísticas de palabras clave."),
    ("¿Qué hace routing.rs?",
     "Selecciona un modelo local por clase de tarea y capacidad desde un registro; el routing es local-only por defecto."),
    ("¿Qué construye hierarchy.rs?",
     "Un árbol determinista raíz→fases→pasos con profundidad y coste, y marca los nodos que exceden la capacidad como Required o DepthLimit."),
    ("¿Cuántos niveles tiene la verificación?",
     "Diez niveles, de sintaxis a verificación formal (Dafny, TLA+/TLC, Z3), con cortocircuito y verdictos acotados."),
    ("¿Qué valida acceptance.rs?",
     "Evidencia, hashes, firma, manifiesto de tests y política de aceptación; es fail-closed y no emite Success sin verificación."),
    ("¿Qué aisla el sandbox?",
     "bubblewrap: workspace en lectura/escritura, /tmp privado, red bloqueada por defecto y --cap-drop ALL; Landlock confina las escrituras del hijo."),
    ("¿Qué limita session_budget.rs?",
     "Tokens, coste, tiempo y CPU por sesión; usa reservas atómicas y bloquea al llegar al límite."),
    ("¿Qué es QLoRA?",
     "Fine-tuning con LoRA sobre un modelo base cuantizado en 4-bit NF4, para que un modelo de 1.5B–3B quepa en una GPU de 8 GB."),
    ("¿Qué significan VFE, EFE y EIG?",
     "Variational Free Energy, Expected Free Energy y Expected Information Gain; son el núcleo de la inferencia activa (Regla 20)."),
    ("¿Qué niveles tiene memory_store?",
     "Cuatro niveles: sesión, proyecto, usuario y global, con procedencia e invalidación."),
    ("¿Qué hace lai tokens?",
     "Audita el coste fijo de cada perfil de herramientas y sugiere el perfil que cabe en la ventana real (Regla 14)."),
    ("¿Qué protocolos expone lai?",
     "MCP (JSON-RPC 2.0) para exponer herramientas y ACP para editores."),
    ("¿Cómo se reporta una tasa SWE-bench?",
     "Con denominador explícito, IC Wilson 95%, tamaño de muestra y contexto; n<30 es PRELIMINAR y 0 resueltas se publica como cota ≈3/n."),
    ("¿Qué exige la Regla 18?",
     "Pre-registrar hipótesis, métrica, n y criterio de falsación antes de medir; los resultados negativos se publican igual."),
    ("¿Qué hace el servicio de especialización?",
     "Entrena LoRA local incremental con datos verificados, guardián congelado y promoción solo si no hay regresión (Regla 30)."),
    ("¿Qué es un harness en lai?",
     "El arnés que ejecuta tareas, aplica parches y verifica con tests/oráculo; ejemplos: agentic_ab y planning_ab_battery."),
]

TEST = [
    {
        "id": "lai_rule0",
        "prompt": "¿Qué prohíbe la Regla 0?",
        "keywords": [["local"], ["nube", "cloud"], ["cuentas", "claves", "api"]],
    },
    {
        "id": "lai_local_url",
        "prompt": "¿Para qué sirve is_local_url?",
        "keywords": [["local"], ["endpoint", "url"]],
    },
    {
        "id": "lai_hierarchy",
        "prompt": "¿Qué produce hierarchy.rs?",
        "keywords": [["arbol"], ["fases"], ["pasos"]],
    },
    {
        "id": "lai_eig",
        "prompt": "¿Qué significan VFE, EFE y EIG?",
        "keywords": [
            ["free energy", "energia libre"],
            ["information gain", "ganancia de informacion"],
        ],
    },
    {
        "id": "lai_swe_report",
        "prompt": "¿Cómo se debe reportar una tasa de SWE-bench?",
        "keywords": [["wilson"], ["denominador"], ["preliminar"]],
    },
    {
        "id": "lai_landlock",
        "prompt": "¿Qué confina Landlock?",
        "keywords": [["escritura"], ["kernel"]],
    },
    {
        "id": "lai_lora",
        "prompt": "¿Qué es LoRA y por qué se usa?",
        "keywords": [["rango", "low-rank"], ["adaptador"], ["parametros"]],
    },
    {
        "id": "lai_rule13",
        "prompt": "¿Qué exige la Regla 13 para una corrida SWE?",
        "keywords": [["registro"], ["run_id"], ["inmutable"]],
    },
    {
        "id": "lai_routing",
        "prompt": "¿Qué hace routing.rs?",
        "keywords": [["modelo"], ["clase"], ["registro"]],
    },
    {
        "id": "lai_verification",
        "prompt": "¿Qué niveles incluye la verificación?",
        "keywords": [["niveles"], ["formal"], ["sintaxis"]],
    },
    {
        "id": "lai_memory",
        "prompt": "¿Qué niveles tiene la memoria?",
        "keywords": [["sesion"], ["proyecto"], ["global"]],
    },
    {
        "id": "lai_tokens",
        "prompt": "¿Qué hace lai tokens?",
        "keywords": [["tokens"], ["perfil"], ["ventana"]],
    },
]


def main() -> int:
    train_path = HERE / "train.jsonl"
    train_path.write_text(
        "".join(
            json.dumps({"prompt": q, "completion": a}, ensure_ascii=False) + "\n"
            for q, a in TRAIN
        ),
        encoding="utf-8",
    )
    test_path = HERE / "test.jsonl"
    test_path.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in TEST),
        encoding="utf-8",
    )
    print(f"train={len(TRAIN)} test={len(TEST)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
