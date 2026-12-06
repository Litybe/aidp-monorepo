---
id: M-168
kind: decision
status: archived
route: art
paths: []
tags:
- review
- fix
- human-in-loop
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.9
evidence: 1
created: 2026-11-19T17:23:16Z
updated: 2026-12-06T18:10:46Z
---

# Review d'art : approbation humaine avant tout fix

Dans les issues de création d'art, la review ne corrige jamais automatiquement : elle demande l'approbation de l'utilisateur, avec les preuves (étape fix_approval, choix ok/ko), avant tout fix. Quand le fix est approuvé, TOUS les défauts majeurs sont corrigés en une seule passe. Raison : dans 99 % des cas, le sprite sorti de l'implémentation est meilleur qu'après les fix de review.
