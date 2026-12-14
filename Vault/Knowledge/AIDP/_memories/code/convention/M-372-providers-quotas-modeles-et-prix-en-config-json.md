---
id: M-372
kind: convention
status: active
route: code
paths: []
tags:
- config
- providers
- quotas
- costs
- pricing
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
- session:77a0b2e4-c216-4fcb-b824-91556467290f
confidence: 0.9
evidence: 2
supersedes: M-423
created: 2026-12-03T15:55:34Z
updated: 2026-12-13T20:46:40Z
---

# Providers, quotas, modèles et prix en config JSON

Les providers (agy/Antigravity, Gemini, free LLM API), leurs quotas de tokens, leurs modèles et la grille de prix par modèle (prices) doivent être dans une configuration JSON sur le PC, éditable depuis le front, Desk ou l'APK. Ne rien coder en dur dans AIDP : ni providers, ni modèles, ni prix. Les prix viennent des tarifs publics des providers. Demande explicite de l'utilisateur. Pourquoi : changer de provider ou de tarif sans toucher au code.
