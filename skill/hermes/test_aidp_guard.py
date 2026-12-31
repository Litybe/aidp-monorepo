#!/usr/bin/env python3
"""Tests de aidp_guard.py : `python skill/hermes/test_aidp_guard.py`. Le hook tourne en sous-processus, comme sous Hermes."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing

HOOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "aidp_guard.py")
VAULT = "D:/AIDP/Vault"


def run(profile, tool, tool_input, cwd="D:/AIDP", session_id="", **env):
    full_env = {k: v for k, v in os.environ.items()
                if not k.startswith(("AIDP_RUN", "AIDP_STAGE", "AIDP_READ_ONLY", "AIDP_GUARD_"))}
    full_env.update({"AIDP_GUARD_VAULT": VAULT, "AIDP_GUARD_WORKTREE_ROOT": "W:/wt",
                     "AIDP_GUARD_EDITOR_ROOT": "W:/PixelHood"})
    full_env.update(env)
    payload = json.dumps({"profile": profile, "tool_name": tool, "tool_input": tool_input, "cwd": cwd,
                          "session_id": session_id})
    proc = subprocess.run([sys.executable, HOOK], input=payload, text=True, capture_output=True, env=full_env)
    return proc.returncode, proc.stdout


class GuardCase(unittest.TestCase):
    def assertAllowed(self, *args, **kw):
        rc, out = run(*args, **kw)
        self.assertEqual(rc, 0, out)

    def assertBlocked(self, *args, **kw):
        rc, out = run(*args, **kw)
        self.assertEqual(rc, 2, out)
        self.assertEqual(json.loads(out)["action"], "block")


class GuardTests(GuardCase):
    def test_default_profile_passthrough(self):
        self.assertAllowed("default", "terminal", {"command": "git push --force origin main"})

    def test_ro_vault_write_allowed(self):
        self.assertAllowed("aidp-ro", "write_file", {"path": f"{VAULT}/Pipelines/x/review/findings.json"})

    def test_ro_repo_write_blocked(self):
        self.assertBlocked("aidp-ro", "write_file", {"path": "W:/wt/GH-1/Assets/Foo.cs"})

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
        self.assertBlocked("aidp-worktree", "write_file", {"path": "W:/PixelHood/Assets/Foo.cs"}, cwd="W:/wt/GH-1")
        self.assertAllowed("aidp-worktree", "write_file", {"path": "W:/wt/GH-1/Assets/Foo.cs"}, cwd="W:/wt/GH-1")

    def test_credentials_and_aidp_config_blocked(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": "W:/wt/GH-1/.env"})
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

    def test_hub_mcp_call_is_guarded_like_the_direct_call(self):
        draw = {"server": "aseprite", "tool": "draw", "arguments": {}}
        for name in ("mcp__hub__mcp_call", "mcp__editor_hub_1a2b3c__mcp_call", "mcp_hub_mcp_call"):
            self.assertBlocked("aidp-art", name, draw, AIDP_STAGE="review")
            self.assertAllowed("aidp-art", name, {"server": "aseprite", "tool": "lint"}, AIDP_STAGE="review")
        unity = {"server": "unity-mcp", "tool": "Unity_RunCommand"}
        self.assertBlocked("aidp-ro", "mcp__hub__mcp_call", unity)
        wrapped = {"calls": [{"name": "mcp__hub__mcp_call", "arguments": draw}]}
        self.assertBlocked("aidp-art", "tool_call", wrapped, AIDP_STAGE="brief")

    def test_direct_editor_tools_are_guarded(self):
        for name in ("mcp__unity-mcp__manage_scene", "mcp__editor_unity_mcp_1a2b3c4d__manage_scene",
                     "mcp__editor_aseprite_1a2b3c4d__pixels_write"):
            self.assertBlocked("aidp-ro", name, {})
        self.assertAllowed("aidp-ro", "mcp__editor_aseprite_1a2b3c4d__sprite_inspect", {})

    def test_unreadable_hub_call_is_refused_in_read_only(self):
        for call in (
            {"server": "aseprite", "tool": "draw.all"},
            {"server": "ase prite", "tool": "draw"},
            {"server": "aseprite", "tool": "draw__lint"},
            {"server": "aseprite"},
            "aseprite",
        ):
            self.assertBlocked("aidp-art", "mcp__hub__mcp_call", call, AIDP_STAGE="review")
            wrapped = {"calls": [{"name": "mcp__hub__mcp_call", "arguments": call}]}
            self.assertBlocked("aidp-art", "tool_call", wrapped, AIDP_STAGE="review")
            self.assertAllowed("aidp-art", "mcp__hub__mcp_call", call, AIDP_STAGE="generate")

    def test_read_only_env_forces_ro(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": "W:/wt/GH-1/a.cs"}, AIDP_READ_ONLY="1")

    def test_custom_roots(self):
        self.assertBlocked("aidp-worktree", "write_file", {"path": "E:/Game/a.cs"}, cwd="E:/trees/GH-1",
                           AIDP_GUARD_WORKTREE_ROOT="E:/trees", AIDP_GUARD_EDITOR_ROOT="E:/Game")


class SessionScopeTests(GuardCase):
    """La gateway Hermes partagée garde l'`AIDP_RUN` du stage qui l'a démarrée : seule la session décide."""

    MERGE = {"command": "gh pr merge 12 --squash"}
    STAGE_PROMPT = "Rôle.\n\n```\nAIDP_RUN=20260101-000000-abcd\nAIDP_STAGE=executor\n```\n"

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = tmp.name
        with closing(sqlite3.connect(os.path.join(tmp.name, "state.db"))) as db:
            db.execute("CREATE TABLE sessions (id TEXT, parent_session_id TEXT, source TEXT)")
            db.execute("CREATE TABLE messages (id INTEGER PRIMARY KEY, session_id TEXT, role TEXT, content TEXT)")
            db.executemany("INSERT INTO sessions VALUES (?, ?, ?)", [
                ("chat", None, "acp"), ("chat-child", "chat", "subagent"),
                ("stage", None, "acp"), ("stage-child", "stage", "subagent"), ("stage-grandchild", "stage-child", "subagent"),
                ("auto", None, "local"), ("retro", None, "tool"), ("empty", None, "acp")])
            db.executemany("INSERT INTO messages (session_id, role, content) VALUES (?, ?, ?)", [
                ("chat", "user", "Pourquoi `AIDP_RUN=x` me bloque ?"), ("chat", "user", self.STAGE_PROMPT),
                ("chat-child", "user", "Merge la PR"),
                ("stage", "user", self.STAGE_PROMPT), ("stage", "user", "continue"),
                ("stage-child", "user", "Corrige"), ("stage-grandchild", "user", "Cherche"),
                ("auto", "user", "You run autonomously: never ask a question. Fix the PR."),
                ("retro", "user", "Rétrospective")])
            db.commit()

    def test_conversation_can_merge_despite_inherited_run(self):
        for session in ("chat", "chat-child"):
            self.assertAllowed("default", "terminal", self.MERGE, session_id=session,
                               HERMES_HOME=self.home, AIDP_RUN="autre-run")

    def test_unattended_session_blocked_without_inherited_run(self):
        for session in ("stage", "stage-child", "stage-grandchild", "auto", "retro"):
            with self.subTest(session):
                self.assertBlocked("default", "terminal", self.MERGE, session_id=session, HERMES_HOME=self.home)

    def test_unreadable_session_falls_back_to_environment(self):
        for home, session in ((self.home, "inconnue"), (self.home, "empty"), (self.home + "/absent", "chat")):
            with self.subTest(session):
                self.assertBlocked("default", "terminal", self.MERGE, session_id=session, HERMES_HOME=home, AIDP_RUN="r")
                self.assertAllowed("default", "terminal", self.MERGE, session_id=session, HERMES_HOME=home)


if __name__ == "__main__":
    unittest.main()
