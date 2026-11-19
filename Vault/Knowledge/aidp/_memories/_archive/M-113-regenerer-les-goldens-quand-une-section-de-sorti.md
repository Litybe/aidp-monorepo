---
id: M-113
kind: lesson
status: archived
route: code
paths: []
tags:
- snapshots
- goldens
- aidp-cli
refs:
- session:a9df54b8-1da6-45a1-84a6-d93d9206d708
confidence: 0.7
evidence: 1
created: 2026-11-16T16:42:13Z
updated: 2026-11-19T17:21:47Z
---

# Régénérer les goldens quand une section de sortie est ajoutée

Le commit f7abfc8 a ajouté la section « Orchestration (Opus stage) » sans régénérer les snapshots aidp-cli, ce qui a fait échouer les tests. Après tout ajout de section dans une sortie rendue, régénérer les snapshots et relire le diff. Ici, 7 snapshots ont chacun gagné 9 lignes, uniquement cette section.
