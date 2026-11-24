---
id: M-77
kind: gotcha
status: archived
route: tooling
paths:
- bin/
tags:
- gitignore
- aidp-testkit
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
confidence: 0.7
evidence: 1
created: 2026-11-13T22:14:20Z
updated: 2026-11-24T12:00:00Z
---

# La règle ignore bin/ écarte les sources aidp-testkit

La règle d'ignore sur bin/ faisait disparaître les sources d'aidp-testkit placées dans bin/. Elles doivent être suivies explicitement. Après l'ajout d'une règle ignore, vérifier avec git status ou git ls-files que les fichiers sources restent suivis.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-81.
