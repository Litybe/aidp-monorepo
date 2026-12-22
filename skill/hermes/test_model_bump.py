#!/usr/bin/env python3
"""Tests unitaires de model_bump.py : `python skill/hermes/test_model_bump.py`. Fixtures temporaires."""
import contextlib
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

import model_bump as mb


def make_env(root: Path):
    hermes = root / "hermes"
    aidp = root / ".aidp"
    hermes.mkdir(parents=True)
    aidp.mkdir(parents=True)
    (hermes / "config.yaml").write_text(
        "model:\n"
        "  default: gemini-3.8-flash\n"
        "  provider: antigravity-oauth\n"
        "fallback_providers:\n"
        "  - provider: anthropic\n"
        "    model: claude-sonnet-5-6\n"
        "delegation:\n"
        "  backends:\n"
        "    model_map:\n"
        "      options:\n"
        "        - name: code\n"
        "          provider: antigravity\n"
        "          model: gemini-4-neon-medium\n"
        "          fallback_providers:\n"
        "            - provider: anthropic\n"
        "              model: claude-haiku-5-5\n"
        "agent:\n"
        "  reasoning_overrides:\n"
        "    claude-sonnet-5-6: medium\n"
        "    claude-haiku-5-5: low\n",
        encoding="utf-8",
    )
    (hermes / "models_dev_cache.json").write_text(
        json.dumps({
            "anthropic": {
                "models": {
                    "claude-haiku-5-5": {"release_date": "2026-10-07", "cost": {"input": 0.1, "output": 0.5, "cache_read": 0.01, "cache_write": 0.125}},
                    "claude-haiku-5-6": {"release_date": "2026-12-22", "cost": {"input": 0.2, "output": 1.0, "cache_read": 0.02, "cache_write": 0.25}},
                    "claude-sonnet-5-5": {"release_date": "2026-09-28", "cost": {"input": 2, "output": 10, "cache_read": 0.1, "cache_write": 2.5}},
                    "claude-sonnet-5-6": {"release_date": "2026-12-21", "cost": {"input": 2, "output": 10, "cache_read": 0.1, "cache_write": 2.5}},
                    "claude-sonnet-5-7": {"release_date": "2026-12-25", "cost": {"input": 2.5, "output": 12, "cache_read": 0.15, "cache_write": 3.0}},
                    "claude-sonnet-5-8-20261230": {"release_date": "2026-12-30", "cost": {"input": 3, "output": 15}},
                    "claude-sonnet-5-9-fast": {"release_date": "2026-12-31", "cost": {"input": 4, "output": 20}},
                }
            },
            "google": {
                "models": {
                    "gemini-4-neon": {"release_date": "2026-11-18", "cost": {"input": 3, "output": 15, "cache_read": 0.15}},
                    "gemini-4.5-neon": {"release_date": "2026-12-28", "cost": {"input": 3.5, "output": 17, "cache_read": 0.17}},
                    "gemini-4-flash": {"release_date": "2026-12-26", "cost": {"input": 1.5, "output": 7.5, "cache_read": 0.1}},
                    "gemini-krypton": {"release_date": "2026-12-29", "cost": {"input": 2, "output": 10}},
                }
            },
        }),
        encoding="utf-8",
    )
    (aidp / "config.json").write_text(
        json.dumps({
            "providers": {
                "hermes-claude": {
                    "catalog": [
                        {"id": "claude-sonnet-5-6", "label": "Sonnet 5.6"},
                        {"id": "claude-haiku-5-5", "label": "Haiku 5.5"},
                    ],
                    "models": {"medium": "claude-sonnet-5-6", "low": "claude-haiku-5-5"},
                },
                "hermes-agy": {
                    "catalog": [
                        {"id": "gemini-4-neon", "label": "Neon"},
                        {"id": "claude-sonnet-5-5", "label": "Claude Sonnet 5.5"},
                    ],
                    "models": {"high": "gemini-4-neon-high"},
                },
            }
        }),
        encoding="utf-8",
    )
    asset = root / "asset-prices.json"
    asset.write_text(
        json.dumps({
            "pricing_version": "2026-12-21",
            "tiers": {"sonnet-5-6": {"input": 2.0, "output": 10.0, "cache_write_5m": 2.5, "cache_write_1h": 4.0, "cache_read": 0.1}},
        }),
        encoding="utf-8",
    )
    return {
        "MODEL_BUMP_HERMES_HOME": str(hermes),
        "MODEL_BUMP_AIDP_HOME": str(aidp),
        "MODEL_BUMP_ASSET_PRICES": str(asset),
        "AIDP_MODEL_PRICES": str(aidp / "model-prices.json"),
        "AIDP_GATEWAY_DIR": str(root / "gateway"),
    }


