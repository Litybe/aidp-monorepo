---
id: M-230
kind: preference
status: superseded
route: tooling
paths: []
tags:
- cargo
- build
- tests
refs:
- session:6e724820-d69b-46e4-930a-9dae4dd8ec82
confidence: 0.9
evidence: 1
created: 2026-11-29T13:29:29Z
updated: 2026-12-07T21:46:12Z
---

# Une seule commande cargo à la fois

L'utilisateur veut qu'une seule commande cargo tourne à la fois : ne pas lancer de builds ni de tests cargo en parallèle. La raison n'a pas été précisée ; éviter les conflits de verrous sur target/ est une hypothèse.
