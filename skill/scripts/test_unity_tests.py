#!/usr/bin/env python3
"""Tests des fonctions pures de unity_tests.py : `python scripts/test_unity_tests.py`."""
import json
import os
import tempfile
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from unity_tests import classify, load_baseline, parse_focus, passed_alone, triage  # noqa: E402


class Classify(unittest.TestCase):
    def test_all(self):
        self.assertEqual(classify([False, False]), "ko")
        self.assertEqual(classify([True, True]), "order_dependent")
        self.assertEqual(classify([True, False]), "flaky")
        self.assertEqual(classify([False, True]), "flaky")
        self.assertEqual(classify([None, None]), "unverified")
        self.assertEqual(classify([False, None]), "unverified")

    def test_passed_alone(self):
        self.assertIsNone(passed_alone({"total": 0, "failed": 0}))
        self.assertTrue(passed_alone({"total": 1, "failed": 0}))
        self.assertFalse(passed_alone({"total": 1, "failed": 1}))


class Triage(unittest.TestCase):
    def test_unverified_note(self):
        self.assertEqual(triage("t", lambda n: None, lambda: False), ("unverified", "rerun matched no test"))

    def test_budget_cut(self):
        calls = []
        self.assertEqual(triage("t", lambda n: calls.append(n), lambda: True), ("ko", "not rerun: budget"))
        self.assertEqual(calls, [])

    def test_budget_mid(self):
        state = iter([False, True])
        self.assertEqual(triage("t", lambda n: False, lambda: next(state)), ("ko", "not rerun: budget"))


class Baseline(unittest.TestCase):
    def test_load(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "b.json")
            with open(p, "w", encoding="utf-8") as f:
                json.dump({"sha": "abc", "failing": ["A.t1"], "flaky": ["B.t2"], "totals": {}}, f)
            self.assertEqual(load_baseline(p), ({"A.t1", "B.t2"}, {"sha": "abc", "path": p}))
            self.assertEqual(load_baseline(os.path.join(d, "none.json")), (set(), None))
            with open(p, "w", encoding="utf-8") as f:
                f.write("{bad")
            self.assertEqual(load_baseline(p), (set(), None))


class Focus(unittest.TestCase):
    def test_parse(self):
        self.assertTrue(parse_focus('{"focused": true, "editor_found": true}'))
        self.assertTrue(parse_focus('{"focused": true}'))
        self.assertFalse(parse_focus('{"focused": false}'))
        self.assertFalse(parse_focus('{"editor_found": true}'))
        self.assertFalse(parse_focus('{"focused": true, "editor_found": false}'))
        self.assertFalse(parse_focus("focused"))
        self.assertFalse(parse_focus(""))


if __name__ == "__main__":
    unittest.main()
