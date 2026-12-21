---
id: M-225
kind: gotcha
status: active
route: tooling
paths:
- Assets/**
- Assets/Scripts/Tests/**
- Assets/Scripts/Tests/Editor/**
- Assets/Scripts/**
- Assets/Tests/Playtest/**
tags:
- unity-lane
- tests
- meta
- playtest
refs:
- issue:GH-681
- pr:759
- run:20261127-210104-5fbc
- issue:GH-669
- pr:676
- run:20261127-090628-d790
- issue:GH-820
- pr:853
- run:20261130-072508-6cb0
- pr:651
- issue:GH-623
- run:20261125-222204-c1ac
confidence: 0.9
evidence: 5
supersedes: M-217
created: 2026-11-27T21:34:49Z
updated: 2026-12-20T13:46:30Z
---

# unity_lane verify : commits seuls, regex, .meta

Committer avant unity_lane.py verify (ne teste que HEAD) et contrôler sha. --filter est une regex. Ne jamais committer un .cs sans son .meta sous peine de bloquer le checkout de la lane.
