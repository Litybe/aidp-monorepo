---
id: M-206
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity
- playmode
- timeout
refs:
- issue:GH-626
- pr:634
- run:20261125-180752-4f0c
confidence: 0.95
evidence: 1
created: 2026-11-25T18:42:25Z
updated: 2026-12-12T10:27:52Z
---

# unity_tests.py : la suite PlayMode complète dépasse le --timeout par défaut de 600 s

La suite PlayMode complète de PixelHood dure environ 720 s (327 tests, 25/11/2026). unity_tests.py attend 600 s par requête par défaut et sort en code 2 « no PlayMode result in 600s » alors que l'éditeur est sain (heartbeat playing). Lancer avec --timeout 1200 ; après un code 2, attendre que le heartbeat repasse idle avant de relancer.
