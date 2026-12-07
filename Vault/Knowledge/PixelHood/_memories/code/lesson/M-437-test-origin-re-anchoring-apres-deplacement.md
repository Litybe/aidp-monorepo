---
id: M-437
kind: lesson
status: active
route: code
paths:
- Assets/Scripts/Tests/Editor/GrandOwlPrefabTests.cs
tags: []
refs:
- issue:GH-821
- run:20261205-182646-04dc
confidence: 0.9
evidence: 1
created: 2026-12-05T18:50:14Z
updated: 2026-12-06T20:41:34Z
---

# Test _origin re-anchoring après déplacement

Après un déplacement du joueur, ResetToSpawn doit recaler _origin sur la position de spawn. Un test EditMode ou PlayMode doit vérifier que l'ancrage se fait correctement et que SetOrigin ne réancre pas autour de l'ancienne position.
