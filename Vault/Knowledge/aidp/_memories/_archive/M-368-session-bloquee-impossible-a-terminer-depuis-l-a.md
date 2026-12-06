---
id: M-368
kind: incident
status: archived
route: code
paths: []
tags:
- studio
- session
- worktree
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.7
evidence: 1
created: 2026-12-03T13:59:00Z
updated: 2026-12-06T18:10:46Z
---

# Session bloquée impossible à terminer depuis l'app Android

Depuis l'app Android ou le web, une session pouvait être démarrée mais pas terminée. Une session bloquée sur PixelHood empêchait d'en lancer une autre. Corrigé par PR #82 avec un bouton Terminer et l'option nouveau worktree. Les tests passent, mais le correctif n'a pas encore été vérifié dans l'app réelle.
