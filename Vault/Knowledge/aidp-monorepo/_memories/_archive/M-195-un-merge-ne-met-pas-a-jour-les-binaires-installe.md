---
id: M-195
kind: gotcha
status: archived
route: tooling
paths:
- D:\AIDP\bin\aidp-desk.exe
tags:
- desk
- daemon
- merge
- release
refs:
- session:8e6acd14-37f3-4d80-b3a5-44104245d933
confidence: 0.7
evidence: 1
created: 2026-11-22T10:29:45Z
updated: 2026-11-24T12:00:00Z
---

# Un merge ne met pas à jour les binaires installés du desk

Après merge d'une PR touchant le desk ou le daemon, les nouveautés ne sont visibles qu'après rebuild de aidp-desk.exe et du daemon. Les exécutables dans D:\AIDP\bin restent les anciens jusqu'à ce rebuild. Le signaler dans le compte rendu de fin de session.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-194.
