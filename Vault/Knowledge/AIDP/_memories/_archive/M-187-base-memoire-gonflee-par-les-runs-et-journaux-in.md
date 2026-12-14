---
id: M-187
kind: incident
status: superseded
route: tooling
paths:
- src/aidp/crates/aidp-gateway/src/memory_ingest.rs
- src/aidp/crates/aidp-memory/src/store.rs
tags:
- memory
- incident
- prune
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
confidence: 0.9
evidence: 1
created: 2026-11-20T09:03:35Z
updated: 2026-12-12T12:06:06Z
---

# Base mémoire gonflée par les runs et journaux indexés

La base mémoire AIDP atteignait 617 Mo : les fichiers run et les journaux de session étaient indexés (environ 19 000 fichiers, 106 000 chunks), et les runs hors dépôt créaient de faux projets GH-*. Ces sources ne sont plus indexées et `memory prune` purge l'existant : 617 à 41 Mo, mémoires M-xxx intactes, intégrité ok.
