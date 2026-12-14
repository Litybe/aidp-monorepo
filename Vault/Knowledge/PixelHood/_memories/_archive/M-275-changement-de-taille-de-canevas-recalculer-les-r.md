---
id: M-275
kind: gotcha
status: superseded
route: art
paths: []
tags:
- unity
- aseprite
- meta
- rects
- sprite
refs:
- session:31308abc-e27b-459a-8c7c-386a9181625b
confidence: 0.7
evidence: 1
created: 2026-12-01T13:09:23Z
updated: 2026-12-13T10:25:39Z
---

# Changement de taille de canevas : recalculer les rects du .meta Unity

Après avoir changé le canevas d'un sprite (ex. Squelette, Renard 40x32), les rects et pivots des frames dans le .meta Unity deviennent faux. Il faut recalculer les rects, réimporter le .meta (IDs conservés) et vérifier l'alignement des pieds sur chaque animation.
