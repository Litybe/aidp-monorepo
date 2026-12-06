---
id: M-336
kind: convention
status: archived
route: tooling
paths: []
tags:
- aidp
- setup
- skills
- mcp
refs:
- session:0992a78d-e1e1-466e-8ba6-da6e1160acc0
confidence: 0.7
evidence: 1
created: 2026-12-02T18:04:03Z
updated: 2026-12-06T18:10:46Z
---

# aidp setup shared est rejouable (idempotent)

Relancer `aidp setup shared` après la migration ne trouve plus rien à changer : la commande peut être relancée sans risque pour resynchroniser la config partagée des skills et MCP.
