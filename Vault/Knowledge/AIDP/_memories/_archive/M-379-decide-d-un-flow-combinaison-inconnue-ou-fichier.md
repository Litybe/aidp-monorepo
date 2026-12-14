---
id: M-379
kind: convention
status: superseded
route: code
paths: []
tags:
- review.decide
- flow
- auto-merge
- approbation
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.7
evidence: 1
created: 2026-12-03T16:06:28Z
updated: 2026-12-13T20:46:40Z
---

# decide d'un flow : combinaison inconnue ou fichier illisible = ask

La future action review.decide (Rust) applique la table des settings aux constats et rend fix, ask ou accept. Une combinaison absente de la table, ou un fichier de constats illisible, donne ask, jamais un fix ou un accept par défaut. Le fix automatique ne porte que sur les constats marqués fix. fix_approval et spec_approval ne reviennent que lorsque la table dit ask.
