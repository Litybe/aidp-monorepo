---
id: M-346
kind: gotcha
status: superseded
route: tooling
paths: []
tags:
- daemon
- worktree
- agy
- mcp-unity
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.7
evidence: 1
created: 2026-12-03T10:00:55Z
updated: 2026-12-12T12:06:03Z
---

# agy refusé dans les lanes worktree du daemon

Le daemon refuse agy dans les lanes worktree, car il ne sait pas retirer le MCP Unity pour une seule session. Tant que cette isolation n'est pas réglée, les flows d'art ne peuvent pas tourner en lane worktree avec agy.
