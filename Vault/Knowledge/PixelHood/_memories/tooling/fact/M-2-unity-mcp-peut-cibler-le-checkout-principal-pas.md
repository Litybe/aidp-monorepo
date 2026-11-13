---
id: M-2
kind: fact
status: active
route: tooling
paths: []
tags: []
refs:
- issue:GH-237
- run:20261107-233346-8994
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:46Z
---

# Unity MCP peut cibler le checkout principal, pas le worktree

Unity_ManageEditor GetProjectRoot renvoie D:/CLAUDE_UNITY/mixandjam-celestemovement (main) pendant les runs worktree : le compile gate C1 ne voit pas les edits du worktree. Vérifier GetProjectRoot avant de compter sur C1.
