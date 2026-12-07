---
id: M-222
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity-test
- playmode
refs:
- issue:GH-678
- pr:747
- run:20261127-181604-4d8c
- issue:GH-679
- pr:758
- run:20261127-203739-6498
- issue:GH-681
- pr:759
- run:20261127-214259-1e50
confidence: 0.9
evidence: 3
created: 2026-11-27T18:49:10Z
updated: 2026-11-27T22:19:01Z
---

# unity_tests.py : la suite PlayMode dépasse le délai par défaut de 600 s

Suite PlayMode (345 tests) : 734 s mesurées. unity_tests.py sort alors en code 2 « no PlayMode result in 600s » alors que l'éditeur tourne (heartbeat frais, state playing). Lancer avec --timeout 1500 (--budget 2400).
