---
id: M-117
kind: decision
status: archived
route: code
paths: []
tags:
- unity
- playmode
- batchmode
- tests
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T16:45:00Z
updated: 2026-12-05T22:16:34Z
---

# PlayMode réservé aux tests qui en ont vraiment besoin

Les tests en PlayMode ne sont gardés que pour les cas qui exigent vraiment l'éditeur. Le reste passe en batchmode, ou en PlayMode exécuté en batchmode, sans perte de qualité. Si AiBridge n'utilise pas PlayMode pour un cas, il y a probablement une raison à vérifier avant de l'ajouter.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-124.
