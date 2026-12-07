---
id: M-365
kind: decision
status: superseded
route: code
paths: []
tags:
- mcp
- provider
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T13:59:00Z
updated: 2026-12-05T22:16:34Z
---

# MCP : le provider décide, AIDP gère le refus

AIDP envoie la demande MCP, mais c'est le provider qui accepte ou refuse. AIDP ne doit pas autoriser lui-même. Il doit gérer proprement le cas où un provider ne supporte pas MCP, comme Antigravity qui pourrait ne pas le permettre.
