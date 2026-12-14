---
id: M-307
kind: gotcha
status: superseded
route: tooling
paths: []
tags:
- ci
- unity
- tests
- pixelhood
refs:
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.7
evidence: 1
created: 2026-12-02T00:57:56Z
updated: 2026-12-13T20:46:45Z
---

# La CI PixelHood ne lance pas les tests EditMode Unity

Un check CI vert ne prouve ni que le code compile dans Unity ni que les tests EditMode passent : la CI ne lance que Trivy et la vérification des .meta. Avant de considérer une feature validée, ouvrir le projet dans Unity, laisser compiler, puis lancer les tests EditMode.
