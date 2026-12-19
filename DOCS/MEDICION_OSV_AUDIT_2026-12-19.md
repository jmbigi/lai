# Medición — Auditoría OSV.dev real de dependencias Cargo — 2026-12-19

**Categoría:** 20 — Interoperabilidad, salud interna y trazabilidad (86→89).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Alcance:** `scripts/osv_audit.py` + `osv-findings.json` sobre las
dependencias de `cargo-metadata-full.json` (331 paquetes), consultando la API
pública de OSV.dev y comparando con la auditoría RustSec local
(`rustsec-advisories.json`). Sin modelo ni cloud propietario (solo API pública
de vulnerabilidades, Regla 17); no forma parte de `make check`.

## Cambio realizado

- **`scripts/osv_audit.py`** (stdlib, sin dependencias):
  - Carga paquetes únicos `crates.io` de `cargo-metadata-full.json`
    (filtra no-crates.io/sin versión).
  - `/v1/querybatch` en lotes de 100 con resultados alineados obligatorios;
    error de red/HTTP/JSON o desalineación → `OsvError` (exit 2, auditoría
    incompleta; nunca se publica como limpia).
  - Descarga `/v1/vulns/<id>` por advisory con errores reportados
    (`detail_errors`, exit 2 si falta alguno).
  - Agrupa IDs por alias (GHSA ↔ RUSTSEC, sin doble conteo) con componentes
    conexos; canónico preferente RUSTSEC.
  - Clasifica informativos reutilizando `rustsec-advisories.json`
    (`informational`) y `database_specific.informational` / resumen
    (`unsound`, `unmaintained`); el resto es `vulnerability`.
  - Compara con RustSec local (`rustsec_matched_groups`, `osv_only_groups`,
    `rustsec_only_ids`).
  - Salida: 0 = completa sin vulnerabilidades activas (informativos OK),
    1 = completa con ≥1 vulnerabilidad activa, 2 = incompleta.
- **`osv-findings.json`** (artifact generado, 3,5 KB) y target opcional
  `make osv-audit` (no en `make check` para no exigir red en la suite local).
- **`tests/test_osv_audit.py`**: 9 tests (filtro/dedup, lotes, agrupación por
  alias, clasificación info/vuln, retirados, comparación local, error HTTP,
  resultados desalineados, errores de detalle no silenciosos).

## Resultado real (2026-12-19)

Comando: `python3 scripts/osv_audit.py --json-out osv-findings.json` → **exit 0**
(completa, 0 vulnerabilidades activas):

- **330 paquetes `crates.io` auditados** (1 omitido: no-crates.io/sin versión
  respecto a los 331 de `cargo-metadata-full.json`).
- Advisory IDs crudos: **9** → **7 grupos** por alias (activos 7, retirados 0).
- **Vulnerabilidades activas: 0; informativos activos: 7**:
  - `RUSTSEC-2020-0095` `difference@2.0.0` — unmaintained
  - `RUSTSEC-2021-0145` `atty@0.2.14` — unsound (alias
    `GHSA-g98v-hv3f-hcfr`, severidad LOW)
  - `RUSTSEC-2024-0375` `atty@0.2.14` — unmaintained
  - `RUSTSEC-2024-0436` `paste@1.0.15` — unmaintained
  - `RUSTSEC-2026-0002` `lru@0.12.5` — unsound (LOW / CVSS v4 score)
  - `RUSTSEC-2026-0253` `lru@0.12.5` — unsound (use-after-free por panic
    safety en `LruCache::pop`)
  - `RUSTSEC-2026-0543` `chrono@0.4.46` — unmaintained
- **Cruce con RustSec local**: `rustsec_local_ids=7`,
  `rustsec_matched_groups=7`, **`osv_only_groups=[]`, `rustsec_only_ids=[]`**
  — acuerdo exacto entre dos fuentes independientes; `complete=true`.
- `pytest tests/test_osv_audit.py -q` → **9 passed**.

## Límites honestos (por qué #20 sube 86→89, no a 90)

- Requiere red para OSV; por eso no entra en `make check` (target opcional
  `make osv-audit`); la instantánea es puntual (`generated_at`), sin refresco
  programado en CI (el proyecto no usa CI cloud; queda como cron/CI local).
- 1 paquete no-crates.io omitido; la clasificación informativo/vulnerable de
  OSV es heurística (severity a menudo `null`, `database_specific` solo en
  algunas fuentes; agrupación por alias); los IDs RUSTSEC desconocidos se
  clasifican por resumen o como vulnerabilidad (conservador).
- Los **7 avisos informativos en dependencias transitivas** (atty, chrono,
  difference, lru, paste) **no se reemplazaron**; `tests live` siguen fuera de
  `make check`.
- La auditoría RustSec/OSV es una foto de vulnerabilidades conocidas, no
  validación externa del proyecto; 90 exigiría refresco programado sostenido y
  validación independiente.

## Decisión

**#20 86→89 (+3)**: segunda fuente independiente de vulnerabilidades
(OSV.dev) cruzada sobre todas las dependencias Cargo, con 0 vulnerabilidades y
coincidencia 7/7 con RustSec, script con fallo cerrado, artifact y tests.
Límites declarados.

## Archivos

- `scripts/osv_audit.py`
- `tests/test_osv_audit.py`
- `osv-findings.json`
- `Makefile` (target opcional `osv-audit`)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#20 86→89 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 15)
- `DOCS/README.md` (índice)
