---
id: M-440
kind: decision
status: archived
route: code
paths: []
tags:
- workflow
- model
- effort
- default
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.9
evidence: 1
created: 2026-12-05T20:14:54Z
updated: 2026-12-06T18:10:46Z
---

# Une étape sans modèle ni effort tourne sur le palier le plus bas, effort low

Dans un workflow, une étape sans effort définie utilise low. Sans modèle défini, elle utilise le palier le plus bas du catalogue. Décision de l'utilisateur, implémentée dans feat(core,skill).
