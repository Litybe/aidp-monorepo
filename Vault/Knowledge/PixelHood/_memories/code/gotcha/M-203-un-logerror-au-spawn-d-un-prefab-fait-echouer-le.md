---
id: M-203
kind: gotcha
status: active
route: code
paths:
- Assets/Tests/Playtest/**
tags:
- playtest
refs:
- issue:GH-625
- pr:630
- run:20261125-130021-b63c
confidence: 0.9
evidence: 1
created: 2026-11-25T13:50:53Z
updated: 2026-11-25T13:50:53Z
---

# Un LogError au spawn d'un prefab fait échouer le scénario dans ScenarioPlayModeTests

PlaytestRunner ne lit pas la console, mais le Test Runner échoue sur tout LogError non attendu, avant les asserts. Un prefab posé nu qui valide sa config dans Awake (Sanctuary.prefab, capacité None) rend le scénario rouge. Au plan, vérifier Awake du prefab à spawn et prévoir une fixture configurée.
