---
id: M-126
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- github-sync
- aidp-ticket
- blocked
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T18:01:36Z
updated: 2026-11-19T12:52:59Z
---

# Ticket fermé hors daemon : poser aidp:done sinon il passe en blocked

Une issue GitHub fermée sans label aidp:* est lue par la synchro comme « pas prête » et le ticket repasse en blocked. Pour un ticket traité hors du daemon, poser le label aidp:done. Le passage direct blocked vers done est interdit : passer par in-review.
