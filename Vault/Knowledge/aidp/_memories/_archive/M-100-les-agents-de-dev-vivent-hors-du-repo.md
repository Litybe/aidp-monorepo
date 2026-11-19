---
id: M-100
kind: gotcha
status: archived
route: tooling
paths:
- C:\Users\Litybe\.claude\agents
tags:
- agents
- config
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T11:07:42Z
updated: 2026-11-19T12:52:59Z
---

# Les agents de dev vivent hors du repo

Les 4 fichiers agents situés dans C:\Users\Litybe\.claude\agents ne sont pas copiés dans le repo AIDP. Une modification de ces agents ne part pas dans une PR et doit être suivie à part.
