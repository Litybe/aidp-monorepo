---
id: M-361
kind: convention
status: superseded
route: code
paths: []
tags:
- config
- providers
- model-tiers
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 2
created: 2026-12-03T12:48:28Z
updated: 2026-12-07T21:46:12Z
---

# Config des providers et des tiers en JSON sur le PC, pas en dur

Les providers, les tiers et leurs modèles doivent être dans une configuration JSON sur le PC, modifiable facilement depuis le front, aidp-desk et l'APK. Ne rien coder en dur dans IDP. Pourquoi : l'utilisateur veut changer les réglages sans recompiler.
