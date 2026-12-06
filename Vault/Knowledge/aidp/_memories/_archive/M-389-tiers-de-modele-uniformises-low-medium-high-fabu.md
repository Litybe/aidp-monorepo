---
id: M-389
kind: decision
status: archived
route: code
paths: []
tags:
- models
- config
- providers
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 2
created: 2026-12-03T18:32:02Z
updated: 2026-12-06T18:10:46Z
---

# Tiers de modèle uniformisés : low, medium, high, fabulous

Remplacer le mapping par étape (Haiku, Sonnet, Fable, Carbone...) par une enum unique à 4 niveaux : low, medium, high, fabulous. La correspondance vers chaque provider vit dans une configuration JSON sur le PC, modifiable depuis le front, Desk ou l'APK, jamais en dur dans AIDP. Pourquoi : changer de provider sans toucher au code des stages.
