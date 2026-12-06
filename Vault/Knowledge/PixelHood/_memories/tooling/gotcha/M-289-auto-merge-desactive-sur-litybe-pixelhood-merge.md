---
id: M-289
kind: gotcha
status: active
route: tooling
paths: []
tags:
- github
- merge
- ci
- PixelHood
refs:
- session:7ae3f0a8-9296-47c6-9567-e63ee4b0bcb8
confidence: 0.7
evidence: 1
created: 2026-12-01T16:35:52Z
updated: 2026-12-01T16:35:52Z
---

# Auto-merge désactivé sur Litybe/PixelHood : merge manuel après CI verte

L'auto-merge est désactivé sur le dépôt Litybe/PixelHood. Une PR ne se merge donc pas toute seule quand la CI passe : il faut la merger à la main une fois les checks verts. Observé une fois, pendant la PR #885.
