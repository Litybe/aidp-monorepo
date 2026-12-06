---
id: M-332
kind: gotcha
status: active
route: code
paths:
- Assets/Scripts/Tests/Editor/AnimationLockTests.cs
tags:
- tests
- animation
refs:
- session:9b1d3554-83fd-4136-913f-40dd6b357b7e
confidence: 0.7
evidence: 1
created: 2026-12-02T14:48:51Z
updated: 2026-12-02T14:48:51Z
---

# Tests AnimationLock : chercher _SecondText par nom, pas par position

La planche hurt contient aussi un _NormalMap. Une recherche positionnelle de _SecondText attrape le mauvais sprite. Dans AnimationLockTests, chercher les textures par nom.
