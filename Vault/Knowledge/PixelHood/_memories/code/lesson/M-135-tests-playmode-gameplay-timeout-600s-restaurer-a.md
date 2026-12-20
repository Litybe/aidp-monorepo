---
id: M-135
kind: lesson
status: active
route: code
paths:
- Assets/Tests/Playtest/**
- Assets/Tests/Playtest/Scenarios/**
- ProjectSettings/TimeManager.asset
- Assets/Scripts/Combat/HitStop.cs
- Assets/Scripts/Camera/ShakeCameraManager.cs
tags:
- unity
- playmode
- editmode
- tests
- baseline
- unity-test
- git
- unity_tests
- playtest
- combat
- feel
refs:
- session:7a36ae5f-9303-48ac-8833-4666a43e3597
- issue:GH-626
- pr:634
- run:20261125-180752-4f0c
- issue:GH-627
- pr:635
- run:20261125-195335-ac64
- issue:GH-680
- pr:760
- run:20261127-223647-6b74
- issue:GH-685
- pr:764
- run:20261128-122401-e4f4
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.9
evidence: 7
supersedes: M-207
created: 2026-11-17T00:31:37Z
updated: 2026-12-20T13:46:29Z
---

# Tests PlayMode : gameplay, timeout >600s, restaurer assets

EditMode ne suffit pas pour le gameplay : jouer en PlayMode et vérifier visuellement le feedback. Baseline main = EditMode seule. Suite PlayMode > 600 s : augmenter --timeout. Après PlayMode, restaurer assets réécrits (notamment TimeManager.asset si timeScale=0).
