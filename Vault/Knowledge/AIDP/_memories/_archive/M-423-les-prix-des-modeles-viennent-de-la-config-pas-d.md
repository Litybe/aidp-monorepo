---
id: M-423
kind: convention
status: superseded
route: code
paths: []
tags:
- costs
- pricing
- config
refs:
- session:77a0b2e4-c216-4fcb-b824-91556467290f
confidence: 0.7
evidence: 1
created: 2026-12-04T21:51:15Z
updated: 2026-12-13T20:46:40Z
---

# Les prix des modèles viennent de la config, pas du code

Le calcul des coûts utilise une grille de prix par modèle stockée dans la config (prices). Cette grille se récupère depuis les tarifs publics des providers. Ne pas coder les prix en dur dans le code.
