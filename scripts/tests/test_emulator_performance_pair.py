"""The comparison must use matched live samples in both orderings."""
import copy
import importlib.util
from pathlib import Path
import sys
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
SPEC = importlib.util.spec_from_file_location('paired', SCRIPTS / 'emulator-performance-pair.py')
paired = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(paired)


class ReleaseComparison(unittest.TestCase):
    def setUp(self):
        self.reports = [{
            'build_revision': version,
            'interruptions': 0,
            'gpu': {'name': 'test'},
            'render_dimensions_start': [273, 591],
            'render_dimensions_end': [273, 591],
            'preferences_start': paired.perf.EXPECTED_PREFERENCES.copy(),
            'summary': {'fps': fps},
        } for version, fps in zip('ABBA', [8, 9, 11, 12])]

    def test_equal_weight_and_both_orders(self):
        comparison = paired.compare(self.reports)
        self.assertEqual(comparison['baseline']['mean_fps'], 10)
        self.assertEqual(comparison['fps_change_percent'], 0)
        self.reports[2]['summary']['fps'] = 6
        self.assertAlmostEqual(paired.compare(self.reports)['fps_change_percent'], -25)

    def test_rejects_different_workloads(self):
        for field, replacement in [
            ('gpu', {'name': 'other'}),
            ('build_revision', 'A'),
            ('interruptions', 1),
            ('render_dimensions_end', [390, 844]),
            ('preferences_start', {}),
        ]:
            with self.subTest(field=field), self.assertRaises(AssertionError):
                reports = copy.deepcopy(self.reports)
                reports[1][field] = replacement
                paired.compare(reports)

    def test_rejects_same_revision(self):
        for report in self.reports:
            report['build_revision'] = 'A'
        with self.assertRaises(AssertionError):
            paired.compare(self.reports)
