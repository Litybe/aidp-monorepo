---
id: M-415
kind: gotcha
status: proposed
route: tooling
paths:
- D:/AIDP/Vault/Pipelines
tags:
- aidp
- vault
- migration
- disque-w
refs:
- session:c42024d1-b4a8-48cc-9325-f58aa35c5a4f
confidence: 0.6
evidence: 1
created: 2026-12-04T16:45:55Z
updated: 2026-12-06T20:41:34Z
---

# Les runs aidp gardent des chemins absolus vers le vault D:

Les runs gardent des chemins absolus D:/AIDP/Vault/Pipelines/... dans state.db. Migration vers W:/AIDP/Vault : daemon arrêté, Pipelines et Reports déplacés, jonctions D:/AIDP/Vault/Pipelines et Reports vers W:, Knowledge et TODO restent dans le dépôt D:/AIDP (jonctions depuis W:). Script : D:/AIDP/backups/run-821/finish-run-821.ps1.
