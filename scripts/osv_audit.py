#!/usr/bin/env python3
"""Auditoría OSV.dev real de dependencias Cargo (Regla 17; categoría 20).

Consulta la API pública de OSV para los paquetes `crates.io` de
`cargo-metadata-full.json`, agrupa advisory IDs enlazados por alias
(GHSA ↔ RUSTSEC, sin doble conteo), clasifica informativos (unsound /
unmaintained, reutilizando `rustsec-advisories.json` si está presente) frente
a vulnerabilidades, y compara con la auditoría RustSec local.

Salida: 0 = auditoría completa sin vulnerabilidades activas (informativos OK),
1 = auditoría completa con ≥1 vulnerabilidad activa, 2 = auditoría incompleta
(fallo de red/API o detalle faltante; nunca se publica como limpia).
"""

from __future__ import annotations

import argparse
import json
import sys
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
from typing import Iterable

OSV_API = 'https://api.osv.dev'
DEFAULT_METADATA = 'cargo-metadata-full.json'
DEFAULT_RUSTSEC = 'rustsec-advisories.json'
DEFAULT_OUT = 'osv-findings.json'


class OsvError(RuntimeError):
    """Fallo consultando o interpretando la API de OSV."""


def emit(text: str) -> None:
    sys.stdout.write(text + '\n')


def load_packages(metadata_path: Path) -> tuple[list[dict], int]:
    """Carga paquetes únicos crates.io de `cargo metadata` y cuenta omitidos."""
    data = json.loads(metadata_path.read_text(encoding='utf-8'))
    packages = data.get('packages', data) if isinstance(data, dict) else data
    if not isinstance(packages, list):
        raise ValueError('metadata sin lista de paquetes')
    seen: set[tuple[str, str]] = set()
    out: list[dict] = []
    skipped = 0
    for pkg in packages:
        if not isinstance(pkg, dict):
            skipped += 1
            continue
        name = pkg.get('name')
        version = pkg.get('version')
        source = str(pkg.get('source') or '')
        if not name or not version or 'crates.io' not in source:
            skipped += 1
            continue
        key = (str(name), str(version))
        if key in seen:
            continue
        seen.add(key)
        out.append(
            {
                'name': str(name),
                'version': str(version),
                'id': f'{name}@{version}',
            }
        )
    return out, skipped


def chunked(items: Iterable, size: int) -> list[list]:
    if size <= 0:
        raise ValueError('tamaño de lote debe ser > 0')
    batch: list = []
    out: list[list] = []
    for item in items:
        batch.append(item)
        if len(batch) >= size:
            out.append(batch)
            batch = []
    if batch:
        out.append(batch)
    return out


def build_queries(packages: list[dict]) -> list[dict]:
    return [
        {
            'package': {'ecosystem': 'crates.io', 'name': pkg['name']},
            'version': pkg['version'],
        }
        for pkg in packages
    ]


