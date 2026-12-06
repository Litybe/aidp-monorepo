---
id: M-229
kind: preference
status: archived
route: tooling
paths:
- .github/workflows/aidp-rust.yml
tags:
- ci
- cout
- github-actions
refs:
- session:6e724820-d69b-46e4-930a-9dae4dd8ec82
confidence: 0.9
evidence: 1
created: 2026-11-29T11:51:03Z
updated: 2026-12-06T18:10:46Z
---

# Ne pas interroger la CI en boucle

L'utilisateur veut que la CI soit surveillée sans polling répété. Lancer le run puis attendre qu'il demande la durée, plutôt que de vérifier l'état en boucle. Les minutes CI sont facturées x2 et le crédit gratuit est limité.
