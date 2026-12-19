#!/usr/bin/env python3
"""Evaluación offline del localizador BM25 de lai (REQ-055; Reglas 12, 17, 18).

Mide, sobre instancias SWE-bench con repositorio local extraído de su imagen,
si `lai locate --json` coloca algún archivo del parche gold en el top-k, y a
nivel de línea/hunk:
- `rank`: posición 1-based del primer archivo gold en el ranking (None si no
  aparece en top-k).
- `hit@k`: 1 si `rank <= k` (alguna ruta gold aparece en el top-k).
- `rr`: 1/rank o 0 si no hay acierto.
- `line_hit@1` / `line_hit@5`: alguna línea candidata (del primer archivo / de
  los top-k) coincide con una línea nueva gold (`+` del patch).
- `hunk_hit@5`: alguna línea candidata cae dentro de un hunk gold del archivo.
- `line_recall`: líneas gold cubiertas / total de líneas nuevas gold.

Agregado: `hit@1/3/5`, `MRR`, `line_hit@1/5`, `hunk_hit@5`, `line_recall`,
e IC95 de Wilson para `hit@5` y `line_hit@5`. Con n < 30 es PRELIMINAR
(Regla 12). No usa red ni modelo: solo el binario de lai y el repo base.

Uso:
    python scripts/evaluate_localizer.py --repos-dir <dir> --json-out out.json
"""

from __future__ import annotations

import argparse
import json
import math
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

MIN_N_FOR_CLAIM = 30
TOP_1 = 1
TOP_3 = 3
TOP_5 = 5
_GOLD_HEADER = re.compile(r'^diff --git a/(.+?) b/(.+)$', re.MULTILINE)
_HUNK_HEADER = re.compile(r'^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@')


class LocalizerError(RuntimeError):
    """Fallo al ejecutar o interpretar `lai locate`."""

    def __init__(self, detail: str, rc: int | None = None) -> None:
        prefix = (
            f'lai locate falló (rc={rc})' if rc is not None else 'salida JSON inválida de lai locate'
        )
        super().__init__(f'{prefix}: {detail}')


def emit(text: str) -> None:
    """Salida estándar del script (interfaz CLI)."""
    sys.stdout.write(text + '\n')


def wilson_interval(
    successes: int, total: int, z: float = 1.959963984540054
) -> tuple[float, float]:
    """IC de Wilson para una proporción (Wilson, 1927). Devuelve (0, 0) si n=0."""
    if total <= 0:
        return (0.0, 0.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    margin = (z / denom) * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total))
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def gold_files_from_patch(patch: str) -> list[str]:
    """Rutas b/ de las cabeceras `diff --git` del parche gold, normalizadas."""
    files: list[str] = []
    for match in _GOLD_HEADER.finditer(patch or ''):
        path = match.group(2).strip().replace('\\', '/')
        if path and path != '/dev/null' and path not in files:
            files.append(path)
    return files


def parse_gold_lines_from_patch(
    patch: str,
) -> tuple[dict[str, list[int]], dict[str, list[tuple[int, int]]]]:
    """Extrae líneas nuevas cambiadas (`+`) y rangos de hunk por archivo del patch.

    Devuelve `(lineas_por_archivo, hunks_por_archivo)`. Los hunks sin líneas
    añadidas (borrado puro) usan su punto/rango nuevo como gold; los rangos de
    hunk son `(inicio, fin)` 1-based en el archivo nuevo.
    """
    changed: dict[str, set[int]] = {}
    hunks: dict[str, list[tuple[int, int]]] = {}
    current: str | None = None
    new_line = 0
    for raw in (patch or '').splitlines():
        header = _GOLD_HEADER.match(raw)
        if header:
            current = header.group(2).strip().replace('\\', '/')
            changed.setdefault(current, set())
            hunks.setdefault(current, [])
            continue
        hunk = _HUNK_HEADER.match(raw)
        if hunk and current is not None:
            start = int(hunk.group(1))
            count = int(hunk.group(2)) if hunk.group(2) is not None else 1
            end = start + max(count - 1, 0)
            hunks.setdefault(current, []).append((max(1, start), max(1, end)))
            new_line = start
            continue
        if current is None or raw.startswith('+++ ') or raw.startswith('--- '):
            continue
        if raw.startswith('+'):
            changed.setdefault(current, set()).add(new_line)
            new_line += 1
        elif raw.startswith('-'):
            continue
        elif raw.startswith(' '):
            new_line += 1
    for path, ranges in hunks.items():
        if not changed.get(path) and ranges:
            expanded: set[int] = set()
            for start, end in ranges:
                expanded.update(range(start, end + 1))
            changed[path] = expanded
    return (
        {path: sorted(lines) for path, lines in changed.items()},
        {path: list(ranges) for path, ranges in hunks.items()},
    )


