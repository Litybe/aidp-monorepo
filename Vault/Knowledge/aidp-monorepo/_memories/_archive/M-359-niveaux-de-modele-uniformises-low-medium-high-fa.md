---
id: M-359
kind: decision
status: superseded
route: code
paths: []
tags:
- model-tiers
- providers
- aidp
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 2
created: 2026-12-03T12:48:27Z
updated: 2026-12-07T21:46:12Z
---

# Niveaux de modèle uniformisés : low, medium, high, fabulous

Ne plus mapper les modèles (Hydrogène, Sonnet, Fable, Carbone…) stage par stage. Utiliser une enum unique à 4 niveaux : low, medium, high, fabulous. Chaque provider traduit ces niveaux vers ses propres modèles. Pourquoi : une seule notion de tier à maintenir, et pas de config spécifique à chaque stage.
