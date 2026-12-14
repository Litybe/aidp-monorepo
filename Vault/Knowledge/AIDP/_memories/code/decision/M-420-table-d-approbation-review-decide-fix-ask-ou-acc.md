---
id: M-420
kind: decision
status: active
route: code
paths: []
tags:
- approval
- decision-engine
- flows
- review.decide
- flow
- auto-merge
- approbation
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.7
evidence: 2
supersedes: M-379
created: 2026-12-04T18:42:56Z
updated: 2026-12-13T20:46:40Z
---

# Table d'approbation review.decide : fix, ask ou accept

Table unique d'approbation : catégorie × gravité, dans la politique d'approbation. La future action review.decide (Rust) l'applique aux constats et rend fix, ask ou accept. Combinaison absente ou fichier de constats illisible : ask, jamais fix ni accept par défaut. Le fix auto ne porte que sur les constats marqués fix. fix_approval et spec_approval reviennent seulement si la table dit ask. Fixes peu graves : auto-approuvés ou auto-mergés. Hors art : l'art garde l'approbation humaine (M-168). Pourquoi : ne pas demander à chaque fois, et ne jamais deviner sur un cas inconnu.