def rank_of_first_gold(candidates: list[str], gold: list[str]) -> int | None:
    """Posición 1-based del primer candidato que está en `gold`."""
    gold_set = {g.replace('\\', '/') for g in gold}
    for index, candidate in enumerate(candidates, start=1):
        if candidate.replace('\\', '/') in gold_set:
            return index
    return None


def localize(lai_cmd: list[str], repo: Path, query: str, limit: int = 5) -> dict:
    """Ejecuta `lai locate --json` sobre `repo` y devuelve el JSON parseado."""
    with tempfile.NamedTemporaryFile('w', encoding='utf-8', suffix='.txt', delete=False) as handle:
        handle.write(query)
        query_path = Path(handle.name)
    try:
        cmd = [
            *lai_cmd,
            'locate',
            '--query-file',
            str(query_path),
            '--root',
            str(repo),
            '--limit',
            str(limit),
            '--json',
        ]
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            encoding='utf-8',
            errors='replace',
            check=False,
        )
    finally:
        query_path.unlink(missing_ok=True)
    if proc.returncode != 0:
        raise LocalizerError(proc.stderr.strip()[:500], rc=proc.returncode)
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise LocalizerError(str(exc)) from exc


def evaluate_instance(lai_cmd: list[str], instance: dict, repo: Path, limit: int = 5) -> dict:
    """Evalúa una instancia y devuelve su registro (sin agregados)."""
    patch = instance.get('patch', '')
    gold = gold_files_from_patch(patch)
    gold_lines_map, gold_hunks = parse_gold_lines_from_patch(patch)
    payload = localize(lai_cmd, repo, instance.get('problem_statement', ''), limit)
    files = payload.get('files', [])
    candidates = [item.get('path', '') for item in files]
    rank = rank_of_first_gold(candidates, gold) if gold else None

    candidate_lines: dict[str, set[int]] = {}
    for item in files:
        path = str(item.get('path', '')).replace('\\', '/')
        lines: set[int] = set()
        for entry in item.get('lines') or []:
            if isinstance(entry, dict) and isinstance(entry.get('line'), int):
                lines.add(int(entry['line']))
        candidate_lines.setdefault(path, set()).update(lines)

    gold_pairs = {
        (path, line) for path, lines in gold_lines_map.items() for line in lines
    }
    matched_pairs = gold_pairs & {
        (path, line) for path, lines in candidate_lines.items() for line in lines
    }
    total_gold = len(gold_pairs)
    first_path = str(candidates[0]).replace('\\', '/') if candidates else ''
    first_pairs = {(first_path, line) for line in candidate_lines.get(first_path, set())} & gold_pairs
    hunk_hit = any(
        start <= line <= end
        for path, ranges in gold_hunks.items()
        for start, end in ranges
        for line in candidate_lines.get(path, set())
    )
    return {
        'instance_id': instance['instance_id'],
        'gold_files': gold,
        'rank': rank,
        'hit@1': rank is not None and rank <= TOP_1,
        'hit@3': rank is not None and rank <= TOP_3,
        'hit@5': rank is not None and rank <= TOP_5,
        'rr': 0.0 if rank is None else 1.0 / rank,
        'gold_lines_count': total_gold,
        'candidate_lines_count': sum(len(v) for v in candidate_lines.values()),
        'matched_lines': len(matched_pairs),
        'line_hit@1': bool(first_pairs),
        'line_hit@5': bool(matched_pairs),
        'hunk_hit@5': hunk_hit,
        'line_recall': (len(matched_pairs) / total_gold) if total_gold else 0.0,
        'top': candidates,
        'indexed_files': payload.get('indexed_files'),
        'complete': payload.get('complete'),
        'error': None,
    }


