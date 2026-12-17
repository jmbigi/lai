# Reglas operativas de lai (resumen)

## Reglas propias

- **Regla 0** — Soberanía local: sin cloud obligatorio, API keys ni cuentas
  externas. Es la restricción superior del proyecto.
- **Regla 4** — La salida de `lai` se genera con modelo local.
- **Regla 5** — El código propio de lai puede generarse con IA cloud, con
  revisión y pruebas.
- **Regla 6/7** — Honestidad y exactitud; lo no verificado se declara.
- **Regla 10** — Documento de cambios antes/después.
- **Regla 11** — Baja gama: medir una variable a la vez.
- **Regla 12** — SWE con denominador, Wilson 95 %, n y contexto.
- **Regla 13** — Registro SWE en `swebench/data/registry.jsonl`.

## Metarreglas

- **P0** — 20 reglas inviolables: evidencia, no inventar, no destruir, no
  producción, no SO, no secretos, no commit sin orden, no código peligroso, no
  datos personales, cadena de suministro, límites, embeddings.
- **P1** — 38 reglas de trabajo: verificación, alcance, contexto, calidad,
  honestidad, estándares, safeguards, autoría, disclosure, revisión humana,
  requisitos, errores, instrumentación, FSM, idempotencia, despliegue.
- **P2** — Preferencias de estilo y calidad.

## Jerarquía

Seguridad > legalidad > privacidad > control humano > exactitud > eficiencia.
Si el conflicto persiste, se pregunta al operador.

## Dónde está cada cosa

- Reglas completas: `DOCS/REGLAS_METAPROYECTOS.md`.
- Reglas propias: `DOCUMENTACION_REGLAS.md`.
- Checklist: `CHECKLIST_ENTREGA.md`.
- Requisitos: `.docs/requirements/`.
- Lecciones: `.docs/lessons/2026.yaml`.
- ADRs: `DOCS/decisions/`.
- Verificación: `scripts/check_metarules.py`.

## Reglas 23 y 24 (2026-12-17)

- **Regla 23 — Contención emocional y autonomía responsable**: ninguna emoción,
  apuro o urgencia autoriza operaciones irreversibles sobre código crítico o
  datos productivos; cambios sensibles exigen evidencia, revisión/segunda llave,
  backup con restauración probada, rollback, permisos mínimos y auditoría; la
  IA no se autoexime ni amplía permisos y escala ante duda/riesgo; excepciones
  humanas registradas y acotadas.
- **Regla 24 — Fidelidad al alcance, humildad estructural y verificación en la
  realidad de la IA**: el contrato del usuario prevalece sobre el conocimiento
  paramétrico; fuentes externas verificables y trazabilidad factual; pruebas
  reales en entornos seguros; detenerse y escalar si no se puede cumplir;
  decisiones de alcance humanas y registradas; prohibida la autoexención.
- Texto normativo completo en `DOCUMENTACION_REGLAS.md`; cambio en
  `DOCS/CAMBIOS_2026-12-17_REGLAS_23_24.md`.
