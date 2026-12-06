---
id: M-384
kind: decision
status: archived
route: code
paths: []
tags:
- mcp
- provider
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T17:34:13Z
updated: 2026-12-06T18:10:46Z
---

# MCP : c'est le provider qui accepte ou refuse, pas AIDP

AIDP envoie la demande MCP, et le provider décide. AIDP doit gérer un refus sans erreur bloquante, sans l'autoriser ni le forcer lui-même. Pourquoi : l'utilisateur ne veut pas qu'AIDP tranche les droits MCP à la place du provider.
