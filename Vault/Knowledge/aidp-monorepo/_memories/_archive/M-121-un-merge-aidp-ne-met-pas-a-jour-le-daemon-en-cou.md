---
id: M-121
kind: gotcha
status: archived
route: tooling
paths:
- D:\AIDP\bin
tags:
- daemon
- deploy
- gateway
refs:
- session:a9df54b8-1da6-45a1-84a6-d93d9206d708
confidence: 0.7
evidence: 1
created: 2026-11-16T17:36:52Z
updated: 2026-11-24T12:00:00Z
---

# Un merge AIDP ne met pas à jour le daemon en cours

Après un merge dans aidp-monorepo, le daemon tourne toujours avec l'ancien binaire. Il faut mettre le repo local à jour, réinstaller aidp dans D:\AIDP\bin, puis redémarrer le daemon. Le redémarrage interrompt les flows en cours, donc demander avant de le faire.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-194.
