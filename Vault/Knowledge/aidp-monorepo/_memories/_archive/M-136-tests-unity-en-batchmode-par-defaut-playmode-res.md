---
id: M-136
kind: decision
status: archived
route: tooling
paths:
- skill/scripts/unity_tests.py
tags:
- unity
- tests
- playmode
- batchmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-17T00:31:48Z
updated: 2026-12-05T22:16:34Z
---

# Tests Unity en batchmode par défaut, PlayMode réservé aux tests qui en ont besoin

Lancer les tests Unity en batchmode par défaut, y compris les tests PlayMode quand l'éditeur n'est pas requis. Garder le vrai PlayMode uniquement pour les tests qui exigent réellement l'éditeur. Pourquoi : c'est plus simple à exécuter sans perte de qualité, validé par l'utilisateur.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-124.
