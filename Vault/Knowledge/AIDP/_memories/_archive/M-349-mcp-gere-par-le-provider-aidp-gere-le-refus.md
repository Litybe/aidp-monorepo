---
id: M-349
kind: convention
status: superseded
route: code
paths: []
tags:
- mcp
- provider
- agy
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T10:01:44Z
updated: 2026-12-05T22:16:34Z
---

# MCP géré par le provider, AIDP gère le refus

La gestion MCP relève du provider : AIDP envoie la demande, et le provider accepte ou refuse. AIDP ne doit pas autoriser lui-même les MCP. Il doit seulement gérer proprement le cas où le provider refuse, par exemple agy qui ne peut pas désactiver un MCP.
