#!/usr/bin/env python3
"""Batería multi-tarea de tokens de prompt: compacto nativo vs extenso (Regla 14).

Mide, sobre las tareas reales de `experiments/agentic_ab/tasks_v1.json` (n=32)
y con el tokenizador real del modelo local (tokenizers), los tokens fijos de:

- **Nativo compacto**: `build_native_agent_prompt` + JSON de esquemas que viaja
  en el campo `tools` del API.
- **Texto extenso** (`--no-native-tools`): `build_text_agent_prompt` más la
  inyección de catálogo de `chat_with_text_tools_max_tokens` si el prompt no
  contiene ya `Available tools:` (sin campo `tools`).

Definición de conteo: `Tokenizer.encode(text, add_special_tokens=False)` por
componente (system, tools JSON o catálogo embebido, y texto de la tarea); no
incluye el overhead fijo de la plantilla de chat. No ejecuta modelo (la calidad
de tarea no se mide aquí; lane GPU compartido).

Uso:
    python scripts/evaluate_prompt_tokens.py --json-out out.json
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
from pathlib import Path
from typing import Callable

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_TASKS = REPO_ROOT / 'experiments' / 'agentic_ab' / 'tasks_v1.json'
PROFILES = ('full', 'lazy', 'bash')
REQUIRED_SURFACE_KEYS = (
    'task_id',
    'task',
    'profile',
    'bug_task',
    'native_system',
    'native_tools_json',
    'extended_system_effective',
)

DEFINITION = (
    'tokens por componente con tokenizer real (add_special_tokens=False): '
    'nativo = system compacto + JSON de native_tools_schemas; '
    'extenso = system texto efectivo (con catálogo inyectado si falta Available tools:); '
    'total por tarea = fijos + tokens de la tarea; sin overhead de plantilla de chat'
)


def emit(text: str) -> None:
    sys.stdout.write(text + '\n')


def wilson_interval(
    successes: int, total: int, z: float = 1.959963984540054
) -> tuple[float, float]:
    if total <= 0:
        return (0.0, 0.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    margin = (z / denom) * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total))
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def default_tokenizer_path() -> Path:
    env = os.environ.get('LAI_TOKENIZER_JSON')
    if env:
        return Path(env)
    home = Path.home()
    candidates = [
        home / 'models' / 'hf' / 'Qwen2.5-0.5B-Instruct' / 'tokenizer.json',
        home / '.cache' / 'huggingface' / 'hub' / 'models--Qwen--Qwen2.5-0.5B-Instruct',
        REPO_ROOT / 'models' / 'tokenizer.json',
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    return candidates[0]


def load_surfaces(path: Path | None, tasks: Path) -> list[dict]:
    """Carga superficies volcadas o las genera con el ejemplo Rust real."""
    if path is not None:
        raw = path.read_text(encoding='utf-8')
    else:
        cmd = [
            'cargo',
            'run',
            '--quiet',
            '--manifest-path',
            str(REPO_ROOT / 'lai_rust' / 'Cargo.toml'),
            '--example',
            'prompt_surfaces',
            '--',
            str(tasks),
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
        if proc.returncode != 0:
            raise RuntimeError(
                f'prompt_surfaces falló (rc={proc.returncode}): {proc.stderr.strip()[:500]}'
            )
        raw = proc.stdout
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise ValueError(f'JSON de superficies inválido: {exc}') from exc
    if not isinstance(data, list) or not data:
        raise ValueError('la lista de superficies está vacía o no es una lista')
    return data


def tokenize_records(records: list[dict], count: Callable[[str], int]) -> list[dict]:
    """Convierte superficies en registros con conteos reales de tokens."""
    out: list[dict] = []
    seen: set[tuple[str, str]] = set()
    for index, record in enumerate(records):
        missing = [key for key in REQUIRED_SURFACE_KEYS if key not in record]
        if missing:
            raise ValueError(f'registro {index} sin campos: {missing}')
        key = (str(record['profile']), str(record['task_id']))
        if key in seen:
            raise ValueError(f'registro duplicado: {key}')
        seen.add(key)
        native_system_tokens = int(count(str(record['native_system'])))
        native_tools_tokens = int(count(str(record['native_tools_json'])))
        extended_tokens = int(count(str(record['extended_system_effective'])))
        task_tokens = int(count(str(record['task'])))
        if min(native_system_tokens, native_tools_tokens, extended_tokens, task_tokens) < 0:
            raise ValueError(f'conteo negativo en registro {index}')
        native_tokens = native_system_tokens + native_tools_tokens
        native_total = native_tokens + task_tokens
        extended_total = extended_tokens + task_tokens
        savings = extended_total - native_total
        ratio = (savings / extended_total) if extended_total > 0 else 0.0
        out.append(
            {
                'task_id': str(record['task_id']),
                'kind': str(record.get('kind', '')),
                'profile': str(record['profile']),
                'bug_task': bool(record['bug_task']),
                'native_system_tokens': native_system_tokens,
                'native_tools_tokens': native_tools_tokens,
                'native_tokens': native_tokens,
                'extended_tokens': extended_tokens,
                'task_tokens': task_tokens,
                'native_total': native_total,
                'extended_total': extended_total,
                'savings_tokens': savings,
                'savings_ratio': ratio,
            }
        )
    return out


def summarize(records: list[dict]) -> dict:
    """Agrega por perfil: medias, rango de ahorro y proporción más barato + IC."""
    if not records:
        return {'n': 0, 'profiles': {}}
    profiles: dict[str, dict] = {}
    names = [p for p in PROFILES if any(r['profile'] == p for r in records)]
    for name in sorted({r['profile'] for r in records} - set(names)):
        names.append(name)
    for profile in names:
        subset = [r for r in records if r['profile'] == profile]
        n = len(subset)
        cheaper = sum(1 for r in subset if r['savings_tokens'] > 0)
        equal = sum(1 for r in subset if r['savings_tokens'] == 0)
        low, high = wilson_interval(cheaper, n)
        ratios = [r['savings_ratio'] for r in subset]
        savings = [r['savings_tokens'] for r in subset]
        profiles[profile] = {
            'n': n,
            'bug_tasks': sum(1 for r in subset if r['bug_task']),
            'native_mean': sum(r['native_total'] for r in subset) / n,
            'extended_mean': sum(r['extended_total'] for r in subset) / n,
            'savings_tokens_mean': sum(savings) / n,
            'savings_ratio_mean': sum(ratios) / n,
            'savings_ratio_min': min(ratios),
            'savings_ratio_max': max(ratios),
            'savings_ratio_median': sorted(ratios)[n // 2] if n % 2 else (sorted(ratios)[n // 2 - 1] + sorted(ratios)[n // 2]) / 2,
            'native_cheaper': cheaper,
            'equal': equal,
            'native_cheaper_fraction': cheaper / n,
            'wilson_native_cheaper': [low, high],
            'total_native': sum(r['native_total'] for r in subset),
            'total_extended': sum(r['extended_total'] for r in subset),
        }
    return {
        'n': len(records),
        'profiles': profiles,
        'bug_tasks': sum(1 for r in records if r['bug_task']),
    }


def format_report(summary: dict, tokenizer: str, tasks: str, surfaces_source: str) -> str:
    lines = [
        'Batería de tokens de prompt: compacto nativo vs extenso (Regla 14)',
        f'Tareas: {tasks} (n={summary["n"]} registros perfil×tarea)',
        f'Tokenizador real: {tokenizer}',
        f'Superficies: {surfaces_source}',
        f'Definición: {DEFINITION}',
    ]
    if not summary['profiles']:
        lines.append('Sin registros.')
        return '\n'.join(lines)
    for profile, s in summary['profiles'].items():
        low, high = s['wilson_native_cheaper']
        lines.append(
            f'Perfil {profile}: n={s["n"]} nativo_medio={s["native_mean"]:.1f} '
            f'extenso_medio={s["extended_mean"]:.1f} '
            f'ahorro_medio={s["savings_tokens_mean"]:.1f} tokens '
            f'({s["savings_ratio_mean"] * 100:.1f}%, mediana {s["savings_ratio_median"] * 100:.1f}%, '
            f'rango {s["savings_ratio_min"] * 100:.1f}%..{s["savings_ratio_max"] * 100:.1f}%) '
            f'nativo_mas_barato={s["native_cheaper"]}/{s["n"]} '
            f'IC95[{low:.3f},{high:.3f}] iguales={s["equal"]} bug_tasks={s["bug_tasks"]}'
        )
    return '\n'.join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tasks', default=str(DEFAULT_TASKS))
    parser.add_argument('--tokenizer', default=str(default_tokenizer_path()))
    parser.add_argument('--surfaces-json', help='JSON de superficies ya volcado (opcional)')
    parser.add_argument('--json-out', help='Escribe registros y resumen en JSON')
    args = parser.parse_args(argv)

    tasks_path = Path(args.tasks)
    tokenizer_path = Path(args.tokenizer)
    if not tokenizer_path.is_file():
        emit(f'ERROR: tokenizador no encontrado: {tokenizer_path}')
        return 2
    surfaces_path = Path(args.surfaces_json) if args.surfaces_json else None
    if surfaces_path is not None and not surfaces_path.is_file():
        emit(f'ERROR: superficies no encontradas: {surfaces_path}')
        return 2
    try:
        surfaces = load_surfaces(surfaces_path, tasks_path)
    except (RuntimeError, ValueError) as exc:
        emit(f'ERROR: {exc}')
        return 2

    try:
        from tokenizers import Tokenizer
    except ImportError as exc:
        emit(f'ERROR: falta la librería tokenizers: {exc}')
        return 2
    tk = Tokenizer.from_file(str(tokenizer_path))

    def count(text: str) -> int:
        return len(tk.encode(text, add_special_tokens=False).ids)

    try:
        records = tokenize_records(surfaces, count)
    except ValueError as exc:
        emit(f'ERROR: {exc}')
        return 2
    summary = summarize(records)
    source = str(surfaces_path) if surfaces_path else 'ejemplo Rust prompt_surfaces'
    emit(format_report(summary, str(tokenizer_path), str(tasks_path), source))
    if args.json_out:
        payload = {
            'definition': DEFINITION,
            'tokenizer': str(tokenizer_path),
            'tasks': str(tasks_path),
            'surfaces': source,
            'summary': summary,
            'records': records,
        }
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + '\n', encoding='utf-8'
        )
    return 0


if __name__ == '__main__':
    sys.exit(main())
