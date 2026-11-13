---
id: M-1
kind: lesson
status: active
route: code
paths: []
tags: []
refs:
- issue:GH-237
- run:20261107-232748-0a54
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:20Z
---

# Vérifier les composants sérialisés dans le prefab, pas seulement le code

Un critère qui dépend d'un composant présent dans un prefab (ex. Animator) ne se prouve pas par la lecture du code seul : le GetComponentInChildren avec null-check passe en silence si le composant manque. Vérifier le YAML du prefab (composants de la racine) ou le lister en test/Play Mode. **Why:** PR #250 (GH-237) : CA-2 marqué prouvé par lecture du code, alors que PlacedItem.prefab n'avait pas d'Animator (R1-01). **How to apply:** pour tout critère qui cite un prefab modifié ou un composant ajouté, contrôler la présence du composant dans le prefab avant de statuer.
