---
id: M-201
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity
- tests
refs:
- issue:GH-610
- pr:620
- run:20261125-101712-99f4
confidence: 0.9
evidence: 1
created: 2026-11-25T10:54:43Z
updated: 2026-11-25T10:54:43Z
---

# Suite PlayMode PixelHood plus longue que le délai par défaut de unity_tests.py

La suite PlayMode complète (324 tests) a duré 715 s sur GH-610. Avec le --timeout par défaut (600 s), unity_tests.py sort en 2 « blocked: unity-editor » alors que l'éditeur avance (state playing, heartbeat frais). Lancer avec --timeout 1500 --budget 2400.
