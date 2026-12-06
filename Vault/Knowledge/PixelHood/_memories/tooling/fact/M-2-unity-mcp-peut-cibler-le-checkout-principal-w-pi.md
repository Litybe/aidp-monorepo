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
updated: 2026-12-04T17:32:36Z
---

# Unity MCP peut cibler le checkout principal W:/PixelHood, pas le worktree

Unity_ManageEditor GetProjectRoot renvoie W:/PixelHood (main) pendant les runs worktree : le compile gate C1 ne voit pas les edits du worktree. Vérifier GetProjectRoot avant de compter sur C1.
