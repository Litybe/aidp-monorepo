---
id: M-424
kind: gotcha
status: archived
route: code
paths:
- src/aidp
tags:
- tests
- integration
- models
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.7
evidence: 1
created: 2026-12-05T09:20:30Z
updated: 2026-12-06T18:10:46Z
---

# Tests d'intégration : 6 échecs préexistants sur main, sans lien avec les changements

Sur main (53155573), 6 tests d'intégration échouent sans rapport avec Hermès : 3 attendent les anciens noms de modèles (`sonnet` au lieu de `medium`) et le contrôle de sources signale `shared.rs`. Les vérifier contre main avant de conclure à une régression causée par une nouvelle modification.
