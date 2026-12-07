---
id: M-293
kind: gotcha
status: active
route: tooling
paths: []
tags:
- git
- worktree
refs:
- session:1102f5fa-9015-415a-9038-82bd86233210
confidence: 0.7
evidence: 1
created: 2026-12-01T18:35:15Z
updated: 2026-12-06T20:41:34Z
---

# Une branche déjà prise par un worktree ne peut pas être checkout dans le dépôt principal

Git refuse de checkout une branche déjà ouverte dans le worktree d'un agent. Pour amener le dépôt principal sur le même code, passer en HEAD détaché sur le commit de la branche, puis revenir sur main après le test.
