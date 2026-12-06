---
id: M-394
kind: gotcha
status: archived
route: tooling
paths:
- .gitignore
- .aidp/approvals.yml
tags:
- gitignore
- aidp
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.7
evidence: 1
created: 2026-12-03T18:41:36Z
updated: 2026-12-06T18:10:46Z
---

# .aidp/ entier ignoré par .gitignore

Le .gitignore ignorait .aidp/ en entier (pont du PlaytestDriver), donc .aidp/approvals.yml n'était pas suivi. Utiliser `.aidp/*` suivi de `!.aidp/approvals.yml` pour n'exclure que le reste.
