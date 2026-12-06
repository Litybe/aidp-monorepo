---
id: M-140
kind: decision
status: archived
route: tooling
paths:
- C:\UNITY_PROJECT\PixelHood_lane_dev
- C:\UNITY_PROJECT\PixelHood_lane_bug
tags:
- unity
- lanes
- hdd
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-17T00:31:49Z
updated: 2026-12-05T22:16:34Z
---

# Un projet Unity par lane, pas de copie du projet de 4 Go

Chaque lane utilise son propre projet Unity : tests (répo actuel), dev (C:\UNITY_PROJECT\PixelHood_lane_dev) et bug (C:\UNITY_PROJECT\PixelHood_lane_bug). Copier les 4 Go du projet sur le HDD est trop lent. Le répo durable de C: reste utilisé pour les tests.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-128.