def http_json(
    url: str, payload: dict | None = None, timeout: float = 30.0
) -> dict:
    data = json.dumps(payload).encode('utf-8') if payload is not None else None
    request = urllib.request.Request(
        url,
        data=data,
        headers={
            'Content-Type': 'application/json',
            'Accept': 'application/json',
            'User-Agent': 'lai-osv-audit/1.0',
        },
        method='POST' if data is not None else 'GET',
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            if response.status != 200:
                raise OsvError(f'HTTP {response.status} en {url}')
            body = response.read().decode('utf-8')
    except urllib.error.HTTPError as exc:
        raise OsvError(f'HTTP {exc.code} en {url}: {exc.reason}') from exc
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise OsvError(f'error de red en {url}: {exc}') from exc
    try:
        parsed = json.loads(body)
    except json.JSONDecodeError as exc:
        raise OsvError(f'JSON inválido de {url}: {exc}') from exc
    if not isinstance(parsed, dict):
        raise OsvError(f'respuesta no-objeto de {url}')
    return parsed


def query_batch(
    packages: list[dict],
    batch_size: int = 100,
    endpoint: str = OSV_API,
    timeout: float = 30.0,
) -> list[dict]:
    """Consulta `/v1/querybatch` en lotes; exige resultados alineados."""
    queries = build_queries(packages)
    results: list[dict] = []
    for batch in chunked(queries, batch_size):
        payload = http_json(f'{endpoint.rstrip("/")}/v1/querybatch', {'queries': batch}, timeout)
        batch_results = payload.get('results')
        if not isinstance(batch_results, list) or len(batch_results) != len(batch):
            raise OsvError(
                f'resultados OSV desalineados: {len(batch_results or [])} != {len(batch)}'
            )
        results.extend(batch_results)
    return results


def collect_hits(packages: list[dict], results: list[dict]) -> dict[str, list[str]]:
    if len(packages) != len(results):
        raise OsvError('paquetes y resultados OSV con tamaño distinto')
    hits: dict[str, list[str]] = {}
    for pkg, result in zip(packages, results):
        vulns = result.get('vulns') or []
        ids = sorted(
            {
                str(v.get('id'))
                for v in vulns
                if isinstance(v, dict) and v.get('id')
            }
        )
        if ids:
            hits[pkg['id']] = ids
    return hits


def fetch_details(
    ids: list[str],
    endpoint: str = OSV_API,
    timeout: float = 30.0,
    workers: int = 8,
) -> tuple[dict[str, dict], list[dict]]:
    """Descarga `/v1/vulns/<id>`; devuelve (detalles, errores) sin ocultar fallos."""
    details: dict[str, dict] = {}
    errors: list[dict] = []

    def fetch_one(vuln_id: str) -> dict:
        return http_json(f'{endpoint.rstrip("/")}/v1/vulns/{vuln_id}', None, timeout)

    with ThreadPoolExecutor(max_workers=max(1, workers)) as pool:
        futures = {pool.submit(fetch_one, vuln_id): vuln_id for vuln_id in ids}
        for future, vuln_id in futures.items():
            try:
                details[vuln_id] = future.result()
            except OsvError as exc:
                errors.append({'id': vuln_id, 'error': str(exc)})
    return details, errors


def load_local_rustsec(path: Path | None) -> dict[str, str]:
    """Mapa advisory_id → tipo informativo local (unsound/unmaintained/...)."""
    if path is None or not path.is_file():
        return {}
    entries = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(entries, list):
        return {}
    mapping: dict[str, str] = {}
    for entry in entries:
        if isinstance(entry, dict) and entry.get('advisory_id'):
            informational = entry.get('informational')
            if isinstance(informational, str) and informational:
                mapping[str(entry['advisory_id'])] = informational
    return mapping


def _alias_components(all_ids: set[str], details: dict[str, dict]) -> list[set[str]]:
    adjacency: dict[str, set[str]] = {vuln_id: set() for vuln_id in all_ids}
    for vuln_id in list(all_ids):
        detail = details.get(vuln_id) or {}
        for alias in detail.get('aliases') or []:
            alias = str(alias)
            adjacency.setdefault(vuln_id, set()).add(alias)
            adjacency.setdefault(alias, set()).add(vuln_id)
    seen: set[str] = set()
    components: list[set[str]] = []
    for node in sorted(adjacency):
        if node in seen:
            continue
        stack = [node]
        comp: set[str] = set()
        while stack:
            current = stack.pop()
            if current in seen:
                continue
            seen.add(current)
            comp.add(current)
            stack.extend(adjacency.get(current, ()))
        components.append(comp)
    return components


def _informational_kind(ids: set[str], details: dict[str, dict], local: dict[str, str]) -> str | None:
    kinds: set[str] = set()
    for vuln_id in ids:
        if local.get(vuln_id):
            kinds.add(local[vuln_id])
        detail = details.get(vuln_id) or {}
        database_specific = detail.get('database_specific') or {}
        info = database_specific.get('informational')
        if isinstance(info, str) and info:
            kinds.add(info)
        summary = str(detail.get('summary') or '').lower()
        if 'unmaintained' in summary:
            kinds.add('unmaintained')
        if 'unsound' in summary:
            kinds.add('unsound')
    if not kinds:
        return None
    for preferred in ('unsound', 'unmaintained'):
        if preferred in kinds:
            return preferred
    return sorted(kinds)[0]


def build_findings(
    hits: dict[str, list[str]],
    details: dict[str, dict],
    local_rustsec: dict[str, str] | None = None,
) -> dict:
    """Agrupa por alias, clasifica y compara con RustSec local (función pura)."""
    local = local_rustsec or {}
    raw_ids: set[str] = set()
    packages_by_id: dict[str, set[str]] = {}
    for pkg_id, vuln_ids in hits.items():
        for vuln_id in vuln_ids:
            raw_ids.add(vuln_id)
            packages_by_id.setdefault(vuln_id, set()).add(pkg_id)

    findings: list[dict] = []
    for component in _alias_components(raw_ids, details):
        members = component & raw_ids
        canonical_candidates = sorted(members)
        canonical = next(
            (cid for cid in canonical_candidates if cid.startswith('RUSTSEC-')),
            canonical_candidates[0] if canonical_candidates else sorted(component)[0],
        )
        packages: set[str] = set()
        summaries: set[str] = set()
        severities: set[str] = set()
        withdrawn_flags: list[bool] = []
        for member in component:
            packages.update(packages_by_id.get(member, ()))
            detail = details.get(member)
            if detail is None:
                continue
            summaries.add(str(detail.get('summary') or ''))
            withdrawn_flags.append(bool(detail.get('withdrawn')))
            database_specific = detail.get('database_specific') or {}
            if database_specific.get('severity'):
                severities.add(str(database_specific['severity']))
            for severity in detail.get('severity') or []:
                if isinstance(severity, dict):
                    score = severity.get('score') or severity.get('type')
                    if score:
                        severities.add(str(score))
        withdrawn = bool(withdrawn_flags) and all(withdrawn_flags)
        info = _informational_kind(component, details, local)
        findings.append(
            {
                'canonical_id': canonical,
                'ids': sorted(component),
                'packages': sorted(packages),
                'kind': 'informational' if info else 'vulnerability',
                'informational': info,
                'summaries': sorted(s for s in summaries if s),
                'severity': sorted(severities),
                'withdrawn': withdrawn,
            }
        )
    findings.sort(
        key=lambda f: (
            f['kind'] != 'vulnerability',
            f['withdrawn'],
            f['canonical_id'],
        )
    )
    active = [f for f in findings if not f['withdrawn']]
    vulnerabilities = [f for f in active if f['kind'] == 'vulnerability']
    informational = [f for f in active if f['kind'] == 'informational']
    local_ids = set(local)
    matched = [
        f['canonical_id']
        for f in findings
        if any(vuln_id in local_ids for vuln_id in f['ids'])
    ]
    osv_only = [
        f['canonical_id']
        for f in findings
        if not any(vuln_id in local_ids for vuln_id in f['ids'])
    ]
    represented = {vuln_id for f in findings for vuln_id in f['ids']}
    rustsec_only = sorted(local_ids - represented)
    return {
        'raw_ids': len(raw_ids),
        'groups': len(findings),
        'active_groups': len(active),
        'vulnerabilities': len(vulnerabilities),
        'informational': len(informational),
        'withdrawn': len(findings) - len(active),
        'vulnerability_ids': [f['canonical_id'] for f in vulnerabilities],
        'informational_ids': [f['canonical_id'] for f in informational],
        'rustsec_local_ids': len(local_ids),
        'rustsec_matched_groups': sorted(matched),
        'osv_only_groups': sorted(osv_only),
        'rustsec_only_ids': rustsec_only,
        'findings': findings,
    }


def summarize_text(summary: dict, packages: int, skipped: int) -> str:
    lines = [
        'Auditoría OSV.dev de dependencias Cargo',
        f'Paquetes: {packages} crates.io auditados; {skipped} omitidos (no crates.io/sin versión)',
        f'Advisory IDs crudos: {summary["raw_ids"]}; grupos por alias: {summary["groups"]} '
        f'(activos={summary["active_groups"]}, retirados={summary["withdrawn"]})',
        f'Vulnerabilidades activas: {summary["vulnerabilities"]}; informativos activos: {summary["informational"]}',
        f'RustSec local: {summary["rustsec_local_ids"]} ids; grupos coincidentes: {len(summary["rustsec_matched_groups"])}; '
        f'grupos solo-OSV: {summary["osv_only_groups"]}; ids solo-RustSec: {summary["rustsec_only_ids"]}',
    ]
    if summary['vulnerability_ids']:
        lines.append('Vulnerabilidades: ' + ', '.join(summary['vulnerability_ids']))
    if summary['informational_ids']:
        lines.append('Informativos: ' + ', '.join(summary['informational_ids']))
    return '\n'.join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--metadata', default=DEFAULT_METADATA)
    parser.add_argument('--rustsec-advisories', default=DEFAULT_RUSTSEC)
    parser.add_argument('--json-out', default=DEFAULT_OUT)
    parser.add_argument('--endpoint', default=OSV_API)
    parser.add_argument('--batch-size', type=int, default=100)
    parser.add_argument('--timeout', type=float, default=30.0)
    parser.add_argument('--workers', type=int, default=8)
    parser.add_argument('--no-write', action='store_true')
    args = parser.parse_args(argv)

    try:
        packages, skipped = load_packages(Path(args.metadata))
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        emit(f'ERROR: no se pudo cargar metadata: {exc}')
        return 2
    if not packages:
        emit('ERROR: sin paquetes crates.io que auditar')
        return 2

    payload: dict = {
        'tool': 'osv_audit',
        'endpoint': args.endpoint,
        'generated_at': datetime.now(timezone.utc).isoformat(),
        'packages_crates_io': len(packages),
        'skipped_packages': skipped,
        'complete': False,
    }
    try:
        results = query_batch(packages, args.batch_size, args.endpoint, args.timeout)
        hits = collect_hits(packages, results)
        details, detail_errors = fetch_details(
            sorted({vuln_id for ids in hits.values() for vuln_id in ids}),
            args.endpoint,
            args.timeout,
            args.workers,
        )
    except OsvError as exc:
        emit(f'ERROR: auditoría OSV incompleta: {exc}')
        payload['error'] = str(exc)
        if not args.no_write:
            Path(args.json_out).write_text(
                json.dumps(payload, indent=2, ensure_ascii=False) + '\n', encoding='utf-8'
            )
        return 2

    local = load_local_rustsec(Path(args.rustsec_advisories) if args.rustsec_advisories else None)
    summary = build_findings(hits, details, local)
    complete = not detail_errors
    payload.update(summary)
    payload['complete'] = complete
    payload['detail_errors'] = detail_errors
    if not args.no_write:
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + '\n', encoding='utf-8'
        )
    emit(summarize_text(summary, len(packages), skipped))
    if detail_errors:
        emit(f'INCOMPLETA: {len(detail_errors)} detalles OSV no obtenidos: {detail_errors[:3]}')
        return 2
    if summary['vulnerabilities']:
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
