---
id: M-218
kind: convention
status: archived
route: tooling
paths:
- gateway/routing.yaml
tags:
- audio
- dispatcher
- routing
- lane
refs:
- session:add36dc6-b15a-4585-80a4-b7c9cdf9f96b
confidence: 0.9
evidence: 1
created: 2026-11-27T10:14:24Z
updated: 2026-12-06T18:10:46Z
---

# Tickets audio : même lane que dev/art/map/docs, un à la fois

Les tickets de type audio (route `audio`, flow `game-audio`) doivent être dispatchés comme les autres types d'issue : une seule issue à la fois dans la lane, pas de dispatch parallèle. Ils partagent la lane avec dev/art/map/docs. Demande explicite de l'utilisateur.