AGY_SAMPLE = {
    "gemini-4-neon-medium": "Gemini Neon (Medium)",
    "gemini-4-neon-high": "Gemini Neon (High)",
    "gemini-4.5-neon-medium": "Gemini 4.5 Neon (Medium)",
    "gemini-4.5-neon-high": "Gemini 4.5 Neon (High)",
    "gemini-4-flash": "Gemini 4 Flash",
    "gemini-krypton-medium": "Gemini Krypton (Medium)",
    "claude-sonnet-5-5-medium": "Claude Sonnet 5.5 (Medium)",
}


class ModelBumpTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.env = make_env(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def _run(self, argv, agy=None, sub_run=None):
        buf = io.StringIO()
        with mock.patch.dict(os.environ, self.env), \
             mock.patch.object(mb, "fetch_agy_models", return_value=AGY_SAMPLE if agy is None else agy), \
             contextlib.redirect_stdout(buf):
            if sub_run is not None:
                with mock.patch.object(mb.subprocess, "run", side_effect=sub_run):
                    rc = mb.main(argv)
            else:
                rc = mb.main(argv)
        return rc, buf.getvalue()

    def test_detect_and_ignore_snapshots_and_fast(self):
        with mock.patch.dict(os.environ, self.env):
            p = mb.resolve_paths()
            ant, goo = mb.load_cache_models(p["models_cache"])
            reps, codes = mb.detect_proposals(mb._load_yaml(p["config_yaml"]), mb._load_json(p["aidp_config"]), ant, goo, AGY_SAMPLE)
        pairs = {(r["old"], r["new"], r["provider"]) for r in reps}
        self.assertIn(("claude-sonnet-5-6", "claude-sonnet-5-7", "anthropic"), pairs)
        self.assertIn(("claude-haiku-5-5", "claude-haiku-5-6", "anthropic"), pairs)
        self.assertIn(("gemini-4-neon-medium", "gemini-4.5-neon-medium", "antigravity"), pairs)
        self.assertIn(("gemini-4-neon-high", "gemini-4.5-neon-high", "antigravity"), pairs)
        self.assertIn(("gemini-3.8-flash", "gemini-4-flash", "antigravity"), pairs)
        # Snapshot daté / -fast ignorés
        self.assertFalse(any("20261230" in r["new"] or "-fast" in r["new"] for r in reps))
        # claude-sonnet-5-5 sur hermes-agy ne doit PAS passer en 5-7 (absent d'agy)
        self.assertFalse(any(r["old"] == "claude-sonnet-5-5" for r in reps))
        # Nouveau nom de code listé
        self.assertEqual([c["id"] for c in codes], ["gemini-krypton"])

    def test_no_downgrade(self):
        ant = {"claude-sonnet-5-5": {"release_date": "2026-09-28"}}
        self.assertIsNone(mb.find_best_claude("claude-sonnet-5-6", ant))
        self.assertIsNone(mb.find_best_gemini("gemini-4.5-neon-high", {"gemini-4-neon-high"}))

    def test_codename_never_auto_bumped(self):
        self.assertIsNone(mb.find_best_gemini("gemini-helium-medium", {"gemini-krypton-medium", "gemini-4-neon-medium"}))

    def test_check_empty_stdout_on_repeat_and_when_clean(self):
        rc, out1 = self._run(["check"])
        self.assertEqual(rc, 0)
        self.assertIn("claude-sonnet-5-6 -> claude-sonnet-5-7", out1)
        self.assertIn("nouveau, à choisir avec --map", out1)
        self.assertIn("Commande pour appliquer : python ", out1)
        self.assertIn("Ne rien appliquer sans le go de l'utilisateur.", out1)
        rc, out2 = self._run(["check"])
        self.assertEqual(rc, 0)
        self.assertEqual(out2, "")
        # Aucun changement
        rc, out3 = self._run(["check", "--reset-state"], agy={})
        self.assertEqual(rc, 0)
        self.assertIn("claude-sonnet-5-6 -> claude-sonnet-5-7", out3)

    def test_apply_rewrites_and_failed_test_writes_nothing(self):
        calls = []

        def fake_fail(cmd, **kw):
            calls.append(cmd)
            return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="boom")

        aidp_before = (self.root / ".aidp" / "config.json").read_text(encoding="utf-8")
        rc, _ = self._run(["apply"], sub_run=fake_fail)
        self.assertEqual(rc, 1)
        self.assertEqual((self.root / ".aidp" / "config.json").read_text(encoding="utf-8"), aidp_before)
        self.assertFalse((self.root / ".aidp" / "model-prices.json").exists())
        self.assertFalse(any("set" in c for c in calls))

        # Maintenant tous les tests réussissent
        set_calls = []

        def fake_ok(cmd, **kw):
            if len(cmd) >= 3 and cmd[1] == "chat":
                return subprocess.CompletedProcess(cmd, 0, stdout="OK", stderr="")
            set_calls.append(cmd)
            return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

        rc, _ = self._run(["apply"], sub_run=fake_ok)
        self.assertEqual(rc, 0)
        aidp_after = json.loads((self.root / ".aidp" / "config.json").read_text(encoding="utf-8"))
        self.assertEqual(aidp_after["providers"]["hermes-claude"]["models"]["medium"], "claude-sonnet-5-7")
        self.assertEqual(aidp_after["providers"]["hermes-claude"]["catalog"][0]["label"], "Sonnet 5.7")
        self.assertEqual(aidp_after["providers"]["hermes-agy"]["models"]["high"], "gemini-4.5-neon-high")
        self.assertEqual(aidp_after["providers"]["hermes-agy"]["catalog"][1]["id"], "claude-sonnet-5-5")
        prices = json.loads((self.root / ".aidp" / "model-prices.json").read_text(encoding="utf-8"))
        self.assertIn("sonnet-5-7", prices["tiers"])
        self.assertEqual(prices["tiers"]["sonnet-5-7"]["cache_write_1h"], 5.0)
        self.assertTrue(any(c[1:3] == ["config", "set"] and c[3] == "delegation.backends.model_map.options" for c in set_calls))
        self.assertTrue(any(c[1:3] == ["config", "set"] and c[3] == "agent.reasoning_overrides" for c in set_calls))
        self.assertTrue(any(c[1:3] == ["config", "set"] and c[3] == "model.default" for c in set_calls))


    def test_apply_rollback_removes_newly_created_prices(self):
        def fake_ok(cmd, **kw):
            self.assertEqual(kw["env"]["HERMES_HOME"], self.env["MODEL_BUMP_HERMES_HOME"])
            return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

        orig_write = mb._write_json

        def flaky_write(path, data):
            if Path(path).name == "model-prices.json":
                orig_write(path, data)
                raise OSError("disk full")
            orig_write(path, data)

        aidp_before = (self.root / ".aidp" / "config.json").read_text(encoding="utf-8")
        with mock.patch.object(mb, "_write_json", side_effect=flaky_write):
            rc, _ = self._run(["apply", "--skip-test"], sub_run=fake_ok)
        self.assertEqual(rc, 1)
        self.assertFalse((self.root / ".aidp" / "model-prices.json").exists())
        self.assertEqual((self.root / ".aidp" / "config.json").read_text(encoding="utf-8"), aidp_before)

    def test_proposal_file_persists_and_tracks_apply_and_ignore(self):
        prop_path = self.root / "gateway" / "model-bump-proposal.json"
        rc, out1 = self._run(["check"])
        self.assertEqual(rc, 0)
        self.assertTrue(out1)
        data = json.loads(prop_path.read_text(encoding="utf-8"))
        self.assertEqual(data["status"], "pending")
        self.assertEqual(data["codenames"][0]["id"], "gemini-krypton")
        self.assertIn("gemini-4-neon-medium", data["codenames"][0]["replaceable"])
        # Répétition silencieuse : fichier conservé
        rc, out2 = self._run(["check"])
        self.assertEqual(rc, 0)
        self.assertEqual(out2, "")
        self.assertTrue(prop_path.is_file())
        self.assertEqual(json.loads(prop_path.read_text(encoding="utf-8"))["status"], "pending")
        # Ignore
        rc, _ = self._run(["ignore"])
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(prop_path.read_text(encoding="utf-8"))["status"], "ignored")
        # Check silencieux après ignore : reste ignored
        rc, out3 = self._run(["check"])
        self.assertEqual(rc, 0)
        self.assertEqual(out3, "")
        self.assertEqual(json.loads(prop_path.read_text(encoding="utf-8"))["status"], "ignored")
        # Reset puis échec test -> status failed avec message
        rc, _ = self._run(["check", "--reset-state"])
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(prop_path.read_text(encoding="utf-8"))["status"], "pending")

        def fake_fail(cmd, **kw):
            return subprocess.CompletedProcess(cmd, 1, stdout="", stderr="boom")

        rc, _ = self._run(["apply"], sub_run=fake_fail)
        self.assertEqual(rc, 1)
        after_fail = json.loads(prop_path.read_text(encoding="utf-8"))
        self.assertEqual(after_fail["status"], "failed")
        self.assertIn("boom", after_fail["message"])
        # Succès -> applied
        def fake_ok(cmd, **kw):
            if len(cmd) >= 3 and cmd[1] == "chat":
                return subprocess.CompletedProcess(cmd, 0, stdout="OK", stderr="")
            return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

        rc, _ = self._run(["apply"], sub_run=fake_ok)
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(prop_path.read_text(encoding="utf-8"))["status"], "applied")

    def test_build_prices_data_missing_cache_fields(self):
        asset = self.root / "b4-asset.json"
        user = self.root / "b4-user.json"
        asset.write_text(
            json.dumps({
                "pricing_version": "2026-12-21",
                "tiers": {
                    "sonnet-5-6": {
                        "input": 2.0,
                        "output": 10.0,
                        "cache_write_5m": 2.5,
                        "cache_write_1h": 4.0,
                        "cache_read": 0.1,
                    }
                },
            }),
            encoding="utf-8",
        )
        anthropic = {
            "claude-sonnet-5-6": {"cost": {"input": 2.2, "output": 11.0}},
            "claude-sonnet-5-8": {"cost": {"input": 4.0, "output": 20.0}},
        }
        google = {
            "gemini-4-flash": {"cost": {"input": 1.0, "output": 5.0}},
        }
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            data, missing, changed = mb.build_prices_data(
                asset, user, ["claude-sonnet-5-6", "claude-sonnet-5-8", "gemini-4-flash"], anthropic, google
            )
        self.assertEqual(missing, [])
        self.assertTrue(changed)
        s56 = data["tiers"]["sonnet-5-6"]
        self.assertEqual(s56["cache_write_5m"], 2.5)
        self.assertEqual(s56["cache_read"], 0.1)
        s58 = data["tiers"]["sonnet-5-8"]
        self.assertEqual(s58["cache_write_5m"], 5.0)
        self.assertEqual(s58["cache_read"], 0.0)
        g4 = data["tiers"]["gemini-4-flash"]
        self.assertEqual(g4["cache_write_5m"], 0.0)
        self.assertEqual(g4["cache_write_1h"], 0.0)
        self.assertEqual(g4["cache_read"], 0.0)
        stderr = err.getvalue()
        lines = [line for line in stderr.splitlines() if line.strip()]
        self.assertEqual(len(lines), 1)
        self.assertNotIn("claude-sonnet-5-6", stderr)
        self.assertIn("cache_read: claude-sonnet-5-8, gemini-4-flash", stderr)
        self.assertIn("cache_write: gemini-4-flash", stderr)
        self.assertNotIn("cache_write: claude-sonnet-5-8", stderr)

    def test_claude_families_fable_unknown_and_dated_ids(self):
        anthropic = {
            "claude-fable-5-1": {"family": "claude-fable", "release_date": "2026-10-01"},
            "claude-fable-5-2": {"family": "claude-fable", "release_date": "2026-12-01"},
            "claude-nova-1-0": {"family": "claude-nova", "release_date": "2026-11-01"},
            "claude-nova-1-1": {"family": "claude-nova", "release_date": "2026-12-10"},
            "claude-haiku-4-5": {"family": "claude-haiku", "release_date": "2025-10-01"},
            "claude-haiku-4-5-20251001": {"family": "claude-haiku", "release_date": "2025-10-02"},
        }
        self.assertEqual(mb.find_best_claude("claude-fable-5-1", anthropic), "claude-fable-5-2")
        self.assertEqual(mb.find_best_claude("claude-nova-1-0", anthropic), "claude-nova-1-1")
        self.assertEqual(mb.parse_claude("claude-zephyr-2-3"), ("zephyr", (2, 3)))
        self.assertIsNone(mb.find_best_claude("claude-haiku-4-5", anthropic))
        self.assertIsNone(mb.parse_claude("claude-haiku-4-5-20251001", anthropic))

    def test_check_updates_prices_without_touching_configs_and_is_idempotent(self):
        yaml_before = (self.root / "hermes" / "config.yaml").read_text(encoding="utf-8")
        aidp_before = (self.root / ".aidp" / "config.json").read_text(encoding="utf-8")
        prices_path = self.root / ".aidp" / "model-prices.json"
        err1 = io.StringIO()
        with contextlib.redirect_stderr(err1):
            rc1, _ = self._run(["check"], sub_run=lambda *a, **kw: self.fail("subprocess.run called"))
        self.assertEqual(rc1, 0)
        self.assertTrue(prices_path.is_file())
        self.assertEqual((self.root / "hermes" / "config.yaml").read_text(encoding="utf-8"), yaml_before)
        self.assertEqual((self.root / ".aidp" / "config.json").read_text(encoding="utf-8"), aidp_before)
        data1 = json.loads(prices_path.read_text(encoding="utf-8"))
        self.assertIn("sonnet-5-7", data1["tiers"])
        self.assertIn("gemini-4-neon", data1["tiers"])
        self.assertEqual(data1["tiers"]["gemini-4-neon"]["cache_write_1h"], 0.0)
        ver1 = data1["pricing_version"]

        err2 = io.StringIO()
        with contextlib.redirect_stderr(err2):
            rc2, out2 = self._run(["check"], sub_run=lambda *a, **kw: self.fail("subprocess.run called"))
        self.assertEqual(rc2, 0)
        self.assertEqual(out2, "")
        data2 = json.loads(prices_path.read_text(encoding="utf-8"))
        self.assertEqual(data2["pricing_version"], ver1)

    def test_check_missing_cache_writes_no_prices_and_warns(self):
        (self.root / "hermes" / "models_dev_cache.json").unlink()
        prices_path = self.root / ".aidp" / "model-prices.json"
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            rc, _ = self._run(["check"], sub_run=lambda *a, **kw: self.fail("subprocess.run called"))
        self.assertEqual(rc, 0)
        self.assertFalse(prices_path.exists())
        self.assertIn("cache absent", err.getvalue())

    def test_check_price_write_failure_still_produces_proposal(self):
        orig_write = mb._write_json

        def fail_prices(path, data):
            if Path(path).name == "model-prices.json":
                raise OSError("read-only")
            orig_write(path, data)

        err = io.StringIO()
        with mock.patch.object(mb, "_write_json", side_effect=fail_prices), contextlib.redirect_stderr(err):
            rc, out = self._run(["check"], sub_run=lambda *a, **kw: self.fail("subprocess.run called"))
        self.assertEqual(rc, 0)
        self.assertIn("claude-sonnet-5-6 -> claude-sonnet-5-7", out)
        self.assertIn("erreur mise à jour prix", err.getvalue())

    def test_check_corrupted_prices_file_left_intact_and_produces_proposal(self):
        prices_path = self.root / ".aidp" / "model-prices.json"
        prices_path.parent.mkdir(parents=True, exist_ok=True)
        prices_path.write_text("{broken", encoding="utf-8")
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            rc, out = self._run(["check"], sub_run=lambda *a, **kw: self.fail("subprocess.run called"))
        self.assertEqual(rc, 0)
        self.assertIn("claude-sonnet-5-6 -> claude-sonnet-5-7", out)
        self.assertEqual(prices_path.read_text(encoding="utf-8"), "{broken")
        self.assertIn("erreur mise à jour prix", err.getvalue())


if __name__ == "__main__":
    unittest.main()
