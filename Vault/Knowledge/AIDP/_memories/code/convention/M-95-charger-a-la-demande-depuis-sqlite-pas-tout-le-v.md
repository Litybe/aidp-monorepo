---
id: M-95
kind: convention
status: active
route: code
paths: []
tags:
- perf
- vault
- sql
- runs
- sqlite
- startup
refs:
- session:6cd0b088-6f6e-474e-ae81-5ec58137f9e1
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.9
evidence: 2
supersedes: M-43
created: 2026-11-15T19:02:54Z
updated: 2026-12-20T13:46:28Z
---

# Charger à la demande depuis SQLite, pas tout le vault

Lire les infos de runs et pipelines depuis SQLite à la demande, sans tout charger au démarrage. Ne pas relire tout le vault à chaque requête : les fichiers de run du vault ne servent qu'aux artefacts.
