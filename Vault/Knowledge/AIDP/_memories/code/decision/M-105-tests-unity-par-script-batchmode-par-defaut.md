---
id: M-105
kind: decision
status: active
route: code
paths:
- skill/templates/unity-test.yaml
- skill/templates/recipes/unity-verify.md
- skill/templates/flows/README.md
- skill/scripts/unity_tests.py
- D:\AIDP\skill\scripts\unity_tests.py
tags:
- unity
- tests
- flows
- pipeline
- playmode
- batchmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 3
supersedes: M-116
created: 2026-11-16T15:20:25Z
updated: 2026-12-13T20:46:40Z
---

# Tests Unity par script, batchmode par défaut

Ne pas laisser l'agent lancer les tests Unity lui-même. Un script les exécute et envoie les résultats à l'agent. Batchmode par défaut ; PlayMode seulement si nécessaire (ou batchmode en PlayMode). Batchmode refusé si l'Editor est ouvert sur le projet (M-111). Avant, un test Unity pouvait tourner plus de 3h dans une boucle de fix et de review (ticket 462). La PR 20 met ce script en place. Pourquoi : PlayMode est plus lourd, et la qualité doit être gardée.
