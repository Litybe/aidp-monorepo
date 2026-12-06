---
id: M-128
kind: decision
status: active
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
updated: 2026-12-05T22:16:34Z
---

# Un projet Unity par lane (test, dev, bug)

Chaque lane a son propre projet Unity : la lane test garde le dépôt durable C:\UNITY_PROJECT\PixelHood, la lane dev utilise C:\UNITY_PROJECT\PixelHood_lane_dev et la lane bug utilise C:\UNITY_PROJECT\PixelHood_lane_bug.

Pourquoi : un dépôt partagé crée des blocages entre lanes parallèles. Ne pas copier le projet à la volée pour créer une lane : ~4 Go, trop lent sur HDD (et la copie recrée des .meta avec de nouveaux GUID). Éviter toute copie complète.

Les projets Unity sur C: sont l'exception assumée à « rien sur C: » (voir _global M-36).
