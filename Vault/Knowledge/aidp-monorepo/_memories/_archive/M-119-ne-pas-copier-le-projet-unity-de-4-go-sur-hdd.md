---
id: M-119
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- unity
- hdd
- lanes
- performance
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T16:45:19Z
updated: 2026-11-24T12:00:00Z
---

# Ne pas copier le projet Unity de 4 Go sur HDD

Copier le projet Unity (environ 4 Go) pour créer une lane est trop lent sur un disque dur (HDD). Éviter cette copie pour isoler les lanes. Préférer un projet Unity distinct par lane, ou une autre solution sans copie complète.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-128.
