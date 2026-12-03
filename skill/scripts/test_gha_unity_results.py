#!/usr/bin/env python3
"""Tests de gha_unity_results.py : `python scripts/test_gha_unity_results.py`."""
import json
import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gha_unity_results as g  # noqa: E402


def res(mode, **kw):
    r = {"schema": 1, "platform": mode, "ok": True, "total": 10, "passed": 10, "skipped": 0, "ko": [],
         "flaky": [], "known_failures": [], "infra_error": None, "seconds": 5.0}
    r.update(kw)
    return r


class Pure(unittest.TestCase):
    def test_pick_latest(self):
        runs = [{"name": "Tests Unity", "started_at": "1"}, {"name": "x", "started_at": "9"},
                {"name": "Tests Unity", "started_at": "2"}]
        self.assertEqual(g.pick_check_run(runs, "Tests Unity")["started_at"], "2")
        self.assertIsNone(g.pick_check_run(runs, "nope"))

    def test_run_id(self):
        self.assertEqual(g.run_id_from_check({"details_url": "https://github.com/o/r/actions/runs/42/job/7"}), "42")
        self.assertIsNone(g.run_id_from_check({}))

    def test_merge(self):
        m = g.merge_results({"EditMode": res("EditMode", ko=["A.t"], total=3, passed=2),
                             "PlayMode": res("PlayMode", flaky=["B.t"], known_failures=["C.t"], seconds=7)})
        self.assertEqual(m["editmode"], {"total": 3, "passed": 2, "skipped": 0})
        self.assertEqual([e["name"] for e in m["ko"]], ["A.t"])
        self.assertEqual(m["flaky"][0]["mode"], "PlayMode")
        self.assertTrue(m["known_failures"][0]["known_on_base"])
        self.assertEqual((m["order_dependent"], m["unverified"], m["duration_s"]), ([], [], 12))

    def test_merge_unavailable(self):
        ok = res("PlayMode")
        with self.assertRaises(g.Unavailable):
            g.merge_results({"EditMode": res("EditMode", infra_error="boom"), "PlayMode": ok})
        with self.assertRaises(g.Unavailable):
            g.merge_results({"EditMode": res("EditMode", schema=2), "PlayMode": ok})
        with self.assertRaises(g.Unavailable):
            g.merge_results({"PlayMode": ok})


class Main(unittest.TestCase):
    CHECK = [{"name": "Tests Unity", "status": "completed", "started_at": "1",
              "details_url": "https://github.com/o/r/actions/runs/42/job/1"}]

    def run_main(self, results, checks, out, extra=("--wait", "0")):
        def fake_gh(*args):
            if args[0] == "pr":
                return "abc123\n"
            if args[0] == "api":
                return json.dumps({"check_runs": checks})
            if args[0] == "run":
                d = args[args.index("-D") + 1]
                for mode, r in results.items():
                    with open(os.path.join(d, "unity-tests-%s.json" % mode), "w") as f:
                        json.dump(r, f)
                return ""
            raise AssertionError(args)

        with mock.patch.object(g, "gh", fake_gh), mock.patch.object(g.time, "sleep"):
            return g.main(["--repo", "o/r", "--pr", "1", "--out", out] + list(extra))

    def both(self, **kw):
        return {m: res(m, **kw) for m in g.MODES}

    def test_ok_and_ko_propagates(self):
        with tempfile.TemporaryDirectory() as d:
            r = self.both()
            r["PlayMode"] = res("PlayMode", ko=["X.y"], ok=False)
            self.assertEqual(self.run_main(r, self.CHECK, d), 0)
            with open(os.path.join(d, "unity-tests.json")) as f:
                out = json.load(f)
            self.assertEqual(out["source"], "gha")
            self.assertTrue(out["run_url"].endswith("/runs/42"))
            self.assertEqual(out["ko"][0]["name"], "X.y")

    def test_infra_error(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.run_main(self.both(infra_error="no license"), self.CHECK, d), 3)
            self.assertFalse(os.path.exists(os.path.join(d, "unity-tests.json")))

    def test_missing_check(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.run_main(self.both(), [], d), 3)

    def test_not_completed(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.run_main(self.both(), [dict(self.CHECK[0], status="in_progress")], d), 3)

    def test_absent_gives_up_before_wait(self):
        with tempfile.TemporaryDirectory() as d:
            extra = ("--wait", "1200", "--absent-grace", "0")
            self.assertEqual(self.run_main(self.both(), [], d, extra), 3)

    def test_queued_gives_up_before_wait(self):
        with tempfile.TemporaryDirectory() as d:
            extra = ("--wait", "1200", "--queued-grace", "0")
            self.assertEqual(self.run_main(self.both(), [dict(self.CHECK[0], status="queued")], d, extra), 3)

    def test_schema(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.run_main(self.both(schema=2), self.CHECK, d), 3)

    def test_artifact_missing(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.run_main({"EditMode": res("EditMode")}, self.CHECK, d), 3)


if __name__ == "__main__":
    unittest.main()
