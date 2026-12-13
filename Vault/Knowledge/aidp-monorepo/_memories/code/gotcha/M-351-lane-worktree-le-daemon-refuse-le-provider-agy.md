---
id: M-351
kind: gotcha
status: active
route: code
paths: []
tags:
- worktree
- agy
- mcp
- unity
- daemon
- mcp-unity
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.7
evidence: 3
supersedes: M-346
created: 2026-12-03T10:01:44Z
updated: 2026-12-12T12:07:00Z
---

# Lane worktree : le daemon refuse le provider agy

Dans une lane worktree, le daemon refuse le provider agy, car il ne sait pas retirer le MCP Unity pour une seule session. Il faut régler cette isolation avant d'utiliser agy pour les flows d'art. Cause observée, pas encore vérifiée par test. Cela bloque aussi les flows d'art en lane worktree avec agy.
