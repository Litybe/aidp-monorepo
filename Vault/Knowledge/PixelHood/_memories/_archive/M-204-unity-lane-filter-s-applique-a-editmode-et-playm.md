---
id: M-204
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity
- tests
refs:
- issue:GH-625
- pr:630
- run:20261125-130021-b63c
confidence: 0.85
evidence: 1
created: 2026-11-25T13:50:56Z
updated: 2026-12-12T10:27:52Z
---

# unity_lane --filter : s'applique à EditMode et PlayMode ; un nom RunScenario complet donne total 0

Avec --tests all, le filtre restreint aussi EditMode : lancer la suite EditMode à part sans filtre. Pour des scénarios précis, le nom complet RunScenario("...") a donné total 0 (aucune preuve) ; la regex '.*issue-625-ca[12]\.json.*' a trouvé les 2 tests. Toujours contrôler total.
