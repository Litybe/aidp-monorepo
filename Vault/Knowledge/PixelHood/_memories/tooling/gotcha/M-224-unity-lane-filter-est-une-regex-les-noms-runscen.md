---
id: M-224
kind: gotcha
status: active
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity-lane
- playtest
refs:
- issue:GH-681
- pr:759
- run:20261127-210104-5fbc
confidence: 0.8
evidence: 1
created: 2026-11-27T21:34:49Z
updated: 2026-12-06T20:41:34Z
---

# unity_lane --filter est une regex : les noms RunScenario("...") littéraux ne trouvent rien

Un nom complet avec parenthèses et guillemets passé à unity_lane.py --filter donne total 0 avec ok true. Utiliser une regex, ex. --tests PlayMode --filter 'ScenarioPlayModeTests.*issue-681-ca', et vérifier que total est celui attendu.
