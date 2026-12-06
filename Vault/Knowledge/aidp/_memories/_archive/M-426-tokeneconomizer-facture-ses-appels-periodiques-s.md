---
id: M-426
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- tokeneconomizer
- hermes
- cout
refs:
- session:e12f9442-2fb7-4a2d-a0e0-fa10674525f0
confidence: 0.7
evidence: 2
created: 2026-12-05T10:55:04Z
updated: 2026-12-06T18:10:46Z
---

# TokenEconomizer facture ses appels périodiques sur le modèle Hermes par défaut

Le plugin TokenEconomizer, en config globale, appelle le modèle Hermes par défaut toutes les 3 sessions pour proposer de nouveaux faits. Ces appels sont facturés sur ce modèle. Avant de l'activer ou de changer le modèle par défaut, chiffrer ce coût, comme pour les CI payantes.
