---
id: M-168
kind: decision
status: active
route: art
paths:
- src/aidp-desk/src/pages/issue/actions.rs
tags:
- review
- fix
- human-in-loop
- approval
- decision-engine
- flows
- review.decide
- flow
- auto-merge
- approbation
- desk
- fix-approval
- verdict
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.9
evidence: 4
supersedes: M-420
created: 2026-11-19T17:23:16Z
updated: 2026-12-20T13:46:29Z
---

# Review art : approbation humaine ok/ko avant fix

En pipeline art, ne jamais corriger automatiquement : demander approbation humaine avec preuves via étape fix_approval. Répondre par verdict ok/ko (jamais reject). La table review.decide (catégorie x gravité) rend fix, ask ou accept.
