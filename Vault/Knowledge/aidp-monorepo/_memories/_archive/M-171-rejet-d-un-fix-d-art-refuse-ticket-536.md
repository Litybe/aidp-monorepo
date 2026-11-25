---
id: M-171
kind: incident
status: archived
route: code
paths:
- src/aidp-desk/src/pages/issue/actions.rs
tags:
- pipeline-art
- fix-approval
- verdict
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.7
evidence: 1
created: 2026-11-19T17:23:17Z
updated: 2026-11-25T16:13:20Z
---

# Rejet d'un fix d'art refusé (ticket 536)

Rejeter un fix dans une pipeline d'art renvoyait « reject is not a choice of step fix_approval ». Cause : les étapes humaines ok/ko ne répondaient pas via le verdict. Corrigé dans fix(desk) : elles répondent désormais via le verdict.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-174.
