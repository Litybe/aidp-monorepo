---
id: M-421
kind: preference
status: superseded
route: tooling
paths: []
tags:
- merge
- tests
- git
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.9
evidence: 1
created: 2026-12-04T18:42:58Z
updated: 2026-12-13T20:46:40Z
---

# Merger uniquement si tous les tests sont verts

Avant tout merge, revérifier que la branche est à jour avec main et que tous les tests passent. Si un test échoue, ne pas merger : rapporter les échecs tels quels à l'utilisateur.
