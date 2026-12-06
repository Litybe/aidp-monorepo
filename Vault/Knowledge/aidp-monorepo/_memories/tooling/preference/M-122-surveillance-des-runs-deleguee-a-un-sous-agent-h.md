---
id: M-122
kind: preference
status: active
route: tooling
paths: []
tags:
- aidp
- pipeline
- monitoring
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 1
created: 2026-11-16T18:01:34Z
updated: 2026-12-05T22:16:34Z
---

# Surveillance des runs déléguée à un sous-agent Haiku

Pour surveiller les runs de dev, utiliser un sous-agent Haiku. L'agent principal ne débloque un run que s'il y a un problème, sans le surveiller lui-même pendant toute la durée du run. Pourquoi : demande explicite de l'utilisateur pour limiter le temps d'attention et le coût.
