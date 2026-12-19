"""Tests de la auditoría OSV (Reglas 15, 17, 18; categoría 20)."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / 'scripts' / 'osv_audit.py'


def load_module():
    spec = importlib.util.spec_from_file_location('osv_audit', SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


mod = load_module()


class TestPackages:
    def test_load_packages_filters_non_crates_and_dedups(self, tmp_path):
        metadata = tmp_path / 'meta.json'
        metadata.write_text(
            json.dumps(
                {
                    'packages': [
                        {
                            'name': 'serde',
                            'version': '1.0.200',
                            'source': 'registry+https://github.com/rust-lang/crates.io-index',
                        },
                        {
                            'name': 'serde',
                            'version': '1.0.200',
                            'source': 'registry+https://github.com/rust-lang/crates.io-index',
                        },
                        {'name': 'lai', 'version': '0.1.0', 'source': None},
                        {'name': 'x', 'version': '1.0.0', 'source': 'git+https://example/x'},
                    ]
                }
            ),
            encoding='utf-8',
        )
        packages, skipped = mod.load_packages(metadata)
        assert packages == [
            {'name': 'serde', 'version': '1.0.200', 'id': 'serde@1.0.200'}
        ]
        assert skipped == 2

    def test_chunked_and_queries(self):
        assert mod.chunked([1, 2, 3, 4, 5], 2) == [[1, 2], [3, 4], [5]]
        with pytest.raises(ValueError):
            mod.chunked([1], 0)
        queries = mod.build_queries([{'name': 'atty', 'version': '0.2.14', 'id': 'atty@0.2.14'}])
        assert queries == [
            {'package': {'ecosystem': 'crates.io', 'name': 'atty'}, 'version': '0.2.14'}
        ]


class TestFindings:
    def _details(self):
        return {
            'GHSA-g98v-hv3f-hcfr': {
                'id': 'GHSA-g98v-hv3f-hcfr',
                'aliases': ['RUSTSEC-2021-0145'],
                'summary': 'atty potential unaligned read',
                'database_specific': {'severity': 'LOW'},
            },
            'RUSTSEC-2021-0145': {
                'id': 'RUSTSEC-2021-0145',
                'aliases': ['GHSA-g98v-hv3f-hcfr'],
                'summary': 'Potential unaligned read',
            },
            'RUSTSEC-2024-0375': {
                'id': 'RUSTSEC-2024-0375',
                'summary': '`atty` is unmaintained',
            },
            'RUSTSEC-2099-0001': {
                'id': 'RUSTSEC-2099-0001',
                'summary': 'Buffer overflow in parser',
                'aliases': ['GHSA-real-vuln'],
            },
            'GHSA-real-vuln': {
                'id': 'GHSA-real-vuln',
                'aliases': ['RUSTSEC-2099-0001'],
                'summary': 'Parser overflow',
                'database_specific': {'severity': 'HIGH'},
            },
            'RUSTSEC-2099-0002': {
                'id': 'RUSTSEC-2099-0002',
                'summary': 'Withdrawn advisory',
                'withdrawn': '2026-01-01T00:00:00Z',
            },
        }

    def test_aliases_collapse_informational_and_vulnerability_counts(self):
        hits = {
            'atty@0.2.14': ['GHSA-g98v-hv3f-hcfr', 'RUSTSEC-2021-0145', 'RUSTSEC-2024-0375'],
            'parser@1.0.0': ['RUSTSEC-2099-0001', 'GHSA-real-vuln'],
            'old@0.1.0': ['RUSTSEC-2099-0002'],
        }
        local = {'RUSTSEC-2021-0145': 'unsound'}
        summary = mod.build_findings(hits, self._details(), local)
        # GHSA+RUSTSEC-2021-0145 es 1 grupo; RUSTSEC-2024-0375 otro; vuln 1 grupo; withdrawn 1.
        assert summary['raw_ids'] == 6
        assert summary['groups'] == 4
        assert summary['withdrawn'] == 1
        assert summary['active_groups'] == 3
        assert summary['vulnerabilities'] == 1
        assert summary['informational'] == 2
        assert summary['vulnerability_ids'] == ['RUSTSEC-2099-0001']
        assert set(summary['informational_ids']) == {'RUSTSEC-2021-0145', 'RUSTSEC-2024-0375'}

        atty_unsound = next(
            f for f in summary['findings'] if f['canonical_id'] == 'RUSTSEC-2021-0145'
        )
        assert atty_unsound['ids'] == ['GHSA-g98v-hv3f-hcfr', 'RUSTSEC-2021-0145']
        assert atty_unsound['packages'] == ['atty@0.2.14']
        assert atty_unsound['informational'] == 'unsound'
        assert atty_unsound['severity'] == ['LOW']
        assert len([f for f in summary['findings'] if 'atty@0.2.14' in f['packages']]) == 2

        vuln = next(f for f in summary['findings'] if f['canonical_id'] == 'RUSTSEC-2099-0001')
        assert vuln['kind'] == 'vulnerability'
        assert vuln['severity'] == ['HIGH']
        assert vuln['packages'] == ['parser@1.0.0']

        withdrawn = next(f for f in summary['findings'] if f['canonical_id'] == 'RUSTSEC-2099-0002')
        assert withdrawn['withdrawn'] is True

    def test_comparison_with_local_rustsec(self):
        hits = {'atty@0.2.14': ['RUSTSEC-2021-0145']}
        details = {'RUSTSEC-2021-0145': {'id': 'RUSTSEC-2021-0145', 'summary': 'unaligned'}}
        local = {'RUSTSEC-2021-0145': 'unsound', 'RUSTSEC-1999-0001': 'unmaintained'}
        summary = mod.build_findings(hits, details, local)
        assert summary['rustsec_local_ids'] == 2
        assert summary['rustsec_matched_groups'] == ['RUSTSEC-2021-0145']
        assert summary['osv_only_groups'] == []
        assert summary['rustsec_only_ids'] == ['RUSTSEC-1999-0001']

    def test_unknown_summary_is_vulnerability(self):
        hits = {'pkg@1.0.0': ['OSV-1']}
        details = {'OSV-1': {'id': 'OSV-1', 'summary': 'Use after free'}}
        summary = mod.build_findings(hits, details, {})
        assert summary['vulnerabilities'] == 1
        assert summary['findings'][0]['kind'] == 'vulnerability'


class TestErrorHonesty:
    def test_http_error_raises_osv_error(self, monkeypatch):
        detail = 'HTTP 503 simulado'

        def fail(*_args, **_kwargs):
            raise mod.OsvError(detail)

        monkeypatch.setattr(mod, 'http_json', fail)
        with pytest.raises(mod.OsvError):
            mod.query_batch(
                [{'name': 'serde', 'version': '1.0.0', 'id': 'serde@1.0.0'}], 100
            )

    def test_desaligned_results_raise(self, monkeypatch):
        monkeypatch.setattr(
            mod, 'http_json', lambda *_args, **_kwargs: {'results': []}
        )
        with pytest.raises(mod.OsvError, match='desalineados'):
            mod.query_batch(
                [
                    {'name': 'a', 'version': '1.0.0', 'id': 'a@1.0.0'},
                    {'name': 'b', 'version': '1.0.0', 'id': 'b@1.0.0'},
                ],
                100,
            )

    def test_fetch_details_reports_errors_not_silence(self, monkeypatch):
        def fake(url, payload=None, timeout=30.0):
            if url.endswith('/OSV-BAD'):
                raise mod.OsvError('timeout')
            return {'id': 'OSV-OK', 'summary': 'ok'}

        monkeypatch.setattr(mod, 'http_json', fake)
        details, errors = mod.fetch_details(['OSV-OK', 'OSV-BAD'], workers=2)
        assert 'OSV-OK' in details
        assert errors == [{'id': 'OSV-BAD', 'error': 'timeout'}]

    def test_collect_hits_mismatch_raises(self):
        with pytest.raises(mod.OsvError):
            mod.collect_hits([{'id': 'a@1.0.0'}], [])
