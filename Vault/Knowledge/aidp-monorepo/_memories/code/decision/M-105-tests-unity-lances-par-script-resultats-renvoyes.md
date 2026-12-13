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
tags:
- unity
- tests
- flows
- pipeline
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 2
supersedes: M-116
created: 2026-11-16T15:20:25Z
updated: 2026-12-12T12:06:03Z
---

# Tests Unity lancés par script, résultats renvoyés à l'agent

Ne pas laisser l'agent lancer les tests Unity lui-même. Un script les exécute et envoie les résultats à l'agent. Avant, un test Unity pouvait tourner plus de 3h dans une boucle de fix et de review (cas du ticket 462). La PR 20 met ce script en place.
