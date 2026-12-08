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
updated: 2026-12-07T21:46:12Z
---

# Un projet Unity par lane (test, dev, bug)

Chaque lane a son propre projet Unity : les projets des lanes test, dev et bug (PixelHood, PixelHood_lane_dev, PixelHood_lane_bug) sont sur le Dev Drive W: (M-407).

Pourquoi : un dépôt partagé crée des blocages entre lanes parallèles. Ne pas copier le projet à la volée pour créer une lane : ~4 Go, trop lent sur HDD (et la copie recrée des .meta avec de nouveaux GUID). Éviter toute copie complète.

Plus aucune exception sur C: ou D: (M-407).
