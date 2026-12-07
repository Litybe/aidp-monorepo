---
id: M-432
kind: decision
status: superseded
route: code
paths: []
tags:
- pipelines
- model
- effort
- defaults
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.9
evidence: 1
created: 2026-12-05T17:09:29Z
updated: 2026-12-05T22:16:34Z
---

# Étape sans model ni effort : tier le plus bas, effort low

Dans les pipelines, une étape sans `model:` tourne sur le tier le plus bas (low, haiku chez Claude) et une étape sans `effort:` tourne en low. Le rôle de l'agent ne change plus rien. Demandé explicitement par l'utilisateur : ne pas réintroduire de défaut par rôle dans le code.
