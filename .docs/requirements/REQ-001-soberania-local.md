---
id: REQ-001
titulo: Soberanía local y ausencia de dependencias cloud obligatorias
estado: Aprobado
prioridad: P0
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-001 — Soberanía local y ausencia de dependencias cloud obligatorias

## Contexto

La Regla 0 de lai exige que la inferencia, el almacenamiento y el procesamiento
ocurran localmente por defecto, sin API keys, cuentas externas ni software
propietario obligatorio. El código debe impedir que un endpoint remoto se use
por accidente.

## Requisito

Toda ruta de generación de lai debe validar que el endpoint del modelo es local
antes de enviar cualquier request; el uso de un endpoint remoto solo se permite
con una decisión explícita del operador (`--allow-remote`) y debe quedar
documentado.

## Criterios de aceptación

- [ ] `is_local_url()` acepta loopback, rangos privados, `.local`, `.localhost`,
      alias de Docker y `0.0.0.0`; rechaza hosts públicos.
- [ ] `LlmClient::check_endpoint()` aborta antes de cualquier request no local
      salvo `--allow-remote`.
- [ ] No hay dependencia obligatoria de cloud, API keys ni cuentas externas en
      el camino de ejecución por defecto.
- [ ] Los tests unitarios de la guarda local pasan.

## Trazabilidad

- `lai_rust/src/llm.rs` — `is_local_url()` y `check_endpoint()` (`REQ-001`).
- `lai_rust/src/main.rs` — opción `--allow-remote`.
- `DOCUMENTACION_REGLAS.md` — Regla 0 y Regla 4.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `cargo test --lib` | 258 tests pasaron; los tests `llm::tests::*` (incluidos `check_endpoint_enforces_rule_4`, `rejects_public_endpoints`, `accepts_loopback_endpoints`) pasaron. 6 fallos: 5 platform-specific ajenos (sandbox Linux-only, rutas/`sleep` de Windows) y 1 de `hierarchy` del trabajo SLM en curso. |

## Notas

Los alias `host.docker.internal`/`gateway.docker.internal` se aceptan porque
resuelven a la propia máquina; no son una puerta a la nube.
