---
id: M-208
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Tests/Playtest/Scenarios/**
tags:
- playmode
- baseline
refs:
- issue:GH-627
- pr:635
- run:20261125-195335-ac64
confidence: 0.8
evidence: 1
created: 2026-11-25T20:33:10Z
updated: 2026-12-13T20:46:44Z
---

# Baseline de main sans PlayMode : 6 scénarios KO récurrents retriés à chaque unity-test

unity-baseline/latest.json ne contient que l'EditMode. issue-227-ca8, 347-ca9, 349-ca2, 400-repro, 461-ca1 et 504-ca6 échouent aux rejeux sur de nombreuses PR sans lien (25/11/2026) et sortent en ko. Comparer aux unity-tests.json des autres runs avant de les imputer à la PR ; pas encore vérifié sur main.
