---
id: M-288
kind: gotcha
status: active
route: art
paths: []
tags:
- unity
- sprite
- meta
- aseprite
refs:
- session:31308abc-e27b-459a-8c7c-386a9181625b
confidence: 0.7
evidence: 1
created: 2026-12-01T15:25:59Z
updated: 2026-12-01T15:25:59Z
---

# Unity : rects des .meta à recalculer après changement de canevas

Quand le canevas d'un sprite change de taille (ex. 40x32 ou 32x32), les rects et pivots des frames dans le .meta Unity deviennent faux. Il faut recalculer les rects, réaligner les pieds, puis réimporter le .meta. Sans cela, les sprites sont décalés en jeu.
