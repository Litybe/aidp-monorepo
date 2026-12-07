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
refs:
- session:8b7c52f1-b16d-4237-bc0c-58ab8dcfeddc
confidence: 0.7
evidence: 1
created: 2026-11-12T14:53:45Z
updated: 2026-11-12T14:53:45Z
---

# Lancer le gate workspace complet avant de merger

Une PR a été mergée après seulement les tests unitaires gateway, le clippy gateway et la validation des templates et flows. Le gate workspace complet n'a pas tourné. Avant un merge, lancer le gate complet, ou indiquer explicitement dans le compte rendu ce qui n'a pas été vérifié.
