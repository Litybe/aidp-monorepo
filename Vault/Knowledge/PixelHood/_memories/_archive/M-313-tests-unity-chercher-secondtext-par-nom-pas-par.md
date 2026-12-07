---
id: M-313
kind: gotcha
status: superseded
route: code
paths:
- Assets/Scripts/Tests/Editor/AnimationLockTests.cs
tags:
- unity
- tests
- lighting
refs:
- session:9b1d3554-83fd-4136-913f-40dd6b357b7e
confidence: 0.7
evidence: 1
created: 2026-12-02T00:57:59Z
updated: 2026-12-06T20:41:34Z
---

# Tests Unity : chercher _SecondText par nom, pas par index

Dans AnimationLockTests, la planche hurt contient aussi une _NormalMap. Prendre la texture secondaire par index ou par position casse le test. Chercher _SecondText par son nom. Pourquoi : une planche peut avoir plusieurs textures.
