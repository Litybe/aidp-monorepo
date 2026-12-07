---
id: M-383
kind: decision
status: superseded
route: code
paths: []
tags:
- models
- tiers
- config
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T17:34:12Z
updated: 2026-12-05T22:16:34Z
---

# Niveaux de modèle uniformes : low, medium, high, fabulous

Ne plus mapper un modèle par stage (Haiku, Sonnet, Fable, Carbone, etc.). Utiliser une enum à 4 niveaux low/medium/high/fabulous, que chaque provider traduit vers son propre modèle. Pourquoi : l'utilisateur veut une configuration unique, lisible et interchangeable entre fournisseurs.
