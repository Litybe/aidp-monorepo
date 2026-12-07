---
id: M-436
kind: lesson
status: active
route: code
paths:
- Assets/Scripts/Character/EnnemieScript/PerchAi.cs
tags: []
refs:
- issue:GH-821
- run:20261205-182646-04dc
confidence: 0.95
evidence: 1
created: 2026-12-05T18:50:13Z
updated: 2026-12-06T20:41:34Z
---

# PerchAi.ResetToSpawn doit synchroniser Body.position

Enemie.ResetToSpawn met à jour transform.SetPositionAndRotation sans assigner _rb.position. Quand m_AutoSyncTransforms vaut 0, Body.position garde l'ancienne position, ce qui cause un mauvais ancrage _origin au respawn. La correction consiste à ajouter `if (Body != null) Body.position = position;` avant base.ResetToSpawn.
