---
id: M-3
kind: fact
status: archived
paths: []
tags: []
refs:
- issue:GH-240
- run:20261109-151816-c97c
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-09T20:12:28Z
---

# StoneArmor absente de tout prefab

StoneArmor n'est qu'un override de scène dans Level_test (base GroundEnemy.prefab) : les scénarios PlaytestArena ne peuvent pas poser d'ennemi blindé sans prefab dédié. Créer le prefab avec la fixture.
