#!/usr/bin/env python3
"""Tests de aidp_guard.py : `python skill/hermes/test_aidp_guard.py`. Le hook tourne en sous-processus, comme sous Hermes."""
import json
import os
import subprocess
import sys
import unittest

HOOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "aidp_guard.py")
if os.name == "nt":
    AIDP_ROOT, WORKTREE_ROOT, EDITOR_ROOT, OTHER_DRIVE = "D:/AIDP", "W:/wt", "W:/PixelHood", "E:"
else:
    AIDP_ROOT, WORKTREE_ROOT, EDITOR_ROOT, OTHER_DRIVE = "/srv/aidp", "/srv/wt", "/srv/PixelHood", "/srv/e"
VAULT = f"{AIDP_ROOT}/Vault"


def run(profile, tool, tool_input, cwd=AIDP_ROOT, **env):
    full_env = {k: v for k, v in os.environ.items()
                if not k.startswith(("AIDP_RUN", "AIDP_STAGE", "AIDP_READ_ONLY", "AIDP_GUARD_"))}
    full_env.update({"AIDP_GUARD_VAULT": VAULT, "AIDP_GUARD_WORKTREE_ROOT": WORKTREE_ROOT,
                     "AIDP_GUARD_EDITOR_ROOT": EDITOR_ROOT})
    full_env.update(env)
    payload = json.dumps({"profile": profile, "tool_name": tool, "tool_input": tool_input, "cwd": cwd})
    proc = subprocess.run([sys.executable, HOOK], input=payload, text=True, capture_output=True, env=full_env)
    return proc.returncode, proc.stdout


class GuardTests(unittest.TestCase):
    def assertAllowed(self, *args, **kw):
        rc, out = run(*args, **kw)
        self.assertEqual(rc, 0, out)

    def assertBlocked(self, *args, **kw):
        rc, out = run(*args, **kw)
        self.assertEqual(rc, 2, out)
        self.assertEqual(json.loads(out)["action"], "block")

    def test_default_profile_passthrough(self):
        self.assertAllowed("default", "terminal", {"command": "git push --force origin main"})

    def test_ro_vault_write_allowed(self):
        self.assertAllowed("aidp-ro", "write_file", {"path": f"{VAULT}/Pipelines/x/review/findings.json"})

    def test_ro_repo_write_blocked(self):
        self.assertBlocked("aidp-ro", "write_file", {"path": f"{WORKTREE_ROOT}/GH-1/Assets/Foo.cs"})

    def test_ro_read_only_git_allowed(self):
        self.assertAllowed("aidp-ro", "terminal", {"command": "git fetch origin && gh api repos/x/y/pulls"})

    def test_ro_git_commit_blocked(self):
        self.assertBlocked("aidp-ro", "terminal", {"command": "git commit -m x"})

    def test_ro_sed_in_place_blocked(self):
        self.assertBlocked("aidp-ro", "terminal", {"command": "sed -i s/a/b/ Foo.cs"})

    def test_ro_execute_code_write_blocked(self):
        self.assertBlocked("aidp-ro", "execute_code", {"code": "Path('a').write_text('x')"})

    def test_worktree_normal_push_allowed(self):
        self.assertAllowed("aidp-worktree", "terminal", {"command": "git push origin feat/GH-1"})

    def test_force_push_blocked(self):
        self.assertBlocked("aidp-worktree", "terminal", {"command": "git push --force origin feat/GH-1"})
        self.assertBlocked("aidp-worktree", "terminal", {"command": "git push origin +feat/GH-1"})

    def test_push_main_blocked(self):
        self.assertBlocked("aidp-worktree", "terminal", {"command": "git push origin HEAD:main"})

    def test_pr_merge_blocked(self):
        self.assertBlocked("aidp-worktree", "terminal", {"command": "gh pr merge 12 --squash"})

    def test_worktree_cannot_write_editor_checkout(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": f"{EDITOR_ROOT}/Assets/Foo.cs"}, cwd=f"{WORKTREE_ROOT}/GH-1")
        self.assertAllowed("aidp-worktree", "write_file", {"path": f"{WORKTREE_ROOT}/GH-1/Assets/Foo.cs"}, cwd=f"{WORKTREE_ROOT}/GH-1")

    def test_credentials_and_aidp_config_blocked(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": f"{WORKTREE_ROOT}/GH-1/.env"})
        self.assertBlocked("aidp-worktree", "write_file", {"path": "~/.aidp/config.json"})

    def test_art_review_stage_mcp(self):
        self.assertAllowed("aidp-art", "mcp__aseprite__lint", {}, AIDP_STAGE="review")
        self.assertBlocked("aidp-art", "mcp__aseprite__draw", {}, AIDP_STAGE="review")
        self.assertBlocked("aidp-art", "mcp__pixellab__create_character", {}, AIDP_STAGE="verify")
        self.assertAllowed("aidp-art", "mcp__pixellab__get_balance", {}, AIDP_STAGE="verify")

    def test_art_produce_stage_mutating_mcp_allowed(self):
        self.assertAllowed("aidp-art", "mcp__aseprite__draw", {}, AIDP_STAGE="generate")

    def test_ro_tool_call_wrapper_checked(self):
        self.assertBlocked("aidp-art", "tool_call", {"calls": [{"name": "mcp__aseprite__draw"}]}, AIDP_STAGE="brief")

    def test_read_only_env_forces_ro(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": f"{WORKTREE_ROOT}/GH-1/a.cs"}, AIDP_READ_ONLY="1")

    def test_custom_roots(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": f"{OTHER_DRIVE}/Game/a.cs"}, cwd=f"{OTHER_DRIVE}/trees/GH-1",
                           AIDP_GUARD_WORKTREE_ROOT=f"{OTHER_DRIVE}/trees", AIDP_GUARD_EDITOR_ROOT=f"{OTHER_DRIVE}/Game")


if __name__ == "__main__":
    unittest.main()
