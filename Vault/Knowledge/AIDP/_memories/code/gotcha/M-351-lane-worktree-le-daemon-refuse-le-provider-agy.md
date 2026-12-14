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
updated: 2026-12-13T20:46:41Z
---

# Lane worktree : le daemon refuse le provider agy

Dans une lane worktree, le daemon refuse le provider agy, car il ne sait pas retirer le MCP Unity pour une seule session. Génération d'art par défaut sur Antigravity (M-402) : elle est donc bloquée en lane worktree tant que cette isolation n'est pas réglée. Cause observée, pas encore vérifiée par test.
