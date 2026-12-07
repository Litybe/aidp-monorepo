---
id: M-418
kind: preference
status: superseded
route: code
paths: []
tags:
- costs
- config
- pricing
- providers
refs:
- session:77a0b2e4-c216-4fcb-b824-91556467290f
confidence: 0.9
evidence: 1
created: 2026-12-04T17:34:58Z
updated: 2026-12-05T22:16:34Z
---

# Coûts LLM : grille de prix dans la config, sans redemander une fois le plan validé

Pour calculer les coûts des providers (ex. Gemini), récupérer la grille tarifaire officielle sur internet, la stocker dans la config (prices), puis calculer à partir de celle-ci. Une fois le plan validé, exécuter sans redemander confirmation à chaque étape.
