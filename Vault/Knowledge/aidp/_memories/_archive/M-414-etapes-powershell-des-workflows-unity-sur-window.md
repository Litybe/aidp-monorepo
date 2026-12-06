---
id: M-414
kind: gotcha
status: archived
route: tooling
paths:
- .github/workflows/pr-checks.yml
tags:
- ci
- unity
- windows
- powershell
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.7
evidence: 1
created: 2026-12-04T15:03:43Z
updated: 2026-12-06T18:10:46Z
---

# Étapes PowerShell des workflows Unity sur Windows

Les étapes PowerShell des workflows CI Unity doivent tourner en -ExecutionPolicy Bypass, car le runner Windows PowerShell 5.1 bloque sinon l'exécution des scripts. Garder aussi les packages embarqués et échapper correctement le -testFilter, sinon le lancement des tests échoue sans message clair.
