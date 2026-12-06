#!/usr/bin/env python3
"""Tests des fonctions pures de unity_batch.py : `python scripts/test_unity_batch.py`."""
import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import unity_batch as ub  # noqa: E402


class IsLive(unittest.TestCase):
    def test_live_project_and_children(self):
        with mock.patch.dict(os.environ, {"AIDP_UNITY_LIVE": "W:/PixelHood"}):
            self.assertTrue(ub.is_live("W:/PixelHood"))
            self.assertTrue(ub.is_live("W:/PixelHood/Assets"))

    def test_sibling_worktrees_are_not_live(self):
        with mock.patch.dict(os.environ, {"AIDP_UNITY_LIVE": "W:/PixelHood"}):
            self.assertFalse(ub.is_live("W:/PixelHood-test-uwt"))
            self.assertFalse(ub.is_live("W:/wt/PixelHood/lane-dev"))

    def test_default_guards_only_the_live_checkout(self):
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertTrue(ub.is_live("W:/PixelHood"))
            self.assertFalse(ub.is_live("W:/wt/PixelHood/lane-dev"))


class SeedLibrary(unittest.TestCase):
    def test_existing_library_is_left_alone(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "Library"))
            with mock.patch.object(ub, "uwt_hydrate") as hydrate:
                self.assertEqual(ub.seed_library(d), "")
                hydrate.assert_not_called()

    def test_uwt_first(self):
        with tempfile.TemporaryDirectory() as d:
            with mock.patch.object(ub, "uwt_hydrate", return_value=True), mock.patch.object(ub, "robocopy") as copy:
                self.assertEqual(ub.seed_library(d), "uwt")
                copy.assert_not_called()

    def test_copy_fallback(self):
        with tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as seed:
            with mock.patch.object(ub, "uwt_hydrate", return_value=False), mock.patch.object(ub, "SEED_DIR", seed), \
                    mock.patch.object(ub, "robocopy", return_value=True):
                self.assertEqual(ub.seed_library(d), "copy")

    def test_nothing_available(self):
        with tempfile.TemporaryDirectory() as d:
            with mock.patch.object(ub, "uwt_hydrate", return_value=False), \
                    mock.patch.object(ub, "SEED_DIR", os.path.join(d, "absent")):
                self.assertEqual(ub.seed_library(d), "")

    def test_uwt_missing_tool(self):
        with tempfile.TemporaryDirectory() as d:
            with mock.patch.dict(os.environ, {"AIDP_UWT": os.path.join(d, "absent.sh")}):
                self.assertFalse(ub.uwt_hydrate(d))


if __name__ == "__main__":
    unittest.main()
