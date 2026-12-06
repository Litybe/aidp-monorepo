---
id: M-174
kind: gotcha
status: archived
route: code
paths:
- src/aidp-desk/src/pages/issue/actions.rs
tags:
- desk
- fix-approval
- verdict
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.7
evidence: 1
created: 2026-11-19T18:21:41Z
updated: 2026-12-06T18:10:46Z
---

# Étape human fix_approval : répondre par verdict ok/ko, pas par « reject »

Rejeter un fix sur une pipeline d'art échouait avec « `reject` is not a choice of step `fix_approval` ». Les étapes humaines doivent répondre via le verdict ok/ko. Corrigé dans le desk (commit bc50396, fichier actions.rs), mais le rejet n'a pas été re-testé de bout en bout.
