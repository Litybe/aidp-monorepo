---
id: M-96
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- daemon
- bootstrap
- deploy
refs:
- session:6cd0b088-6f6e-474e-ae81-5ec58137f9e1
confidence: 0.7
evidence: 1
created: 2026-11-15T19:03:00Z
updated: 2026-11-24T12:00:00Z
---

# Après un merge, le daemon garde l'ancien code

Un merge ne met pas à jour le binaire en cours d'exécution. Il faut reconstruire et réinstaller aidp avec bootstrap.ps1 dans D:\AIDP\bin, puis relancer le daemon et le desk. Sinon le daemon continue de tourner sur l'ancien code.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-194.
