---
id: M-360
kind: convention
status: superseded
route: code
paths: []
tags:
- mcp
- providers
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 3
created: 2026-12-03T12:48:28Z
updated: 2026-12-05T22:16:34Z
---

# MCP : c'est le provider qui décide, AIDP gère le refus

AIDP envoie la demande MCP, le provider accepte ou refuse. AIDP ne décide pas à la place du provider. Si un provider (ex. agy) ne supporte pas MCP, AIDP doit gérer ce refus proprement sans bloquer le flux. Pourquoi : l'autorisation MCP relève du provider, pas d'AIDP.
