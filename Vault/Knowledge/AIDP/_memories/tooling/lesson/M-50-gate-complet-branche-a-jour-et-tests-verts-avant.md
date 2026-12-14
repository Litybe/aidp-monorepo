---
id: M-50
kind: lesson
status: active
route: tooling
paths:
- crates/aidp-gateway/tests/unit/flow_actions_tests.rs
tags:
- merge
- gate
- tests
- git
refs:
- session:8b7c52f1-b16d-4237-bc0c-58ab8dcfeddc
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.9
evidence: 2
supersedes: M-421
created: 2026-11-12T14:53:45Z
updated: 2026-12-13T20:46:40Z
---

# Gate complet, branche à jour et tests verts avant merge

Avant tout merge : 1) lancer le gate workspace complet ; 2) vérifier que la branche est à jour avec main ; 3) vérifier que tous les tests passent. Si un test échoue, ne pas merger : rapporter les échecs tels quels à l'utilisateur. Exception : si des échecs existent déjà sur main (M-424), les vérifier contre main avant de conclure à une régression. Cas vécu : PR mergée après les seuls tests gateway. Pourquoi : éviter les merges sur gate partiel.
