---
id: M-124
kind: decision
status: superseded
route: code
paths:
- D:\AIDP\skill\scripts\unity_tests.py
tags:
- unity
- tests
- playmode
- batchmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T18:01:36Z
updated: 2026-12-13T20:46:40Z
---

# Tests Unity en batchmode par défaut, PlayMode seulement si nécessaire

Les tests Unity passent en batchmode par défaut ; le PlayMode est réservé aux tests qui en ont vraiment besoin, ou batchmode en PlayMode. Les tests sont lancés par script et leurs résultats renvoyés à l'agent, qui ne les exécute pas lui-même. Pourquoi : PlayMode est plus lourd, et la qualité doit être gardée.
