---
id: M-438
kind: lesson
status: active
route: code
paths:
- Assets/Scripts/Character/EnnemieScript/PerchAi.cs
tags: []
refs:
- issue:GH-821
- run:20261205-182646-04dc
confidence: 0.9
evidence: 1
created: 2026-12-05T18:50:14Z
updated: 2026-12-05T18:50:14Z
---

# MoveDive doit projeter extents sur direction

Dans MoveDive, utiliser extents.y comme marge le long de direction coïncide avec un collider carré mais échoue si largeur/hauteur divergent. La correction : `Mathf.Abs(direction.x) * extents.x + Mathf.Abs(direction.y) * extents.y`.
