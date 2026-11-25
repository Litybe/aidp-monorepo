---
id: M-97
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- daemon
- build
- aidp.exe
- desk
refs:
- session:bcd0edeb-2780-4492-a726-f1bfaf3f8bc5
confidence: 0.7
evidence: 1
created: 2026-11-16T07:07:07Z
updated: 2026-11-25T16:13:20Z
---

# Un merge sur main ne met pas à jour le daemon en cours d'exécution

Après un merge, le daemon continue d'exécuter l'ancien code. Pour activer le correctif, il faut reconstruire aidp.exe depuis main puis redémarrer le daemon. Sans ces deux étapes, le comportement observé ne change pas.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-194.
