---
id: M-406
kind: gotcha
status: superseded
route: tooling
paths:
- .github/workflows/pr-checks.yml
tags:
- ci
- windows
- powershell
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.7
evidence: 1
created: 2026-12-04T10:46:51Z
updated: 2026-12-05T22:16:34Z
---

# CI Windows : étapes PowerShell en -ExecutionPolicy Bypass

Les étapes PowerShell des workflows CI tournent sur Windows PowerShell 5.1. Elles doivent être lancées avec -ExecutionPolicy Bypass, sinon l'exécution des scripts échoue. Penser à ce réglage pour toute nouvelle étape PowerShell.
