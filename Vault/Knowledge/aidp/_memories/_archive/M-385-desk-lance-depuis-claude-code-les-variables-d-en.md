---
id: M-385
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- desk
- free
- env
- claude-code
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.7
evidence: 1
created: 2026-12-03T17:34:13Z
updated: 2026-12-06T18:10:46Z
---

# Desk lancé depuis Claude Code : les variables d'env héritées font ignorer le token free

Un Desk lancé depuis une session Claude Code hérite de CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH, CLAUDE_CODE_ENTRYPOINT et CLAUDECODE. Ces variables priment sur le token free, et la session retombe sur le login Max. Le Desk les vide désormais dans chaque terminal. Relancer le Desk via l'Explorateur, pas depuis une session Claude Code. À vérifier avec /status.
