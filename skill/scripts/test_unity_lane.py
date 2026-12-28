#!/usr/bin/env python3
"""Tests des fonctions pures de unity_lane.py : `python scripts/test_unity_lane.py`."""
import argparse
import os
import sys
import tempfile
import unittest
from unittest import mock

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

    def test_no_test_ran_is_not_ok(self):
        none = {"total": 0, "passed": 0, "failed": 0, "skipped": 0, "failures": []}
        one = dict(none, total=1, passed=1)
        r = ul.apply_baseline(ul.build_result("dev", "p", "r", "s", [], {"PlayMode": dict(none)}, 1, "l"), set())
        self.assertEqual((r["ok"], r["error"]), (False, ul.NO_TEST))
        both = {"EditMode": dict(none), "PlayMode": one}
        self.assertTrue(ul.apply_baseline(ul.build_result("dev", "p", "r", "s", [], both, 1, "l"), set())["ok"])

    def test_unity_without_result_is_infra(self):
        with tempfile.TemporaryDirectory() as out, mock.patch.object(ul, "run_unity", return_value="ok\nInternal build system error\nbye\n"):
            with self.assertRaisesRegex(ul.Infra, "Internal build system error"):
                ul.unity_pass("Unity.exe", "p", out, "EditMode", None, 0)

    def test_compile_failure_without_cs_code_is_not_infra(self):
        log = "Assembly with name 'A' already exists (B.asmdef)\n%s.\n" % ul.COMPILE_FAILED
        with tempfile.TemporaryDirectory() as out, mock.patch.object(ul, "run_unity", return_value=log):
            errors, _ = ul.unity_pass("Unity.exe", "p", out, "EditMode", None, 0)
        self.assertIn("already exists", errors[0]["message"])

    def test_log_of_the_previous_run_is_never_read(self):
        with tempfile.TemporaryDirectory() as out, mock.patch.object(ul.ub, "start_unity") as start:
            start.return_value.poll.return_value = 0
            with open(os.path.join(out, "EditMode.log"), "w") as f:
                f.write("A.cs(1,1): error CS0103: old\n")
            with self.assertRaises(ul.Infra) as caught:
                ul.unity_pass("Unity.exe", "p", out, "EditMode", None, 0)
            self.assertNotIn("CS0103", str(caught.exception))

    def test_known_failures_come_from_the_project(self):
        with tempfile.TemporaryDirectory() as project:
            self.assertEqual(ul.load_known(project), set())
            os.mkdir(os.path.join(project, ".github"))
            with open(os.path.join(project, ul.KNOWN_FAILURES), "w", encoding="utf-8") as f:
                f.write("# échec connu\n\nA.B.Ko\n")
            self.assertEqual(ul.load_known(project), {"A.B.Ko"})

    def test_snapshot_never_uses_the_real_index(self):
        with tempfile.TemporaryDirectory() as source:
            index = os.path.join(source, "index")
            open(index, "w").close()
            calls = []

            def git(_, *args, env=None):
                calls.append((args[0], (env or {}).get("GIT_INDEX_FILE")))
                return "index" if args[0] == "rev-parse" else "sha"

            with mock.patch.object(ul, "git", git):
                self.assertEqual(ul.snapshot(source), "sha")
            used = dict(calls)
            self.assertTrue(used["add"] and used["add"] == used["write-tree"] != index)
            self.assertNotIn("GIT_INDEX_FILE", os.environ)

    def test_args(self):
        with self.assertRaises(ul.Infra):
            ul.validate_args(argparse.Namespace(lane="x", cmd="baseline"))
        with self.assertRaises(ul.Infra):
            ul.validate_args(argparse.Namespace(lane="dev", cmd="verify", source="Z:/nope"))
        with self.assertRaises(SystemExit):
            ul.main(["verify", "--lane", "dev", "--source", ".", "--tests", "bad"])
        with self.assertRaises(SystemExit):
            ul.main(["verify", "--lane", "dev", "--source", ".", "--ref", "main", "--working-tree"])


    def test_baseline_known_failures_do_not_break_ok(self):
        t = {"total": 3, "passed": 1, "failed": 2, "skipped": 0, "failures": [{"name": "A"}, {"name": "B"}]}
        r = ul.build_result("dev", "p", "r", "s", [], {"EditMode": t}, 1, "l")
        self.assertTrue(ul.apply_baseline(r, {"A", "B"})["ok"])
        self.assertEqual(r["tests"]["EditMode"]["new_failed"], 0)
        self.assertFalse(ul.apply_baseline(r, {"A"})["ok"])
        self.assertEqual([f["known_on_base"] for f in t["failures"]], [True, False])


if __name__ == "__main__":
    unittest.main()
