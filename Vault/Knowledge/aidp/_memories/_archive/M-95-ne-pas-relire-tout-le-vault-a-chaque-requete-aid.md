---
id: M-95
kind: convention
status: archived
route: code
paths: []
tags:
- perf
- vault
- sql
- runs
refs:
- session:6cd0b088-6f6e-474e-ae81-5ec58137f9e1
confidence: 0.9
evidence: 1
created: 2026-11-15T19:02:54Z
updated: 2026-11-18T19:48:12Z
---

# Ne pas relire tout le vault à chaque requête AIDP

Les informations des runs passent par la base SQL. AIDP ne doit pas relire l'intégralité du vault à chaque fois. Les fichiers de run du vault ne servent qu'à récupérer les artefacts ou fichiers de run à afficher. Pourquoi : relire tout le vault est coûteux et ralentit chaque requête.
