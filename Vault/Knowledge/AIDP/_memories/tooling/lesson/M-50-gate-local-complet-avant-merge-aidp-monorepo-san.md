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
- ci
refs:
- session:8b7c52f1-b16d-4237-bc0c-58ab8dcfeddc
- session:5f723bdc-720d-429d-917d-c99815a061c2
- session:add36dc6-b15a-4585-80a4-b7c9cdf9f96b
confidence: 0.9
evidence: 3
supersedes: M-421
created: 2026-11-12T14:53:45Z
updated: 2026-12-20T13:46:29Z
---

# Gate local complet avant merge (aidp-monorepo sans CI)

Le repo aidp-monorepo n'a aucune CI GitHub : avant tout merge, lancer le gate workspace complet en local, vérifier que la branche est à jour avec main et que tous les tests passent.
