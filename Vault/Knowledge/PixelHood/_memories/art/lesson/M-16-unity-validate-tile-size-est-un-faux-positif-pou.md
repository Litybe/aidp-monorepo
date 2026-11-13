---
id: M-16
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-275
- run:20261109-151237-fc1c
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:27Z
---

# unity_validate TILE_SIZE est un faux positif pour les icônes UI 6x6

Sur une icône UI (ex. cadenas de carte 6x6), unity_validate remonte TILE_SIZE (6x6 non multiple de 8). Cause : le profil PixelHood n'a pas de characterCanvas et force kind=tile. Ne pas corriger le sprite pour ça ; le signaler comme constat minor et corriger le profil si besoin.

**Why:** GH-275 (map_icon_lock_a2) : le constat était attendu pour une icône UI hors règle tuile.
**How to apply:** pour un asset UI non tuile, lire le finding TILE_SIZE comme un faux positif de profil, noter-le, ne pas recadrer l'asset.
