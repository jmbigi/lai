"""Tests de la batería de tokens de prompt (Reglas 12, 14, 15, 18)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / 'scripts' / 'evaluate_prompt_tokens.py'


def load_module():
    spec = importlib.util.spec_from_file_location('evaluate_prompt_tokens', SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


mod = load_module()


def surface(task_id: str = 't1', profile: str = 'full', bug: bool = False) -> dict:
    return {
        'task_id': task_id,
        'kind': 'create_text',
        'task': 'Crea el archivo precio.txt con exactamente el texto 34.75',
        'profile': profile,
        'bug_task': bug,
        'native_system': 'abcd efgh',
        'native_tools_json': 'ijkl mnop',
        'extended_system_effective': 'abcd efgh ijkl mnop qrst uvwx yz',
    }


class TestTokenize:
    def test_tokenize_records_computes_native_tools_and_savings(self):
        def count(text: str) -> int:
            return len(text.split())

        records = mod.tokenize_records([surface()], count)
        assert len(records) == 1
        r = records[0]
        assert r['native_system_tokens'] == 2
        assert r['native_tools_tokens'] == 2
        assert r['native_tokens'] == 4
        assert r['extended_tokens'] == 7
        assert r['task_tokens'] == 9
        assert r['native_total'] == 13
        assert r['extended_total'] == 16
        assert r['savings_tokens'] == 3
        assert r['savings_ratio'] == pytest.approx(3 / 16)

    def test_missing_key_is_an_error(self):
        bad = surface()
        del bad['native_tools_json']
        with pytest.raises(ValueError, match='native_tools_json'):
            mod.tokenize_records([bad], lambda _text: 1)

    def test_duplicate_profile_task_is_an_error(self):
        with pytest.raises(ValueError, match='duplicado'):
            mod.tokenize_records([surface(), surface()], lambda _text: 1)


class TestSummary:
    def test_summarize_per_profile_means_and_wilson(self):
        records = [
            {
                'task_id': 't1',
                'profile': 'full',
                'bug_task': False,
                'native_total': 100,
                'extended_total': 150,
                'savings_tokens': 50,
                'savings_ratio': 50 / 150,
            },
            {
                'task_id': 't2',
                'profile': 'full',
                'bug_task': True,
                'native_total': 200,
                'extended_total': 200,
                'savings_tokens': 0,
                'savings_ratio': 0.0,
            },
            {
                'task_id': 't3',
                'profile': 'full',
                'bug_task': False,
                'native_total': 120,
                'extended_total': 180,
                'savings_tokens': 60,
                'savings_ratio': 60 / 180,
            },
        ]
        summary = mod.summarize(records)
        full = summary['profiles']['full']
        assert summary['n'] == 3
        assert full['n'] == 3
        assert full['bug_tasks'] == 1
        assert full['native_mean'] == 140
        assert full['extended_mean'] == pytest.approx(530 / 3)
        assert full['savings_tokens_mean'] == pytest.approx(110 / 3)
        assert full['native_cheaper'] == 2
        assert full['equal'] == 1
        assert full['native_cheaper_fraction'] == pytest.approx(2 / 3)
        low, high = full['wilson_native_cheaper']
        assert 0.0 < low < 2 / 3 < high <= 1.0

    def test_wilson_interval_bounds(self):
        assert mod.wilson_interval(0, 0) == (0.0, 0.0)
        low, high = mod.wilson_interval(3, 3)
        assert low > 0.0 and high == 1.0

    def test_report_includes_each_profile(self):
        records = mod.tokenize_records(
            [surface(profile='full'), surface(task_id='t2', profile='bash')],
            lambda text: len(text.split()),
        )
        summary = mod.summarize(records)
        report = mod.format_report(summary, 'tok.json', 'tasks.json', 'test')
        assert 'Perfil full:' in report
        assert 'Perfil bash:' in report
        assert 'Definición:' in report
