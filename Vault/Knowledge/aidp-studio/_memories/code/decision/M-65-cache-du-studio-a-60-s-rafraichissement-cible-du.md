---
id: M-65
kind: decision
status: active
route: code
paths:
- D:\AIDP\src\aidp-studio-cache\src\api\targetedRefresh.ts
tags:
- cache
- studio
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.7
evidence: 1
created: 2026-11-12T19:02:12Z
updated: 2026-11-12T19:02:12Z
---

# Cache du studio à 60 s, rafraîchissement ciblé du ticket touché par une action

Le cache du studio est fixé à 60 s. Après une action (par exemple annuler un run), seul le ticket concerné est relu, pas tout le cache. Pourquoi : éviter de tout recharger à chaque action.
