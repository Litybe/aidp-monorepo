---
id: M-227
kind: gotcha
status: active
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- playmode
- git
- unity_tests
refs:
- issue:GH-685
- pr:764
- run:20261128-122401-e4f4
confidence: 0.9
evidence: 1
created: 2026-11-28T12:57:16Z
updated: 2026-12-13T20:46:46Z
---

# La suite PlayMode complète réécrit des assets suivis

Après unity_tests.py (PlayMode), git status montre Level_1.unity, Assets/Data/Beats/*, des prefabs Npc/Playtest, des .controller et la police TMP Fallback modifiés. Comparer au git status d'avant le run, puis git restore ces seuls fichiers ; ne jamais les commiter. Idem pour la suite EditMode (BEAT_*.asset, prefabs Npc, Beat*Fixture, controllers Perrine/Aiguille réécrits, cause non vérifiée) : indexer fichier par fichier avant commit, jamais git add -A.
