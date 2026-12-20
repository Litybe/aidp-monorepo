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
- freellmapi
- llm-provider
- free-llm-gateway
- aidp-desk
- aidp-studio
- claude-code
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
- session:77a0b2e4-c216-4fcb-b824-91556467290f
- session:4699150d-7a25-4020-8ea3-1a09ae2f6133
confidence: 0.9
evidence: 5
supersedes: M-423
created: 2026-12-03T15:55:34Z
updated: 2026-12-20T13:46:29Z
---

# Providers et FreeLLMAPI : config JSON et quotas

Centraliser providers (agy/Gemini, freellmapi), quotas, modèles et prix en config JSON. Utiliser tashfeenahmed/freellmapi (pas free-llm). Avec la clé API, seul /v1/usage répond (pas /api/free-tier). Derrière Claude Code, vérifier l'API réelle.