def aggregate(records: list[dict]) -> dict:
    """Agrega los registros evaluados (ignora registros con `error`)."""
    valid = [r for r in records if not r.get('error')]
    n = len(valid)
    if n == 0:
        return {
            'n': 0,
            'preliminary': True,
            'metrics': {},
            'wilson_hit@5': [0.0, 0.0],
            'wilson_line_hit@5': [0.0, 0.0],
        }
    hit1 = sum(1 for r in valid if r['hit@1'])
    hit3 = sum(1 for r in valid if r['hit@3'])
    hit5 = sum(1 for r in valid if r['hit@5'])
    mrr = sum(r['rr'] for r in valid) / n
    line_hit1 = sum(1 for r in valid if r.get('line_hit@1'))
    line_hit5 = sum(1 for r in valid if r.get('line_hit@5'))
    hunk_hit5 = sum(1 for r in valid if r.get('hunk_hit@5'))
    line_recall = sum(float(r.get('line_recall', 0.0)) for r in valid) / n
    return {
        'n': n,
        'preliminary': n < MIN_N_FOR_CLAIM,
        'metrics': {
            'hit@1': hit1 / n,
            'hit@3': hit3 / n,
            'hit@5': hit5 / n,
            'mrr': mrr,
            'line_hit@1': line_hit1 / n,
            'line_hit@5': line_hit5 / n,
            'hunk_hit@5': hunk_hit5 / n,
            'line_recall': line_recall,
            'counts': {
                'hit@1': hit1,
                'hit@3': hit3,
                'hit@5': hit5,
                'line_hit@1': line_hit1,
                'line_hit@5': line_hit5,
                'hunk_hit@5': hunk_hit5,
            },
        },
        'wilson_hit@5': list(wilson_interval(hit5, n)),
        'wilson_line_hit@5': list(wilson_interval(line_hit5, n)),
    }


def load_instances(path: Path, ids: set[str] | None) -> list[dict]:
    instances: list[dict] = []
    for raw in path.read_text(encoding='utf-8').splitlines():
        line = raw.strip()
        if not line:
            continue
        row = json.loads(line)
        if ids is None or row.get('instance_id') in ids:
            instances.append(row)
    return instances


def format_report(records: list[dict], summary: dict) -> str:
    lines = [
        'Evaluación offline del localizador BM25',
        f'Instancias evaluadas: {summary["n"]}'
        + (' (PRELIMINAR: n<30, Regla 12)' if summary['preliminary'] else ''),
    ]
    metrics = summary.get('metrics') or {}
    if metrics:
        counts = metrics['counts']
        low, high = summary['wilson_hit@5']
        l_low, l_high = summary.get('wilson_line_hit@5', [0.0, 0.0])
        lines.extend(
            [
                f'hit@1 = {metrics["hit@1"]:.3f} ({counts["hit@1"]}/{summary["n"]})',
                f'hit@3 = {metrics["hit@3"]:.3f} ({counts["hit@3"]}/{summary["n"]})',
                f'hit@5 = {metrics["hit@5"]:.3f} ({counts["hit@5"]}/{summary["n"]})'
                f'  IC95 Wilson [{low:.3f}, {high:.3f}]',
                f'MRR   = {metrics["mrr"]:.3f}',
                f'line_hit@1 = {metrics.get("line_hit@1", 0.0):.3f}'
                f' ({counts.get("line_hit@1", 0)}/{summary["n"]})',
                f'line_hit@5 = {metrics.get("line_hit@5", 0.0):.3f}'
                f' ({counts.get("line_hit@5", 0)}/{summary["n"]})'
                f'  IC95 Wilson [{l_low:.3f}, {l_high:.3f}]',
                f'hunk_hit@5 = {metrics.get("hunk_hit@5", 0.0):.3f}'
                f' ({counts.get("hunk_hit@5", 0)}/{summary["n"]})',
                f'line_recall = {metrics.get("line_recall", 0.0):.3f}',
            ]
        )
    lines.append('Por instancia:')
    for record in records:
        if record.get('error'):
            lines.append(f'  {record["instance_id"]}: ERROR {record["error"]}')
            continue
        rank = record['rank'] if record['rank'] is not None else '-'
        lines.append(
            f'  {record["instance_id"]}: rank={rank} '
            f'hit@1={int(record["hit@1"])} hit@3={int(record["hit@3"])} '
            f'hit@5={int(record["hit@5"])} '
            f'line_hit@5={int(record.get("line_hit@5", False))} '
            f'hunk_hit@5={int(record.get("hunk_hit@5", False))} '
            f'gold={record["gold_files"]} top={record["top"][:TOP_3]}'
        )
    return '\n'.join(lines)


