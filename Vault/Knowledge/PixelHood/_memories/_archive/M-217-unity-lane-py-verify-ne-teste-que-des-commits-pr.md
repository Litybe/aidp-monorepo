---
id: M-217
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Scripts/Tests/**
tags:
- unity-lane
- tests
refs:
- issue:GH-669
- pr:676
- run:20261127-090628-d790
confidence: 0.9
evidence: 1
created: 2026-11-27T09:14:23Z
updated: 2026-12-13T20:46:44Z
---

# unity_lane.py verify ne teste que des commits : preuve de mutation via ref temporaire

La lane fait un fetch du ref puis reset --hard : une modification non commitée n'est pas testée. Pour une preuve de mutation sans toucher la branche : modifier, `git stash create`, `git update-ref refs/heads/tmp-mut <sha>`, restaurer, `verify --ref tmp-mut --filter ...`, puis `git update-ref -d`.
