---
id: M-48
kind: fact
status: active
route: code
paths:
- crates/aidp-tickets/src/config.rs
- crates/aidp-tickets/src/dispatcher_state.rs
- crates/aidp-gateway/src/dispatcher.rs
tags:
- dispatcher
- bug-lane
- tickets
refs:
- session:61c15454-67e4-45d3-a48d-48872d6c4d26
confidence: 0.7
evidence: 1
created: 2026-11-12T14:37:25Z
updated: 2026-12-07T21:46:12Z
---

# dispatcher.bug_slots : voie bug séparée des slots dev

Les tickets bug ont une voie propre bornée par dispatcher.bug_slots (défaut 1), distincte de slots et test_slots. Un bug ne consomme jamais de slot dev et se lance même si la voie dev est pleine ; budget_left s'applique aux deux voies. bug_slots se règle dans la config tickets seulement, pas encore dans les réglages gateway.
