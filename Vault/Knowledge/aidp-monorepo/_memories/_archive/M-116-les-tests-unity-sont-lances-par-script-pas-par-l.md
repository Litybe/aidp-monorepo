---
id: M-116
kind: decision
status: superseded
route: tooling
paths:
- skill/scripts/unity_tests.py
- skill/templates/unity-test.yaml
tags:
- unity
- tests
- flows
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T16:44:42Z
updated: 2026-12-12T12:06:03Z
---

# Les tests Unity sont lancés par script, pas par l'agent

Les tests Unity sont exécutés par un script, puis les résultats sont transmis à l'agent. L'agent ne lance plus les tests lui-même. Cela évite les boucles longues et non contrôlées pendant l'implémentation (PR 20).
