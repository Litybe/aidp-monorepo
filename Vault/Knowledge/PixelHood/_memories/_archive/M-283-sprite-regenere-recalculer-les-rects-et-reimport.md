---
id: M-283
kind: gotcha
status: superseded
route: art
paths: []
tags:
- unity
- meta
- rects
- pixellab
refs:
- session:31308abc-e27b-459a-8c7c-386a9181625b
confidence: 0.7
evidence: 1
created: 2026-12-01T14:17:08Z
updated: 2026-12-13T10:25:39Z
---

# Sprite regenere : recalculer les rects et reimporter le .meta dans Unity

Apres avoir regenere ou changer la taille d'un sprite (ex. canevas 40x32 ou 32x32), les rects des frames dans le .meta Unity deviennent faux. Il faut recalculer les rects, aligner les pieds, reimporter le .meta et ajuster le collider du prefab, sinon le sprite est decale ou mal cadre en jeu.
