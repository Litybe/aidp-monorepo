---
id: M-128
kind: decision
status: archived
route: tooling
paths: []
tags:
- unity
- lanes
- projet
- blocage
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T21:58:48Z
updated: 2026-11-19T17:21:47Z
---

# Un projet Unity par lane (test, dev, bug)

Chaque lane a son propre projet Unity : la lane test garde son dépôt actuel, la lane dev utilise C:\UNITY_PROJECT\PixelHood_lane_dev et la lane bug utilise C:\UNITY_PROJECT\PixelHood_lane_bug. Éviter de copier le projet (4 Go sur HDD, trop long) et ne pas partager un seul projet entre lanes.
