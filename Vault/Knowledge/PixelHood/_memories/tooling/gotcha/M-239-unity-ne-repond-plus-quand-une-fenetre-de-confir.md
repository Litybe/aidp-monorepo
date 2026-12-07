---
id: M-239
kind: gotcha
status: active
route: tooling
paths: []
tags:
- unity
- editor
- blocage
refs:
- session:4be5d652-04f6-4d7c-ba71-ddf567533d06
confidence: 0.7
evidence: 1
created: 2026-11-30T11:24:57Z
updated: 2026-12-06T20:41:34Z
---

# Unity ne répond plus quand une fenêtre de confirmation bloque l'éditeur

Quand une scène est modifiée (titre `Level_1*`), Unity peut ouvrir une fenêtre de confirmation modale. Tous les appels à l'éditeur expirent alors. Avant de piloter Unity, vérifier qu'aucune scène n'est sale ou fermer la fenêtre. Observé une fois, cause non confirmée.
