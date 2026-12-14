---
id: M-337
kind: gotcha
status: active
route: code
paths: []
tags:
- freellmapi
- quotas
- aidp-desk
- aidp-studio
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.7
evidence: 1
created: 2026-12-02T19:01:10Z
updated: 2026-12-13T20:46:41Z
---

# FreeLLMAPI : quotas restants par fournisseur non accessibles par clé API

Avec la clé FreeLLMAPI, seul /v1/usage répond (requêtes et tokens du mois). Les quotas restants par fournisseur amont (/api/free-tier) exigent une session du tableau de bord. Objectif voulu (M-340) : afficher quotas agy et free LLM dans Desk/Studio. Seul /v1/usage est affichable par clé API : ne pas présenter les quotas restants comme disponibles.
