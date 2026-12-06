---
id: M-127
kind: decision
status: archived
route: tooling
paths:
- skill/scripts/unity_tests.py
tags:
- unity
- tests
- batchmode
- playmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T21:58:23Z
updated: 2026-12-05T22:16:34Z
---

# Tests Unity en batchmode par défaut, PlayMode réservé aux tests qui en ont besoin

Les tests Unity tournent en batchmode par défaut, et le PlayMode n'est utilisé que pour les tests qui dépendent vraiment de l'éditeur. Le script lance les tests et renvoie les résultats à l'agent, au lieu de laisser l'agent les exécuter. Raison : c'est plus simple à réaliser sans perdre en qualité, et AiBridge fonctionne ainsi.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-124.
