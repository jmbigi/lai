"""Tests del evaluador offline del localizador (Reglas 12, 15, 18).

El evaluador debe poder fallar y medir: los stubs devuelven rankings
controlados para verificar hit@k, MRR, gold por archivo y por línea/hunk
(`+` del patch y rangos de hunk), agregados y errores.
"""

from __future__ import annotations

import importlib.util
import json
import sys
import textwrap
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / 'scripts' / 'evaluate_localizer.py'


def load_evaluator():
    spec = importlib.util.spec_from_file_location('evaluate_localizer', SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ev = load_evaluator()

PATCH = textwrap.dedent(
    """\
    diff --git a/pkg/core.py b/pkg/core.py
    index 111..222 100644
    --- a/pkg/core.py
    +++ b/pkg/core.py
    @@ -1 +1 @@
    -x = 1
    +x = 2
    diff --git a/pkg/util.py b/pkg/util.py
    --- a/pkg/util.py
    +++ b/pkg/util.py
    @@ -1 +1 @@
    -y = 1
    +y = 2
    diff --git a/old.py b/old.py
    deleted file mode 100644
    --- a/old.py
    +++ /dev/null
    """
)

LINES_PATCH = textwrap.dedent(
    """\
    diff --git a/pkg/core.py b/pkg/core.py
    --- a/pkg/core.py
    +++ b/pkg/core.py
    @@ -1,3 +1,4 @@
     line1
    -old
    +new1
    +new2
     line4
    @@ -10,2 +11,2 @@
    -x
    +y
    diff --git a/del.py b/del.py
    --- a/del.py
    +++ b/del.py
    @@ -5,2 +4,0 @@
    -a
    -b
    """
)


def write_stub(tmp_path: Path, payload: dict, exit_code: int = 0) -> Path:
    stub = tmp_path / 'stub_lai.py'
    body = textwrap.dedent(
        f"""\
        import json
        import sys
        print(json.dumps({json.dumps(payload)}))
        sys.exit({exit_code})
        """
    )
    stub.write_text(body, encoding='utf-8')
    return stub


def instance(instance_id: str = 'repo__x-1', patch: str = PATCH) -> dict:
    return {
        'instance_id': instance_id,
        'problem_statement': 'fix the parser',
        'patch': patch,
    }


class TestParsing:
    def test_gold_files_from_patch_deduplicates_paths(self):
        assert ev.gold_files_from_patch(PATCH) == ['pkg/core.py', 'pkg/util.py', 'old.py']

    def test_gold_files_from_empty_patch(self):
        assert ev.gold_files_from_patch('') == []

    def test_rank_of_first_gold(self):
        assert ev.rank_of_first_gold(['a.py', 'pkg/util.py', 'pkg/core.py'], ['pkg/core.py']) == 3
        assert ev.rank_of_first_gold(['a.py'], ['pkg/core.py']) is None

    def test_parse_gold_lines_extracts_added_lines_and_hunks(self):
        changed, hunks = ev.parse_gold_lines_from_patch(LINES_PATCH)
        assert changed['pkg/core.py'] == [2, 3, 11]
        # Hunk nuevo: `@@ -1,3 +1,4 @@` → (1,4); `@@ -10,2 +11,2 @@` → (11,12).
        assert hunks['pkg/core.py'] == [(1, 4), (11, 12)]
        # Borrado puro (`+4,0`): fallback al punto de inserción (4,4) y hunk (4,4).
        assert changed['del.py'] == [4]
        assert hunks['del.py'] == [(4, 4)]

    def test_parse_gold_lines_empty_patch(self):
        assert ev.parse_gold_lines_from_patch('') == ({}, {})

    def test_parse_gold_lines_single_line_hunk_header_without_count(self):
        patch = 'diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -1 +1 @@\n-x=1\n+x=2\n'
        changed, hunks = ev.parse_gold_lines_from_patch(patch)
        assert changed == {'a.py': [1]}
        assert hunks == {'a.py': [(1, 1)]}

    def test_wilson_interval_bounds(self):
        low, high = ev.wilson_interval(5, 5)
        assert 0.0 < low < 0.6 and high == 1.0
        assert ev.wilson_interval(0, 0) == (0.0, 0.0)


class TestEvaluation:
    def test_evaluate_instance_uses_stub_ranking(self, tmp_path):
        payload = {'files': [{'path': 'other.py'}, {'path': 'pkg/core.py'}]}
        stub = write_stub(tmp_path, payload)
        record = ev.evaluate_instance([sys.executable, str(stub)], instance(), tmp_path, limit=5)
        assert record['rank'] == 2
        assert record['hit@1'] is False
        assert record['hit@3'] is True
        assert record['rr'] == 0.5
        # Sin `lines` en el payload (compatibilidad): métricas de línea a cero.
        assert record['line_hit@1'] is False
        assert record['line_hit@5'] is False
        assert record['hunk_hit@5'] is False
        assert record['line_recall'] == 0.0
        assert record['error'] is None

    def test_evaluate_instance_reports_line_and_hunk_metrics(self, tmp_path):
        payload = {
            'files': [
                {'path': 'other.py', 'lines': [{'line': 1, 'preview': 'x'}]},
                {
                    'path': 'pkg/core.py',
                    'lines': [{'line': 2, 'preview': 'new1'}, {'line': 99, 'preview': 'x'}],
                },
            ]
        }
        stub = write_stub(tmp_path, payload)
        record = ev.evaluate_instance(
            [sys.executable, str(stub)], instance(patch=LINES_PATCH), tmp_path, limit=5
        )
        assert record['rank'] == 2
        assert record['gold_lines_count'] == 4  # core.py {2,3,11} + del.py {4}
        assert record['candidate_lines_count'] == 3
        assert record['matched_lines'] == 1  # (pkg/core.py, 2)
        assert record['line_hit@1'] is False  # primer archivo = other.py
        assert record['line_hit@5'] is True
        assert record['hunk_hit@5'] is True  # línea 2 dentro del hunk (1,4)
        assert record['line_recall'] == pytest.approx(1 / 4)

    def test_evaluate_instance_reports_failure(self, tmp_path):
        stub = write_stub(tmp_path, {'files': []}, exit_code=2)
        with pytest.raises(ev.LocalizerError, match='rc=2'):
            ev.evaluate_instance([sys.executable, str(stub)], instance(), tmp_path)

    def test_aggregate_metrics_and_preliminary_flag(self):
        records = [
            {
                'hit@1': True,
                'hit@3': True,
                'hit@5': True,
                'rr': 1.0,
                'line_hit@1': True,
                'line_hit@5': True,
                'hunk_hit@5': True,
                'line_recall': 0.5,
                'error': None,
            },
            {
                'hit@1': False,
                'hit@3': True,
                'hit@5': True,
                'rr': 0.5,
                'line_hit@1': False,
                'line_hit@5': True,
                'hunk_hit@5': False,
                'line_recall': 0.25,
                'error': None,
            },
            {
                'hit@1': False,
                'hit@3': False,
                'hit@5': False,
                'rr': 0.0,
                'line_hit@1': False,
                'line_hit@5': False,
                'hunk_hit@5': False,
                'line_recall': 0.0,
                'error': None,
            },
        ]
        summary = ev.aggregate(records)
        assert summary['n'] == 3
        assert summary['preliminary'] is True
        assert summary['metrics']['hit@1'] == 1 / 3
        assert summary['metrics']['hit@3'] == 2 / 3
        assert summary['metrics']['mrr'] == 0.5
        assert summary['metrics']['line_hit@1'] == 1 / 3
        assert summary['metrics']['line_hit@5'] == 2 / 3
        assert summary['metrics']['hunk_hit@5'] == 1 / 3
        assert summary['metrics']['line_recall'] == pytest.approx(0.75 / 3)
        assert summary['metrics']['counts']['line_hit@5'] == 2
        low, high = summary['wilson_line_hit@5']
        assert 0.0 <= low < high <= 1.0

    def test_aggregate_defaults_line_metrics_when_absent(self):
        summary = ev.aggregate([{'hit@1': True, 'hit@3': True, 'hit@5': True, 'rr': 1.0, 'error': None}])
        assert summary['metrics']['line_hit@5'] == 0.0
        assert summary['metrics']['line_recall'] == 0.0

    def test_main_writes_json_for_repos_present(self, tmp_path):
        repos = tmp_path / 'repos'
        (repos / 'repo__x-1').mkdir(parents=True)
        (repos / 'repo__x-2').mkdir(parents=True)
        instances_path = tmp_path / 'instances.jsonl'
        rows = [instance('repo__x-1'), instance('repo__x-2')]
        instances_path.write_text('\n'.join(json.dumps(r) for r in rows) + '\n', encoding='utf-8')
        payload = {
            'files': [
                {'path': 'pkg/core.py', 'lines': [{'line': 1, 'preview': 'x'}]},
                {'path': 'pkg/util.py', 'lines': [{'line': 1, 'preview': 'y'}]},
            ]
        }
        stub = write_stub(tmp_path, payload)
        out = tmp_path / 'out.json'
        rc = ev.main(
            [
                '--instances',
                str(instances_path),
                '--repos-dir',
                str(repos),
                '--lai',
                f'{sys.executable} {stub}',
                '--json-out',
                str(out),
            ]
        )
        assert rc == 0
        data = json.loads(out.read_text(encoding='utf-8'))
        assert data['summary']['n'] == 2
        assert data['summary']['metrics']['hit@1'] == 1.0
        assert data['summary']['metrics']['mrr'] == 1.0
        # PATCH añade la línea 1 en core.py y util.py; el stub la devuelve.
        assert data['summary']['metrics']['line_hit@5'] == 1.0
        assert data['summary']['metrics']['line_recall'] == 1.0
