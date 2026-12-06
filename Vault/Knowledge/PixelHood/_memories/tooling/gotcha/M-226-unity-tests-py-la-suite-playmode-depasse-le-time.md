---
id: M-226
kind: gotcha
status: active
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity-test
- playmode
refs:
- issue:GH-680
- pr:760
- run:20261127-223647-6b74
confidence: 0.9
evidence: 1
created: 2026-11-27T23:19:56Z
updated: 2026-11-27T23:19:56Z
---

# unity_tests.py : la suite PlayMode dépasse le timeout par défaut de 600 s

La suite PlayMode complète (352 tests) a duré 758 s. unity_tests.py, avec --timeout 600 par défaut (--budget ne le change pas), sort en code 2 « blocked: unity-editor » alors que l'éditeur travaille. Passer --timeout 1200 ou plus ; avant de conclure à un éditeur muet, vérifier heartbeat et résultat tardif dans .aidp/test-results/.