def split_lai_command(text: str) -> list[str]:
    """Divide `--lai` en argv respetando comillas de rutas (Windows/Unix)."""
    if sys.platform == 'win32':
        return [token.strip('"') for token in shlex.split(text, posix=False)]
    return shlex.split(text)


def default_lai() -> str:
    root = Path(__file__).resolve().parent.parent
    for rel in (
        'lai_rust/target/debug/lai.exe',
        'lai_rust/target/release/lai.exe',
        'lai_rust/target/debug/lai',
        'lai_rust/target/release/lai',
    ):
        candidate = root / rel
        if candidate.is_file():
            return str(candidate)
    return 'lai'


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        '--instances',
        default='swebench/data/instances.jsonl',
        help='JSONL de instancias SWE-bench (default: swebench/data/instances.jsonl)',
    )
    parser.add_argument(
        '--repos-dir',
        required=True,
        help='Directorio con un subdirectorio <instance_id> por repositorio base',
    )
    parser.add_argument(
        '--lai',
        default=default_lai(),
        help='Binario o comando de lai (p. ej. "python fake_lai.py")',
    )
    parser.add_argument('--limit', type=int, default=5)
    parser.add_argument('--ids', nargs='*', help='Restringe a estos instance_id')
    parser.add_argument('--json-out', help='Escribe registros y resumen en JSON')
    args = parser.parse_args(argv)

    instances = load_instances(Path(args.instances), set(args.ids) if args.ids else None)
    repos_dir = Path(args.repos_dir)
    lai_cmd = split_lai_command(args.lai)
    records: list[dict] = []
    skipped: list[str] = []
    for instance in instances:
        repo = repos_dir / instance['instance_id']
        if not repo.is_dir():
            skipped.append(instance['instance_id'])
            continue
        if not gold_files_from_patch(instance.get('patch', '')):
            skipped.append(instance['instance_id'])
            continue
        try:
            records.append(evaluate_instance(lai_cmd, instance, repo, args.limit))
        except LocalizerError as exc:
            records.append(
                {
                    'instance_id': instance['instance_id'],
                    'error': str(exc),
                    'gold_files': gold_files_from_patch(instance.get('patch', '')),
                    'rank': None,
                    'hit@1': False,
                    'hit@3': False,
                    'hit@5': False,
                    'rr': 0.0,
                    'gold_lines_count': 0,
                    'candidate_lines_count': 0,
                    'matched_lines': 0,
                    'line_hit@1': False,
                    'line_hit@5': False,
                    'hunk_hit@5': False,
                    'line_recall': 0.0,
                    'top': [],
                }
            )
    summary = aggregate(records)
    emit(format_report(records, summary))
    if skipped:
        emit(f'Omitidas sin repositorio/gold local: {len(skipped)}')
    if args.json_out:
        payload = {'summary': summary, 'records': records, 'skipped': skipped}
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + '\n', encoding='utf-8'
        )
    errors = [r for r in records if r.get('error')]
    return 1 if errors else 0


if __name__ == '__main__':
    sys.exit(main())
