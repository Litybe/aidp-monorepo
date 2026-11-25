---
id: M-132
kind: decision
status: archived
route: code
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
created: 2026-11-16T23:47:50Z
updated: 2026-11-25T16:13:20Z
---

# Tests Unity en batchmode par défaut, PlayMode réservé aux cas nécessaires

Les tests Unity passent en batchmode, ou en PlayMode batch quand c'est possible. Le vrai PlayMode est réservé aux tests qui en ont vraiment besoin. Les scripts exécutent les tests et renvoient les résultats à l'agent, qui ne les lance pas lui-même.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-124.
