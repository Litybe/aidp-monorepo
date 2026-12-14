---
id: M-223
kind: gotcha
status: archived
route: tooling
paths:
- Assets/Scripts/Tests/Editor/**
tags:
- unity-test
- editmode
- git
refs:
- issue:GH-679
- run:20261127-203739-6498
confidence: 0.6
evidence: 1
created: 2026-11-27T21:11:50Z
updated: 2026-12-13T20:46:46Z
---

# Une suite de tests dans l'éditeur ouvert peut salir des assets suivis

Pendant la suite EditMode du checkout principal, BEAT_*.asset, des prefabs Npc et Beat*Fixture, Level_1.unity et les controllers Perrine et Aiguille ont été réécrits (mtime pendant la suite, cause exacte non vérifiée). Avant un commit après des tests, indexer fichier par fichier, jamais git add -A.
