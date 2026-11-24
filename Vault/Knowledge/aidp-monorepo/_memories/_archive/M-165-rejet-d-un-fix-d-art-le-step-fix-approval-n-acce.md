---
id: M-165
kind: gotcha
status: archived
route: code
paths:
- src/aidp-desk/src/pages/issue/actions.rs
tags:
- fix_approval
- reject
- desk
- art-pipeline
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.7
evidence: 1
created: 2026-11-19T16:29:38Z
updated: 2026-11-24T12:00:00Z
---

# Rejet d'un fix d'art : le step fix_approval n'accepte pas 'reject'

Rejeter un fix dans une pipeline d'art (ticket 536) a produit l'erreur `reject is not a choice of step fix_approval`. Le step ne propose pas le choix reject : vérifier les choices du step avant de câbler une action de rejet. Correctif dans actions.rs non vérifié à la fin de la session.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-174.
