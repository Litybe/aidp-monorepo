#!/usr/bin/env python3
"""Tests de aidp_flow_learn.py : `python skill/hermes/test_aidp_flow_learn.py`. Vault temporaire, Hermes simulé."""
import importlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def load(vault: Path, **env):
    with mock.patch.dict(os.environ, {"AIDP_VAULT": str(vault), "LOCALAPPDATA": str(vault / "_local"), **env}):
        import aidp_flow_learn
        return importlib.reload(aidp_flow_learn)


def make_vault(root: Path) -> Path:
    run = root / "Pipelines" / "PixelHood" / "GH-9" / "20261207-000000-abcd"
    (run / "review").mkdir(parents=True)
    (run / "review" / "findings.json").write_text("{}", encoding="utf-8")
    (run / "review" / "scratch.txt").write_text("ignoré", encoding="utf-8")
    (run / "effective-pipeline.yaml").write_text("id: unity-review\n", encoding="utf-8")
    return root


def fake_proc(rc, out):
    return subprocess.CompletedProcess(args=[], returncode=rc, stdout=out, stderr="")


class FlowLearnTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.vault = make_vault(Path(self.tmp.name))

    def tearDown(self):
        self.tmp.cleanup()

    def test_vault_off_falls_back(self):
        m = load(self.vault, AIDP_VAULT="off")
        self.assertNotEqual(str(m.VAULT), "off")

    def test_index_lists_interesting_artifacts_only(self):
        m = load(self.vault)
        index = m.index_artifacts("GH-9")
        self.assertIn("findings.json", index)
        self.assertIn("unity-review", index)
        self.assertNotIn("scratch.txt", index)
        self.assertIn("aucun artefact", m.index_artifacts("GH-404"))

    def test_context_from_automation_env(self):
        m = load(self.vault)
        ctx = json.dumps({"event": {"type": "flow.ended"}, "payload": {"key": "GH-9", "flow": "game-full-lite-sonnet", "status": "done"}})
        with mock.patch.dict(os.environ, {"AIDP_AUTOMATION_CONTEXT": ctx}):
            payload = m.read_context(mock.Mock(key=None, flow=None, status=None))
        self.assertEqual((payload["key"], payload["status"]), ("GH-9", "done"))

    def test_routes_default_order(self):
        m = load(self.vault)
        self.assertEqual([p for p, _ in m.ROUTES], ["freellm", "nous", "anthropic"])
        self.assertEqual(m.ROUTES[0][1], "auto:smart")

    def _main(self, m, results, *argv):
        with mock.patch.object(sys, "argv", ["aidp_flow_learn.py", *argv]), \
             mock.patch.object(m.subprocess, "run", side_effect=results) as run:
            return m.main(), run

    def test_aborted_is_skipped(self):
        m = load(self.vault)
        rc, run = self._main(m, [], "--key", "GH-9", "--status", "aborted")
        self.assertEqual(rc, 0)
        run.assert_not_called()

    def test_falls_back_until_a_route_succeeds(self):
        m = load(self.vault)
        ok = '{"key": "GH-9", "skills_changed": [], "lessons": 0}'
        rc, run = self._main(m, [fake_proc(1, "boom"), fake_proc(0, "pas de json"), fake_proc(0, ok)],
                             "--key", "GH-9", "--flow", "game-full-lite-sonnet", "--status", "done")
        self.assertEqual(rc, 0)
        providers = [c.args[0][c.args[0].index("--provider") + 1] for c in run.call_args_list]
        self.assertEqual(providers, ["freellm", "nous", "anthropic"])
        toolsets = run.call_args.args[0][run.call_args.args[0].index("--toolsets") + 1]
        self.assertIn("no_mcp", toolsets.split(","))
        ledger = (m.REPORT_DIR / "_ledger.jsonl").read_text(encoding="utf-8").splitlines()
        self.assertEqual([json.loads(l)["ok"] for l in ledger], [False, False, True])

    def test_output_survives_a_cp1252_console(self):
        m = load(self.vault)
        ok = '{"skills_changed": [], "lessons": 0, "note": "a → b"}'
        console = io.TextIOWrapper(io.BytesIO(), encoding="cp1252")
        with mock.patch.object(sys, "stdout", console):
            rc, _ = self._main(m, [fake_proc(0, ok)], "--key", "GH-9", "--flow", "game-full-lite-sonnet", "--status", "done")
        self.assertEqual(rc, 0)

    def test_all_routes_fail(self):
        m = load(self.vault, AIDP_LEARN_ROUTES="freellm:auto:smart")
        rc, _ = self._main(m, [fake_proc(3, "")], "--key", "GH-9", "--flow", "game-full-lite-sonnet", "--status", "done")
        self.assertEqual(rc, 3)


if __name__ == "__main__":
    unittest.main()
