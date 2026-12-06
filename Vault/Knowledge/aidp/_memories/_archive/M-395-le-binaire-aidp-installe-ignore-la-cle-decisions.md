---
id: M-395
kind: gotcha
status: archived
route: tooling
paths:
- .aidp/approvals.yml
tags:
- aidp
- approbation
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.7
evidence: 1
created: 2026-12-03T18:41:36Z
updated: 2026-12-06T18:10:46Z
---

# Le binaire aidp installé ignore la clé decisions

Le binaire aidp installé ne reconnaît pas la clé `decisions` de approvals.yml : `aidp gh pr-policy` ne peut pas valider ce fichier sur PixelHood. Vérifier autrement, ou mettre aidp à jour, avant de s'y fier.
