---
id: M-221
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- playmode
- unity-lane
refs:
- issue:GH-678
- pr:747
- run:20261127-172935-6760
confidence: 0.85
evidence: 1
created: 2026-11-27T17:59:15Z
updated: 2026-12-12T10:27:52Z
---

# unity_lane --filter : noms de scénarios RunScenario("...") complets trouvent 0 test

Passer à unity_lane.py verify les noms complets RunScenario("Assets/.../x.json") donne total 0 avec ok true et exit 0. Utiliser une sous-chaîne sans parenthèses ni guillemets (ex. issue-678-ca) et toujours vérifier total > 0.
