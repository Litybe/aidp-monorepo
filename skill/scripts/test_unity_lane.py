#!/usr/bin/env python3
"""Tests des fonctions pures de unity_lane.py : `python scripts/test_unity_lane.py`."""
import argparse
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import unity_lane as ul  # noqa: E402

XML = """<test-run><test-suite><test-case fullname="A.B.Ok" result="Passed"/>
<test-case fullname="A.B.Ko" result="Failed"><failure><message><![CDATA[boom]]></message><stack-trace>%s</stack-trace></failure></test-case>
<test-case fullname="A.B.Skip" result="Skipped"/></test-suite></test-run>""" % ("x" * 3000)
LOG = """Foo
Assets/Scripts/A.cs(12,5): error CS0103: The name 'x' does not exist
Assets/Scripts/A.cs(12,5): error CS0103: The name 'x' does not exist
warning CS0168: nope
"""


class Parts(unittest.TestCase):
    def test_nunit(self):
        r = ul.parse_nunit(XML)
        self.assertEqual((r["total"], r["passed"], r["failed"], r["skipped"]), (3, 1, 1, 1))
        self.assertEqual(r["failures"][0]["name"], "A.B.Ko")
        self.assertEqual(r["failures"][0]["message"], "boom")
        self.assertEqual(len(r["failures"][0]["stack"]), 2000)

    def test_compile_errors(self):
        e = ul.parse_compile_errors(LOG)
        self.assertEqual(e, [{"file": "Assets/Scripts/A.cs", "line": 12, "message": "CS0103: The name 'x' does not exist"}])

    def test_editor_log(self):
        log = LOG + "Shader error in 'X': bad\n" * 3 + "Failed to import foo.png\n"
        r = ul.summarize_editor_log(log, "C:\\p\\Editor.log", 1)
        self.assertEqual(r["log"], "C:/p/Editor.log")
        self.assertEqual((r["compile"]["count"], len(r["compile"]["items"])), (1, 1))
        self.assertEqual((r["shader"]["count"], r["import"]["count"]), (1, 1))
        self.assertEqual(ul.main(["editor-log", "--path", "/nonexistent/Editor.log"]), 2)

    def test_result(self):
        ok = {"total": 1, "passed": 1, "failed": 0, "skipped": 0, "failures": []}
        self.assertTrue(ul.build_result("dev", "p", "r", "s", [], {"EditMode": ok}, 1, "l")["ok"])
        self.assertFalse(ul.build_result("dev", "p", "r", "s", [{"file": "f"}], {}, 1, "l")["ok"])
        self.assertFalse(ul.build_result("dev", "p", "r", "s", [], {"EditMode": dict(ok, failed=1)}, 1, "l")["ok"])

    def test_args(self):
        with self.assertRaises(ul.Infra):
            ul.validate_args(argparse.Namespace(lane="x", cmd="baseline"))
        with self.assertRaises(ul.Infra):
            ul.validate_args(argparse.Namespace(lane="dev", cmd="verify", source="Z:/nope"))
        with self.assertRaises(SystemExit):
            ul.main(["verify", "--lane", "dev", "--source", ".", "--tests", "bad"])


    def test_baseline_known_failures_do_not_break_ok(self):
        t = {"total": 3, "passed": 1, "failed": 2, "skipped": 0, "failures": [{"name": "A"}, {"name": "B"}]}
        r = ul.build_result("dev", "p", "r", "s", [], {"EditMode": t}, 1, "l")
        self.assertTrue(ul.apply_baseline(r, {"A", "B"})["ok"])
        self.assertEqual(r["tests"]["EditMode"]["new_failed"], 0)
        self.assertFalse(ul.apply_baseline(r, {"A"})["ok"])
        self.assertEqual([f["known_on_base"] for f in t["failures"]], [True, False])


if __name__ == "__main__":
    unittest.main()
