---
id: M-209
kind: gotcha
status: active
route: code
paths:
- Assets/Scripts/**
tags:
- unity-lane
- meta
refs:
- pr:651
- issue:GH-623
- run:20261125-222204-c1ac
confidence: 0.85
evidence: 1
created: 2026-11-25T22:40:21Z
updated: 2026-11-25T22:40:21Z
---

# unity_lane : un .cs commité sans .meta bloque le checkout quand on ajoute ensuite ce .meta

Si une branche commite un script sans son .meta, la lane en génère un non suivi. Commiter plus tard ce .meta fait échouer unity_lane.py verify au git checkout (untracked working tree files would be overwritten). Commiter le .meta dès la création du script, avant le premier verify.
