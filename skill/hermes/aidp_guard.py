#!/usr/bin/env python3
"""Hermes pre_tool_call guard for AIDP worker profiles and runs.

Enforces two layers that `--yolo` cannot enforce natively:
1. Autonomous safety rules across all `aidp-*` worker profiles and every unattended AIDP session
   (see `_is_unattended_session`); a conversation with the user is never restricted:
   - No `git push --force` / `-f` / `--force-with-lease` or force refspecs (`+...`)
   - No `git push` targeting `main` or `master`
   - No `gh pr merge` or `gh pr close`
   - No writes to `~/.aidp` or `.env` / `auth.json` credential files
   - From a `W:/wt/<ticket>` worktree, no writes into the live `W:/PixelHood` Editor checkout
2. Read-Only enforcement on `aidp-ro`, and on `aidp-art` during read-only stages
   (`$AIDP_STAGE` in review/verify/brief/prepare/verdict/report/diagnose/plan, or `AIDP_READ_ONLY=1`):
   - `write_file` / `patch` allowed ONLY under `D:/AIDP/Vault` (`$AIDP_VAULT` / `$AIDP_STAGE_DIR`) and temp/scratch dirs
   - Mutating `git` / `gh` commands and `sed -i` / `perl -i` blocked in `terminal`
   - Mutating `aseprite`, `pixellab`, and `unity` MCP calls (direct or via `tool_call`) blocked
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import sys
from contextlib import closing
from pathlib import Path
from typing import Any

WORKER_PROFILES = {"aidp-ro", "aidp-worktree", "aidp-editor", "aidp-art"}
# Machine paths, overridable per install. Defaults match the gamedev profile (D: for AIDP, W: for Unity).
VAULT_ROOT = os.environ.get("AIDP_GUARD_VAULT", "D:/AIDP/Vault")
WORKTREE_ROOT = os.environ.get("AIDP_GUARD_WORKTREE_ROOT", "W:/wt")
EDITOR_ROOT = os.environ.get("AIDP_GUARD_EDITOR_ROOT", "W:/PixelHood")
RO_ART_STAGES = {"review", "verify", "brief", "prepare", "verdict", "report", "diagnose", "plan"}

# What AIDP writes in the first message of a session nobody attends: the stage variables, the autonomy preamble.
UNATTENDED_PROMPT_RE = re.compile(r"^AIDP_RUN=\S+\s*$|\AYou run autonomously: never ask a question\.", re.MULTILINE)
# Source AIDP gives its background `hermes chat --oneshot` launches.
UNATTENDED_SOURCE = "tool"
ROOT_SESSION_SQL = """
WITH RECURSIVE chain(id, parent, source, depth) AS (
    SELECT id, parent_session_id, source, 0 FROM sessions WHERE id = ?
    UNION ALL
    SELECT s.id, s.parent_session_id, s.source, depth + 1 FROM sessions s JOIN chain ON s.id = chain.parent
    WHERE depth < 50
)
SELECT source, (SELECT content FROM messages WHERE session_id = chain.id AND role = 'user' ORDER BY id LIMIT 1)
FROM chain ORDER BY depth DESC LIMIT 1
"""

ASEPRITE_RO_TOOLS = {
    "health",
    "project_profile",
    "sprite_inspect",
    "sprite_stats",
    "preview",
    "read_grid",
    "pixels_read",
    "lint",
    "anim_audit",
    "tag_list",
    "slice_list",
    "palette_get",
    "palette_presets",
    "unity_validate",
    "list_prompts",
    "get_prompt",
    "list_resources",
    "read_resource",
}

PIXELLAB_RO_EXACT = {
    "pixelart_workbench",
    "search_help",
    "search_knowledge",
    "view_map",
    "read_resource",
    "sandbox_read",
    "sandbox_read_image",
}
PIXELLAB_RO_PREFIXES = ("get_", "list_")


def block(reason: str) -> None:
    sys.stdout.write(json.dumps({"action": "block", "message": f"[aidp_guard] {reason}"}, ensure_ascii=False))
    sys.stdout.flush()
    sys.exit(2)


def _is_unattended_session(session_id: str) -> bool:
    """Whether AIDP runs this session, or the one that delegated to it, without the user.

    Hermes serves every session from one gateway and hooks inherit that gateway's environment, frozen when it
    started: `AIDP_RUN` there belongs to whichever stage started the gateway, not to the calling session.
    The environment only decides when the session cannot be read.
    """
    home = os.environ.get("HERMES_HOME") or os.path.join(os.path.expanduser("~"), "AppData", "Local", "hermes")
    try:
        with closing(sqlite3.connect(f"{Path(home, 'state.db').as_uri()}?mode=ro", uri=True, timeout=5)) as db:
            row = db.execute(ROOT_SESSION_SQL, (session_id,)).fetchone()
    except (sqlite3.Error, ValueError):
        row = None
    if row and row[0] == UNATTENDED_SOURCE:
        return True
    if row and row[1]:
        return bool(UNATTENDED_PROMPT_RE.search(str(row[1])))
    return bool(os.environ.get("AIDP_RUN"))


def _norm_path(raw: str, cwd: str) -> str:
    text = raw.strip().strip('"').strip("'")
    m = re.match(r"^/([a-zA-Z])/(.*)$", text)
    if m:
        text = f"{m.group(1).upper()}:/{m.group(2)}"
    expanded = os.path.expanduser(os.path.expandvars(text))
    p = Path(expanded)
    if not p.is_absolute() and cwd:
        p = Path(cwd) / p
    try:
        resolved = str(p.resolve(strict=False))
    except OSError:
        resolved = os.path.abspath(str(p))
    return os.path.normcase(resolved).replace("\\", "/").rstrip("/")


def _is_under(path_norm: str, root_norm: str) -> bool:
    if not root_norm:
        return False
    r = root_norm.rstrip("/")
    return path_norm == r or path_norm.startswith(r + "/")


def _allowed_ro_roots(cwd: str) -> list[str]:
    home = os.path.expanduser("~")
    candidates = [
        VAULT_ROOT,
        os.environ.get("AIDP_VAULT", ""),
        os.environ.get("AIDP_STAGE_DIR", ""),
        os.environ.get("TMPDIR", ""),
        os.environ.get("TEMP", ""),
        os.environ.get("TMP", ""),
        os.path.join(home, "AppData", "Local", "hermes", "cache"),
        os.path.join(home, "AppData", "Local", "Temp"),
        "/tmp",
    ]
    return [_norm_path(c, cwd) for c in candidates if c and c.strip()]


def _check_file_target(raw_path: str, cwd: str, read_only: bool) -> None:
    if not raw_path:
        return
    target = _norm_path(raw_path, cwd)
    aidp_cfg_root = _norm_path(os.path.join(os.path.expanduser("~"), ".aidp"), cwd)
    if _is_under(target, aidp_cfg_root):
        block(f"Écriture interdite dans ~/.aidp ({raw_path}).")
    base = os.path.basename(target)
    if base in {".env", "auth.json"} or base.startswith(".env."):
        block(f"Écriture interdite sur fichier de credentials ({raw_path}).")

    cwd_norm = _norm_path(cwd, "") if cwd else ""
    wt_root = _norm_path(WORKTREE_ROOT, "")
    main_editor_root = _norm_path(EDITOR_ROOT, "")
    if cwd_norm and _is_under(cwd_norm, wt_root) and _is_under(target, main_editor_root):
        block(f"Session en worktree ({cwd}) : écriture interdite dans le checkout Éditeur principal {EDITOR_ROOT} ({raw_path}).")

    if read_only:
        allowed = _allowed_ro_roots(cwd)
        if not any(_is_under(target, root) for root in allowed):
            block(
                f"Profil/stage lecture seule : écriture refusée hors Vault/stage_dir ({raw_path}). "
                f"Écris uniquement tes artefacts dans le dossier de stage sous {VAULT_ROOT}."
            )


_GIT_PUSH_RE = re.compile(r"(?:^|[;&|]|&&|\|\|)\s*(?:rtk\s+)?git\b([^;&|]*)\bpush\b([^;&|]*)", re.IGNORECASE)


def _check_autonomous_shell(cmd: str) -> None:
    for m in _GIT_PUSH_RE.finditer(cmd):
        tail = m.group(2) or ""
        if re.search(r"(?:^|\s)(?:--force(?:-with-lease)?|-[a-zA-Z]*f[a-zA-Z]*)(?:\s|$)", tail):
            block("git push --force / -f interdit en session autonome AIDP.")
        if re.search(r"(?:^|\s)\+[A-Za-z0-9_./-]+", tail):
            block("git push avec refspec forcé (+branch) interdit en session autonome AIDP.")
        tokens = [t.strip('"').strip("'") for t in tail.split() if not t.startswith("-")]
        # tokens[0] is typically remote (e.g. origin), subsequent tokens are refspecs
        for ref in tokens[1:] if len(tokens) >= 2 else tokens:
            dest = ref.split(":")[-1]
            if dest in {"main", "master", "refs/heads/main", "refs/heads/master"}:
                block(f"git push direct vers {dest} interdit : pousse uniquement sur la branche de travail.")

    if re.search(r"(?:^|[;&|]\s*)(?:rtk\s+)?gh\s+pr\s+(?:merge|close)\b", cmd, re.IGNORECASE):
        block("gh pr merge / close interdit à l'agent : le merge appartient au FlowEngine AIDP.")

    if re.search(r"[/\\]\.aidp(?:[/\\]|\s|$|[\x22\x27])", cmd, re.IGNORECASE) and re.search(
        r"(?:>|\brm\b|\bmv\b|\bcp\b|\btee\b|Remove-Item|Set-Content|Out-File)", cmd, re.IGNORECASE
    ):
        block("Modification de ~/.aidp interdite en session autonome.")


_RO_GIT_MUT_RE = re.compile(
    r"(?:^|[;&|]|&&|\|\|)\s*(?:rtk\s+)?git\b(?:\s+-C\s+(?:[\x22\x27][^\x22\x27]+[\x22\x27]|\S+))?\s+"
    r"(commit|push|reset|checkout|switch|restore|merge|rebase|cherry-pick|revert|apply|am|stash|clean|rm|mv|tag)\b",
    re.IGNORECASE,
)
_RO_GH_MUT_RE = re.compile(
    r"(?:^|[;&|]|&&|\|\|)\s*(?:rtk\s+)?gh\s+(?:pr\s+(?:create|merge|close|ready|edit)|issue\s+(?:close|delete))\b",
    re.IGNORECASE,
)


def _check_ro_shell(cmd: str) -> None:
    m = _RO_GIT_MUT_RE.search(cmd)
    if m:
        block(f"Profil/stage lecture seule : `git {m.group(1)}` interdit.")
    if _RO_GH_MUT_RE.search(cmd):
        block("Profil/stage lecture seule : création/modification d'état PR ou fermeture d'issue interdite (`gh pr review --comment` et `gh api` restent autorisés).")
    if re.search(r"\b(?:sed|perl)\s+-[a-zA-Z]*i\b", cmd):
        block("Profil/stage lecture seule : édition in-place (`sed -i` / `perl -i`) interdite.")


# The `mcp_call` of the AIDP hub, under the prefix of any harness.
_HUB_CALL_RE = re.compile(r"^mcp_{1,2}(?:editor_)?hub(?:_[0-9a-f]+)?_{1,2}mcp_call$", re.IGNORECASE)


# Stands for a hub call whose target cannot be classified: refused wherever MCP calls are checked.
_HUB_UNREADABLE = "mcp__hub_unreadable"


def _unwrap_hub(tool_name: str, tool_input: Any) -> tuple[str, Any]:
    """`mcp_call(server, tool, arguments)` of the hub as the direct call it stands for."""
    if not _HUB_CALL_RE.match(tool_name):
        return tool_name, tool_input
    call = tool_input if isinstance(tool_input, dict) else {}
    server, tool = str(call.get("server") or ""), str(call.get("tool") or "")
    direct = f"mcp__{server}__{tool}"
    # The direct name must read back as the same server and tool, or a `__` would shift the split.
    if _parse_mcp_name(direct) != (server.lower().replace("-", "_"), tool.lower()):
        return _HUB_UNREADABLE, {}
    arguments = call.get("arguments")
    return direct, arguments if isinstance(arguments, dict) else {}


def _parse_mcp_name(tool_name: str) -> tuple[str, str] | None:
    m = re.match(r"^mcp__([a-zA-Z0-9_-]+)__([a-zA-Z0-9_-]+)$", tool_name)
    if m:
        server = m.group(1).lower().replace("-", "_")
        # A server Hermes gets from AIDP over ACP is named `editor_<server>_<hash>`.
        editor = re.match(r"^editor_(.+)_[0-9a-f]{6,}$", server)
        return (editor.group(1) if editor else server), m.group(2).lower()
    m = re.match(r"^mcp_(aseprite|pixellab|unity_mcp|unity|aidp_rag|rag|procmon)_(.+)$", tool_name, re.IGNORECASE)
    if m:
        return m.group(1).lower().replace("-", "_"), m.group(2).lower()
    return None


def _check_ro_mcp(tool_name: str) -> None:
    if tool_name == _HUB_UNREADABLE:
        block("Stage lecture seule : `mcp_call` du hub avec un server/tool illisible, refusé.")
    parsed = _parse_mcp_name(tool_name)
    if not parsed:
        return
    server, action = parsed
    if server in {"aidp_rag", "rag"}:
        return
    if server == "aseprite":
        if action not in ASEPRITE_RO_TOOLS:
            block(f"Stage lecture seule : outil Aseprite mutateur `{tool_name}` interdit (inspection/lint/audit uniquement).")
        return
    if server == "pixellab":
        if action in PIXELLAB_RO_EXACT or action.startswith(PIXELLAB_RO_PREFIXES):
            return
        block(f"Stage lecture seule : outil Pixellab mutateur/payant `{tool_name}` interdit (get_*/list_*/pixelart_workbench uniquement).")
    if server in {"unity", "unity_mcp"}:
        block(f"Profil/stage lecture seule : appel Unity MCP `{tool_name}` interdit.")


def main() -> None:
    raw = sys.stdin.read()
    if not raw.strip():
        sys.exit(0)
    payload: dict[str, Any] = json.loads(raw)
    profile = str(payload.get("profile") or "").strip().lower()
    tool_name = str(payload.get("tool_name") or "").strip()
    tool_input = payload.get("tool_input") if isinstance(payload.get("tool_input"), dict) else {}
    cwd = str(payload.get("cwd") or os.getcwd())
    tool_name, tool_input = _unwrap_hub(tool_name, tool_input)

    aidp_stage = str(os.environ.get("AIDP_STAGE") or "").strip().lower()
    force_ro = str(os.environ.get("AIDP_READ_ONLY") or "").strip().lower() in {"1", "true", "yes"}

    if profile not in WORKER_PROFILES and not _is_unattended_session(str(payload.get("session_id") or "")):
        sys.exit(0)

    read_only = (
        profile == "aidp-ro"
        or force_ro
        or (profile == "aidp-art" and aidp_stage in RO_ART_STAGES)
    )

    if tool_name in {"write_file", "patch"}:
        _check_file_target(str(tool_input.get("path") or ""), cwd, read_only)
    elif tool_name == "terminal":
        cmd = str(tool_input.get("command") or "")
        _check_autonomous_shell(cmd)
        if read_only:
            _check_ro_shell(cmd)
    elif tool_name == "execute_code" and read_only:
        code = str(tool_input.get("code") or "")
        if re.search(r"\b(?:write_file|patch)\s*\(|\.write_text\s*\(|\.write_bytes\s*\(", code):
            block("Profil/stage lecture seule : écriture via execute_code désactivée ; utilise write_file vers D:/AIDP/Vault pour les artefacts de stage.")
    elif tool_name == "tool_call" and read_only:
        calls = tool_input.get("calls")
        if isinstance(calls, list):
            for entry in calls:
                if isinstance(entry, dict) and entry.get("name"):
                    _check_ro_mcp(_unwrap_hub(str(entry["name"]), entry.get("arguments"))[0])
    elif read_only and tool_name.startswith("mcp"):
        _check_ro_mcp(tool_name)

    sys.exit(0)


if __name__ == "__main__":
    main()
