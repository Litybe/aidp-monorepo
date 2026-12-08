---
id: M-371
kind: decision
status: superseded
route: code
paths: []
tags:
- mcp
- providers
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T15:55:34Z
updated: 2026-12-07T21:46:12Z
---

# MCP : c'est le provider qui décide, pas AIDP

AIDP envoie la demande MCP au provider, qui accepte ou refuse. AIDP ne décide pas lui-même de l'autorisation. Il doit gérer proprement le cas où le provider refuse (par exemple Antigravity/agy). Demande explicite de l'utilisateur.
