---
id: M-207
kind: gotcha
status: active
route: tooling
paths:
- Assets/Tests/Playtest/**
- Assets/Tests/Playtest/Scenarios/**
tags:
- unity
- baseline
- playmode
refs:
- issue:GH-626
- pr:634
- run:20261125-180752-4f0c
- issue:GH-627
- pr:635
- run:20261125-195335-ac64
confidence: 0.9
evidence: 2
supersedes: M-208
created: 2026-11-25T18:42:26Z
updated: 2026-12-13T20:46:44Z
---

# Baseline main EditMode seulement : 6 scénarios PlayMode KO récurrents

D:/AIDP/cache/unity-baseline/PixelHood/latest.json (sha cf697b16) n'a que des totaux EditMode : les rouges PlayMode préexistants ressortent en ko dans unity-test. Avant de les imputer à une PR, comparer avec un ancien .aidp/test-results/*PlayMode.json antérieur à son premier commit, et retrouver la branche du run par git reflog. Scénarios KO récurrents, retriés à chaque unity-test : issue-227-ca8, 347-ca9, 349-ca2, 400-repro, 461-ca1, 504-ca6 (échecs sur des PR sans lien, 25/11/2026). Comparer aux unity-tests.json des autres runs ; pas encore vérifié sur main.
