---
id: M-110
kind: decision
status: archived
route: code
paths: []
tags:
- unity
- tests
- playmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T16:14:11Z
updated: 2026-11-25T16:13:20Z
---

# Tests Unity : batchmode par défaut, PlayMode seulement si nécessaire

Remplacer par des tests sans Editor (EditMode ou batchmode) tout ce qui le permet. Réserver le PlayMode aux tests qui en ont vraiment besoin. Pourquoi : le PlayMode est plus lent et exige l'Editor, donc il sérialise les runs.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-124.
