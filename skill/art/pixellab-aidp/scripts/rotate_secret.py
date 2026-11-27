#!/usr/bin/env python3
r"""Rotate the Pixellab API token used by the `pixellab` MCP server.

Reads the tokens from D:\CLAUDE_UNITY\pixellab-secret.json (tolerant: every
`pixl_...` string found is a token, in file order), picks the next one that is
not the current token and not marked exhausted today, and writes it into
~/.claude.json (user scope + project scopes) for the `pixellab` server:
  - HTTP server  -> headers.Authorization = "Bearer <token>"
  - stdio server -> env.AUTH_HEADER       = "Bearer <token>"

Usage:  rotate_secret.py [--secret FILE] [--dry-run] [--status] [--reset]
Restart Claude Code afterwards: MCP config is read at session start.
"""
import argparse, datetime, json, os, re, sys

DEFAULT_SECRET = r"D:\CLAUDE_UNITY\pixellab-secret.json"
CLAUDE_JSON = os.path.expanduser("~/.claude.json")
STATE = r"D:\CLAUDE_UNITY\pixellab-exhausted.json"
TOKEN_RE = re.compile(r"pixl_[A-Za-z0-9]+")


def mask(t): return t[:9] + "..." + t[-4:]


def load_tokens(path):
    with open(path, encoding="utf-8-sig") as f:
        found = TOKEN_RE.findall(f.read())
    return list(dict.fromkeys(found))


def patch(server, token):
    bearer = f"Bearer {token}"
    old = None
    if server.get("type") == "http" or "url" in server:
        h = server.setdefault("headers", {})
        old, h["Authorization"] = h.get("Authorization"), bearer
    else:
        e = server.setdefault("env", {})
        old, e["AUTH_HEADER"] = e.get("AUTH_HEADER"), bearer
        args = server.get("args", [])  # inline header case
        server["args"] = [re.sub(r"Bearer pixl_[A-Za-z0-9]+", bearer, a) for a in args]
    return old


def current_token(cfg):
    for s in iter_servers(cfg):
        blob = json.dumps(s)
        m = TOKEN_RE.search(blob)
        if m: return m.group(0)


def iter_servers(cfg):
    if "pixellab" in cfg.get("mcpServers", {}): yield cfg["mcpServers"]["pixellab"]
    for p in cfg.get("projects", {}).values():
        if "pixellab" in p.get("mcpServers", {}): yield p["mcpServers"]["pixellab"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--secret", default=DEFAULT_SECRET)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--status", action="store_true")
    ap.add_argument("--reset", action="store_true", help="forget exhausted tokens")
    a = ap.parse_args()

    today = datetime.date.today().isoformat()
    state = {}
    if os.path.exists(STATE):
        state = json.load(open(STATE))
    if a.reset: state = {}
    state = {k: v for k, v in state.items() if v == today}  # quotas reset daily

    tokens = load_tokens(a.secret)
    if not tokens: sys.exit(f"No pixl_ token found in {a.secret}")
    cfg = json.load(open(CLAUDE_JSON, encoding="utf-8"))
    cur = current_token(cfg)

    if a.status:
        print(f"current: {mask(cur) if cur else 'none'}")
        for t in tokens:
            print(f"  {mask(t)}{'  <- current' if t == cur else ''}{'  EXHAUSTED today' if t in state else ''}")
        return

    if cur: state[cur] = today  # rotating means the current one hit its daily limit
    start = tokens.index(cur) + 1 if cur in tokens else 0
    order = tokens[start:] + tokens[:start]
    cand = [t for t in order if t != cur and t not in state]
    if not cand:
        json.dump(state, open(STATE, "w"))
        sys.exit("All tokens in the secret file are exhausted today. Add new ones or retry tomorrow.")
    new = cand[0]

    n = 0
    for s in iter_servers(cfg):
        patch(s, new); n += 1
    if n == 0: sys.exit("No `pixellab` MCP server found in ~/.claude.json")
    if a.dry_run:
        print(f"[dry-run] {mask(cur) if cur else 'none'} -> {mask(new)} ({n} entries)"); return
    with open(CLAUDE_JSON + ".bak", "w", encoding="utf-8") as f:
        json.dump(json.load(open(CLAUDE_JSON, encoding="utf-8")), f, indent=2)
    with open(CLAUDE_JSON, "w", encoding="utf-8") as f:
        json.dump(cfg, f, indent=2)
    json.dump(state, open(STATE, "w"))
    print(f"Rotated {mask(cur) if cur else 'none'} -> {mask(new)} ({n} entries). Restart Claude Code to apply.")


main()
