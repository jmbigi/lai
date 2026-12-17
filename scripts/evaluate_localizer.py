#!/usr/bin/env python3
"""Evaluación offline del localizador BM25 de lai (REQ-055; Reglas 12, 17, 18).

Mide, sobre instancias SWE-bench con repositorio local extraído de su imagen,
si `lai locate --json` coloca algún archivo del parche gold en el top-k.
No usa red ni modelo: solo el binario de lai y el repositorio base.

Métricas por instancia (nivel archivo):
- `rank`: posición 1-based del primer archivo gold en el ranking (None si no
  aparece en top-k).
- `hit@k`: 1 si `rank <= k` (alguna ruta gold aparece en el top-k).
- `rr`: 1/rank o 0 si no hay acierto.

Agregado: `recall@1/3/5` (media de hit@k), `MRR` (media de rr), IC95 de
Wilson para `hit@5`. Con n < 30 el resultado es PRELIMINAR (Regla 12).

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
    gold = gold_files_from_patch(instance.get('patch', ''))
    payload = localize(lai_cmd, repo, instance.get('problem_statement', ''), limit)
    candidates = [item.get('path', '') for item in payload.get('files', [])]
    rank = rank_of_first_gold(candidates, gold) if gold else None
    return {
        'instance_id': instance['instance_id'],
        'gold_files': gold,
        'rank': rank,
        'hit@1': rank is not None and rank <= TOP_1,
        'hit@3': rank is not None and rank <= TOP_3,
        'hit@5': rank is not None and rank <= TOP_5,
        'rr': 0.0 if rank is None else 1.0 / rank,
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
        return {'n': 0, 'preliminary': True, 'metrics': {}, 'wilson_hit@5': [0.0, 0.0]}
    hit1 = sum(1 for r in valid if r['hit@1'])
    hit3 = sum(1 for r in valid if r['hit@3'])
    hit5 = sum(1 for r in valid if r['hit@5'])
    mrr = sum(r['rr'] for r in valid) / n
    return {
        'n': n,
        'preliminary': n < MIN_N_FOR_CLAIM,
        'metrics': {
            'hit@1': hit1 / n,
            'hit@3': hit3 / n,
            'hit@5': hit5 / n,
            'mrr': mrr,
            'counts': {'hit@1': hit1, 'hit@3': hit3, 'hit@5': hit5},
        },
        'wilson_hit@5': list(wilson_interval(hit5, n)),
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
        lines.extend(
            [
                f'hit@1 = {metrics["hit@1"]:.3f} ({counts["hit@1"]}/{summary["n"]})',
                f'hit@3 = {metrics["hit@3"]:.3f} ({counts["hit@3"]}/{summary["n"]})',
                f'hit@5 = {metrics["hit@5"]:.3f} ({counts["hit@5"]}/{summary["n"]})'
                f'  IC95 Wilson [{low:.3f}, {high:.3f}]',
                f'MRR   = {metrics["mrr"]:.3f}',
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
            f'hit@5={int(record["hit@5"])} gold={record["gold_files"]} '
            f'top={record["top"][:TOP_3]}'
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
