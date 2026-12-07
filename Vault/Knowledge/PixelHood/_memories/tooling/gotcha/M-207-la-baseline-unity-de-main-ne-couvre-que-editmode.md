---
id: M-207
kind: gotcha
status: active
route: tooling
paths:
- Assets/Tests/Playtest/**
tags:
- unity
- baseline
refs:
- issue:GH-626
- pr:634
- run:20261125-180752-4f0c
confidence: 0.9
evidence: 1
created: 2026-11-25T18:42:26Z
updated: 2026-12-06T20:41:34Z
---

# La baseline Unity de main ne couvre que EditMode

D:/AIDP/cache/unity-baseline/PixelHood/latest.json (sha cf697b16) n'a de totaux que pour EditMode : les rouges PlayMode préexistants ressortent en ko dans unity-test. Avant de les imputer à une PR, comparer avec un ancien .aidp/test-results/*PlayMode.json antérieur à son premier commit, et retrouver la branche de ce run par git reflog.
