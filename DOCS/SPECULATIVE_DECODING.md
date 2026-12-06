# Speculative decoding en el gateway

**Módulo:** `gateway-go/main.go` (Go), no `lai_rust/`.
**Vigente desde:** 2026-12-06
**Estado:** implementado en el gateway; **sin tests automatizados todavía**
(ver §6). No se ha medido una ganancia de velocidad en este equipo.

Este documento corrige una atribución: el `SpeculativeDecoder` **no** vive en
el crate Rust. Es parte del gateway Go (`gateway-go/`), que LAI usa como proxy
opcional delante de llama.cpp/Ollama.

---

## 1. Qué es

*Speculative decoding* genera varios tokens con un modelo borrador pequeño y
los verifica con el modelo objetivo. Si el objetivo acepta el token, se ahorra
una evaluación; si lo rechaza, se descarta y se continúa con la generación
normal.

Referencia: Chen et al., *Accelerating Large Language Model Decoding with
Speculative Sampling* (2023).

---

## 2. Implementación

| Elemento | Ubicación |
|---|---|
| `SpeculativeConfig` | `gateway-go/main.go` |
| `SpeculativeDecoder` | `gateway-go/main.go` |
| `NewSpeculativeDecoder` | normaliza defaults y crea clientes HTTP |
| `GenerateDraftTokens` | pide `maxDraftTokens` al modelo borrador |
| `VerifyDraftTokens` | verifica los borradores contra el modelo objetivo |
| `GenerateWithSpeculation` | algoritmo completo con aceptación/rechazo |
| `fallbackGeneration` | generación normal si el borrador falla |
| `Stats` | aceptados, rechazados, total de borradores, latencia media |

### 2.1. Configuración

```yaml
speculative:
  enabled: false
  draft_model: "qwen2.5-0.5b"
  max_draft_tokens: 10
  accept_threshold: 0.9
  max_retries: 3
  num_draft_models: 1
```

`SpeculativeConfig` también tiene `num_draft_models`: el decodificador crea un
cliente HTTP por borrador y construye las URLs como
`http://localhost:<8081+i>/v1/chat/completions` (es decir, 8081, 8082, …).
`LAI_SPECULATIVE_DRAFT_URLS` (lista separada por comas) las sobrescribe, para
probar contra un `httptest` o mover los puertos.

> Nota de implementación: `GenerateDraftTokens` usa hoy `draftURLs[0]`. Tener
> varios borradores configura clientes, pero no reparte la generación entre
> ellos; no se debe presentar como *ensemble*.

`enabled: false` por defecto: el gateway no activa el camino especulativo sin
que el operador lo pida.

### 2.2. Flujo

```text
request
  │
  ├─ speculative.enabled? ── no ──► generación normal
  │
  sí
  ▼
GenerateDraftTokens (modelo borrador)
  │
  ▼
VerifyDraftTokens (modelo objetivo)
  │
  ├─ aceptado ──► acumular tokens
  └─ rechazado ─► descartar y continuar
  │
  ▼
respuesta + Stats()
```

---

## 3. Límites declarados

- El gateway no mide aquí la ganancia de tokens/s frente a la generación
  normal; `Stats` solo cuenta aceptaciones/rechazos y latencia del borrador.
- Un modelo borrador mal elegido puede **empeorar** la latencia: el coste del
  borrador se paga siempre, la ganancia depende de la tasa de aceptación.
- No hay garantía de que `num_draft_models > 1` ayude; cada borrador consume
  recursos.
- La corrección de la salida no cambia: el modelo objetivo sigue verificando.

---

## 4. Cómo activarlo (local)

```bash
# 1. Servidor del modelo borrador en 127.0.0.1:8081 (o el puerto que elijas)
# 2. Editar gateway-go/config.yaml
#    speculative:
#      enabled: true
#      draft_model: "qwen2.5-0.5b"
# 3. make gateway-build && reiniciar el gateway
```

> El valor por defecto apunta a `localhost:8081`, que es el propio gateway si
> se ejecuta con la configuración de ejemplo: define
> `LAI_SPECULATIVE_DRAFT_URLS=http://127.0.0.1:<puerto>/v1/chat/completions`
> con el puerto real del borrador. No se debe asumir que el camino
> especulativo está probado en tu instalación.

---

## 5. Relación con la Regla 0

Todo el camino es local: no hay llamadas a servicios cloud ni claves. El
borrador y el objetivo son modelos servidos en loopback.

---

## 6. Pendiente real

- Tests Go con `httptest` para `GenerateDraftTokens`, `VerifyDraftTokens` y
  `GenerateWithSpeculation` (incluido el rechazo y el fallback).
- Medición de latencia y tasa de aceptación con modelos reales en este equipo
  (Regla 11: una variable a la vez).

Hasta entonces, este documento describe el código, no un resultado medido.

---

## 7. Referencias

- `gateway-go/main.go`
- `gateway-go/config.yaml`
- `DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md`
