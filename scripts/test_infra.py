"""These tests never count toward engine results."""
import tempfile
import unittest
from pathlib import Path

from arena import create, manifest, snapshot, validate, persist, connect


class FidelityTests(unittest.TestCase):
    def test_complex_measurements(self):
        import gzip
        import json
        from unittest.mock import patch
        import extended
        import psutil

        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(extended, 'analyze'), patch.object(extended, 'controls'), \
                patch.object(extended, 'random_cases', return_value=[]), \
                patch.object(psutil.Process, 'children', return_value=[psutil.Process()]):
            out = Path(tmp)
            extended.extended('test', out, {}, {}, [], lambda req: {'id': req['id']},
                              'full', '')
            with gzip.open(out/'test-complex.jsonl.gz') as data:
                rows = list(map(json.loads, data))
            self.assertEqual([(k, i) for k, i, *_ in rows],
                             [(k, i) for k, _ in extended.workload() for i in range(3)])
            for key, _, elapsed, cpu, response in rows:
                self.assertGreaterEqual(min(elapsed, cpu), 0)
                self.assertEqual(response['id'], 'bench-' + key)

    def test_trace_failures(self):
        from extended import same_trace
        trace = dict(states=[{}], trace=[dict(action='pass')])
        self.assertEqual(same_trace(trace, {}), 'UNAVAILABLE')
        partial = dict(trace, error='stalled')
        self.assertEqual(same_trace(partial, partial), 'PARTIAL')
        self.assertEqual(same_trace(trace, dict(trace, trace=[])), 'DIFFERENT_action')


class RegistryTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / 'registry.db'
        self.db = create(self.path, 1000, 1)
        self.addCleanup(self.db.close)

    def test_inventory_and_assignment(self):
        self.assertEqual(manifest(self.db, 500, 1000)[1:3], (998, 999))
        self.assertEqual(manifest(self.db, 501, 1000)[1:3], (0, 1))
        profile = snapshot(self.db, 1)
        profile['owned']['Island'] -= 1
        with self.assertRaisesRegex(ValueError, 'unowned'):
            validate(profile)
        self.assertEqual(snapshot(self.db, 1)['owned']['Island'], 14)
        profile['deck']['Unknown'] = 1
        with self.assertRaisesRegex(ValueError, 'unsupported'):
            validate(profile)

    def test_interruption_and_snapshot(self):
        assignment = manifest(self.db, 1, 1000)
        self.assertEqual(assignment[-1], 1)
        with self.assertRaises(AssertionError):
            persist(self.db, assignment, dict(seed=1, mask=2), False)
        persist(self.db, assignment, dict(seed=1, mask=1, status='timeout'), True)
        self.db.execute('DELETE FROM matches')
        self.db.close()
        db = connect(self.path)
        self.addCleanup(db.close)
        self.assertEqual(sorted(db.execute('SELECT seed,id FROM history')), [(1,0),(1,1)])


if __name__ == '__main__':
    unittest.main()
