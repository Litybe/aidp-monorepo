---
id: M-205
kind: gotcha
status: active
route: code
paths:
- Assets/Scripts/Tests/Editor/**
tags:
- tests
- sprite
refs:
- issue:GH-624
- pr:632
- run:20261125-152416-3388
confidence: 0.7
evidence: 1
created: 2026-11-25T17:13:40Z
updated: 2026-12-06T20:41:34Z
---

# Comparer les pixels d'une texture importée non lisible dans un test EditMode

Pour lire les pixels d'une texture importée non lisible en test EditMode (lane batch), la copier avec EditorUtility.CopySerialized, passer m_IsReadable à true via SerializedObject, puis GetPixels32 : l'asset et son .meta restent intacts. Évite une relecture GPU, non vérifiée sous -nographics.
